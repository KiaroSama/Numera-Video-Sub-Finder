#[cfg(target_arch = "wasm32")]
mod dom {
    use crate::{close_modal::StudioDialog, ipc, maintenance::Status, state::Ui};
    use leptos::prelude::*;
    use nvsf_core::maintenance::Preferences;
    use serde::Deserialize;
    use serde_json::json;
    use wasm_bindgen_futures::spawn_local;

    #[derive(Clone, Debug, Default, Deserialize)]
    struct CacheSummary {
        cache_dir: String,
        temp_dir: String,
        files: u64,
        bytes: u64,
    }

    #[derive(Clone, Debug, Default, Deserialize)]
    struct PreferencesSnapshot {
        preferences: Preferences,
        effective_projects_dir: String,
        effective_temp_dir: String,
        effective_cache_dir: String,
        effective_exports_dir: Option<String>,
        cache: CacheSummary,
    }

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Tab {
        General,
        Folders,
        Gpu,
        Updates,
    }

    fn fmt_bytes(bytes: u64) -> String {
        if bytes >= 1_048_576 {
            format!("{:.1} MB", bytes as f64 / 1_048_576.0)
        } else if bytes >= 1024 {
            format!("{:.1} KB", bytes as f64 / 1024.0)
        } else {
            format!("{bytes} B")
        }
    }

    #[component]
    pub(crate) fn PreferencesModal(ui: Ui) -> impl IntoView {
        let visible = ui.studio.preferences_open;
        let tab = RwSignal::new(Tab::General);
        let prefs = RwSignal::new(Preferences::default());
        let effective = RwSignal::new(PreferencesSnapshot::default());
        let cache = RwSignal::new(CacheSummary::default());
        let status_msg = RwSignal::new(String::new());
        let busy = RwSignal::new(false);

        Effect::new(move |_| {
            if !visible.get() {
                return;
            }
            status_msg.set(String::new());
            spawn_local(async move {
                if let Ok(snap) =
                    ipc::call::<PreferencesSnapshot>("get_preferences", json!({})).await
                {
                    ui.set_accent(&snap.preferences.accent);
                    prefs.set(snap.preferences.clone());
                    cache.set(snap.cache.clone());
                    effective.set(snap);
                }
            });
        });

        let save = move || {
            let current = prefs.get_untracked();
            busy.set(true);
            spawn_local(async move {
                match ipc::call::<PreferencesSnapshot>(
                    "save_preferences",
                    json!({"preferences": current}),
                )
                .await
                {
                    Ok(snap) => {
                        ui.set_accent(&snap.preferences.accent);
                        prefs.set(snap.preferences.clone());
                        cache.set(snap.cache.clone());
                        effective.set(snap);
                        status_msg.set("Preferences saved.".into());
                        ui.push_notice("Preferences saved.");
                    }
                    Err(e) => {
                        status_msg.set(e.clone());
                        ui.error.set(Some(e));
                    }
                }
                busy.set(false);
            });
        };

        let pick = move |field: &'static str| {
            spawn_local(async move {
                match ipc::call::<Option<String>>("pick_folder", json!({"title": field})).await {
                    Ok(Some(path)) => prefs.update(|p| match field {
                        "Projects folder" => p.projects_dir = Some(path),
                        "Temp folder" => p.temp_dir = Some(path),
                        "Cache folder" => p.cache_dir = Some(path),
                        "Exports folder" => p.exports_dir = Some(path),
                        _ => {}
                    }),
                    Ok(None) => {}
                    Err(e) => ui.error.set(Some(e)),
                }
            });
        };

        let clear = move |_| {
            busy.set(true);
            spawn_local(async move {
                match ipc::call::<CacheSummary>("clear_cache", json!({})).await {
                    Ok(summary) => {
                        status_msg.set(format!(
                            "Cleared {} files ({}).",
                            summary.files,
                            fmt_bytes(summary.bytes)
                        ));
                        cache.set(CacheSummary {
                            cache_dir: summary.cache_dir,
                            temp_dir: summary.temp_dir,
                            files: 0,
                            bytes: 0,
                        });
                    }
                    Err(e) => {
                        status_msg.set(e.clone());
                        ui.error.set(Some(e));
                    }
                }
                busy.set(false);
            });
        };

        let reset_folders = move |_| {
            prefs.update(|p| {
                p.projects_dir = None;
                p.temp_dir = None;
                p.cache_dir = None;
                p.exports_dir = None;
            });
            status_msg.set("Folders reset to defaults. Click Save to apply.".into());
        };

