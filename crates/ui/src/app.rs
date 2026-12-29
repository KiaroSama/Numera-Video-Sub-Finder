use crate::{
    close_modal::CloseModal,
    extract::Extract,
    helpers,
    hotkeys::{self, ShortcutsModal},
    ipc,
    models::Models,
    review::Review,
    state::Ui,
    toolbar::Topbar,
    update_banner::UpdateBanner,
    workspace::{History, Queue, Settings},
};
use leptos::{ev, prelude::*};
use serde_json::json;
use wasm_bindgen::{JsCast, closure::Closure};
use wasm_bindgen_futures::spawn_local;

pub(crate) fn mount_trace(step: &str) {
    if let Some(window) = web_sys::window() {
        let _ = js_sys::Reflect::set(
            &window,
            &"__NVSF_STEP__".into(),
            &wasm_bindgen::JsValue::from_str(step),
        );
    }
}

pub fn mount() {
    std::panic::set_hook(Box::new(|info| {
        if let Some(window) = web_sys::window() {
            let msg = wasm_bindgen::JsValue::from_str(&info.to_string());
            let _ = js_sys::Reflect::set(&window, &"__NVSF_PANIC__".into(), &msg);
        }
    }));
    if let Some(window) = web_sys::window() {
        let on_err = Closure::<dyn FnMut(web_sys::Event)>::new(move |event: web_sys::Event| {
            if let Some(win) = web_sys::window() {
                let msg = ["message", "filename", "lineno", "error"]
                    .iter()
                    .map(|k| {
                        let v = js_sys::Reflect::get(&event, &(*k).into())
                            .map(|v| format!("{v:?}"))
                            .unwrap_or_default();
                        format!("{k}={v}")
                    })
                    .collect::<Vec<_>>()
                    .join(" ");
                let _ = js_sys::Reflect::set(
                    &win,
                    &"__NVSF_JS_ERR__".into(),
                    &wasm_bindgen::JsValue::from_str(&msg),
                );
            }
        });
        let _ = window.add_event_listener_with_callback("error", on_err.as_ref().unchecked_ref());
        on_err.forget();
        let on_rej = Closure::<dyn FnMut(web_sys::Event)>::new(move |event: web_sys::Event| {
            if let Some(win) = web_sys::window() {
                let reason = js_sys::Reflect::get(&event, &"reason".into())
                    .map(|v| format!("{v:?}"))
                    .unwrap_or_else(|_| "unknown rejection".into());
                let _ = js_sys::Reflect::set(
                    &win,
                    &"__NVSF_JS_ERR__".into(),
                    &wasm_bindgen::JsValue::from_str(&reason),
                );
            }
        });
        let _ = window.add_event_listener_with_callback(
            "unhandledrejection",
            on_rej.as_ref().unchecked_ref(),
        );
        on_rej.forget();
    }
    #[cfg(feature = "e2e")]
    if let Some(window) = web_sys::window() {
        let _ = js_sys::Reflect::set(
            &window,
            &"__NVSF_E2E__".into(),
            &wasm_bindgen::JsValue::TRUE,
        );
    }
    let storage = web_sys::window().and_then(|w| w.local_storage().ok().flatten());
    let read = |k: &str| storage.as_ref().and_then(|s| s.get_item(k).ok().flatten());
    let os_prefers_dark = web_sys::window()
        .and_then(|w| w.match_media("(prefers-color-scheme: dark)").ok().flatten())
        .is_some_and(|m| m.matches());
    let theme = helpers::resolve_theme(read("nvsf-theme").as_deref(), os_prefers_dark).to_string();
    let surface = read("nvsf-surface")
        .filter(|v| {
            matches!(
                v.as_str(),
                "obsidian"
                    | "midnight"
                    | "black"
                    | "dark"
                    | "slate"
                    | "medium-gray"
                    | "silver"
                    | "light"
            )
        })
        .map(|v| nvsf_core::maintenance::normalize_surface(&v).to_owned())
        .unwrap_or_else(|| if theme == "light" { "light" } else { "dark" }.into());
    let palette = read("nvsf-palette")
        .filter(|v| {
            matches!(
                v.as_str(),
                "graphite"
                    | "nord"
                    | "tokyo-night"
                    | "catppuccin"
                    | "dracula"
                    | "rose-pine"
                    | "warm"
                    | "high-contrast"
                    | "custom"
            )
        })
        .unwrap_or_else(|| "graphite".into());
    let accent = read("nvsf-accent")
        .filter(|v| {
            matches!(
                v.as_str(),
                "crimson"
                    | "cobalt"
                    | "blue"
                    | "emerald"
                    | "amber"
                    | "violet"
                    | "cyan"
                    | "coral"
                    | "gold"
                    | "custom"
            )
        })
        .map(|v| nvsf_core::maintenance::normalize_accent(&v).to_owned())
        .unwrap_or_else(|| "crimson".into());
    let font_size: u16 = read("nvsf-font-size")
        .and_then(|v| v.parse::<u16>().ok())
        .map(|v| v.clamp(12, 18))
        .unwrap_or(14);
    if let Some(root) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.document_element())
    {
        let _ = root.set_attribute("data-theme", &theme);
        let _ = root.set_attribute("data-surface", &surface);
        let _ = root.set_attribute("data-palette", &palette);
        let _ = root.set_attribute("data-accent", &accent);
        if let Ok(html) = root.dyn_into::<web_sys::HtmlElement>() {
            let _ = html
                .style()
                .set_property("--ui-font-size", &format!("{font_size}px"));
            if let Some(color) = web_sys::window()
                .and_then(|w| w.local_storage().ok().flatten())
                .and_then(|s| s.get_item("nvsf-guide-color").ok().flatten())
                .filter(|c| nvsf_core::maintenance::is_valid_hex_color(c))
            {
                let _ = html.style().set_property("--guide-color", &color);
            }
        }
    }
    mount_trace("before-mount");
    leptos::mount::mount_to_body(move || view! {<App initial_theme=theme.clone()/>});
    mount_trace("after-mount");
}

