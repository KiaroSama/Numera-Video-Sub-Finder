use image::{Rgb, RgbImage};
use ndarray::Array4;
use nvsf_app::{
    providers::{cpu_admitted, fallback_warning, is_oom_error},
    runtimes, updates, vision,
};
use std::io::Write;

#[test]
fn vision_changed_and_signature_cover_length_empty_and_threshold_edges() {
    assert!(vision::changed(&[], &[], 0.0));
    assert!(vision::changed(&[1, 2], &[1], 5.0));
    assert!(!vision::changed(&[10, 20, 30], &[10, 20, 30], 0.0));
    assert!(!vision::changed(&[10, 20, 30], &[12, 22, 32], 2.0));
    assert!(vision::changed(&[10, 20, 30], &[13, 23, 33], 2.0));

    let img_a = RgbImage::from_pixel(32, 32, Rgb([10, 20, 30]));
    let img_b = RgbImage::from_pixel(32, 32, Rgb([10, 20, 30]));
    let img_c = RgbImage::from_pixel(32, 32, Rgb([200, 210, 220]));
    let sig_a = vision::signature(&img_a);
    let sig_b = vision::signature(&img_b);
    let sig_c = vision::signature(&img_c);
    assert_eq!(sig_a.len(), 64 * 16 * 3);
    assert!(!vision::changed(&sig_a, &sig_b, 0.5));
    assert!(vision::changed(&sig_a, &sig_c, 10.0));
}

#[test]
fn vision_db_regions_handles_limits_nonfinite_and_small_components() {
    let empty = Array4::<f32>::zeros((1, 1, 16, 16));
    assert!(
        vision::db_regions(empty.view().into_dyn(), 16, 16, 160, 90)
            .unwrap()
            .is_empty()
    );
    // Invalid shape / zero dims / non-finite values fail closed.
    assert!(vision::db_regions(empty.view().into_dyn(), 16, 8, 160, 90).is_err());
    assert!(vision::db_regions(empty.view().into_dyn(), 16, 16, 0, 90).is_err());
    assert!(vision::db_regions(empty.view().into_dyn(), 16, 16, 160, 0).is_err());
    let mut nonfinite = Array4::<f32>::zeros((1, 1, 8, 8));
    nonfinite[[0, 0, 1, 1]] = f32::NAN;
    assert!(vision::db_regions(nonfinite.view().into_dyn(), 8, 8, 80, 80).is_err());

    // Component with fewer than 4 pixels or low mean confidence is discarded.
    let mut tiny = Array4::<f32>::zeros((1, 1, 12, 12));
    tiny[[0, 0, 2, 2]] = 0.9;
    tiny[[0, 0, 2, 3]] = 0.9;
    tiny[[0, 0, 3, 2]] = 0.9;
    assert!(
        vision::db_regions(tiny.view().into_dyn(), 12, 12, 120, 120)
            .unwrap()
            .is_empty()
    );
    let mut weak = Array4::<f32>::zeros((1, 1, 12, 12));
    for y in 2..4 {
        for x in 2..5 {
            weak[[0, 0, y, x]] = 0.4;
        }
    }
    assert!(
        vision::db_regions(weak.view().into_dyn(), 12, 12, 120, 120)
            .unwrap()
            .is_empty()
    );

    // Two valid components are returned sorted by (y, x).
    let mut two = Array4::<f32>::zeros((1, 1, 32, 32));
    for y in 20..24 {
        for x in 4..8 {
            two[[0, 0, y, x]] = 0.95;
        }
    }
    for y in 4..8 {
        for x in 18..22 {
            two[[0, 0, y, x]] = 0.95;
        }
    }
    let boxes = vision::db_regions(two.view().into_dyn(), 32, 32, 320, 320).unwrap();
    assert_eq!(boxes.len(), 2);
    assert!(boxes[0].1 <= boxes[1].1);

    // Strided (non-contiguous) view exercises fallback accessor cleanly.
    let transposed = two.clone().permuted_axes([0, 1, 3, 2]);
    let t_boxes = vision::db_regions(transposed.view().into_dyn(), 32, 32, 320, 320).unwrap();
    assert_eq!(t_boxes.len(), 2);
}

