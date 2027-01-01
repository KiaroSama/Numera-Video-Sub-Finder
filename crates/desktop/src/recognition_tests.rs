use crate::{
    command_tests::{project, workspace},
    files, recognition,
    state::{Host, lock},
    visual_retry,
};
use nvsf_core::{Cue, Rect};
use tauri::Manager;

#[test]
fn recognition_uses_validated_unsaved_cues_without_mutating_the_open_project() {
    let (directory, app) = workspace();
    let host = app.state::<Host>();
    let source = directory.path().join("source.mp4");
    std::fs::write(&source, b"source with deliberately mismatched fingerprint").unwrap();
    lock(&host.inner().0.sources)
        .unwrap()
        .insert("granted".into(), source);
    let mut original = project();
    let exclusion = Rect::new(0.0, 0.8, 0.1, 0.1).unwrap();
    original.config.exclusions = vec![exclusion];
    original.config.rotation_deg = 90.0;
    original.config.timeline = vec![nvsf_core::TimelineSegment {
        start_ms: 0,
        end_ms: 3000,
        enabled: true,
        invert: true,
    }];
    *lock(&host.inner().0.project).unwrap() = Some(original);
    let before = serde_json::to_vec(&*lock(&host.inner().0.project).unwrap()).unwrap();
    let mut submitted = files::current_project(host.clone()).unwrap().unwrap();
    submitted.cues[0].end_ms = 500;
    submitted
        .cues
        .push(Cue::new(2, 0, 500, 1000, "Unsaved split".into()).unwrap());
    let previous = lock(&host.inner().0.project).unwrap().clone().unwrap();
    let prepared =
        files::prepare_review_request(host.inner(), &previous, submitted.clone()).unwrap();
    let request =
        recognition::cue_request(&prepared, 2, "en".into(), Rect::default(), 750).unwrap();
    let nvsf_app::native_request::Operation::Recognize {
        at_ms,
        region,
        exclusions,
        invert,
        rotation_deg,
        ..
    } = request
    else {
        panic!("cue request changed operation");
    };
    assert_eq!((at_ms, region), (750, Rect::default()));
    assert_eq!(exclusions, [exclusion]);
    assert!(invert);
    assert_eq!(rotation_deg, 90.0);

    let recognize = |cue_id, region, at_ms, project| {
        tauri::async_runtime::block_on(recognition::recognize_cue(
            host.clone(),
            "granted".into(),
            cue_id,
            "en".into(),
            region,
            at_ms,
            project,
        ))
        .unwrap_err()
    };
    assert_eq!(
        recognize(2, Rect::default(), 750, Some(submitted.clone())),
        "Linked source does not match the review project's fingerprint"
    );
    assert_eq!(
        recognize(2, exclusion, 750, Some(submitted.clone())),
        "Cue recognition region must match its configured track"
    );
    let mut invalid_track = submitted.clone();
    invalid_track.cues[1].track = 99;
    assert_eq!(
        recognize(2, Rect::default(), 750, Some(invalid_track)),
        "Cue track has no configured region"
    );
    submitted.config.timeline[0].invert = false;
    assert!(
        recognize(2, Rect::default(), 750, Some(submitted))
            .contains("Only cue corrections may replace a review project")
    );
    assert_eq!(
        serde_json::to_vec(&*lock(&host.inner().0.project).unwrap()).unwrap(),
        before
    );
    assert_eq!(
        std::fs::read_dir(&host.inner().0.paths.cache)
            .unwrap()
            .count(),
        0
    );
}

#[test]
fn visual_retry_binds_the_validated_unsaved_cue_without_publishing_it() {
    let (directory, app) = workspace();
    let host = app.state::<Host>();
    let source = directory.path().join("source.mp4");
    let source_bytes = b"source with deliberately mismatched fingerprint";
    std::fs::write(&source, source_bytes).unwrap();
    lock(&host.inner().0.sources)
        .unwrap()
        .insert("granted".into(), source.clone());
    let mut original = project();
    original.config.exclusions = vec![Rect::new(0.0, 0.8, 0.1, 0.1).unwrap()];
    original.config.timeline = vec![nvsf_core::TimelineSegment {
        start_ms: 0,
        end_ms: 3000,
        enabled: true,
        invert: true,
    }];
    *lock(&host.inner().0.project).unwrap() = Some(original);
    let before = serde_json::to_vec(&*lock(&host.inner().0.project).unwrap()).unwrap();
    let mut submitted = files::current_project(host.clone()).unwrap().unwrap();
    submitted.cues[0].end_ms = 500;
    submitted
        .cues
        .push(Cue::new(2, 0, 500, 1000, "Unsaved split".into()).unwrap());
    let retry = |token, cue_id, region, at_ms, project| {
        tauri::async_runtime::block_on(visual_retry::propose_visual_retry(
            host.clone(),
            token,
            cue_id,
            at_ms,
            region,
            true,
            project,
        ))
        .unwrap_err()
    };
    let retry_cue =
        |cue_id, region, at_ms, project| retry("granted".into(), cue_id, region, at_ms, project);
    assert_eq!(
        retry_cue(2, Rect::default(), 750, Some(submitted.clone())),
        "Linked video does not match the project's source fingerprint"
    );
    assert_eq!(
        retry_cue(2, Rect::default(), 750, None),
        "Cue no longer exists in the review project"
    );
    assert_eq!(
        retry_cue(99, Rect::default(), 750, Some(submitted.clone())),
        "Cue no longer exists in the review project"
    );
    for at_ms in [499, 1000] {
        assert_eq!(
            retry_cue(2, Rect::default(), at_ms, Some(submitted.clone())),
            "Cue preview time is outside the selected cue interval"
        );
    }
    assert_eq!(
        retry_cue(
            2,
            Rect::new(0.0, 0.0, 1.0, 0.5).unwrap(),
            750,
            Some(submitted.clone())
        ),
        "Cue recognition region must match its configured track"
    );
    let mut invalid_track = submitted.clone();
    invalid_track.cues[1].track = 99;
    assert_eq!(
        retry_cue(2, Rect::default(), 750, Some(invalid_track)),
        "Cue track has no configured region"
    );
    let mut forged_identity = submitted.clone();
    forged_identity.source_hash = "d".repeat(64);
    assert!(
        retry_cue(2, Rect::default(), 750, Some(forged_identity))
            .contains("Only cue corrections may replace a review project")
    );
    let mut forged_config = submitted.clone();
    forged_config.config.exclusions.clear();
    assert!(
        retry_cue(2, Rect::default(), 750, Some(forged_config))
            .contains("Only cue corrections may replace a review project")
    );
    assert_eq!(
        retry("ungranted".into(), 2, Rect::default(), 750, Some(submitted)),
        "Select a video with the native picker first"
    );
    assert!(
        !host
            .inner()
            .0
            .model_busy
            .load(std::sync::atomic::Ordering::Acquire)
    );
    assert_eq!(
        serde_json::to_vec(&*lock(&host.inner().0.project).unwrap()).unwrap(),
        before
    );
    assert_eq!(std::fs::read(source).unwrap(), source_bytes);
    assert_eq!(
        std::fs::read_dir(&host.inner().0.paths.cache)
            .unwrap()
            .count(),
        0
    );
}
