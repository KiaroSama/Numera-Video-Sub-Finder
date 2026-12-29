use crate::{
    close_modal::StudioDialog,
    maintenance::Status,
    state::Ui,
    studio_state::{CanvasTool, RulerUnit},
};
use leptos::{ev, prelude::*};
use serde_json::json;
use wasm_bindgen::JsCast;

const TITLES: [&str; 5] = ["File", "Edit", "View", "Tools", "Help"];
const IDS: [&str; 5] = ["file", "edit", "view", "tools", "help"];

#[derive(Clone, Copy)]
enum MenuAction {
    Open,
    Save(bool),
    Export,
    Undo,
    Redo,
    Preferences,
    Add(bool),
    Delete,
    Zoom(i8),
    Theme,
    FocusMode,
    SelectTool,
    RegionTool,
    Rulers,
    RulerUnitLabel,
    Unit(RulerUnit),
    SnapGuides,
    NewGuideH,
    NewGuideV,
    ClearGuides,
    Donate,
    OpenRepository,
    HandTool,
    ZoomTool,
    ToggleAudio,
    Route(&'static str),
    RunDoctor,
    Updates,
    ToolsGuide,
    Shortcuts,
    About,
}
use MenuAction::*;

const MENUS: [&[(&str, &str, MenuAction)]; 5] = [
    &[
        ("Open video", "Ctrl+O", Open),
        ("Save project", "Ctrl+S", Save(false)),
        ("Save project as", "Ctrl+Shift+S", Save(true)),
        ("Export subtitles", "", Export),
    ],
    &[
        ("Undo", "Ctrl+Z", Undo),
        ("Redo", "Ctrl+Y", Redo),
        ("Add subtitle region", "", Add(false)),
        ("Add exclusion region", "", Add(true)),
        ("Delete selected region", "Delete", Delete),
        ("Preferences…", "Ctrl+,", Preferences),
    ],
    &[
        ("Zoom to fit", "Ctrl+0", Zoom(0)),
        ("Zoom in", "Ctrl++", Zoom(1)),
        ("Zoom out", "Ctrl+-", Zoom(-1)),
        ("Toggle Dark / Light theme", "Ctrl+Shift+T", Theme),
        ("Extract", "Ctrl+1", Route("Extract")),
        ("Review", "Ctrl+3", Route("Review")),
        ("Queue", "Ctrl+2", Route("Queue")),
        ("Models", "Ctrl+4", Route("Models")),
        ("History", "Ctrl+5", Route("History")),
        ("Settings", "Ctrl+6", Route("Settings")),
        ("Focus mode", "`", FocusMode),
        ("Audio on/off", "M", ToggleAudio),
        ("Show Rulers", "Ctrl+R", Rulers),
        ("Snap to Guides", "", SnapGuides),
        ("New Horizontal Guide", "", NewGuideH),
        ("New Vertical Guide", "", NewGuideV),
        ("Ruler unit", "", RulerUnitLabel),
        ("px", "", Unit(RulerUnit::Px)),
        ("mm", "", Unit(RulerUnit::Mm)),
        ("cm", "", Unit(RulerUnit::Cm)),
        ("in", "", Unit(RulerUnit::In)),
        ("pt", "", Unit(RulerUnit::Pt)),
        ("pc", "", Unit(RulerUnit::Pc)),
        ("%", "", Unit(RulerUnit::Percent)),
        ("Clear guides", "", ClearGuides),
    ],
    &[
        ("Run diagnostics", "", RunDoctor),
        ("Open Queue", "", Route("Queue")),
        ("Manage Models", "", Route("Models")),
        ("Select Tool", "V", SelectTool),
        ("Hand Tool", "H", HandTool),
        ("Region Tool", "R", RegionTool),
        ("Zoom Tool", "Z", ZoomTool),
        ("Fit View Tool", "Ctrl+0", Zoom(0)),
    ],
    &[
        ("Tools & workflow guide", "Shift+F1", ToolsGuide),
        ("Keyboard shortcuts", "F1", Shortcuts),
        ("Check for updates", "", Updates),
        ("About Numera Video Sub Finder", "", About),
        ("GitHub Repository", "", OpenRepository),
        ("Donate", "", Donate),
    ],
];

impl MenuAction {
    fn id(self, menu: &str, index: usize) -> String {
        match self {
            Rulers => "menu-view-rulers".into(),
            SnapGuides => "menu-view-snap-guides".into(),
            ClearGuides => "menu-view-clear-guides".into(),
            Preferences => "menu-edit-preferences".into(),
            ToolsGuide => "menu-help-tools-guide".into(),
            Updates => "menu-help-check-updates".into(),
            About => "menu-help-about".into(),
            OpenRepository => "menu-help-repo".into(),
            Donate => "menu-help-donate".into(),
            _ => format!("menu-item-{menu}-{index}"),
        }
    }