fn listen_native(ui: Ui, drop_ready: RwSignal<bool>, initial_theme: String) {
    let dropped = |ui: Ui| {
        Closure::<dyn FnMut(wasm_bindgen::JsValue)>::new(move |event| {
            ui.dragging.set(false);
            if let Some(token) = js_sys::Reflect::get(&event, &"payload".into())
                .ok()
                .and_then(|value| value.as_string())
            {
                ui.accept_drop(token);
            }
        })
    };
    let callbacks = [
        (
            "nvsf://close-requested",
            Closure::<dyn FnMut(wasm_bindgen::JsValue)>::new(move |_| {
                ui.studio.shortcuts.set(false);
                ui.studio.close_open.set(true);
            }),
        ),
        (
            "nvsf://drag-state",
            Closure::<dyn FnMut(wasm_bindgen::JsValue)>::new(move |event| {
                let active = js_sys::Reflect::get(&event, &"payload".into())
                    .ok()
                    .and_then(|value| value.as_bool())
                    .unwrap_or(false);
                ui.dragging.set(active);
            }),
        ),
        ("nvsf://files-dropped", dropped(ui)),
        ("nvsf://drop-paths", dropped(ui)),
    ];
    let listeners = callbacks
        .iter()
        .map(|(event, callback)| {
            (
                *event,
                callback
                    .as_ref()
                    .unchecked_ref::<js_sys::Function>()
                    .clone(),
            )
        })
        .collect::<Vec<_>>();
    let callbacks = StoredValue::new_local(callbacks);
    let unlisteners = StoredValue::new_local(Vec::<js_sys::Function>::new());
    spawn_local(async move {
        if let Some(renderer) = probe_webgl_renderer() {
            if let Some(window) = web_sys::window() {
                let _ = js_sys::Reflect::set(
                    &window,
                    &"__NVSF_GPU_RENDERER__".into(),
                    &wasm_bindgen::JsValue::from_str(&renderer),
                );
            }
            let _ = ipc::call::<serde_json::Value>(
                "log_graphics_renderer",
                json!({ "renderer": renderer }),
            )
            .await;
        }
    });
    spawn_local(async move {
        let mut ready = true;
        for (event, callback) in listeners {
            match ipc::listen_event(event, &callback).await {
                Ok(Some(unlisten)) if !drop_ready.is_disposed() => {
                    unlisteners.update_value(|items| items.push(unlisten));
                    if event == "nvsf://close-requested"
                        && let Some(window) = web_sys::window()
                    {
                        let _ = js_sys::Reflect::set(
                            &window,
                            &"__NVSF_CLOSE_READY__".into(),
                            &wasm_bindgen::JsValue::TRUE,
                        );
                    }
                }
                Ok(Some(unlisten)) => {
                    let _ = unlisten.call0(&wasm_bindgen::JsValue::NULL);
                    return;
                }
                Ok(None) => {
                    if event != "nvsf://close-requested" {
                        ready = false;
                    }
                }
                Err(error) if !drop_ready.is_disposed() => {
                    if event != "nvsf://close-requested" {
                        ready = false;
                        ui.error.set(Some(format!(
                            "Native file-drop subscription failed: {error}"
                        )));
                    }
                }
                Err(_) => return,
            }
        }
        if drop_ready.is_disposed() {
            return;
        }
        ui.busy.set(true);
        let startup_project = ipc::take_startup_project().await;
        if drop_ready.is_disposed() {
            return;
        }
        ui.busy.set(false);
        match startup_project {
            Ok(Some(project)) => ui.load(project),
            Ok(None) => {}
            Err(error) => ui.error.set(Some(error)),
        }
        if let Err(error) = ipc::call::<()>("ui_ready", json!({"theme":initial_theme})).await {
            ui.error.set(Some(error));
        }
        drop_ready.set(ready);
        match ipc::call::<ipc::Doctor>("doctor", json!({})).await {
            Ok(report) => {
                if report
                    .dependencies
                    .iter()
                    .any(|row| row.state != "verified")
                {
                    ui.push_notice(
                        "A native dependency needs attention. Run resource checks in Settings.",
                    );
                }
                ui.diagnostics.set(Some(report));
            }
            Err(error) => ui.error.set(Some(error)),
        }
        match ipc::call::<Vec<ipc::QueueEntry>>("queue_list", json!({})).await {
            Ok(entries) => ui.queue.set(entries),
            Err(error) => ui.error.set(Some(error)),
        }
        if let Ok(val) = ipc::call::<serde_json::Value>("get_preferences", json!({})).await
            && let Some(p) = val.get("preferences")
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
            if let Some(surface) = p["surface"].as_str()
                && (has_saved_surface || (!has_saved_theme && surface != "dark"))
            {
                ui.set_surface(surface);
            }
            if let Some(palette) = p["palette"].as_str() {
                ui.set_palette(palette);
            }
            if let Some(accent) = p["accent"].as_str() {
                ui.set_accent(accent);
            }
            if let Some(font_size) = p["font_size"].as_u64() {
                ui.set_font_size(font_size as u16);
            }
            if let Some(snap) = p["snap_to_guides"].as_bool() {
                ui.set_snap_to_guides(snap);
            }
            if let Some(follow) = p["timeline_follow_cti"].as_bool() {
                ui.set_timeline_follow_cti(follow);
            }
            if let Some(color) = p["guide_color"].as_str() {
                ui.set_guide_color(color);
            }
        }
    });
    on_cleanup(move || {
        if let Some(window) = web_sys::window() {
            let _ = js_sys::Reflect::delete_property(&window, &"__NVSF_CLOSE_READY__".into());
        }
        unlisteners.with_value(|list| {
            for unlisten in list {
                let _ = unlisten.call0(&wasm_bindgen::JsValue::NULL);
            }
        });
        callbacks.with_value(|_| {});
    });
}

