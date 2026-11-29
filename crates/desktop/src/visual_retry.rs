use crate::{
    files, model_manager, recognition,
    state::{Host, Result, blocking, lock},
};
use nvsf_core::{Project, Rect};
use std::sync::atomic::Ordering;

fn require_opt_in(enabled: bool) -> Result<()> {
    if enabled {
        Ok(())
    } else {
        Err("Local visual retry requires explicit opt-in; ordinary OCR remains unchanged".into())
    }
}

#[tauri::command]
pub async fn install_visual_retry(host: tauri::State<'_, Host>, enabled: bool) -> Result<()> {
    require_opt_in(enabled)?;
    let host = host.inner().clone();
    let operation = model_manager::begin(&host)?;
    blocking(move || {
        let _operation = operation;
        host.0.log.event(
            "INFO",
            "VISUAL",
            "User explicitly requested separate visual retry model/projector provisioning",
        );
        nvsf_app::assistant::install(&host.0.paths, &host.0.model_cancel).map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
pub fn cancel_visual_retry(host: tauri::State<'_, Host>) -> Result<()> {
    let host = host.inner();
    if !host.0.model_busy.load(Ordering::Acquire) {
        return Err("No optional resource operation is active".into());
    }
    host.0.model_cancel.store(true, Ordering::Release);
    host.0.log.event(
        "INFO",
        "VISUAL",
        "User requested optional operation cancellation",
    );
    Ok(())
}

#[tauri::command]
pub async fn propose_visual_retry(
    host: tauri::State<'_, Host>,
    token: String,
    cue_id: u64,
    at_ms: u64,
    region: Rect,
    enabled: bool,
    project: Option<Project>,
) -> Result<nvsf_app::assistant::Proposal> {
    require_opt_in(enabled)?;
    region.validate().map_err(|e| e.to_string())?;
    let host = host.inner().clone();
    let operation = model_manager::begin(&host)?;
    blocking(move || {
        let _operation = operation;
        let source = host.source(&token)?;
        let previous = lock(&host.0.project)?
            .clone()
            .ok_or_else(|| "Open a review project first".to_string())?;
        let project = match project {
            Some(project) => files::prepare_review_request(&host, &previous, project)?,
            None => previous,
        };
        let region = recognition::cue_region(&project, cue_id, region, at_ms)?;
        if nvsf_app::storage::hash_file(&source).map_err(|e| e.to_string())? != project.source_hash {
            return Err("Linked video does not match the project's source fingerprint".into());
        }
        if host.0.model_cancel.load(Ordering::Acquire) {
            return Err("Visual retry cancelled before inference".into());
        }
        host.0.log.event(
            "INFO",
            "VISUAL",
            "Explicit source-color crop proposal with configured exclusions requested; current cue remains unchanged",
        );
        nvsf_app::assistant::propose_with_exclusions(
            &host.0.paths,
            &source,
            at_ms,
            region,
            &project.config.exclusions,
            true,
            &host.0.model_cancel,
        )
        .map_err(|e| e.to_string())
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn visual_operations_fail_closed_without_explicit_opt_in() {
        assert!(require_opt_in(false).is_err());
        require_opt_in(true).unwrap();
    }
}