    fn checked(self, ui: Ui) -> Option<bool> {
        match self {
            Rulers => Some(ui.studio.show_rulers.get()),
            SnapGuides => Some(ui.studio.snap_to_guides.get()),
            Unit(unit) => Some(ui.studio.ruler_unit.get() == unit),
            _ => None,
        }
    }

    fn disabled(self, ui: Ui) -> bool {
        ui.closing.get()
            || match self {
                Open | RunDoctor | Updates => ui.busy.get(),
                Save(_) => !ui.can_save_project(),
                Export => ui.project.with(Option::is_none),
                Undo => !ui.can_undo(),
                Redo => !ui.can_redo(),
                Add(excluded) => {
                    ui.busy.get()
                        || ui.active()
                        || ui.config.with(|c| {
                            if excluded {
                                c.exclusions.len() >= 32
                            } else {
                                c.regions.len() >= 8
                            }
                        })
                }
                Delete => {
                    ui.busy.get()
                        || ui.active()
                        || ui.route.get() != "Extract"
                        || ui.studio.roi.with(|r| {
                            r.is_none_or(|id| {
                                ui.config.with(|c| {
                                    if id.excluded {
                                        id.index >= c.exclusions.len()
                                    } else {
                                        c.regions.len() <= 1 || id.index >= c.regions.len()
                                    }
                                })
                            })
                        })
                }
                Zoom(_) => {
                    ui.source.with(Option::is_none)
                        || !matches!(ui.route.get().as_str(), "Extract" | "Review")
                }
                SelectTool | HandTool | ZoomTool => {
                    !matches!(ui.route.get().as_str(), "Extract" | "Review")
                }
                RegionTool => ui.route.get() != "Extract",
                ClearGuides => ui.studio.canvas_guides.with(Vec::is_empty),
                ToggleAudio => {
                    !matches!(ui.route.get().as_str(), "Extract" | "Review")
                        || !ui.preview_controls_available()
                }
                _ => false,
            }
    }

