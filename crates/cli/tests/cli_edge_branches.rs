use serde_json::json;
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
fn cli_main_bulk_queue_recovery_and_media_validation_cover_edge_branches() {
    let dir = root();

    // Top-level CLI commands & missing-input errors (crates/cli/src/main.rs).
    assert!(
        run_nvsf(&dir, &["doctor", "--format", "json"])
            .status
            .success()
    );
    let _ = run_nvsf(&dir, &["dependencies"]);
    assert!(run_nvsf(&dir, &["models", "list"]).status.success());
    let _ = run_nvsf(&dir, &["models", "verify"]);
    assert!(run_nvsf(&dir, &["languages", "list"]).status.success());
    assert!(
        !run_nvsf(&dir, &["probe", dir.join("missing.mp4").to_str().unwrap()])
            .status
            .success()
    );
    assert!(
        !run_nvsf(
            &dir,
            &[
                "export",
                dir.join("missing.nvsf.json").to_str().unwrap(),
                dir.join("out.srt").to_str().unwrap(),
            ]
        )
        .status
        .success()
    );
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
                "batch",
                dir.join("missing.mp4").to_str().unwrap(),
                "--output-dir",
                dir.join("batch-out").to_str().unwrap(),
            ]
        )
        .status
        .success()
    );
    assert!(
        !run_nvsf(
            &dir,
            &[
                "native-request",
                "--request",
                dir.join("missing-req.json").to_str().unwrap(),
            ]
        )
        .status
        .success()
    );
    assert!(
        !run_nvsf(
            &dir,
            &[
                "worker",
                "--request",
                dir.join("missing-req.json").to_str().unwrap(),
                "--control",
                dir.join("missing-ctrl.json").to_str().unwrap(),
            ]
        )
        .status
        .success()
    );

    // Bulk config validation edges (format, threads, min-confidence, empty inputs-file).
    let fake_vid = dir.join("vid.mp4");
    std::fs::write(&fake_vid, b"not-a-video").unwrap();
    let v_str = fake_vid.to_str().unwrap();
    let out_dir = dir.join("bulk-out");
    let o_str = out_dir.to_str().unwrap();
    assert!(
        !run_nvsf(
            &dir,
            &[
                "bulk",
                "--input",
                v_str,
                "--output-dir",
                o_str,
                "--format",
                "xml"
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
                "--input",
                v_str,
                "--output-dir",
                o_str,
                "--threads",
                "0"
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
                "--input",
                v_str,
                "--output-dir",
                o_str,
                "--min-confidence",
                "2.0"
            ]
        )
        .status
        .success()
    );
    let empty_list = dir.join("empty-list.txt");
    std::fs::write(&empty_list, b"\n  # comment\n").unwrap();
    assert!(
        !run_nvsf(
            &dir,
            &[
                "bulk",
                "--inputs-file",
                empty_list.to_str().unwrap(),
                "--output-dir",
                o_str
            ]
        )
        .status
        .success()
    );

    // Queue store recovery & clear state variants.
    let qpath = dir.join("data").join("desktop-queue.json");
    std::fs::write(&qpath, b"{bad-json").unwrap();
    assert!(!run_nvsf(&dir, &["queue", "list"]).status.success());
    std::fs::write(&qpath, br#"{"schema":2,"records":[]}"#).unwrap();
    assert!(!run_nvsf(&dir, &["queue", "list"]).status.success());
    let running_queue = json!({
        "schema": 1,
        "records": [{
            "id": "rec-1",
            "source": fake_vid.to_string_lossy(),
            "output": dir.join("rec-1.srt").to_string_lossy(),
            "source_hash": "a".repeat(64),
            "config": {
                "input": fake_vid.to_string_lossy(),
                "output": dir.join("rec-1.srt").to_string_lossy(),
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
            "checkpoint": null,
            "state": "running",
            "error": null
        }]
    });
    std::fs::write(&qpath, serde_json::to_vec(&running_queue).unwrap()).unwrap();
    let list_recovered = run_nvsf(&dir, &["queue", "list"]);
    assert!(
        list_recovered.status.success(),
        "{}",
        String::from_utf8_lossy(&list_recovered.stderr)
    );
    for state in ["queued", "failed", "cancelled", "all"] {
        assert!(
            run_nvsf(&dir, &["queue", "clear", "--state", state])
                .status
                .success()
        );
    }

    // Media preview validation errors (invalid crop, count 0, draw-box, pixel-box).
    let f_out = dir.join("frame.png");
    let s_out = dir.join("strip");
    assert!(
        !run_nvsf(
            &dir,
            &[
                "preview",
                "frame",
                "--input",
                v_str,
                "--at-ms",
                "0",
                "--output",
                f_out.to_str().unwrap(),
                "--crop",
                "0.9,0.9,0.5,0.5"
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
                "frame",
                "--input",
                v_str,
                "--at-ms",
                "0",
                "--output",
                f_out.to_str().unwrap(),
                "--pixel-box",
                "bad"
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
                v_str,
                "--output-dir",
                s_out.to_str().unwrap(),
                "--count",
                "0"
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
                v_str,
                "--output-dir",
                s_out.to_str().unwrap(),
                "--draw-box",
                "0,0.7,1,0.3",
                "--grid"
            ]
        )
        .status
        .success()
    );

    let _ = std::fs::remove_dir_all(&dir);
}
