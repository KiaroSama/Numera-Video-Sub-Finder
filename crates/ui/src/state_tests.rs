use super::*;
use nvsf_core::MediaInfo;

fn sample_project() -> Project {
    Project {
        schema: 1,
        source_hash: "src-hash".into(),
        config_hash: "cfg-hash".into(),
        model_hash: "mdl-hash".into(),
        config: ExtractConfig::default(),
        media: MediaInfo {
            width: 1280,
            height: 720,
            duration_ms: Some(5000),
            codec: "h264".into(),
            time_base_num: 1,
            time_base_den: 1000,
            subtitle_streams: 0,
            rotation: 0,
            fps: None,
        },
        cues: vec![Cue::new(1, 0, 0, 1000, "Original".into()).expect("cue")],
        processed_ms: 5000,
        active_appearances: Vec::new(),
        guides: Vec::new(),
        completed: true,
        warnings: Vec::new(),
    }
}

#[test]
fn request_allowed_guards_closing_busy_and_unsaved_review() {
    Owner::new().with(|| {
        let ui = Ui::new("dark".into());
        assert!(ui.request_allowed("pick_project"));

        ui.closing.set(true);
        assert!(!ui.request_allowed("pick_project"));
        ui.closing.set(false);

        ui.busy.set(true);
        assert!(!ui.request_allowed("start_job"));
        ui.busy.set(false);

        ui.dirty.set(true);
        assert!(!ui.request_allowed("pick_project"));
        assert!(
            ui.error
                .get_untracked()
                .is_some_and(|e| e.contains("Save your current review project"))
        );
        ui.dirty.set(false);
        ui.error.set(None);

        ui.draft_dirty.set(true);
        assert!(!ui.request_allowed("open_history"));
        assert!(ui.request_allowed("save_project"));
        ui.draft_dirty.set(false);

        ui.review_loading.set(true);
        assert!(!ui.request_allowed("queue_start"));
        ui.review_loading.set(false);

        ui.status.set(JobStatus {
            state: "running".into(),
            ..JobStatus::default()
        });
        assert!(!ui.request_allowed("pick_checkpoint"));
    });
}

#[test]
fn apply_and_travel_handle_draft_guard_empty_history_and_undo_redo() {
    Owner::new().with(|| {
        let ui = Ui::new("dark".into());
        // No project loaded yet: travel is a no-op.
        ui.travel(false);
        assert!(!ui.dirty.get_untracked());

        ui.project.set(Some(sample_project()));
        // Draft dirty blocks undo/redo.
        ui.draft_dirty.set(true);
        ui.travel(false);
        assert!(
            ui.error
                .get_untracked()
                .is_some_and(|e| e.contains("Apply or discard"))
        );
        ui.draft_dirty.set(false);
        ui.error.set(None);

        // Empty history is a no-op.
        ui.travel(false);
        ui.travel(true);
        assert_eq!(ui.revision.get_untracked(), 0);

        // Apply valid edit, then undo and redo.
        ui.edit(|cues| {
            cues[0].text = "Edited".into();
            Ok(())
        });
        assert!(ui.dirty.get_untracked());
        assert_eq!(ui.revision.get_untracked(), 1);
        assert_eq!(ui.project.get_untracked().unwrap().cues[0].text, "Edited");

        ui.travel(false);
        assert_eq!(ui.revision.get_untracked(), 2);
        assert_eq!(ui.project.get_untracked().unwrap().cues[0].text, "Original");

        ui.travel(true);
        assert_eq!(ui.revision.get_untracked(), 3);
        assert_eq!(ui.project.get_untracked().unwrap().cues[0].text, "Edited");

        // Invalid edit records an error instead of crashing.
        ui.edit(|_| Err(nvsf_core::Error::Invalid("edit rejected".into())));
        assert!(ui.error.get_untracked().is_some());
    });
}

#[test]
fn current_queue_requires_both_source_and_output() {
    Owner::new().with(|| {
        let ui = Ui::new("dark".into());
        assert!(ui.current_queue().is_none());
        ui.source.set(Some(Source {
            token: "src-tok".into(),
            name: "clip.mp4".into(),
            fingerprint: "fp".into(),
            media: sample_project().media,
        }));
        assert!(ui.current_queue().is_none());
        ui.output.set(Some(Destination {
            token: "out-tok".into(),
            name: "clip.srt".into(),
        }));
        let queued = ui.current_queue().expect("queued");
        assert_eq!(queued.source.token, "src-tok");
        assert_eq!(queued.output.token, "out-tok");
    });
}