#[component]
fn App(initial_theme: String) -> impl IntoView {
    let ui = Ui::new(initial_theme.clone());
    ui.studio.surface.set(if initial_theme == "light" {
        "light".into()
    } else {
        "dark".into()
    });
    if let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
        if let Ok(Some(v)) = storage.get_item("nvsf-surface") {
            ui.set_surface(&v);
        }
        if let Ok(Some(v)) = storage.get_item("nvsf-palette") {
            ui.set_palette(&v);
        }
        if let Ok(Some(v)) = storage.get_item("nvsf-accent") {
            ui.set_accent(&v);
        }
        if let Ok(Some(v)) = storage.get_item("nvsf-font-size")
            && let Ok(px) = v.parse::<u16>()
        {
            ui.set_font_size(px);
        }
        if let Ok(Some(v)) = storage.get_item("nvsf-snap-guides") {
            ui.set_snap_to_guides(v != "false");
        }
        if let Ok(Some(v)) = storage.get_item("nvsf-follow-cti") {
            ui.set_timeline_follow_cti(v != "false");
        }
        if let Ok(Some(v)) = storage.get_item("nvsf-guide-color") {
            ui.set_guide_color(&v);
        }
    }
    let drop_ready = RwSignal::new(false);
    crate::maintenance::watch(ui);
    crate::player::watch_playback(ui);
    hotkeys::register(ui);
    if let Some(window) = web_sys::window() {
        let snapshot = Closure::<dyn FnMut(bool) -> wasm_bindgen::JsValue>::new(move |closing| {
            let state = ui.close_snapshot(closing);
            serde::Serialize::serialize(&state, &serde_wasm_bindgen::Serializer::json_compatible())
                .unwrap_or(wasm_bindgen::JsValue::NULL)
        });
        if js_sys::Reflect::set(&window, &"__NVSF_REVIEW_STATE__".into(), snapshot.as_ref())
            .is_err()
        {
            ui.error.set(Some(
                "Review close protection could not initialize; closing will be refused".into(),
            ));
        }
        let snapshot = StoredValue::new_local(snapshot);
        on_cleanup(move || {
            if let Some(window) = web_sys::window() {
                let _ = js_sys::Reflect::delete_property(&window, &"__NVSF_REVIEW_STATE__".into());
            }
            snapshot.with_value(|_| {});
        });
    }
    Effect::new(move |_| {
        if !ui.closing.get()
            && let Some(project) = ui.pending_project.get_untracked()
        {
            ui.pending_project.set(None);
            ui.load(project);
        }
    });
    let main = NodeRef::<leptos::html::Main>::new();
    let icons = [
        "M4 5h16v14H4z M10 9l6 3-6 3z",
        "M5 6h14 M5 12h14 M5 18h9",
        "M4 5h16v14H4z M8 9h8 M8 13h5",
        "M12 3l9 5-9 5-9-5z M3 12l9 5 9-5 M3 16l9 5 9-5",
        "M3 12a9 9 0 1 0 3-7 M3 3v5h5 M12 7v5l3 2",
        "M4 7h16 M4 17h16 M8 4v6 M16 14v6",
    ];
    Effect::new(move |prev: Option<(bool, bool)>| {
        let review_dirty = ui.dirty.get() || ui.draft_dirty.get();
        let dirty = ui.has_unsaved_close_state();
        let next = (dirty, review_dirty);
        if prev == Some(next) {
            return next;
        }
        wasm_bindgen_futures::spawn_local(async move {
            if let Err(e) = ipc::call::<()>(
                "set_unsaved",
                json!({"dirty": dirty, "reviewDirty": review_dirty}),
            )
            .await
            {
                ui.error.set(Some(e));
            }
        });
        next
    });
    Effect::new(move |_| {
        let route = ui.route.get();
        if route != "Extract" && ui.studio.focus_mode.get_untracked() {
            ui.toggle_focus_mode();
        }
        if let Some(window) = web_sys::window() {
            let _ = window.location().set_hash(&route.to_lowercase());
        }
        if let Some(main) = main.get() {
            let _ = main.focus();
        }
    });
    if let Some(window) = web_sys::window() {
        if let Ok(hash) = window.location().hash()
            && let Some(route) = helpers::route_value(&hash)
        {
            ui.route.set(route.into());
        }
        let route_listener = Closure::<dyn FnMut(web_sys::Event)>::new(move |_| {
            if let Some(window) = web_sys::window()
                && let Ok(hash) = window.location().hash()
                && let Some(route) = helpers::route_value(&hash)
            {
                ui.route.set(route.into());
            }
        });
        let _ = window.add_event_listener_with_callback(
            "hashchange",
            route_listener.as_ref().unchecked_ref(),
        );
        let route_listener = StoredValue::new_local(route_listener);
        on_cleanup(move || {
            if let Some(window) = web_sys::window() {
                route_listener.with_value(|listener| {
                    let _ = window.remove_event_listener_with_callback(
                        "hashchange",
                        listener.as_ref().unchecked_ref(),
                    );
                });
            }
        });
    }
    listen_native(ui, drop_ready, initial_theme);
    on_cleanup(move || {
        let url = ui.preview_url.get_untracked();
        if !url.is_empty() {
            let _ = web_sys::Url::revoke_object_url(&url);
        }
    });
    #[cfg(feature = "e2e")]
    let fixture_controls = view! { <crate::e2e::FixtureControls ui/> }.into_any();
    #[cfg(not(feature = "e2e"))]
    let fixture_controls = ().into_any();
    let about = RwSignal::new(false);
    Effect::new(move |_| {
        let focus = ui.studio.focus_mode.get();
        if let Some(root) = document().document_element() {
            let _ = if focus {
                root.set_attribute("data-focus-mode", "true")
            } else {
                root.remove_attribute("data-focus-mode")
            };
        }
    });
    Effect::new(move |previous: Option<Option<String>>| {
        let token = ui
            .source
            .with(|source| source.as_ref().map(|source| source.token.clone()));
        if token.is_some() && previous.as_ref() != Some(&token) {
            ui.capture_extract_baseline();
        }
        token
    });
    Effect::new(move |_| {
        let pending = ui.busy.get() || ui.preview_busy.get() || ui.studio.initial.get();
        if !pending && ui.studio.loading_video.get_untracked() {
            ui.studio.loading_video.set(false);
        }
    });
    view! {
        <a class="skip-link" href="#main-content">"Skip to workspace"</a>
        <div class="app-shell shell" class:focus-mode=move ||ui.studio.focus_mode.get()
            data-native-drop-ready=move ||drop_ready.get().to_string()>
            <crate::menubar::MenuBar ui about/>
            <aside class="sidebar" id="workspace-sidebar">
                <a class="brand" href="#extract" on:click=move |_|ui.route.set("Extract".into()) aria-label="Numera Video Sub Finder home">
                    <img src="logo.svg" width="32" height="32" alt=""/>
                    <span><strong>"Numera"</strong><small>"Video Sub Finder"</small></span>
                </a>
                <nav aria-label="Workspace navigation">{helpers::ROUTES.into_iter().zip(icons).map(|(route,path)|view!{
                    <button class="nav-item" title=route class:active=move ||ui.route.get()==route aria-current=move ||if ui.route.get()==route{Some("page")}else{None}
                        on:click=move |_|ui.route.set(route.into())>
                        <svg viewBox="0 0 24 24" aria-hidden="true"><path d=path/></svg><span>{route}</span>
                    </button>
                }).collect_view()}</nav>
                <div class="sidebar-footer"><span class="version mono">{concat!("v",env!("CARGO_PKG_VERSION"))}</span></div>
            </aside>
            <div class="workspace">
                <Topbar ui/>
                <UpdateBanner ui/>
                <main id="main-content" tabindex="-1" node_ref=main class:extract-workspace=move ||ui.route.get()=="Extract">
                    {fixture_controls}
                    <Show when=move ||ui.error.with(Option::is_some)><div class="message error" role="alert"><strong>"Action could not complete"</strong><p>{move ||ui.error.get().unwrap_or_default()}</p><button on:click=move |_|ui.error.set(None)>"Dismiss error"</button></div></Show>
                    <div class="extract-route" hidden=move ||ui.route.get()!="Extract">{view! { <Extract ui/> }.into_any()}</div>
                    <div hidden=move ||ui.route.get()!="Queue">{view! { <Queue ui/> }.into_any()}</div>
                    <div hidden=move ||ui.route.get()!="Review">{view! { <Review ui/> }.into_any()}</div>
                    <div hidden=move ||ui.route.get()!="Models">{view! { <Models ui/> }.into_any()}</div>
                    <div hidden=move ||ui.route.get()!="History">{view! { <History ui/> }.into_any()}</div>
                    <div hidden=move ||ui.route.get()!="Settings">{view! { <Settings ui/> }.into_any()}</div>
                </main>
                <footer class="statusbar" role="status">{move ||if ui.busy.get(){"Native operation in progress"}else if ui.active(){"Extraction active"}else{"No active extraction"}}</footer>
            </div>
            <Notices ui about/>
        </div>
        <crate::menubar::AboutModal visible=about/>
        <ShortcutsModal ui/>
        <crate::preferences_modal::PreferencesModal ui/>
        <crate::tools_guide_modal::ToolsGuideModal ui/>
        <crate::donate_modal::DonateModal ui/>
        <CloseModal ui/>
        <crate::tooltip::TooltipPortal/>
        <Show when=move || ui.dragging.get()>
            <div class="drop-overlay" role="status" aria-live="polite">
                <div class="drop-card">
                    <strong>"Drop video files or a folder"</strong>
                    <span>"Single video opens in Extract · multiple videos or folders add to Queue"</span>
                </div>
            </div>
        </Show>
    }
}

