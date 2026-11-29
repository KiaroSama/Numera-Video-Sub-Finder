//! Hosted timeline extraction with actual native decoding, OCR, checkpoints and SRT bytes.
use nvsf_app::{AppError, Control, Paths, extraction, storage};
use nvsf_core::{ExtractConfig, TimelineSegment};
use std::{error::Error, path::Path, process::Command, sync::atomic::Ordering, time::Duration};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

pub fn generate(ffmpeg: &Path, root: &Path) -> Result<()> {
    let mut command = Command::new(ffmpeg);
    command
        .args([
            "-nostdin",
            "-hide_banner",
            "-loglevel",
            "error",
            "-filter_threads",
            "2",
            "-i",
        ])
        .arg(root.join("en.mp4"))
        .args([
            "-vf",
            "select=eq(n\\,0)+eq(n\\,2)+eq(n\\,3)",
            "-fps_mode",
            "vfr",
            // Preserve the 10 fps source clock without requesting constant-rate output.
            "-enc_time_base:v",
            "1:10",
            "-c:v",
            "mpeg4",
            "-g",
            "1",
            "-threads",
            "2",
            "-q:v",
            "2",
            "-an",
            "-n",
        ])
        .arg(root.join("timeline-vfr.mkv"));
    crate::fixture::bounded(&mut command, Duration::from_secs(10))
}

pub fn verify(input: &Path, paths: &Paths, root: &Path) -> Result<serde_json::Value> {
    let log = nvsf_app::logging::Log::new(paths, "nvsf-timeline-witness");
    log.event(
        "INFO",
        "TIMELINE",
        "Checking source-frame boundaries and cancellation with actual OCR",
    );
    let output = root.join("timeline.srt");
    let checkpoint = output.with_extension("nvsf.json");
    let config = ExtractConfig {
        input: input.to_str().ok_or("Invalid source path")?.into(),
        output: output.to_str().ok_or("Invalid output path")?.into(),
        data_root: Some(paths.root.to_str().ok_or("Invalid data path")?.into()),
        device: "cpu".into(),
        quality: "fast".into(),
        threads: 2,
        start_ms: 25,
        end_ms: Some(250),
        timeline: [
            (25, 50, true, false),
            (50, 100, true, false),
            (100, 150, false, false),
            (150, 200, true, true),
            (225, 300, true, false),
        ]
        .into_iter()
        .map(|(start_ms, end_ms, enabled, invert)| TimelineSegment {
            start_ms,
            end_ms,
            enabled,
            invert,
        })
        .collect(),
        ..Default::default()
    };
    let control = Control::default();
    let mut positions = Vec::new();
    let result = extraction::run(config.clone(), &control, |progress| {
        positions.push(progress.position_ms);
        control.cancel.store(true, Ordering::Release);
    });
    if !matches!(result, Err(AppError::Cancelled)) || positions != [0] || output.exists() {
        return Err("Timeline did not cancel after one complete source frame".into());
    }
    let saved = storage::load_project(&checkpoint)?;
    if saved.completed
        || saved.processed_ms != 100
        || saved.cues.len() != 1
        || saved.active_appearances.len() != 1
    {
        return Err("Timeline checkpoint lost a sub-frame segment or active appearance".into());
    }
    let first = &saved.cues[0];
    let second = &saved.active_appearances[0];
    if (first.start_ms, first.end_ms, second.start_ms, second.end_ms) != (25, 50, 50, 100)
        || first.raw_text != second.raw_text
        || !first.text.to_lowercase().contains("hello")
    {
        return Err(
            "Identical text across adjacent timeline segments was merged or mistimed".into(),
        );
    }
    let preserved = std::fs::read(&checkpoint)?;
    let mut changed = config.clone();
    changed.timeline[3].invert = false;
    let refusal = extraction::run(changed, &Control::default(), |_| {})
        .err()
        .ok_or("Changed inversion policy incorrectly resumed checkpoint")?;
    if !refusal
        .to_string()
        .contains("source/configuration/model mismatch")
        || std::fs::read(&checkpoint)? != preserved
        || output.exists()
    {
        return Err("Timeline mismatch did not preserve the selected checkpoint".into());
    }
    let control = Control::default();
    let mut resumed_positions = Vec::new();
    let resumed = extraction::run(config.clone(), &control, |progress| {
        resumed_positions.push(progress.position_ms);
        if progress.position_ms == 200 {
            control.cancel.store(true, Ordering::Release);
        }
    });
    if !matches!(resumed, Err(AppError::Cancelled))
        || resumed_positions != [100, 200]
        || output.exists()
    {
        return Err(
            "Cancellation at the final committed timeline frame still published output".into(),
        );
    }
    let final_checkpoint = storage::load_project(&checkpoint)?;
    if final_checkpoint.completed
        || final_checkpoint.processed_ms != 250
        || final_checkpoint.active_appearances.len() != 1
        || (
            final_checkpoint.active_appearances[0].start_ms,
            final_checkpoint.active_appearances[0].end_ms,
        ) != (225, 250)
    {
        return Err(
            "Final-frame cancellation did not retain the exact resumable timeline endpoint".into(),
        );
    }
    let completed = extraction::run(config, &Control::default(), |_| {
        panic!("A fully processed timeline must finish without decoding again")
    })?;
    if !completed.completed || !completed.active_appearances.is_empty() {
        return Err("Fully processed timeline checkpoint did not complete on resume".into());
    }
    let allowed = [(25, 50), (50, 100), (150, 200), (225, 250)];
    if completed
        .cues
        .iter()
        .any(|cue| !allowed.contains(&(cue.start_ms, cue.end_ms)))
    {
        return Err("Timeline emitted a cue outside its exact enabled intervals".into());
    }
    for required in [(25, 50), (50, 100), (225, 250)] {
        if !completed.cues.iter().any(|cue| {
            (cue.start_ms, cue.end_ms) == required && cue.text.to_lowercase().contains("hello")
        }) {
            return Err(
                format!("Ordinary known visible text was lost in segment {required:?}").into(),
            );
        }
    }
    let parsed = nvsf_core::parse_srt(&std::fs::read_to_string(&output)?)?;
    if parsed.len() != completed.cues.len()
        || parsed.iter().zip(&completed.cues).any(|(actual, cue)| {
            (actual.start_ms, actual.end_ms, &actual.text) != (cue.start_ms, cue.end_ms, &cue.text)
        })
    {
        return Err("Timeline SRT bytes differ from completed cue intervals/text".into());
    }
    let runtime = nvsf_app::media::MediaRuntime::load(paths)?;
    for cue in &completed.cues {
        let evidence = nvsf_app::crop_evidence::read(
            paths,
            cue.crop
                .as_deref()
                .ok_or("Missing timeline crop evidence")?,
        )?;
        let pixels = image::load_from_memory(&evidence)?.into_rgb8();
        let source = runtime.preview(input, cue.start_ms)?;
        let (x, y, width, height) =
            completed.config.regions[cue.track as usize].pixels(source.width(), source.height())?;
        if pixels != image::imageops::crop_imm(&source, x, y, width, height).to_image() {
            return Err(
                "Timeline evidence pixels were transformed instead of preserving the source crop"
                    .into(),
            );
        }
    }
    let vfr = verify_vfr(input.parent().ok_or("Missing fixture parent")?, paths, root)?;
    log.event(
        "INFO",
        "TIMELINE",
        "Verified exact timeline cues, final-frame cancellation, resume and source evidence",
    );
    Ok(serde_json::json!({
        "passed": true,
        "source_frame_ms": 100,
        "vfr": vfr,
        "enabled_intervals": allowed,
        "actual_intervals": completed.cues.iter().map(|cue| [cue.start_ms, cue.end_ms]).collect::<Vec<_>>(),
        "proof": ["global start inside a source frame", "adjacent equal text remains separate", "in-frame boundaries", "disabled segment and gap", "inversion identity mismatch refusal", "resume discards already-committed preroll", "resume at an exact policy boundary", "cancel at final committed frame", "resume final checkpoint without decoding", "source-colored evidence", "exported SRT bytes"],
        "not_proved": ["inverted-text recognition accuracy", "real-language quality"]
    }))
}