#[test]
fn provider_policy_covers_shape_allowlist_and_oom_variants() {
    for op in [
        "MemcpyFromHost",
        "MemcpyToHost",
        "Shape",
        "Size",
        "Slice",
        "Concat",
        "Gather",
        "Unsqueeze",
        "Squeeze",
        "Reshape",
        "Cast",
        "Range",
        "ConstantOfShape",
    ] {
        assert!(cpu_admitted(op), "{op} should be admitted");
    }
    for op in ["Conv", "MatMul", "Gemm", "Relu"] {
        assert!(!cpu_admitted(op), "{op} must not be admitted");
    }
    assert!(is_oom_error("cudaErrorMemoryAllocation"));
    assert!(is_oom_error("failed to allocate memory for tensor"));
    assert!(is_oom_error("alloc_failed in allocator"));
    assert!(!is_oom_error("device disconnected"));
    assert!(
        fallback_warning("auto", "cuda", false, "out of memory")
            .unwrap()
            .unwrap()
            .contains("gpu_oom_fallback")
    );
    assert!(fallback_warning("auto", "cuda", true, "E_OUTOFMEMORY").is_err());
    assert!(
        fallback_warning("cpu", "cpu", false, "anything")
            .unwrap()
            .is_none()
    );
}

#[test]
fn updates_and_runtimes_signature_verification_rejects_invalid_inputs() {
    assert!(updates::verify_signature(b"payload", b"").is_err());
    assert!(updates::verify_signature(b"payload", b"not-a-minisign-sig").is_err());
    assert!(runtimes::authenticate(b"{}", b"").is_err());
    assert!(runtimes::authenticate(b"{}", b"invalid-sig").is_err());

    let mut tmp = tempfile::NamedTempFile::new().unwrap();
    tmp.write_all(b"artifact-bytes").unwrap();
    tmp.flush().unwrap();
    assert!(updates::verify_artifact_file(tmp.path(), b"bad-sig", "0.9.1").is_err());
    assert!(updates::verify_artifact_file(tmp.path(), b"bad-sig", "").is_err());
    let missing = tmp.path().with_file_name("does-not-exist-nvsf.bin");
    assert!(updates::verify_artifact_file(&missing, b"bad-sig", "0.9.1").is_err());

    // Official asset URL contract validation.
    let valid_url =
        "https://github.com/KiaroSama/Numera-Video-Sub-Finder/releases/download/v0.9.1/app.zip";
    assert!(updates::official_asset(valid_url).is_ok());
    for bad in [
        "http://github.com/KiaroSama/Numera-Video-Sub-Finder/releases/download/v0.9.1/app.zip",
        "https://evil.example/KiaroSama/Numera-Video-Sub-Finder/releases/download/v0.9.1/app.zip",
        "https://github.com/KiaroSama/Numera-Video-Sub-Finder/releases/download/v0.9.1/a%20b.zip",
        "https://github.com/KiaroSama/Numera-Video-Sub-Finder/releases/download/v0.9.1/../app.zip",
        "https://github.com/KiaroSama/Numera-Video-Sub-Finder/releases/download/v0.9.1/app.zip?x=1",
        "https://github.com/KiaroSama/Numera-Video-Sub-Finder/releases/download/v0.9.1/extra/app.zip",
    ] {
        assert!(updates::official_asset(bad).is_err(), "should reject {bad}");
    }

    // Artifact and manifest contract validation.
    let target = updates::target("portable");
    assert!(target.ends_with("-portable"));
    let good_artifact = updates::Artifact {
        url: valid_url.into(),
        signature: "sig".into(),
        sha256: "a".repeat(64),
        bytes: 1024,
    };
    assert!(updates::validate_artifact(&good_artifact).is_ok());
    let mut bad_sha = good_artifact.clone();
    bad_sha.sha256 = "not-hex".into();
    assert!(updates::validate_artifact(&bad_sha).is_err());
    let mut zero_bytes = good_artifact.clone();
    zero_bytes.bytes = 0;
    assert!(updates::validate_artifact(&zero_bytes).is_err());
    let mut empty_sig = good_artifact.clone();
    empty_sig.signature = String::new();
    assert!(updates::validate_artifact(&empty_sig).is_err());

    let mut platforms = std::collections::BTreeMap::new();
    platforms.insert(target.clone(), good_artifact);
    let newer = serde_json::to_vec(&updates::Manifest {
        version: "9.9.9".into(),
        notes: "Upgrade".into(),
        platforms,
    })
    .unwrap();
    assert!(
        updates::manifest(&newer, "0.9.1", &target)
            .unwrap()
            .is_some()
    );
    assert!(
        updates::manifest(&newer, "9.9.9", &target)
            .unwrap()
            .is_none()
    );
    assert!(updates::manifest(&newer, "0.9.1", "unknown-target").is_err());
    assert!(updates::manifest(b"{bad", "0.9.1", &target).is_err());

    // Preferences round-trip and runtime diagnostics.
    let dir = tempfile::tempdir().unwrap();
    let paths = nvsf_app::Paths::new(Some(dir.path())).unwrap();
    let mut prefs = updates::preferences(&paths).unwrap();
    assert!(prefs.enabled);
    prefs.enabled = false;
    prefs.last_attempt = Some(123);
    updates::save_preferences(&paths, &prefs).unwrap();
    let reloaded = updates::preferences(&paths).unwrap();
    assert!(!reloaded.enabled);
    assert_eq!(reloaded.last_attempt, Some(123));

    std::fs::write(
        paths.root.join("updates.json"),
        br#"{"schema":2,"enabled":true,"last_attempt":null}"#,
    )
    .unwrap();
    assert!(updates::preferences(&paths).is_err());

    assert!(!runtimes::target().is_empty());
    let diags = runtimes::diagnose(&paths);
    assert!(!diags.is_empty());
    let _ = runtimes::managed(&paths);
}