#[component]
fn Notices(ui: Ui, about: RwSignal<bool>) -> impl IntoView {
    let hovered = RwSignal::new(false);
    let focused = RwSignal::new(false);
    let showing = move || {
        ui.toast_visible.get()
            && !about.get()
            && !ui.studio.shortcuts.get()
            && !ui.studio.preferences_open.get()
            && !ui.studio.tools_guide_open.get()
            && !ui.studio.close_open.get()
    };

    Effect::new(move |_| {
        let message = ui.notice.get();
        // Other workspaces still use the original notice signal.
        if !ui
            .notifications
            .with_untracked(|items| items.first().is_some_and(|item| item.message == message))
        {
            ui.record_notice(&message);
        }
    });
    Effect::new(move |_| {
        if !showing() {
            hovered.set(false);
            focused.set(false);
        }
    });
    Effect::new(
        move |previous: Option<Option<gloo_timers::callback::Timeout>>| {
            drop(previous);
            let _ = ui
                .notifications
                .with(|items| items.first().map(|item| item.id));
            let paused = hovered.get() || focused.get();
            (showing() && !paused).then(|| {
                gloo_timers::callback::Timeout::new(5_000, move || {
                    ui.toast_visible.set(false);
                })
            })
        },
    );
    Effect::new(move |_| {
        if ui.notifications_open.get() {
            wasm_bindgen_futures::spawn_local(async move {
                if ui.notifications_open.get_untracked() {
                    crate::menubar::focus("#notifications-panel");
                }
            });
        }
    });
    let outside = window_event_listener(ev::pointerdown, move |event| {
        if ui.notifications_open.get_untracked()
            && !event
                .target()
                .and_then(|node| node.dyn_into::<web_sys::Element>().ok())
                .is_some_and(|node| {
                    node.closest("#header-notifications, #notifications-panel")
                        .ok()
                        .flatten()
                        .is_some()
                })
        {
            ui.close_notifications(false);
        }
    });
    on_cleanup(move || outside.remove());

    view! {
        <section id="notifications-panel" class="notifications-panel" aria-labelledby="notifications-title"
            tabindex="-1" hidden=move || !ui.notifications_open.get() inert=move || !ui.notifications_open.get()>
            <div class="panel-heading">
                <h2 id="notifications-title">"Notifications"</h2>
                <button type="button" class="ghost" on:click=move |_|ui.close_notifications(true)>"Close"</button>
            </div>
            <div class="button-row">
                <button type="button" disabled=move ||!ui.notifications.with(|items|items.iter().any(|item|!item.read))
                    on:click=move |_|{
                        crate::menubar::focus("#notifications-panel");
                        ui.notifications.update(|items|for item in items { item.read = true; });
                    }>"Mark all read"</button>
                <button type="button" disabled=move ||ui.notifications.with(Vec::is_empty)
                    on:click=move |_|ui.clear_notifications()>"Clear all"</button>
            </div>
            <Show when=move ||ui.notifications.with(Vec::is_empty)>
                <p class="hint">"No notifications yet."</p>
            </Show>
            <ul class="notifications-list">
                <For each=move ||ui.notifications.get() key=|item|(item.id, item.read) children=move |item| view! {
                    <li><p>{item.message}</p><small>{item.time}{if item.read { "" } else { " · Unread" }}</small></li>
                }/>
            </ul>
        </section>
        <div class="toast-stack" aria-label="Latest notification">
            <div class="toast-item" class:notice=showing hidden=move ||!showing() inert=move ||!showing()
                on:mouseenter=move |_|hovered.set(true) on:mouseleave=move |_|hovered.set(false)
                on:focusin=move |_|focused.set(true) on:focusout=move |_|focused.set(false)>
                <span role="status">{move ||if showing() { ui.notice.get() } else { String::new() }}</span>
                <button type="button" on:click=move |_|{
                    if focused.get_untracked() && !ui.studio.focus_mode.get_untracked() {
                        crate::menubar::focus("#header-notifications");
                    } else if focused.get_untracked() {
                        crate::menubar::focus("#main-content");
                    }
                    hovered.set(false);
                    focused.set(false);
                    ui.toast_visible.set(false);
                }>"Dismiss"</button>
            </div>
        </div>
    }
}

impl Ui {
    pub(crate) fn set_guide_color(self, color: &str) {
        if !nvsf_core::maintenance::is_valid_hex_color(color) {
            return;
        }
        let hex = color.to_ascii_lowercase();
        self.studio.guide_color.set(hex.clone());
        if let Some(html) = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.document_element())
            .and_then(|el| el.dyn_into::<web_sys::HtmlElement>().ok())
        {
            let _ = html.style().set_property("--guide-color", &hex);
        }
        if let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
            let _ = storage.set_item("nvsf-guide-color", &hex);
        }
    }
}

fn probe_webgl_renderer() -> Option<String> {
    let doc = web_sys::window()?.document()?;
    let canvas: web_sys::HtmlCanvasElement = doc.create_element("canvas").ok()?.dyn_into().ok()?;
    let gl: web_sys::WebGlRenderingContext = canvas.get_context("webgl").ok()??.dyn_into().ok()?;
    let ext = gl.get_extension("WEBGL_debug_renderer_info").ok()??;
    let param = js_sys::Reflect::get(&ext, &"UNMASKED_RENDERER_WEBGL".into())
        .ok()?
        .as_f64()? as u32;
    let val = gl.get_parameter(param).ok()?.as_string()?;
    let trimmed = val.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}