fn verify_vfr(fixture_root: &Path, paths: &Paths, root: &Path) -> Result<serde_json::Value> {
    let input = fixture_root.join("timeline-vfr.mkv").canonicalize()?;
    let runtime = nvsf_app::media::MediaRuntime::load(paths)?;
    let mut observed = Vec::new();
    runtime.decode(&input, 0, None, |frame| {
        observed.push((frame.time_ms, frame.estimated_duration_ms));
        Ok(true)
    })?;
    if observed.iter().map(|frame| frame.0).collect::<Vec<_>>() != [0, 200, 300]
        || observed[0].1 >= 150
    {
        return Err(format!(
            "Generated VFR source does not prove the short-duration gap: {observed:?}"
        )
        .into());
    }
    let output = root.join("timeline-vfr.srt");
    let config = ExtractConfig {
        input: input.to_str().ok_or("Invalid VFR source path")?.into(),
        output: output.to_str().ok_or("Invalid VFR output path")?.into(),
        data_root: Some(paths.root.to_str().ok_or("Invalid data path")?.into()),
        device: "cpu".into(),
        quality: "fast".into(),
        threads: 2,
        start_ms: 150,
        end_ms: Some(175),
        timeline: vec![TimelineSegment {
            start_ms: 150,
            end_ms: 175,
            enabled: true,
            invert: false,
        }],
        ..Default::default()
    };
    let mut positions = Vec::new();
    let project = extraction::run(config, &Control::default(), |progress| {
        positions.push(progress.position_ms)
    })?;
    if positions != [0]
        || project.processed_ms != 175
        || project.cues.len() != 1
        || (project.cues[0].start_ms, project.cues[0].end_ms) != (150, 175)
        || !project.cues[0].text.to_lowercase().contains("hello")
    {
        return Err("VFR end lookahead failed to preserve the covering source frame or emitted outside the selected interval".into());
    }
    let exported = nvsf_core::parse_srt(&std::fs::read_to_string(output)?)?;
    if exported.len() != 1 || (exported[0].start_ms, exported[0].end_ms) != (150, 175) {
        return Err("VFR timeline interval did not reach the actual SRT export".into());
    }
    Ok(serde_json::json!({
        "source_pts_and_estimated_durations": observed,
        "requested_interval": [150, 175],
        "actual_interval": [project.cues[0].start_ms, project.cues[0].end_ms],
        "progress_source_pts": positions,
        "proof": "The 200ms boundary frame brackets the source frame at0 without recognition outside150..175ms"
    }))
}