#[test]
fn provider_profiles_and_paths_cover_error_and_cache_branches() {
    use nvsf_app::{Paths, providers::profiles};
    use nvsf_core::maintenance::Preferences;

    // Provider profile parser validation and hash stability.
    assert_eq!(profiles::hash_bytes(b"abc").len(), 64);
    assert!(profiles::parse(b"[]", "bogus", false).is_err());
    assert!(profiles::parse(b"[]", "cpu", false).is_err());
    assert!(profiles::parse(b"not-json", "cpu", false).is_err());
    assert!(profiles::parse(&vec![b' '; profiles::PROFILE_LIMIT + 1], "cpu", false).is_err());

    for bad in [
        serde_json::json!([
            {"cat": "Node", "ph": "B", "args": {"provider": "CPUExecutionProvider", "op_name": "Conv"}, "dur": 1.0}
        ]),
        serde_json::json!([
            {"cat": "Node", "ph": "X", "args": {"provider": "UnknownEP", "op_name": "Conv"}, "dur": 1.0}
        ]),
        serde_json::json!([
            {"cat": "Node", "ph": "X", "args": {"provider": "CPUExecutionProvider", "op_name": "Bad\nOp"}, "dur": 1.0}
        ]),
        serde_json::json!([
            {"cat": "Node", "ph": "X", "args": {"provider": "CPUExecutionProvider", "op_name": "Conv"}, "dur": -1.0}
        ]),
    ] {
        assert!(profiles::parse(&serde_json::to_vec(&bad).unwrap(), "cpu", false).is_err());
    }

    let valid_cpu = serde_json::json!([
        {"cat": "Session", "ph": "X"},
        {"cat": "Node", "ph": "X", "args": {"provider": "CPUExecutionProvider", "op_name": "MemcpyFromHost"}, "dur": 2.0},
        {"cat": "Node", "ph": "X", "args": {"provider": "CPUExecutionProvider", "op_name": "Conv"}, "dur": 10.5}
    ]);
    let bytes = serde_json::to_vec(&valid_cpu).unwrap();
    let parsed = profiles::parse(&bytes, "cpu", true).unwrap();
    assert_eq!(parsed.requested_compute, 1);
    assert_eq!(parsed.transfer_events, 1);
    let pair = profiles::parse_pair(&bytes, &bytes, "cpu", true).unwrap();
    assert_eq!(pair.detector.requested_compute, 1);
    assert_eq!(pair.recognizer.requested_compute, 1);

    let cuda_with_cpu_matmul = serde_json::json!([
        {"cat": "Node", "ph": "X", "args": {"provider": "CUDAExecutionProvider", "op_name": "Conv"}, "dur": 5.0},
        {"cat": "Node", "ph": "X", "args": {"provider": "CPUExecutionProvider", "op_name": "MatMul"}, "dur": 1.0}
    ]);
    let cuda_bytes = serde_json::to_vec(&cuda_with_cpu_matmul).unwrap();
    assert!(profiles::parse(&cuda_bytes, "cuda", true).is_err());
    assert!(profiles::parse(&cuda_bytes, "cuda", false).is_ok());

    let dml = serde_json::json!([
        {"cat": "Node", "ph": "X", "args": {"provider": "DmlExecutionProvider", "op_name": "Conv"}, "dur": 4.0},
        {"cat": "Node", "ph": "X", "args": {"provider": "CPUExecutionProvider", "op_name": "Shape"}, "dur": 0.5}
    ]);
    assert!(profiles::parse(&serde_json::to_vec(&dml).unwrap(), "directml", true).is_ok());

    // Paths helpers: display_path, preferences persistence, cache clearing.
    assert_eq!(
        nvsf_app::paths::display_path(std::path::Path::new(r"\\?\C:\foo\bar.mp4")),
        r"C:\foo\bar.mp4"
    );
    assert_eq!(
        nvsf_app::paths::display_path(std::path::Path::new(r"\\?\UNC\server\share\a.mp4")),
        r"\\server\share\a.mp4"
    );
    assert_eq!(
        nvsf_app::paths::display_path(std::path::Path::new("/tmp/video.mp4")),
        "/tmp/video.mp4"
    );

    let dir = tempfile::tempdir().unwrap();
    let mut paths = Paths::new(Some(dir.path())).unwrap();
    let mut prefs = Preferences::default();
    let custom_cache = dir.path().join("custom-cache");
    let custom_temp = dir.path().join("custom-temp");
    prefs.cache_dir = Some(custom_cache.to_string_lossy().into());
    prefs.temp_dir = Some(custom_temp.to_string_lossy().into());
    paths.save_preferences(&prefs).unwrap();
    std::fs::write(paths.cache.join("a.bin"), b"hello").unwrap();
    std::fs::write(paths.temp.join("b.bin"), b"world!").unwrap();
    let stats = paths.cache_stats();
    assert_eq!(stats.files, 2);
    assert_eq!(stats.bytes, 11);
    let cleared = paths.clear_cache().unwrap();
    assert_eq!(cleared.files, 2);
    assert_eq!(paths.cache_stats().files, 0);

    // extraction::run_resuming / run_profiled and regions::suggest / suggest_detailed fail cleanly on missing media.
    let mut cfg = nvsf_core::ExtractConfig {
        input: dir.path().join("absent.mp4").to_string_lossy().into(),
        output: dir.path().join("absent.srt").to_string_lossy().into(),
        data_root: Some(dir.path().to_string_lossy().into()),
        ..Default::default()
    };
    let control = nvsf_app::Control::default();
    assert!(
        nvsf_app::extraction::run_resuming(
            cfg.clone(),
            &control,
            |_| {},
            &dir.path().join("absent.nvsf.json"),
        )
        .is_err()
    );
    assert!(nvsf_app::extraction::run_profiled(cfg.clone(), &control, |_| {}, dir.path()).is_err());
    cfg.input = String::new();
    assert!(nvsf_app::extraction::run_resuming(cfg, &control, |_| {}, dir.path()).is_err());

    let missing = dir.path().join("absent.mp4");
    assert!(nvsf_app::regions::suggest(&paths, &missing, "en").is_err());
    assert!(nvsf_app::regions::suggest_detailed(&paths, &missing, "en", 0.0).is_err());
}