    fn invoke(self, ui: Ui, about: RwSignal<bool>) {
        match self {
            Open => ui.open_video(),
            Save(as_new) => ui.save(as_new),
            Export => {
                ui.route.set("Review".into());
                later(|| focus("#export-format"));
            }
            Undo => ui.undo(),
            Redo => ui.redo(),
            Preferences => ui.studio.preferences_open.set(true),
            Add(excluded) => {
                ui.route.set("Extract".into());
                ui.add_region(excluded, nvsf_core::Rect::default());
                later(|| focus(".region-select[aria-pressed=true]"));
            }
            Delete => {
                ui.remove_selected_region();
            }
            Zoom(delta) => ui.change_zoom(delta),
            Theme => ui.toggle_theme(),
            FocusMode => ui.toggle_focus_mode(),
            SelectTool => ui.studio.set_tool(CanvasTool::Select),
            RegionTool => ui.studio.toggle_region_tool(),
            Rulers => ui.studio.toggle_rulers(),
            SnapGuides => ui.set_snap_to_guides(!ui.studio.snap_to_guides.get_untracked()),
            NewGuideH => {
                ui.studio.guides.set(true);
                ui.studio.add_canvas_guide(true, 0.7);
            }
            NewGuideV => {
                ui.studio.guides.set(true);
                ui.studio.add_canvas_guide(false, 0.5);
            }
            RulerUnitLabel => ui
                .studio
                .set_ruler_unit(ui.studio.ruler_unit.get_untracked().next()),
            Unit(unit) => ui.studio.set_ruler_unit(unit),
            ClearGuides => ui.studio.clear_canvas_guides(),
            Donate => ui.studio.open_donate(),
            OpenRepository => crate::donate_modal::open_repository_in_browser(None),
            HandTool => ui.studio.toggle_hand_tool(),
            ZoomTool => ui.studio.toggle_zoom_tool(),
            ToggleAudio => ui.toggle_audio(),
            Route(route) => ui.route.set(route.into()),
            RunDoctor => {
                ui.route.set("Settings".into());
                ui.request::<crate::ipc::Doctor>("doctor", json!({}), move |d| {
                    ui.diagnostics.set(Some(d))
                });
            }
            Updates => {
                ui.route.set("Settings".into());
                ui.request::<Status>("check_updates", json!({}), move |s| ui.maintenance.set(s));
            }
            ToolsGuide => ui.studio.tools_guide_open.set(true),
            Shortcuts => ui.studio.shortcuts.set(true),
            About => about.set(true),
        }
    }
}

pub(crate) fn focus(selector: &str) {
    if let Some(node) = document()
        .query_selector(selector)
        .ok()
        .flatten()
        .and_then(|node| node.dyn_into::<web_sys::HtmlElement>().ok())
    {
        let _ = node.focus();
    }
}

fn later(action: impl FnOnce() + 'static) {
    wasm_bindgen_futures::spawn_local(async move { action() });
}

fn focus_trigger(menu: usize) {
    focus(&format!("#menu-trigger-{}", IDS[menu]));
}

fn move_item(menu: usize, key: &str) {
    let doc = document();
    let items: Vec<_> = MENUS[menu]
        .iter()
        .enumerate()
        .filter_map(|(i, (_, _, action))| {
            doc.query_selector(&format!("#{}:enabled", action.id(IDS[menu], i)))
                .ok()?
                .and_then(|item| item.dyn_into::<web_sys::HtmlElement>().ok())
        })
        .collect();
    if items.is_empty() {
        return;
    }
    let active = document().active_element();
    let current = items.iter().position(|item| {
        active
            .as_ref()
            .is_some_and(|active| item.id() == active.id())
    });
    let count = items.len();
    let next = match key {
        "Home" => 0,
        "End" => count - 1,
        "ArrowUp" => current.map_or(count - 1, |i| (i + count - 1) % count),
        _ => current.map_or(0, |i| (i + 1) % count),
    };
    let _ = items[next].focus();
}

pub(crate) fn dismiss_menu(ui: Ui) {
    if let Some(index) = ui.studio.menu_open.get_untracked() {
        ui.studio.menu_open.set(None);
        focus_trigger(index);
    }
}

#[component]
pub(crate) fn MenuBar(ui: Ui, about: RwSignal<bool>) -> impl IntoView {
    let open = ui.studio.menu_open;
    let active = RwSignal::new(0_usize);
    let maximized = RwSignal::new(true);
    wasm_bindgen_futures::spawn_local(async move {
        if let Ok(state) = crate::ipc::call::<bool>("window_is_maximized", json!({})).await
            && !maximized.is_disposed()
        {
            maximized.set(state);
        }
    });
    let on_resize = window_event_listener(ev::resize, move |_| {
        wasm_bindgen_futures::spawn_local(async move {
            if let Ok(state) = crate::ipc::call::<bool>("window_is_maximized", json!({})).await
                && !maximized.is_disposed()
            {
                maximized.set(state);
            }
        });
    });
    let pointer = window_event_listener(ev::pointerdown, move |event| {
        if !event
            .target()
            .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
            .is_some_and(|target| target.closest("#app-menubar").ok().flatten().is_some())
        {
            open.set(None);
        }
    });
    on_cleanup(move || {
        pointer.remove();
        on_resize.remove();
    });
    let open_pos = RwSignal::new((4.0_f64, 34.0_f64));
    let measure_trigger = move |index: usize| {
        if let Some(doc) = web_sys::window().and_then(|w| w.document())
            && let Ok(Some(el)) = doc.query_selector(&format!("#menu-trigger-{}", IDS[index]))
        {
            let rect = el.get_bounding_client_rect();
            let vw = web_sys::window()
                .and_then(|w| w.inner_width().ok())
                .and_then(|v| v.as_f64())
                .unwrap_or(1280.0);
            let menu_w = 248.0_f64;
            let left = rect.left().clamp(4.0, (vw - menu_w - 4.0).max(4.0));
            let top = rect.bottom() + 4.0;
            open_pos.set((left, top));
        }
    };
    let keydown = move |event: web_sys::KeyboardEvent| {
        if event.is_composing() || event.alt_key() || event.ctrl_key() || event.meta_key() {
            return;
        }
        let menu = active.get_untracked();
        let key = event.key();
        let trigger = event
            .target()
            .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
            .is_some_and(|target| target.closest(".menu-trigger").ok().flatten().is_some());
        match key.as_str() {
            "Enter" | " " if trigger => {
                measure_trigger(menu);
                open.set(Some(menu));
                later(move || move_item(menu, "Home"));
            }
            "ArrowLeft" | "ArrowRight" => {
                let next = (menu + if key == "ArrowLeft" { IDS.len() - 1 } else { 1 }) % IDS.len();
                active.set(next);
                if open.get_untracked().is_some() {
                    measure_trigger(next);
                    open.set(Some(next));
                }
                focus_trigger(next);
            }
            "ArrowDown" | "ArrowUp" | "Home" | "End" => {
                measure_trigger(menu);
                open.set(Some(menu));
                later(move || move_item(menu, &key));
            }
            "Escape" if open.get_untracked().is_some() => {
                open.set(None);
                focus_trigger(menu);
            }
            "Tab" => {
                open.set(None);
                return;
            }
            _ => return,
        }
        event.prevent_default();
        event.stop_propagation();
    };
    let toggle_maximize = move || {
        wasm_bindgen_futures::spawn_local(async move {
            if let Ok(state) = crate::ipc::call::<bool>("window_toggle_maximize", json!({})).await
                && !maximized.is_disposed()
            {
                maximized.set(state);
            }
        });
    };
    let start_drag = move |event: web_sys::MouseEvent| {
        if event.button() == 0 && event.detail() == 1 {
            wasm_bindgen_futures::spawn_local(async move {
                let _ = crate::ipc::call::<()>("window_start_dragging", json!({})).await;
            });
        }
    };
    let title_text = move || {
        let dirty = if ui.dirty.get() || ui.extract_dirty() {
            "• "
        } else {
            ""
        };
        let doc = ui.source.with(|s| s.as_ref().map(|s| s.name.clone()));
        match doc {
            Some(name) => format!("{dirty}{name} — Numera Video Sub Finder"),
            None => format!(
                "{dirty}Numera Video Sub Finder (v{})",
                env!("CARGO_PKG_VERSION")
            ),
        }
    };
    view! {
        <header id="app-titlebar" class="titlebar" dir="ltr">
            <img src="logo.svg" class="titlebar-logo" width="16" height="16" alt="" draggable="false"/>
            <div id="app-menubar" role="menubar" aria-label="Application menu" on:keydown=keydown>
                {(0..IDS.len()).map(|index| {
                    let id = IDS[index];
                    view! {
                        <button type="button" class="menu-trigger" id=format!("menu-trigger-{id}") role="menuitem" aria-haspopup="menu" data-menu=id
                            aria-expanded=move || if open.get() == Some(index) { "true" } else { "false" }
                            tabindex=move || if active.get() == index { "0" } else { "-1" }
                            on:pointerenter=move |_| if open.get_untracked().is_some() && open.get_untracked() != Some(index) { measure_trigger(index); open.set(Some(index)); focus_trigger(index); }
                            on:focus=move |_| active.set(index)
                            on:click=move |_| {
                                active.set(index);
                                if open.get_untracked() == Some(index) {
                                    open.set(None);
                                } else {
                                    measure_trigger(index);
                                    open.set(Some(index));
                                }
                            }>
                            {TITLES[index]}
                        </button>
                        <div class="app-menu" role="menu" aria-labelledby=format!("menu-trigger-{id}")
                            style=move || {
                                let (left, top) = open_pos.get();
                                format!("--menu-left: {left:.1}px; --menu-top: {top:.1}px;")
                            }
                            hidden=move || open.get() != Some(index) inert=move || open.get() != Some(index)>
                            {MENUS[index].iter().copied().enumerate().map(|(item, (label, shortcut, action))| view! {
                                <button type="button" id=action.id(id,item)
                                    role=match action { Rulers | SnapGuides => "menuitemcheckbox", Unit(_) => "menuitemradio", _ => "menuitem" }
                                    aria-checked=move || action.checked(ui).map(|checked| checked.to_string())
                                    tabindex="-1" disabled=move || action.disabled(ui)
                                    on:click=move |_| {
                                        if !action.disabled(ui) {
                                            open.set(None);
                                            focus_trigger(index);
                                            action.invoke(ui, about);
                                        }
                                    }>
                                    <span>
                                        {matches!(action, Rulers | SnapGuides | Unit(_)).then(||view! {
                                            <span aria-hidden="true">{move ||if action.checked(ui) == Some(true) { "✓ " } else { "\u{2007} " }}</span>
                                        })}
                                        {move || if matches!(action, RulerUnitLabel) {
                                        format!("Ruler unit: {}", ui.studio.ruler_unit.get().code())
                                    } else { label.to_owned() }}</span>
                                    {(!shortcut.is_empty()).then(|| view! { <kbd>{shortcut}</kbd> })}
                                </button>
                            }).collect_view()}
                        </div>
                    }
                }).collect_view()}
            </div>
            <div class="titlebar-drag" on:mousedown=start_drag on:dblclick=move |_| toggle_maximize()>
                <span class="titlebar-title" dir="auto">{title_text}</span>
            </div>
            <div class="titlebar-controls" role="group" aria-label="Window controls">
                <button type="button" id="win-minimize" class="win-ctrl" aria-label="Minimize window" title="Minimize"
                    on:click=move |_| {
                        wasm_bindgen_futures::spawn_local(async move {
                            let _ = crate::ipc::call::<()>("window_minimize", json!({})).await;
                        });
                    }>
                    <svg viewBox="0 0 12 12" aria-hidden="true"><path d="M2 6h8" stroke="currentColor" stroke-width="1.2" fill="none"/></svg>
                </button>
                <button type="button" id="win-maximize" class="win-ctrl"
                    aria-label=move || if maximized.get() { "Restore window" } else { "Maximize window" }
                    title=move || if maximized.get() { "Restore" } else { "Maximize" }
                    on:click=move |_| toggle_maximize()>
                    <Show when=move || maximized.get() fallback=|| view! {
                        <svg viewBox="0 0 12 12" aria-hidden="true"><rect x="2" y="2" width="8" height="8" stroke="currentColor" stroke-width="1.2" fill="none"/></svg>
                    }>
                        <svg viewBox="0 0 12 12" aria-hidden="true"><path d="M4 2h6v6M2 4h6v6H2Z" stroke="currentColor" stroke-width="1.2" fill="none"/></svg>
                    </Show>
                </button>
                <button type="button" id="win-close" class="win-ctrl win-close" aria-label="Close window" title="Close"
                    on:click=move |_| {
                        wasm_bindgen_futures::spawn_local(async move {
                            let _ = crate::ipc::call::<()>("window_close", json!({})).await;
                        });
                    }>
                    <svg viewBox="0 0 12 12" aria-hidden="true"><path d="M2.5 2.5l7 7M9.5 2.5l-7 7" stroke="currentColor" stroke-width="1.2" fill="none"/></svg>
                </button>
            </div>
        </header>
    }
}

#[component]
pub(crate) fn AboutModal(visible: RwSignal<bool>) -> impl IntoView {
    let gpu_renderer = move || {
        visible.get();
        web_sys::window()
            .and_then(|w| js_sys::Reflect::get(&w, &"__NVSF_GPU_RENDERER__".into()).ok())
            .and_then(|v| v.as_string())
            .filter(|s| !s.trim().is_empty())
    };
    view! {
        <StudioDialog id="about-modal" label="about-title" role="dialog" visible=visible on_cancel=move || visible.set(false)>
            <h2 id="about-title">"Numera Video Sub Finder"</h2>
            <p>{concat!("Version ", env!("CARGO_PKG_VERSION"))}</p>
            <Show when=move || gpu_renderer().is_some()>
                <p id="about-graphics" class="hint mono">{move || format!("Graphics: {}", gpu_renderer().unwrap_or_default())}</p>
            </Show>
            <p>"GPL-3.0-or-later"</p>
            <p>"An offline desktop subtitle extraction and review app built with Rust, Tauri, and Leptos."</p>
            <p>
                <a id="about-repo-link" class="donate-repo-link" href=crate::donate_modal::REPOSITORY_URL
                    target="_blank" rel="noopener noreferrer"
                    on:click=move |event: web_sys::MouseEvent| {
                        event.prevent_default();
                        crate::donate_modal::open_repository_in_browser(None);
                    }>
                    {crate::donate_modal::REPOSITORY_URL}
                </a>
            </p>
            <div class="dialog-actions"><button type="button" autofocus on:click=move |_| visible.set(false)>"Close"</button></div>
        </StudioDialog>
    }
}
