use crate::state::{Host, Result, blocking};
use nvsf_app::paths::CacheStats;
use nvsf_core::maintenance::Preferences;
use serde::Serialize;
use tauri_plugin_dialog::DialogExt;

#[derive(Debug, Clone, Serialize)]
pub struct PreferencesSnapshot {
    pub preferences: Preferences,
    pub effective_projects_dir: String,
    pub effective_temp_dir: String,
    pub effective_cache_dir: String,
    pub effective_exports_dir: Option<String>,
    pub cache: CacheStats,
}

fn snapshot(host: &Host) -> PreferencesSnapshot {
    let mut paths = host.0.paths.clone();
    let preferences = nvsf_app::updates::preferences(&paths).unwrap_or_default();
    paths.apply_preferences(&preferences);
    let cache = paths.cache_stats();
    PreferencesSnapshot {
        effective_projects_dir: nvsf_app::paths::display_path(&paths.projects),
        effective_temp_dir: nvsf_app::paths::display_path(&paths.temp),
        effective_cache_dir: nvsf_app::paths::display_path(&paths.cache),
        effective_exports_dir: paths
            .exports
            .as_ref()
            .map(|p| nvsf_app::paths::display_path(p)),
        preferences,
        cache,
    }
}

#[tauri::command]
pub async fn get_preferences(host: tauri::State<'_, Host>) -> Result<PreferencesSnapshot> {
    let host = host.inner().clone();
    blocking(move || Ok(snapshot(&host))).await
}

#[tauri::command]
pub async fn save_preferences(
    host: tauri::State<'_, Host>,
    preferences: Preferences,
) -> Result<PreferencesSnapshot> {
    let host = host.inner().clone();
    blocking(move || {
        let mut paths = host.0.paths.clone();
        paths
            .save_preferences(&preferences)
            .map_err(|e| e.to_string())?;
        nvsf_app::gpu_paths::sync_app_gpu_preferences(preferences.prefer_high_performance_gpu);
        host.0.log.event(
            "INFO",
            "PREFERENCES",
            &format!(
                "Saved preferences accent={} gpu_decode={} high_perf_gpu={}",
                preferences.accent, preferences.gpu_decode, preferences.prefer_high_performance_gpu
            ),
        );
        Ok(snapshot(&host))
    })
    .await
}

#[tauri::command]
pub async fn pick_folder(app: tauri::AppHandle, title: Option<String>) -> Result<Option<String>> {
    let label = title
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| "Select folder".into());
    blocking(move || {
        let Some(folder) = app.dialog().file().set_title(&label).blocking_pick_folder() else {
            return Ok(None);
        };
        let path = folder.into_path().map_err(|e| e.to_string())?;
        Ok(Some(nvsf_app::paths::display_path(&path)))
    })
    .await
}

#[tauri::command]
pub async fn clear_cache(host: tauri::State<'_, Host>) -> Result<CacheStats> {
    let host = host.inner().clone();
    blocking(move || {
        let mut paths = host.0.paths.clone();
        let prefs = nvsf_app::updates::preferences(&paths).unwrap_or_default();
        paths.apply_preferences(&prefs);
        let cleared = paths.clear_cache().map_err(|e| e.to_string())?;
        host.0.log.event(
            "INFO",
            "CACHE",
            &format!(
                "Cleared {} cache/temp files ({} bytes)",
                cleared.files, cleared.bytes
            ),
        );
        Ok(cleared)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use nvsf_app::paths::Paths;

    #[test]
    fn snapshot_reflects_saved_preferences_and_clear_cache_removes_temp_files() {
        let dir = tempfile::tempdir().expect("tempdir");
        let mut paths = Paths::new(Some(dir.path())).expect("paths");
        let projects_override = dir.path().join("custom-projects");
        let temp_override = dir.path().join("custom-temp");
        let cache_override = dir.path().join("custom-cache");
        let exports_override = dir.path().join("custom-exports");
        let prefs = Preferences {
            accent: "blue".into(),
            surface: "medium-gray".into(),
            palette: "nord".into(),
            font_size: 15,
            gpu_decode: false,
            prefer_high_performance_gpu: true,
            projects_dir: Some(projects_override.to_string_lossy().into_owned()),
            temp_dir: Some(temp_override.to_string_lossy().into_owned()),
            cache_dir: Some(cache_override.to_string_lossy().into_owned()),
            exports_dir: Some(exports_override.to_string_lossy().into_owned()),
            ..Preferences::default()
        };
        paths.save_preferences(&prefs).expect("save prefs");
        std::fs::write(paths.temp.join("scratch.tmp"), b"abc").expect("write temp");
        std::fs::write(paths.cache.join("thumb.bin"), b"12345").expect("write cache");
        let stats = paths.cache_stats();
        assert_eq!(stats.files, 2);
        assert_eq!(stats.bytes, 8);
        let cleared = paths.clear_cache().expect("clear cache");
        assert_eq!(cleared.files, 2);
        assert_eq!(cleared.bytes, 8);
        assert_eq!(paths.cache_stats().files, 0);
        let mut bad = prefs.clone();
        bad.accent = "neon".into();
        assert!(paths.save_preferences(&bad).is_err());
    }
}
