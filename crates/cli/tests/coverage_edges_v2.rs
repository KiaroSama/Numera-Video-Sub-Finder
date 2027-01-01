use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    sync::atomic::{AtomicU32, Ordering},
};

static NEXT: AtomicU32 = AtomicU32::new(0);

fn root() -> PathBuf {
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("nvsf-cov2-{}-{id}", std::process::id()));
    std::fs::create_dir_all(path.join("data")).expect("data dir");
    path
}

fn run_nvsf(root: &Path, args: &[&str]) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_Numera-Video-Sub-Finder-cli"));
    cmd.arg("--data-root")
        .arg(root.join("data"))
        .args(args)
        .current_dir(root)
        .env("NVSF_RUNTIME_ROOT", root.join("empty-runtimes"))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd.output().expect("run nvsf")
}

fn write_sample_project(path: &Path, video: &Path, output_srt: &Path) {
    let project = json!({
        "schema": 1,
        "source_hash": "a".repeat(64),
        "config_hash": "b".repeat(64),
        "model_hash": "c".repeat(64),
        "config": {
            "input": video.to_string_lossy(),
            "output": output_srt.to_string_lossy(),
            "data_root": null,
            "language": "en",
            "device": "cpu",
            "quality": "balanced",
            "regions": [{"x": 0.1, "y": 0.8, "width": 0.8, "height": 0.15}],
            "exclusions": [],
            "start_ms": 0,
            "end_ms": null,
            "threads": 1,
            "overwrite": true,
            "normalize_persian": false,
            "min_confidence": 0.7,
            "gpu_required": false,
            "accelerator_required": false
        },
        "media": {
            "width": 1280,
            "height": 720,
            "duration_ms": 10000,
            "codec": "h264",
            "time_base_num": 1,
            "time_base_den": 1000,
            "subtitle_streams": 0,
            "rotation": 0
        },
        "cues": [
            {
                "id": 1,
                "track": 0,
                "start_ms": 0,
                "end_ms": 2000,
                "text": "Hello",
                "raw_text": "Hello",
                "confidence": 0.95,
                "reviewed": false,
                "edited": false,
                "crop": null
            },
            {
                "id": 2,
                "track": 0,
                "start_ms": 2500,
                "end_ms": 5000,
                "text": "World",
                "raw_text": "World",
                "confidence": 0.90,
                "reviewed": false,
                "edited": false,
                "crop": null
            }
        ],
        "processed_ms": 5000,
        "active_appearances": [],
        "completed": true,
        "warnings": []
    });
    std::fs::write(path, serde_json::to_vec_pretty(&project).unwrap()).unwrap();
}

