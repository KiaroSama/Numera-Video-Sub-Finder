use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    sync::atomic::{AtomicU32, Ordering},
};

static NEXT: AtomicU32 = AtomicU32::new(0);

fn root() -> PathBuf {
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("nvsf-cov-{}-{id}", std::process::id()));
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
            "regions": [{ "x": 0.0, "y": 0.7, "width": 1.0, "height": 0.3 }],
            "exclusions": [],
            "start_ms": 0,
            "end_ms": null,
            "threads": 2,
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
                "start_ms": 1000,
                "end_ms": 2500,
                "text": "First line",
                "raw_text": "First line",
                "confidence": 0.95,
                "reviewed": false,
                "edited": false,
                "crop": null
            },
            {
                "id": 2,
                "track": 0,
                "start_ms": 3000,
                "end_ms": 5000,
                "text": "Second line",
                "raw_text": "Second line",
                "confidence": 0.55,
                "reviewed": false,
                "edited": false,
                "crop": null
            }
        ],
        "processed_ms": 10000,
        "active_appearances": [],
        "completed": true,
        "warnings": []
    });
    std::fs::write(path, serde_json::to_vec_pretty(&project).unwrap()).unwrap();
}

#[test]
fn preferences_and_updates_cover_status_config_and_validation_errors() {
    let dir = root();
    let out = run_nvsf(&dir, &["preferences", "get"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let prefs: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(prefs["update_checks_enabled"], true);

    // Missing flags rejected cleanly.
    assert!(!run_nvsf(&dir, &["preferences", "set"]).status.success());

    // Valid preferences round-trip.
    let set_off = run_nvsf(&dir, &["preferences", "set", "--update-checks", "false"]);
    assert!(set_off.status.success());
    let set_on = run_nvsf(
        &dir,
        &[
            "preferences",
            "set",
            "--update-checks",
            "true",
            "--reset-last-attempt",
        ],
    );
    assert!(set_on.status.success());

    // Updates status accepts valid packaging formats and rejects bogus ones.
    for fmt in ["portable", "msi", "appimage", "deb", "rpm"] {
        let st = run_nvsf(&dir, &["updates", "status", "--format", fmt]);
        assert!(
            st.status.success(),
            "format {fmt}: {}",
            String::from_utf8_lossy(&st.stderr)
        );
    }
    assert!(
        !run_nvsf(&dir, &["updates", "status", "--format", "xml"])
            .status
            .success()
    );

    assert!(
        run_nvsf(&dir, &["updates", "config", "--enabled", "false"])
            .status
            .success()
    );
    assert!(
        run_nvsf(&dir, &["updates", "config", "--enabled", "true"])
            .status
            .success()
    );

    // Verify validates required args and missing artifact safely.
    assert!(!run_nvsf(&dir, &["updates", "verify"]).status.success());
    assert!(
        !run_nvsf(&dir, &["updates", "verify", "--file", "missing.msi"])
            .status
            .success()
    );
    assert!(
        !run_nvsf(
            &dir,
            &[
                "updates",
                "verify",
                "--file",
                "missing.msi",
                "--signature",
                "missing.sig",
            ]
        )
        .status
        .success()
    );
    assert!(
        !run_nvsf(
            &dir,
            &[
                "updates",
                "verify",
                "--file",
                "missing.msi",
                "--signature",
                "missing.sig",
                "--version",
                "0.9.1",
            ]
        )
        .status
        .success()
    );

    // Download requires explicit consent.
    assert!(
        !run_nvsf(&dir, &["updates", "download", "--token", "upd-fake"])
            .status
            .success()
    );

    // Corrupt and wrong-schema cached offer fail closed cleanly in status.
    let cache = dir.join("data").join("cache");
    std::fs::create_dir_all(&cache).unwrap();
    std::fs::write(cache.join("cli-update-offer.json"), b"{bad-json").unwrap();
    let st_corrupt = run_nvsf(&dir, &["updates", "status", "--format", "portable"]);
    assert!(st_corrupt.status.success());
    std::fs::write(
        cache.join("cli-update-offer.json"),
        br#"{"schema":2,"token":"x"}"#,
    )
    .unwrap();
    let st_bad_schema = run_nvsf(&dir, &["updates", "status", "--format", "portable"]);
    assert!(st_bad_schema.status.success());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn queue_and_bulk_cover_empty_clear_remove_and_bad_input_paths() {
    let dir = root();
    let list = run_nvsf(&dir, &["queue", "list"]);
    assert!(list.status.success());
    assert!(
        !run_nvsf(&dir, &["queue", "remove", "--id", "nonexistent-id"])
            .status
            .success()
    );
    assert!(
        !run_nvsf(&dir, &["queue", "clear", "--state", "bogus"])
            .status
            .success()
    );
    let clear_done = run_nvsf(&dir, &["queue", "clear", "--state", "completed"]);
    assert!(clear_done.status.success());
    let run_empty = run_nvsf(&dir, &["queue", "run"]);
    assert!(run_empty.status.success());

    // Bulk validation failures (no inputs, missing file, bad concurrency, empty dir).
    assert!(!run_nvsf(&dir, &["bulk"]).status.success());
    assert!(
        !run_nvsf(
            &dir,
            &[
                "bulk",
                "--input",
                dir.join("missing.mp4").to_str().unwrap(),
                "--concurrency",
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
                "bulk",
                "--inputs-file",
                dir.join("missing.txt").to_str().unwrap(),
            ]
        )
        .status
        .success()
    );
    assert!(
        !run_nvsf(
            &dir,
            &[
                "bulk",
                "--input-dir",
                dir.join("no-such-dir").to_str().unwrap(),
            ]
        )
        .status
        .success()
    );
    let empty_dir = dir.join("empty-vids");
    std::fs::create_dir_all(&empty_dir).unwrap();
    assert!(
        !run_nvsf(
            &dir,
            &[
                "bulk",
                "--input-dir",
                empty_dir.to_str().unwrap(),
                "--output-dir",
                dir.join("out").to_str().unwrap(),
            ]
        )
        .status
        .success()
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn project_regions_preview_and_provider_profile_cover_edit_and_error_branches() {
    let dir = root();
    let sample_mp4 = dir.join("sample.mp4");
    let output_srt = dir.join("sample.srt");
    std::fs::write(&sample_mp4, b"not-a-real-video").unwrap();
    let proj = dir.join("demo.nvsf.json");
    write_sample_project(&proj, &sample_mp4, &output_srt);

    let bad_proj = dir.join("bad.nvsf.json");
    std::fs::write(&bad_proj, b"not-json").unwrap();
    assert!(
        !run_nvsf(&dir, &["project", "inspect", bad_proj.to_str().unwrap()])
            .status
            .success()
    );

    let p_str = proj.to_str().unwrap();
    let inspect = run_nvsf(&dir, &["project", "inspect", p_str]);
    assert!(
        inspect.status.success(),
        "{}",
        String::from_utf8_lossy(&inspect.stderr)
    );

    let cues = run_nvsf(&dir, &["project", "cues", p_str, "--filter", "all"]);
    assert!(
        cues.status.success(),
        "{}",
        String::from_utf8_lossy(&cues.stderr)
    );
    for f in ["unreviewed", "uncertain", "edited"] {
        assert!(
            run_nvsf(
                &dir,
                &["project", "cues", p_str, "--query", "line", "--filter", f]
            )
            .status
            .success()
        );
    }
    assert!(
        !run_nvsf(
            &dir,
            &["project", "cues", p_str, "--filter", "invalid-filter"]
        )
        .status
        .success()
    );

    // Real cue edit -> accept -> revert -> split -> merge -> save -> history.
    let edited = dir.join("edited.nvsf.json");
    let e_str = edited.to_str().unwrap();
    assert!(
        run_nvsf(
            &dir,
            &[
                "project",
                "edit-cue",
                p_str,
                "--id",
                "1",
                "--text",
                "Updated line",
                "--output",
                e_str,
            ]
        )
        .status
        .success()
    );
    assert!(
        run_nvsf(&dir, &["project", "accept-cue", e_str, "--id", "2"])
            .status
            .success()
    );
    assert!(
        run_nvsf(&dir, &["project", "revert-cue", e_str, "--id", "1"])
            .status
            .success()
    );
    assert!(
        run_nvsf(
            &dir,
            &[
                "project",
                "split-cue",
                e_str,
                "--id",
                "1",
                "--at-ms",
                "1700"
            ]
        )
        .status
        .success()
    );
    assert!(run_nvsf(&dir, &["project", "save", e_str]).status.success());
    assert!(
        run_nvsf(&dir, &["project", "history", "--limit", "10"])
            .status
            .success()
    );

    // Missing cue and invalid evidence paths fail cleanly.
    assert!(
        !run_nvsf(
            &dir,
            &["project", "edit-cue", e_str, "--id", "999", "--text", "x"]
        )
        .status
        .success()
    );
    assert!(
        !run_nvsf(
            &dir,
            &[
                "project",
                "merge-cues",
                e_str,
                "--first",
                "1",
                "--second",
                "999",
            ]
        )
        .status
        .success()
    );
    assert!(
        !run_nvsf(
            &dir,
            &[
                "project",
                "cue-evidence",
                e_str,
                "--id",
                "1",
                "--output",
                dir.join("ev.png").to_str().unwrap(),
            ]
        )
        .status
        .success()
    );
    assert!(
        !run_nvsf(&dir, &["project", "visual-retry-install"])
            .status
            .success()
    );

    // Regions & preview reject missing media cleanly.
    let missing_mp4 = dir.join("missing.mp4");
    let m_str = missing_mp4.to_str().unwrap();
    assert!(
        !run_nvsf(
            &dir,
            &["regions", "suggest", "--input", m_str, "--language", "en"]
        )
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
                m_str,
                "--at-ms",
                "0",
                "--output",
                dir.join("f.png").to_str().unwrap(),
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
                m_str,
                "--output-dir",
                dir.join("strip").to_str().unwrap(),
            ]
        )
        .status
        .success()
    );

    // Provider profile validation rejects relative path, auto device, and existing dir.
    let out_srt = dir.join("out.srt");
    assert!(
        !run_nvsf(
            &dir,
            &[
                "extract",
                "--input",
                m_str,
                "--output",
                out_srt.to_str().unwrap(),
                "--provider-profile",
                "relative/dir",
            ]
        )
        .status
        .success()
    );
    let abs_prof = dir.join("prof-out");
    assert!(
        !run_nvsf(
            &dir,
            &[
                "extract",
                "--input",
                m_str,
                "--output",
                out_srt.to_str().unwrap(),
                "--device",
                "auto",
                "--provider-profile",
                abs_prof.to_str().unwrap(),
            ]
        )
        .status
        .success()
    );
    std::fs::create_dir_all(&abs_prof).unwrap();
    assert!(
        !run_nvsf(
            &dir,
            &[
                "extract",
                "--input",
                m_str,
                "--output",
                out_srt.to_str().unwrap(),
                "--device",
                "cpu",
                "--provider-profile",
                abs_prof.to_str().unwrap(),
            ]
        )
        .status
        .success()
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn v092_formats_cache_preferences_regions_and_language_remove_end_to_end() {
    let dir = root();

    // formats lists all 30 supported video & animated image extensions.
    let fmt_out = run_nvsf(&dir, &["formats"]);
    assert!(
        fmt_out.status.success(),
        "{}",
        String::from_utf8_lossy(&fmt_out.stderr)
    );
    let formats: Value = serde_json::from_slice(&fmt_out.stdout).expect("formats json");
    let list = formats.as_array().expect("formats array");
    assert_eq!(list.len(), 30);
    for ext in ["mp4", "mkv", "gif", "apng", "webp"] {
        assert!(list.iter().any(|v| v == ext), "missing format {ext}");
    }

    // cache status -> populate -> status -> clear -> status.
    let cs0 = run_nvsf(&dir, &["cache", "status"]);
    assert!(cs0.status.success());
    let j0: Value = serde_json::from_slice(&cs0.stdout).expect("cache json 0");
    assert_eq!(j0["files"], 0);

    let cache_dir = dir.join("data").join("cache");
    let temp_dir = dir.join("data").join("temp");
    std::fs::create_dir_all(&cache_dir).expect("mkdir cache");
    std::fs::create_dir_all(&temp_dir).expect("mkdir temp");
    std::fs::write(cache_dir.join("thumb.bin"), b"12345").expect("write cache");
    std::fs::write(temp_dir.join("work.tmp"), b"abc").expect("write temp");

    let cs1 = run_nvsf(&dir, &["cache", "status"]);
    assert!(cs1.status.success());
    let j1: Value = serde_json::from_slice(&cs1.stdout).expect("cache json 1");
    assert_eq!(j1["files"], 2);
    assert!(j1["bytes"].as_u64().unwrap_or(0) >= 8);

    let cc = run_nvsf(&dir, &["cache", "clear"]);
    assert!(cc.status.success());
    let jc: Value = serde_json::from_slice(&cc.stdout).expect("cache clear json");
    assert_eq!(jc["cleared_files"], 2);

    let cs2 = run_nvsf(&dir, &["cache", "status"]);
    assert!(cs2.status.success());
    let j2: Value = serde_json::from_slice(&cs2.stdout).expect("cache json 2");
    assert_eq!(j2["files"], 0);

    // preferences set/invalid/reset preserve the full JSON wrapper contract.
    let custom_p = dir.join("custom-projects");
    let custom_t = dir.join("custom-temp");
    let custom_c = dir.join("custom-cache");
    let custom_e = dir.join("custom-exports");
    let pset = run_nvsf(
        &dir,
        &[
            "preferences",
            "set",
            "--accent",
            "blue",
            "--gpu-decode",
            "false",
            "--projects-dir",
            custom_p.to_str().expect("p"),
            "--temp-dir",
            custom_t.to_str().expect("t"),
            "--cache-dir",
            custom_c.to_str().expect("c"),
            "--exports-dir",
            custom_e.to_str().expect("e"),
        ],
    );
    assert!(
        pset.status.success(),
        "{}",
        String::from_utf8_lossy(&pset.stderr)
    );
    let jp: Value = serde_json::from_slice(&pset.stdout).expect("prefs set json");
    assert_eq!(jp["update_checks_enabled"], true);
    assert_eq!(jp["accent"], "blue");
    assert_eq!(jp["gpu_decode"], false);
    assert!(jp["data_root"].is_string());

    let bad = run_nvsf(&dir, &["preferences", "set", "--accent", "invalid"]);
    assert_eq!(bad.status.code(), Some(3));

    let preset = run_nvsf(&dir, &["preferences", "reset"]);
    assert!(preset.status.success());
    let jr: Value = serde_json::from_slice(&preset.stdout).expect("prefs reset json");
    assert_eq!(jr["accent"], "crimson");
    assert_eq!(jr["gpu_decode"], true);
    assert_eq!(jr["prefer_high_performance_gpu"], true);
    assert!(jr["projects_dir"].is_null());

    // project regions reads timed regions and exclusions cleanly.
    let proj = dir.join("regions.nvsf.json");
    let sample_mp4 = dir.join("clip.mp4");
    let out_srt = dir.join("clip.srt");
    write_sample_project(&proj, &sample_mp4, &out_srt);
    let mut parsed: Value =
        serde_json::from_slice(&std::fs::read(&proj).expect("read proj")).expect("parse proj");
    parsed["config"]["regions"][0]["start_ms"] = json!(1000);
    parsed["config"]["regions"][0]["end_ms"] = json!(4000);
    parsed["config"]["exclusions"] = json!([{"x": 0.0, "y": 0.0, "width": 0.2, "height": 0.1}]);
    std::fs::write(&proj, serde_json::to_vec_pretty(&parsed).expect("ser proj"))
        .expect("write timed proj");

    let reg = run_nvsf(&dir, &["project", "regions", proj.to_str().expect("proj")]);
    assert!(
        reg.status.success(),
        "{}",
        String::from_utf8_lossy(&reg.stderr)
    );
    let jreg: Value = serde_json::from_slice(&reg.stdout).expect("regions json");
    assert_eq!(jreg["regions"][0]["start_ms"], 1000);
    assert_eq!(jreg["regions"][0]["end_ms"], 4000);
    assert_eq!(jreg["exclusions"].as_array().expect("excl").len(), 1);

    // languages remove handles missing dir, existing files, non-regular dirs, and invalid codes.
    let rem_missing = run_nvsf(&dir, &["languages", "remove", "fra"]);
    assert!(rem_missing.status.success());
    let jm: Value = serde_json::from_slice(&rem_missing.stdout).expect("rem missing json");
    assert_eq!(jm["removed"], false);

    let tess = dir.join("data").join("models").join("tessdata");
    std::fs::create_dir_all(&tess).expect("mkdir tessdata");
    std::fs::write(tess.join("fra.traineddata"), b"model").expect("write model");
    std::fs::write(tess.join("fra.traineddata.part"), b"part").expect("write part");
    let rem_ok = run_nvsf(&dir, &["languages", "remove", "fra"]);
    assert!(rem_ok.status.success());
    let jok: Value = serde_json::from_slice(&rem_ok.stdout).expect("rem ok json");
    assert_eq!(jok["removed"], true);
    assert!(!tess.join("fra.traineddata").exists());
    assert!(!tess.join("fra.traineddata.part").exists());

    std::fs::create_dir_all(tess.join("deu.traineddata")).expect("mkdir dir trap");
    assert!(
        !run_nvsf(&dir, &["languages", "remove", "deu"])
            .status
            .success()
    );
    assert_eq!(
        run_nvsf(&dir, &["languages", "remove", "../bad"])
            .status
            .code(),
        Some(3)
    );

    // Valid timed ROI passes preflight and fails only when input media is missing.
    let timed_ext = run_nvsf(
        &dir,
        &[
            "extract",
            "--input",
            dir.join("missing.mp4").to_str().expect("missing"),
            "--output",
            out_srt.to_str().expect("out"),
            "--roi",
            "0,0.7,1,0.3@1000..5000",
        ],
    );
    assert!(!timed_ext.status.success());
    assert_ne!(timed_ext.status.code(), Some(3));

    let _ = std::fs::remove_dir_all(&dir);
}