        view! {
            <StudioDialog id="preferences-modal" label="prefs-title" role="dialog"
                visible=visible on_cancel=move || visible.set(false)>
                <h2 id="prefs-title">"Preferences"</h2>
                <div class="prefs-tabs" role="tablist" aria-label="Preferences sections">
                    <button type="button" role="tab" id="prefs-tab-general"
                        aria-selected=move || (tab.get() == Tab::General).to_string()
                        on:click=move |_| tab.set(Tab::General)>"General & Theme"</button>
                    <button type="button" role="tab" id="prefs-tab-folders"
                        aria-selected=move || (tab.get() == Tab::Folders).to_string()
                        on:click=move |_| tab.set(Tab::Folders)>"Folders & Cache"</button>
                    <button type="button" role="tab" id="prefs-tab-gpu"
                        aria-selected=move || (tab.get() == Tab::Gpu).to_string()
                        on:click=move |_| tab.set(Tab::Gpu)>"GPU & Performance"</button>
                    <button type="button" role="tab" id="prefs-tab-updates"
                        aria-selected=move || (tab.get() == Tab::Updates).to_string()
                        on:click=move |_| tab.set(Tab::Updates)>"Updates"</button>
                </div>

                <Show when=move || tab.get() == Tab::General>
                    <div role="tabpanel" aria-labelledby="prefs-tab-general">
                        <label>"Appearance mode"</label>
                        <div class="button-row">
                            <button type="button" id="prefs-theme-dark"
                                aria-pressed=move || (ui.theme.get() == "dark").to_string()
                                on:click=move |_| ui.set_theme("dark".into())>"Dark"</button>
                            <button type="button" id="prefs-theme-light"
                                aria-pressed=move || (ui.theme.get() == "light").to_string()
                                on:click=move |_| ui.set_theme("light".into())>"Light"</button>
                        </div>
                        <label>"Accent theme"</label>
                        <div class="button-row">
                            <button type="button" id="prefs-accent-crimson"
                                aria-pressed=move || (ui.studio.accent.get() == "crimson").to_string()
                                on:click=move |_| {
                                    ui.set_accent("crimson");
                                    prefs.update(|p| p.accent = "crimson".into());
                                }>"Numera Crimson"</button>
                            <button type="button" id="prefs-accent-blue"
                                aria-pressed=move || (ui.studio.accent.get() == "blue").to_string()
                                on:click=move |_| {
                                    ui.set_accent("blue");
                                    prefs.update(|p| p.accent = "blue".into());
                                }>"ArtCraft Blue"</button>
                        </div>
                        <p class="hint">"Every interactive control, active tool, timeline clip, playhead, and primary button follows the selected accent with zero color mismatch."</p>
                    </div>
                </Show>

                <Show when=move || tab.get() == Tab::Folders>
                    <div role="tabpanel" aria-labelledby="prefs-tab-folders">
                        <p class="hint">"Leave blank to use the default portable app data folders (Premiere-style scratch disks)."</p>
                        <label for="prefs-projects-dir">"Default projects folder"</label>
                        <div class="folder-row">
                            <input id="prefs-projects-dir" type="text"
                                placeholder=move || effective.with(|e| if e.effective_projects_dir.is_empty() { "Default (data/projects)".into() } else { e.effective_projects_dir.clone() })
                                prop:value=move || prefs.with(|p| p.projects_dir.clone().unwrap_or_default())
                                on:input=move |e| { let v = event_target_value(&e); prefs.update(|p| p.projects_dir = (!v.trim().is_empty()).then_some(v)); }/>
                            <button type="button" on:click=move |_| pick("Projects folder")>"Browse…"</button>
                            <button type="button" on:click=move |_| prefs.update(|p| p.projects_dir = None)>"Default"</button>
                        </div>
                        <label for="prefs-temp-dir">"Temp folder"</label>
                        <div class="folder-row">
                            <input id="prefs-temp-dir" type="text"
                                placeholder=move || effective.with(|e| if e.effective_temp_dir.is_empty() { "Default (data/temp)".into() } else { e.effective_temp_dir.clone() })
                                prop:value=move || prefs.with(|p| p.temp_dir.clone().unwrap_or_default())
                                on:input=move |e| { let v = event_target_value(&e); prefs.update(|p| p.temp_dir = (!v.trim().is_empty()).then_some(v)); }/>
                            <button type="button" on:click=move |_| pick("Temp folder")>"Browse…"</button>
                            <button type="button" on:click=move |_| prefs.update(|p| p.temp_dir = None)>"Default"</button>
                        </div>
                        <label for="prefs-cache-dir">"Preview & cache folder"</label>
                        <div class="folder-row">
                            <input id="prefs-cache-dir" type="text"
                                placeholder=move || effective.with(|e| if e.effective_cache_dir.is_empty() { "Default (data/cache)".into() } else { e.effective_cache_dir.clone() })
                                prop:value=move || prefs.with(|p| p.cache_dir.clone().unwrap_or_default())
                                on:input=move |e| { let v = event_target_value(&e); prefs.update(|p| p.cache_dir = (!v.trim().is_empty()).then_some(v)); }/>
                            <button type="button" on:click=move |_| pick("Cache folder")>"Browse…"</button>
                            <button type="button" on:click=move |_| prefs.update(|p| p.cache_dir = None)>"Default"</button>
                        </div>
                        <label for="prefs-exports-dir">"Default exports folder"</label>
                        <div class="folder-row">
                            <input id="prefs-exports-dir" type="text"
                                placeholder=move || effective.with(|e| e.effective_exports_dir.clone().unwrap_or_else(|| "Default (choose on export)".into()))
                                prop:value=move || prefs.with(|p| p.exports_dir.clone().unwrap_or_default())
                                on:input=move |e| { let v = event_target_value(&e); prefs.update(|p| p.exports_dir = (!v.trim().is_empty()).then_some(v)); }/>
                            <button type="button" on:click=move |_| pick("Exports folder")>"Browse…"</button>
                            <button type="button" on:click=move |_| prefs.update(|p| p.exports_dir = None)>"Default"</button>
                        </div>
                        <div class="button-row" style="margin-top:8px">
                            <button type="button" id="prefs-clear-cache" disabled=move || busy.get() on:click=clear>"Clear temp & cache"</button>
                            <button type="button" id="prefs-reset-folders" on:click=reset_folders>"Reset all to defaults"</button>
                        </div>
                        <Show when=move || cache.with(|c| c.files > 0)>
                            <p class="hint mono">{move || cache.with(|c| format!("{} cached files ({}) · {} / {}", c.files, fmt_bytes(c.bytes), c.cache_dir, c.temp_dir))}</p>
                        </Show>
                    </div>
                </Show>

                <Show when=move || tab.get() == Tab::Gpu>
                    <div role="tabpanel" aria-labelledby="prefs-tab-gpu">
                        <label class="check">
                            <input id="prefs-gpu-decode" type="checkbox"
                                prop:checked=move || prefs.with(|p| p.gpu_decode)
                                on:change=move |e| prefs.update(|p| p.gpu_decode = event_target_checked(&e))/>
                            <span>"Use GPU hardware decoding for playback, scrubbing, and OCR extraction"</span>
                        </label>
                        <p class="hint">"Tries CUDA, NVDEC, D3D11VA, VideoToolbox, or VAAPI automatically. Animated GIF, APNG, and WebP always decode on CPU for frame accuracy."</p>
                        <label class="check">
                            <input type="checkbox"
                                prop:checked=move || ui.config.with(|c| c.gpu_required)
                                on:change=move |e| ui.config.update(|c| c.gpu_required = event_target_checked(&e))/>
                            <span>"Fail fast if proven GPU acceleration is unavailable during OCR extraction"</span>
                        </label>
                    </div>
                </Show>

                <Show when=move || tab.get() == Tab::Updates>
                    <div role="tabpanel" aria-labelledby="prefs-tab-updates">
                        <p class="mono">{concat!("Current version: v", env!("CARGO_PKG_VERSION"))}</p>
                        <p class="hint">"Checks GitHub Releases over HTTPS only when requested. Downloads require your approval and integrity verification."</p>
                        <div class="button-row">
                            <button type="button" id="prefs-check-updates" disabled=move || ui.busy.get()
                                on:click=move |_| {
                                    ui.request::<Status>("check_updates", json!({}), move |s| ui.maintenance.set(s));
                                }>"Check for updates"</button>
                        </div>
                        <p class="hint" role="status">{move || ui.maintenance.with(|s| s.message.clone())}</p>
                    </div>
                </Show>

                <Show when=move || !status_msg.with(String::is_empty)>
                    <p class="hint" role="status">{move || status_msg.get()}</p>
                </Show>
                <div class="dialog-actions">
                    <button type="button" id="prefs-save" class="primary" disabled=move || busy.get() on:click=move |_| save()>"Save"</button>
                    <button type="button" on:click=move |_| visible.set(false)>"Close"</button>
                </div>
            </StudioDialog>
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub(crate) use dom::PreferencesModal;
