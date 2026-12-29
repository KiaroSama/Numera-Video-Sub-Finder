#[cfg(target_arch = "wasm32")]
mod dom {
    use crate::{
        close_modal::StudioDialog, ipc, maintenance::Status, state::Ui, studio_state::RulerUnit,
    };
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
        Appearance,
        Workspace,
        Folders,
        Gpu,
        Updates,
    }

    const SURFACES: [(&str, &str, &str); 6] = [
        ("obsidian", "Obsidian", "#070708"),
        ("midnight", "Midnight", "#0e1116"),
        ("dark", "Dark", "#1f1f22"),
        ("slate", "Slate Gray", "#454548"),
        ("silver", "Silver", "#d4d7dc"),
        ("light", "Light", "#ececec"),
    ];
    const PALETTES: [(&str, &str, &str); 9] = [
        (
            "graphite",
            "Graphite",
            "linear-gradient(135deg,#252525 50%,#454548 50%)",
        ),
        (
            "nord",
            "Nord",
            "linear-gradient(135deg,#2e3440 50%,#5e81ac 50%)",
        ),
        (
            "tokyo-night",
            "Tokyo Night",
            "linear-gradient(135deg,#1a1b26 50%,#7aa2f7 50%)",
        ),
        (
            "catppuccin",
            "Catppuccin",
            "linear-gradient(135deg,#1e1e2e 50%,#cba6f7 50%)",
        ),
        (
            "dracula",
            "Dracula",
            "linear-gradient(135deg,#282a36 50%,#bd93f9 50%)",
        ),
        (
            "rose-pine",
            "Rosé Pine",
            "linear-gradient(135deg,#191724 50%,#ebbcba 50%)",
        ),
        (
            "warm",
            "Warm Studio",
            "linear-gradient(135deg,#292522 50%,#a89f94 50%)",
        ),
        (
            "high-contrast",
            "High Contrast",
            "linear-gradient(135deg,#000000 50%,#ffffff 50%)",
        ),
        (
            "custom",
            "Custom Hex",
            "conic-gradient(#c63d3d, #2d7ff9, #047857, #f59e0b, #c63d3d)",
        ),
    ];
    const ACCENTS: [(&str, &str, &str); 8] = [
        ("crimson", "Numera Crimson", "#C63D3D"),
        ("cobalt", "Cobalt Blue", "#1D6EC2"),
        ("emerald", "Emerald", "#047857"),
        ("amber", "Amber", "#B45309"),
        ("violet", "Violet", "#6D28D9"),
        ("cyan", "Cyan", "#0E7490"),
        ("coral", "Coral", "#C2410C"),
        ("gold", "Gold", "#A16207"),
    ];
    const FONT_PRESETS: [u16; 5] = [12, 13, 14, 16, 18];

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
    fn CheckIcon() -> impl IntoView {
        view! {
            <svg class="swatch-check" viewBox="0 0 20 20" aria-hidden="true">
                <path d="m4 10 4 4 8-8" stroke-width="2.4"/>
            </svg>
        }
    }

    #[component]
    pub(crate) fn PreferencesModal(ui: Ui) -> impl IntoView {
        let visible = ui.studio.preferences_open;
        let tab = RwSignal::new(Tab::Appearance);
        let prefs = RwSignal::new(Preferences::default());
        let initial_prefs = RwSignal::new(None::<Preferences>);
        let effective = RwSignal::new(PreferencesSnapshot::default());
        let cache = RwSignal::new(CacheSummary::default());
        let status_msg = RwSignal::new(String::new());
        let busy = RwSignal::new(false);

        let apply_preview = move |p: &Preferences| {
            ui.set_surface(&p.surface);
            ui.set_palette(&p.palette);
            if p.palette == "custom"
                && let Some(cp) = p.custom_palette.as_ref()
                && cp.validate().is_ok()
            {
                ui.apply_custom_palette(cp);
            }
            ui.set_accent(&p.accent);
            ui.set_font_size(p.font_size);
            ui.set_snap_to_guides(p.snap_to_guides);
            ui.set_timeline_follow_cti(p.timeline_follow_cti);
            ui.set_guide_color(&p.guide_color);
        };

        let is_dirty = move || {
            let Some(orig) = initial_prefs.get() else {
                return false;
            };
            let cur = prefs.get();
            cur != orig
                || ui.studio.surface.get() != orig.surface
                || ui.studio.palette.get() != orig.palette
                || ui.studio.accent.get() != orig.accent
                || ui.studio.font_size.get() != orig.font_size
                || ui.studio.snap_to_guides.get() != orig.snap_to_guides
                || ui.studio.timeline_follow_cti.get() != orig.timeline_follow_cti
                || ui.studio.guide_color.get() != orig.guide_color
        };

        let discard = move || {
            if let Some(orig) = initial_prefs.get_untracked() {
                apply_preview(&orig);
                prefs.set(orig);
                status_msg.set("Changes discarded.".into());
            }
        };

        let close_modal = move || {
            if is_dirty() {
                discard();
            }
            visible.set(false);
        };

        Effect::new(move |_| {
            if !visible.get() {
                return;
            }
            status_msg.set(String::new());
            spawn_local(async move {
                if let Ok(snap) =
                    ipc::call::<PreferencesSnapshot>("get_preferences", json!({})).await
                {
                    let (has_saved_theme, has_saved_surface) = web_sys::window()
                        .and_then(|w| w.local_storage().ok().flatten())
                        .map(|s| {
                            (
                                s.get_item("nvsf-theme").ok().flatten().is_some(),
                                s.get_item("nvsf-surface").ok().flatten().is_some(),
                            )
                        })
                        .unwrap_or((false, false));
                    if has_saved_surface || (!has_saved_theme && snap.preferences.surface != "dark")
                    {
                        ui.set_surface(&snap.preferences.surface);
                    }
                    ui.set_palette(&snap.preferences.palette);
                    ui.set_accent(&snap.preferences.accent);
                    ui.set_font_size(snap.preferences.font_size);
                    ui.set_snap_to_guides(snap.preferences.snap_to_guides);
                    ui.set_timeline_follow_cti(snap.preferences.timeline_follow_cti);
                    ui.set_guide_color(&snap.preferences.guide_color);
                    let mut loaded = snap.preferences.clone();
                    if !(has_saved_surface || (!has_saved_theme && loaded.surface != "dark")) {
                        // Keep the OS-derived initial surface in the snapshot so modal opens clean.
                        loaded.surface = ui.studio.surface.get_untracked();
                        loaded.theme = ui.theme.get_untracked();
                    }
                    initial_prefs.set(Some(loaded.clone()));
                    prefs.set(loaded);
                    cache.set(snap.cache.clone());
                    effective.set(snap);
                }
            });
        });

        let save = move || {
            let mut current = prefs.get_untracked();
            current.theme = ui.theme.get_untracked();
            current.surface = ui.studio.surface.get_untracked();
            current.palette = ui.studio.palette.get_untracked();
            current.accent = ui.studio.accent.get_untracked();
            current.font_size = ui.studio.font_size.get_untracked();
            current.snap_to_guides = ui.studio.snap_to_guides.get_untracked();
            current.timeline_follow_cti = ui.studio.timeline_follow_cti.get_untracked();
            current.guide_color = ui.studio.guide_color.get_untracked();
            busy.set(true);
            spawn_local(async move {
                match ipc::call::<PreferencesSnapshot>(
                    "save_preferences",
                    json!({"preferences": current}),
                )
                .await
                {
                    Ok(snap) => {
                        initial_prefs.set(Some(snap.preferences.clone()));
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

        let nav_items: [(Tab, &str, &str, &str); 5] = [
            (
                Tab::Appearance,
                "prefs-tab-general",
                "Appearance",
                "M12 3a9 9 0 0 0 0 18c1.5 0 2-1 2-2 0-1-.5-1.5-.5-2.5 0-1 1-1.5 2-1.5h2A3.5 3.5 0 0 0 21 11.5C21 6.8 17 3 12 3Z",
            ),
            (
                Tab::Workspace,
                "prefs-tab-workspace",
                "Workspace & Guides",
                "M3 5h18v14H3z M9 5v14 M3 12h18",
            ),
            (
                Tab::Folders,
                "prefs-tab-folders",
                "Folders & Cache",
                "M3 7V5h6l2 3h10v11H3z",
            ),
            (
                Tab::Gpu,
                "prefs-tab-gpu",
                "GPU & Performance",
                "M4 6h16v12H4z M8 10h8v4H8z M9 2v4 M15 2v4 M9 18v4 M15 18v4",
            ),
            (
                Tab::Updates,
                "prefs-tab-updates",
                "Updates",
                "M21 12a9 9 0 1 1-2.6-6.4L21 8 M21 3v5h-5",
            ),
        ];

        view! {
            <StudioDialog id="preferences-modal" label="prefs-title" role="dialog"
                visible=visible on_cancel=close_modal>
                <div class="prefs-shell">
                    <aside class="prefs-sidebar">
                        <h2 id="prefs-title">"Preferences"</h2>
                        <div class="prefs-nav" role="tablist" aria-orientation="vertical" aria-label="Preferences sections">
                            {nav_items.into_iter().map(|(target, id, label, icon)| view! {
                                <button type="button" role="tab" id=id
                                    aria-selected=move || (tab.get() == target).to_string()
                                    on:click=move |_| tab.set(target)>
                                    <svg viewBox="0 0 24 24" aria-hidden="true"><path d=icon/></svg>
                                    <span>{label}</span>
                                </button>
                            }).collect_view()}
                        </div>
                    </aside>

                    <div class="prefs-content">
                        <Show when=move || tab.get() == Tab::Appearance>
                            <section role="tabpanel" aria-labelledby="prefs-tab-general" class="prefs-pane">
                                <h3>"Workspace brightness"</h3>
                                <p class="hint">"Match your lighting environment like Photoshop. Applies instantly."</p>
                                <div class="swatch-grid">
                                    {SURFACES.into_iter().map(|(id, label, color)| {
                                        let btn_id = match id {
                                            "dark" => "prefs-theme-dark",
                                            "light" => "prefs-theme-light",
                                            "black" => "prefs-surface-black",
                                            _ => "prefs-surface-medium-gray",
                                        };
                                        view! {
                                            <button type="button" id=btn_id class="swatch-card"
                                                aria-pressed=move || (ui.studio.surface.get() == id).to_string()
                                                on:click=move |_| {
                                                    ui.set_surface(id);
                                                    prefs.update(|p| {
                                                        p.surface = id.into();
                                                        p.theme = if id == "light" { "light" } else { "dark" }.into();
                                                    });
                                                }>
                                                <span class="swatch-box" style=format!("background:{color}") aria-hidden="true"></span>
                                                <span class="swatch-label">{label}</span>
                                                <Show when=move || ui.studio.surface.get() == id><CheckIcon/></Show>
                                            </button>
                                        }
                                    }).collect_view()}
                                </div>

                                <h3>"Color palette"</h3>
                                <div class="swatch-grid">
                                    {PALETTES.into_iter().map(|(id, label, bg)| view! {
                                        <button type="button" id=format!("prefs-palette-{id}") class="swatch-card"
                                            aria-pressed=move || (ui.studio.palette.get() == id).to_string()
                                            on:click=move |_| {
                                                ui.set_palette(id);
                                                prefs.update(|p| p.palette = id.into());
                                            }>
                                            <span class="swatch-box" style=format!("background:{bg}") aria-hidden="true"></span>
                                            <span class="swatch-label">{label}</span>
                                            <Show when=move || ui.studio.palette.get() == id><CheckIcon/></Show>
                                        </button>
                                    }).collect_view()}
                                </div>

                                <h3>"Accent color"</h3>
                                <div class="swatch-grid">
                                    {ACCENTS.into_iter().map(|(id, label, color)| view! {
                                        <button type="button" id=format!("prefs-accent-{id}") class="swatch-card"
                                            aria-pressed=move || (ui.studio.accent.get() == id).to_string()
                                            on:click=move |_| {
                                                ui.set_accent(id);
                                                prefs.update(|p| p.accent = id.into());
                                            }>
                                            <span class="swatch-box" style=format!("background:{color}") aria-hidden="true"></span>
                                            <span class="swatch-label">{label}</span>
                                            <Show when=move || ui.studio.accent.get() == id><CheckIcon/></Show>
                                        </button>
                                    }).collect_view()}
                                </div>

                                <Show when=move || prefs.with(|p| p.palette == "custom")>
                                <h3>"Custom hex palette"</h3>
                                <p class="hint">"Set exact #RRGGBB colors to build your own studio theme. Changes preview live."</p>
                                {
                                    let apply_hex = move |field: &'static str, raw: String| {
                                        let mut cp = prefs.with_untracked(|p| p.custom_palette.clone().unwrap_or_default());
                                        let normalized = if raw.starts_with('#') { raw } else { format!("#{raw}") };
                                        match field {
                                            "bg" => cp.bg = normalized,
                                            "surface" => cp.surface = normalized,
                                            "text" => cp.text = normalized,
                                            "accent" => cp.accent = normalized,
                                            _ => {}
                                        }
                                        prefs.update(|p| {
                                            p.palette = "custom".into();
                                            p.custom_palette = Some(cp.clone());
                                        });
                                        if cp.validate().is_ok() {
                                            ui.set_palette("custom");
                                            ui.apply_custom_palette(&cp);
                                        }
                                    };
                                    view! {
                                        <div class="custom-palette-grid">
                                            {[("bg", "Background"), ("surface", "Surface"), ("text", "Text"), ("accent", "Accent")].into_iter().map(|(field, label)| {
                                                let current = move || {
                                                    let cp = prefs.with(|p| p.custom_palette.clone().unwrap_or_default());
                                                    match field { "bg" => cp.bg, "surface" => cp.surface, "text" => cp.text, _ => cp.accent }
                                                };
                                                view! {
                                                    <label class="custom-color-field">
                                                        <span>{label}</span>
                                                        <div class="custom-color-row">
                                                            <input type="color" prop:value=current on:input=move |e| apply_hex(field, event_target_value(&e)) />
                                                            <input type="text" maxlength="7" placeholder="#RRGGBB" prop:value=current on:input=move |e| apply_hex(field, event_target_value(&e)) />
                                                        </div>
                                                    </label>
                                                }
                                            }).collect_view()}
                                        </div>
                                        {move || {
                                            let cp = prefs.with(|p| p.custom_palette.clone().unwrap_or_default());
                                            let ratio = nvsf_core::maintenance::contrast_ratio(&cp.bg, &cp.text).unwrap_or(0.0);
                                            let pass = ratio >= 4.5;
                                            view! {
                                                <div class="button-row">
                                                    <span class=if pass { "contrast-pill pass" } else { "contrast-pill fail" }>
                                                        {format!("Contrast {ratio:.2}:1 · {}", if pass { "AA Pass" } else { "Low" })}
                                                    </span>
                                                    <button type="button" on:click=move |_| {
                                                        let def = nvsf_core::maintenance::CustomPalette::default();
                                                        prefs.update(|p| { p.palette = "graphite".into(); p.custom_palette = Some(def.clone()); });
                                                        ui.set_palette("graphite");
                                                    }>"Reset custom colors"</button>
                                                </div>
                                            }
                                        }}
                                    }
                                }
                                </Show>

                                <h3>"Interface font size"</h3>
                                <p class="hint">"Inter, JetBrains Mono, and Vazirmatn scale proportionally across every panel."</p>
                                <div class="font-size-row">
                                    <input id="prefs-font-size" type="range" min="12" max="18" step="1"
                                        aria-label="Interface font size in pixels"
                                        prop:value=move || ui.studio.font_size.get().to_string()
                                        on:input=move |e| {
                                            if let Ok(px) = event_target_value(&e).parse::<u16>() {
                                                ui.set_font_size(px);
                                                prefs.update(|p| p.font_size = px);
                                            }
                                        }/>
                                    <output class="mono font-size-readout">{move || format!("{} px", ui.studio.font_size.get())}</output>
                                </div>
                                <div class="button-row">
                                    {FONT_PRESETS.into_iter().map(|px| view! {
                                        <button type="button" class="swatch-card font-chip"
                                            aria-pressed=move || (ui.studio.font_size.get() == px).to_string()
                                            on:click=move |_| {
                                                ui.set_font_size(px);
                                                prefs.update(|p| p.font_size = px);
                                            }>{format!("{px} px")}</button>
                                    }).collect_view()}
                                </div>
                            </section>
                        </Show>

                        <Show when=move || tab.get() == Tab::Workspace>
                            <section role="tabpanel" aria-labelledby="prefs-tab-workspace" class="prefs-pane">
                                <h3>"Window & guides"</h3>
                                <label class="check">
                                    <input id="prefs-start-maximized" type="checkbox"
                                        prop:checked=move || prefs.with(|p| p.start_maximized)
                                        on:change=move |e| prefs.update(|p| p.start_maximized = event_target_checked(&e))/>
                                    <span>"Open main window maximized on launch"</span>
                                </label>
                                <label class="check">
                                    <input id="prefs-snap-guides" type="checkbox"
                                        prop:checked=move || ui.studio.snap_to_guides.get()
                                        on:change=move |e| {
                                            let on = event_target_checked(&e);
                                            ui.set_snap_to_guides(on);
                                            prefs.update(|p| p.snap_to_guides = on);
                                        }/>
                                    <span>"Snap regions and guides magnetically while dragging"</span>
                                </label>
                                <label class="check">
                                    <input id="prefs-follow-cti" type="checkbox"
                                        prop:checked=move || ui.studio.timeline_follow_cti.get()
                                        on:change=move |e| {
                                            let on = event_target_checked(&e);
                                            ui.set_timeline_follow_cti(on);
                                            prefs.update(|p| p.timeline_follow_cti = on);
                                        }/>
                                    <span>"Scroll timeline automatically to follow CTI during playback"</span>
                                </label>
                                <label for="prefs-guide-color-hex">"Guide color"</label>
                                <div class="guide-color-row" role="group" aria-label="Guide line color presets">
                                    {[
                                        ("#38bdf8", "Cyan"),
                                        ("#f43f5e", "Rose"),
                                        ("#22c55e", "Green"),
                                        ("#f59e0b", "Amber"),
                                        ("#a855f7", "Violet"),
                                        ("#ffffff", "White"),
                                    ].into_iter().map(|(hex, label)| view! {
                                        <button type="button" class="guide-swatch"
                                            style:background-color=hex
                                            title=format!("{label} ({hex})")
                                            aria-label=format!("Set guide color to {label}")
                                            aria-pressed=move || ui.studio.guide_color.get().eq_ignore_ascii_case(hex).to_string()
                                            on:click=move |_| {
                                                ui.set_guide_color(hex);
                                                prefs.update(|p| p.guide_color = hex.to_string());
                                            }></button>
                                    }).collect_view()}
                                    <input id="prefs-guide-color-picker" type="color"
                                        aria-label="Custom guide color"
                                        prop:value=move || ui.studio.guide_color.get()
                                        on:input=move |e| {
                                            let v = event_target_value(&e);
                                            ui.set_guide_color(&v);
                                            prefs.update(|p| p.guide_color = v);
                                        }/>
                                    <input id="prefs-guide-color-hex" type="text" maxlength="7"
                                        placeholder="#38bdf8"
                                        aria-label="Guide color hex code"
                                        prop:value=move || ui.studio.guide_color.get()
                                        on:change=move |e| {
                                            let v = event_target_value(&e);
                                            if nvsf_core::maintenance::is_valid_hex_color(&v) {
                                                let hex = v.to_ascii_lowercase();
                                                ui.set_guide_color(&hex);
                                                prefs.update(|p| p.guide_color = hex);
                                            }
                                        }/>
                                </div>
                                <label for="prefs-ruler-unit">"Default ruler unit"</label>
                                <select id="prefs-ruler-unit"
                                    prop:value=move || ui.studio.ruler_unit.get().code()
                                    on:change=move |e| {
                                        let code = event_target_value(&e);
                                        if let Some(unit) = RulerUnit::ALL.into_iter().find(|u| u.code() == code) {
                                            ui.studio.set_ruler_unit(unit);
                                        }
                                    }>
                                    {RulerUnit::ALL.into_iter().map(|u| view! {
                                        <option value=u.code()>{format!("{} ({})", u.label(), u.code())}</option>
                                    }).collect_view()}
                                </select>
                            </section>
                        </Show>

                        <Show when=move || tab.get() == Tab::Folders>
                            <section role="tabpanel" aria-labelledby="prefs-tab-folders" class="prefs-pane">
                                <h3>"Scratch disks & folders"</h3>
                                <p class="hint">"Leave blank to use default app data folders."</p>
                                <label for="prefs-projects-dir">"Projects folder"</label>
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
                                        placeholder=move || effective.with(|e| e.effective_exports_dir.clone().unwrap_or_else(|| "Choose on export".into()))
                                        prop:value=move || prefs.with(|p| p.exports_dir.clone().unwrap_or_default())
                                        on:input=move |e| { let v = event_target_value(&e); prefs.update(|p| p.exports_dir = (!v.trim().is_empty()).then_some(v)); }/>
                                    <button type="button" on:click=move |_| pick("Exports folder")>"Browse…"</button>
                                    <button type="button" on:click=move |_| prefs.update(|p| p.exports_dir = None)>"Default"</button>
                                </div>
                                <div class="button-row" style="margin-top:10px">
                                    <button type="button" id="prefs-clear-cache" disabled=move || busy.get() on:click=clear>"Clear temp & cache"</button>
                                    <button type="button" id="prefs-reset-folders" on:click=move |_| {
                                        prefs.update(|p| { p.projects_dir = None; p.temp_dir = None; p.cache_dir = None; p.exports_dir = None; });
                                        status_msg.set("Folders reset to defaults. Save to apply.".into());
                                    }>"Reset folders"</button>
                                </div>
                                <Show when=move || cache.with(|c| c.files > 0)>
                                    <p class="hint mono">{move || cache.with(|c| format!("{} cached files ({}) · {} / {}", c.files, fmt_bytes(c.bytes), c.cache_dir, c.temp_dir))}</p>
                                </Show>
                            </section>
                        </Show>

                        <Show when=move || tab.get() == Tab::Gpu>
                            <section role="tabpanel" aria-labelledby="prefs-tab-gpu" class="prefs-pane">
                                <h3>"Hardware acceleration"</h3>
                                <label class="check">
                                    <input id="prefs-gpu-decode" type="checkbox"
                                        prop:checked=move || prefs.with(|p| p.gpu_decode)
                                        on:change=move |e| prefs.update(|p| p.gpu_decode = event_target_checked(&e))/>
                                    <span>"Use GPU hardware decoding for playback, scrubbing, and OCR"</span>
                                </label>
                                <p class="hint">"Tries CUDA, NVDEC, D3D11VA, VideoToolbox, or VAAPI automatically. Animated GIF, APNG, and WebP always decode on CPU."</p>
                                <label class="check">
                                    <input id="prefs-gpu-high-perf" type="checkbox"
                                        prop:checked=move || prefs.with(|p| p.prefer_high_performance_gpu)
                                        on:change=move |e| prefs.update(|p| p.prefer_high_performance_gpu = event_target_checked(&e))/>
                                    <span>"Prefer the high-performance discrete GPU (Windows)"</span>
                                </label>
                                <p class="hint">"Sets Windows Graphics settings to High performance for the app and CLI executables. Restart after changing."</p>
                                <label class="check">
                                    <input type="checkbox"
                                        prop:checked=move || ui.config.with(|c| c.gpu_required)
                                        on:change=move |e| ui.config.update(|c| c.gpu_required = event_target_checked(&e))/>
                                    <span>"Require verified GPU acceleration for OCR extraction"</span>
                                </label>
                            </section>
                        </Show>

                        <Show when=move || tab.get() == Tab::Updates>
                            <section role="tabpanel" aria-labelledby="prefs-tab-updates" class="prefs-pane">
                                <h3>"Software updates"</h3>
                                <p class="mono">{concat!("Current version: v", env!("CARGO_PKG_VERSION"))}</p>
                                <p class="hint">"Checks GitHub Releases over HTTPS only when requested. Downloads and installs always ask first."</p>
                                <div class="button-row">
                                    <button type="button" id="prefs-check-updates" disabled=move || ui.busy.get()
                                        on:click=move |_| { ui.request::<Status>("check_updates", json!({}), move |s| ui.maintenance.set(s)); }>
                                        "Check for updates"
                                    </button>
                                </div>
                                <p class="hint" role="status">{move || ui.maintenance.with(|s| s.message.clone())}</p>
                            </section>
                        </Show>

                        <Show when=move || !status_msg.with(String::is_empty)>
                            <p class="hint prefs-status" role="status">{move || status_msg.get()}</p>
                        </Show>
                        <div class="dialog-actions prefs-footer">
                            <Show when=is_dirty>
                                <button type="button" id="prefs-discard" disabled=move || busy.get() on:click=move |_| discard()>"Discard changes"</button>
                            </Show>
                            <button type="button" id="prefs-save" class="primary" disabled=move || busy.get() on:click=move |_| save()>"Save changes"</button>
                            <button type="button" id="prefs-close" on:click=move |_| close_modal()>"Close"</button>
                        </div>
                    </div>
                </div>
            </StudioDialog>
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub(crate) use dom::PreferencesModal;
