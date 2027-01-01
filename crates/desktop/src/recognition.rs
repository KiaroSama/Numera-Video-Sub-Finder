use crate::{
    files,
    state::{Host, Result, blocking, lock},
};
use nvsf_app::native_request::{self, Operation, Response};
use nvsf_core::{Project, Recognition, Rect};

pub(crate) fn cue_region(project: &Project, cue_id: u64, region: Rect, at_ms: u64) -> Result<Rect> {
    if cue_id == 0 || at_ms > 359_999_999_999 {
        return Err("Invalid cue or preview timestamp".into());
    }
    if project
        .media
        .duration_ms
        .is_some_and(|duration| at_ms >= duration)
    {
        return Err("Cue preview time is outside the source duration".into());
    }
    let cue = project
        .cues
        .iter()
        .find(|cue| cue.id == cue_id)
        .ok_or_else(|| "Cue no longer exists in the review project".to_string())?;
    if at_ms < cue.start_ms || at_ms >= cue.end_ms {
        return Err("Cue preview time is outside the selected cue interval".into());
    }
    let configured = project
        .config
        .regions
        .get(cue.track as usize)
        .ok_or_else(|| "Cue track has no configured region".to_string())?;
    if *configured != region {
        return Err("Cue recognition region must match its configured track".into());
    }
    Ok(*configured)
}

pub(crate) fn cue_request(
    project: &Project,
    cue_id: u64,
    language: String,
    region: Rect,
    at_ms: u64,
) -> Result<Operation> {
    let region = cue_region(project, cue_id, region, at_ms)?;
    let invert = nvsf_app::regions::inversion_at(&project.config, at_ms)
        .map_err(|error| error.to_string())?;
    Ok(Operation::Recognize {
        at_ms,
        region,
        language,
        exclusions: project.config.exclusions.clone(),
        invert,
        rotation_deg: project.config.rotation_deg,
    })
}

#[tauri::command]
pub async fn suggest_regions(
    host: tauri::State<'_, Host>,
    token: String,
    language: String,
    rotation_deg: Option<f64>,
) -> Result<Vec<Rect>> {
    if nvsf_core::languages::find(&language).is_none() {
        return Err("Choose a language from the official catalog".into());
    }
    let rotation_deg = rotation_deg.unwrap_or(0.0);
    if !rotation_deg.is_finite() || !(-180.0..=180.0).contains(&rotation_deg) {
        return Err("Rotation angle must be between -180 and 180 degrees".into());
    }
    let host = host.inner().clone();
    blocking(move || {
        let _operation = lock(&host.0.operation)?;
        host.ensure_idle()?;
        let source = host.source(&token)?;
        host.0
            .source_cancel
            .store(false, std::sync::atomic::Ordering::Release);
        let (response, _) = native_request::supervise(
            &host.0.paths,
            &source,
            Operation::Suggest {
                language,
                rotation_deg,
            },
            &host.0.source_cancel,
        )
        .map_err(|e| e.to_string())?;
        match response {
            Response::Suggest(regions) => Ok(regions),
            _ => Err("Native suggestion returned a different response".into()),
        }
    })
    .await
}

#[tauri::command]
pub async fn cue_evidence(
    host: tauri::State<'_, Host>,
    cue_id: u64,
) -> Result<tauri::ipc::Response> {
    let host = host.inner().clone();
    blocking(move || {
        let _operation = lock(&host.0.operation)?;
        host.ensure_idle()?;
        let recorded = lock(&host.0.project)?
            .as_ref()
            .and_then(|p| p.cues.iter().find(|cue| cue.id == cue_id))
            .and_then(|cue| cue.crop.clone())
            .ok_or_else(|| {
                "Original crop evidence is unavailable; link the source video for a new preview"
                    .to_string()
            })?;
        let bytes =
            nvsf_app::crop_evidence::read(&host.0.paths, &recorded).map_err(|e| e.to_string())?;
        Ok(tauri::ipc::Response::new(bytes))
    })
    .await
}

#[tauri::command]
pub async fn recognize_cue(
    host: tauri::State<'_, Host>,
    token: String,
    cue_id: u64,
    language: String,
    region: Rect,
    at_ms: u64,
    project: Option<Project>,
) -> Result<Recognition> {
    if nvsf_core::languages::find(&language).is_none() {
        return Err("Choose a language from the official catalog".into());
    }
    region.validate().map_err(|e| e.to_string())?;
    let host = host.inner().clone();
    blocking(move || {
        let _operation = lock(&host.0.operation)?;
        host.ensure_idle()?;
        let source = host.source(&token)?;
        let previous = lock(&host.0.project)?
            .clone()
            .ok_or_else(|| "No review project is open".to_string())?;
        let project = match project {
            Some(project) => files::prepare_review_request(&host, &previous, project)?,
            None => previous,
        };
        let operation = cue_request(&project, cue_id, language, region, at_ms)?;
        if nvsf_app::storage::hash_file(&source).map_err(|e| e.to_string())? != project.source_hash
        {
            return Err("Linked source does not match the review project's fingerprint".into());
        }
        host.0
            .source_cancel
            .store(false, std::sync::atomic::Ordering::Release);
        let (response, _) =
            native_request::supervise(&host.0.paths, &source, operation, &host.0.source_cancel)
                .map_err(|e| e.to_string())?;
        match response {
            Response::Recognize(text) => Ok(text),
            _ => Err("Native recognition returned a different response".into()),
        }
    })
    .await
}