#[test]
fn updates_and_preferences_cli_cover_status_config_validation_and_verify() {
    let dir = root();

    // Updates status + invalid format + config toggle + download/verify guards.
    let st = run_nvsf(&dir, &["updates", "status", "--format", "portable"]);
    assert!(
        st.status.success(),
        "{}",
        String::from_utf8_lossy(&st.stderr)
    );
    let val: Value = serde_json::from_slice(&st.stdout).unwrap();
    assert_eq!(val["enabled"], true);

    assert!(
        !run_nvsf(&dir, &["updates", "status", "--format", "bogus"])
            .status
            .success()
    );
    assert!(
        !run_nvsf(&dir, &["updates", "check", "--format", "bogus"])
            .status
            .success()
    );

    let off = run_nvsf(&dir, &["updates", "config", "--enabled", "false"]);
    assert!(off.status.success());
    let on = run_nvsf(&dir, &["updates", "config", "--enabled", "true"]);
    assert!(on.status.success());

    // Download requires consent and cached offer token.
    assert!(
        !run_nvsf(&dir, &["updates", "download", "--token", "missing"])
            .status
            .success()
    );
    assert!(
        !run_nvsf(
            &dir,
            &["updates", "download", "--token", "missing", "--consent"]
        )
        .status
        .success()
    );

    // Verify fails cleanly on missing file, bad sig, and missing args.
    let dummy = dir.join("upd.bin");
    std::fs::write(&dummy, b"payload").unwrap();
    assert!(!run_nvsf(&dir, &["updates", "verify"]).status.success());
    assert!(
        !run_nvsf(
            &dir,
            &[
                "updates",
                "verify",
                "--file",
                dummy.to_str().unwrap(),
                "--signature",
                "not-a-sig",
                "--version",
                "9.9.9"
            ]
        )
        .status
        .success()
    );
    assert!(
        !run_nvsf(&dir, &["updates", "verify", "--token", "missing"])
            .status
            .success()
    );

    // Preferences get / set / reset + cache status / clear.
    let pg = run_nvsf(&dir, &["preferences", "get"]);
    assert!(pg.status.success());
    let ps = run_nvsf(
        &dir,
        &[
            "preferences",
            "set",
            "--theme",
            "dark",
            "--surface",
            "midnight",
            "--palette",
            "nord",
            "--accent",
            "cyan",
            "--font-size",
            "15",
            "--snap-to-guides",
            "true",
            "--guide-color",
            "#22d3ee",
            "--timeline-follow-cti",
            "false",
            "--start-maximized",
            "true",
            "--gpu-decode",
            "true",
            "--prefer-high-performance-gpu",
            "true",
            "--custom-bg",
            "#111827",
            "--custom-surface",
            "#1f2937",
            "--custom-text",
            "#f9fafb",
            "--custom-accent",
            "#38bdf8",
            "--update-checks",
            "false",
            "--reset-last-attempt",
        ],
    );
    assert!(
        ps.status.success(),
        "{}",
        String::from_utf8_lossy(&ps.stderr)
    );
    let pr = run_nvsf(&dir, &["preferences", "reset"]);
    assert!(pr.status.success());

    let cs = run_nvsf(&dir, &["cache", "status"]);
    assert!(cs.status.success());
    let cc = run_nvsf(&dir, &["cache", "clear"]);
    assert!(cc.status.success());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn preview_and_project_cli_cover_error_and_mutation_branches() {
    let dir = root();
    let missing_vid = dir.join("missing.mp4");
    let out_png = dir.join("frame.png");
    let strip_dir = dir.join("strip");

    // Preview frame & strip fail cleanly on missing video / bad args.
    assert!(
        !run_nvsf(&dir, &["probe", missing_vid.to_str().unwrap()])
            .status
            .success()
    );
    assert!(
        !run_nvsf(
            &dir,
            &[
                "preview",
                "frame",
                "--input",
                missing_vid.to_str().unwrap(),
                "--at-ms",
                "0",
                "--output",
                out_png.to_str().unwrap(),
            ]
        )
        .status
        .success()
    );
    assert!(
        !run_nvsf(
            &dir,
            &[
                "preview",
                "strip",
                "--input",
                missing_vid.to_str().unwrap(),
                "--output-dir",
                strip_dir.to_str().unwrap(),
                "--count",
                "0",
            ]
        )
        .status
        .success()
    );
    assert!(
        !run_nvsf(
            &dir,
            &[
                "preview",
                "strip",
                "--input",
                missing_vid.to_str().unwrap(),
                "--output-dir",
                strip_dir.to_str().unwrap(),
                "--count",
                "3",
                "--start-ms",
                "500",
                "--end-ms",
                "100",
            ]
        )
        .status
        .success()
    );

    // Project inspect, cues, edit, accept, revert, split, merge, and export formats.
    let proj_path = dir.join("sample.nvsf");
    let out_srt = dir.join("out.srt");
    write_sample_project(&proj_path, &missing_vid, &out_srt);
    let p = proj_path.to_str().unwrap();

    assert!(run_nvsf(&dir, &["project", "inspect", p]).status.success());
    assert!(
        run_nvsf(&dir, &["project", "cues", p, "--query", "Hel"])
            .status
            .success()
    );
    assert!(
        !run_nvsf(&dir, &["project", "cues", p, "--filter", "bogus"])
            .status
            .success()
    );

    let edited = dir.join("edited.nvsf");
    assert!(
        run_nvsf(
            &dir,
            &[
                "project",
                "edit-cue",
                p,
                "--id",
                "1",
                "--text",
                "Updated",
                "--output",
                edited.to_str().unwrap()
            ]
        )
        .status
        .success()
    );
    let ep = edited.to_str().unwrap();
    assert!(
        run_nvsf(&dir, &["project", "accept-cue", ep, "--id", "1"])
            .status
            .success()
    );
    assert!(
        run_nvsf(&dir, &["project", "revert-cue", ep, "--id", "1"])
            .status
            .success()
    );
    assert!(
        run_nvsf(
            &dir,
            &["project", "split-cue", ep, "--id", "2", "--at-ms", "3500"]
        )
        .status
        .success()
    );
    assert!(
        run_nvsf(
            &dir,
            &["project", "merge-cues", ep, "--first", "1", "--second", "2"]
        )
        .status
        .success()
    );

    for fmt in ["srt", "vtt", "ass", "json"] {
        let dest = dir.join(format!("exp.{fmt}"));
        let r = run_nvsf(
            &dir,
            &[
                "export",
                ep,
                dest.to_str().unwrap(),
                "--format",
                fmt,
                "--overwrite",
            ],
        );
        assert!(
            r.status.success(),
            "export {fmt}: {}",
            String::from_utf8_lossy(&r.stderr)
        );
        assert!(dest.is_file());
    }
    assert!(
        !run_nvsf(
            &dir,
            &[
                "export",
                ep,
                dir.join("bad.xyz").to_str().unwrap(),
                "--format",
                "xyz"
            ]
        )
        .status
        .success()
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cli_discovery_and_cached_offer_branches() {
    let dir = root();

    let doc = run_nvsf(&dir, &["doctor", "--format", "json"]);
    assert!(
        doc.status.success(),
        "{}",
        String::from_utf8_lossy(&doc.stderr)
    );
    let doc_json: Value = serde_json::from_slice(&doc.stdout).unwrap();
    assert!(doc_json["version"].as_str().is_some());

    let deps = run_nvsf(&dir, &["dependencies"]);
    assert!(
        deps.status.success(),
        "{}",
        String::from_utf8_lossy(&deps.stderr)
    );

    let mods = run_nvsf(&dir, &["models", "list"]);
    assert!(mods.status.success());

    let langs = run_nvsf(&dir, &["languages", "list"]);
    assert!(langs.status.success());

    let q = run_nvsf(&dir, &["queue", "list"]);
    assert!(q.status.success());

    assert!(
        !run_nvsf(
            &dir,
            &["resume", dir.join("missing.nvsf.json").to_str().unwrap()]
        )
        .status
        .success()
    );
    assert!(
        !run_nvsf(
            &dir,
            &[
                "regions",
                "suggest",
                dir.join("missing.mp4").to_str().unwrap(),
                "--language",
                "bogus"
            ]
        )
        .status
        .success()
    );
    assert!(
        !run_nvsf(
            &dir,
            &[
                "regions",
                "suggest",
                dir.join("missing.mp4").to_str().unwrap(),
                "--language",
                "en"
            ]
        )
        .status
        .success()
    );

    // Pre-seed cached update offer to exercise load_cached_offer and token verify branch.
    let cache_dir = dir.join("data").join("cache");
    std::fs::create_dir_all(&cache_dir).unwrap();
    let payload = dir.join("fake-update.zip");
    std::fs::write(&payload, b"tampered").unwrap();
    let offer = json!({
        "schema": 1,
        "token": "tok-test-123",
        "version": "9.9.9",
        "notes": "Test offer",
        "target": "linux-x64-portable",
        "artifact": {
            "url": "https://github.com/KiaroSama/Numera-Video-Sub-Finder/releases/download/v9.9.9/app.zip",
            "signature": "bad-sig",
            "sha256": "a".repeat(64),
            "bytes": 8
        },
        "checked_at": 1700000000,
        "downloaded_path": payload.to_string_lossy()
    });
    std::fs::write(
        cache_dir.join("cli-update-offer.json"),
        serde_json::to_vec(&offer).unwrap(),
    )
    .unwrap();
    let st = run_nvsf(&dir, &["updates", "status", "--format", "portable"]);
    assert!(st.status.success());
    assert!(
        !run_nvsf(&dir, &["updates", "verify", "--token", "tok-test-123"])
            .status
            .success()
    );

    // Oversized / unsupported cached offer schema fails cleanly.
    std::fs::write(cache_dir.join("cli-update-offer.json"), br#"{"schema":2}"#).unwrap();
    assert!(
        !run_nvsf(&dir, &["updates", "verify", "--token", "tok-test-123"])
            .status
            .success()
    );

    // Additional CLI error branches in main.rs run().
    assert!(
        !run_nvsf(&dir, &["dependencies", "--repair"])
            .status
            .success()
    );
    assert!(!run_nvsf(&dir, &["models", "verify"]).status.success());
    assert!(
        !run_nvsf(&dir, &["languages", "install", "bad/code"])
            .status
            .success()
    );
    assert!(!run_nvsf(&dir, &["worker"]).status.success());

    let _ = std::fs::remove_dir_all(&dir);
}
