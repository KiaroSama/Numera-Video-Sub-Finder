use crate::{menubar::focus, state::Ui, studio_state::CanvasTool};
use leptos::{ev, prelude::*};
use wasm_bindgen::JsCast;
use web_sys::{Element, KeyboardEvent, PointerEvent};

const SELECT_ICON: &str = "M4 3v15l4-4 4 7 3-2-4-7h6Z";
const REGION_ICON: &str = "M4 9V4h5m6 0h5v5m0 6v5h-5m-6 0H4v-5M9 12h6m-3-3v6";
const HAND_ICON: &str = "M8 13V6a1.5 1.5 0 0 1 3 0v6-8a1.5 1.5 0 0 1 3 0v8-6a1.5 1.5 0 0 1 3 0v6-3a1.5 1.5 0 0 1 3 0v6a6 6 0 0 1-6 6h-1a5 5 0 0 1-4-2l-5-5a1.5 1.5 0 0 1 2-2Z";
// Photoshop-style Rotate View Tool: hand silhouette with curved rotation arrow arc above fingertips.
const ROTATE_ICON: &str = "M5.5 7.2A8.5 8.5 0 0 1 18.5 7.2M18.6 4.4l.1 3-3-.4M9 15.2v-4.8a1.1 1.1 0 0 1 2.2 0v4-5a1.1 1.1 0 0 1 2.2 0v5-4.3a1.1 1.1 0 0 1 2.2 0v4.3-2.5a1.1 1.1 0 0 1 2.2 0v4.4a4.2 4.2 0 0 1-4.2 4.2h-.9a3.8 3.8 0 0 1-3-1.5l-2.6-3.1a1.1 1.1 0 0 1 1.6-1.5L9 15.2Z";
const ZOOM_ICON: &str = "M15.5 15.5 21 21M17 10.5a6.5 6.5 0 1 1-13 0 6.5 6.5 0 0 1 13 0Z";
const FIT: &str = "tool-reset-view";

#[component]
pub(crate) fn CanvasTools(ui: Ui) -> impl IntoView {
    let width = ui.studio.tools_width;
    let set_width = move |value: i32| width.set(value.clamp(48, 168));
    let active = RwSignal::new(0_usize);
    let flyout = ui.studio.rotate_flyout;
    let hold_timer = StoredValue::new_local(None::<gloo_timers::callback::Timeout>);
    let long_pressed = RwSignal::new(false);
    let cancel_hold = move || {
        hold_timer.update_value(|slot| {
            slot.take();
        });
    };
    let hand_group = NodeRef::<leptos::html::Div>::new();
    let active_ids = [
        "tool-select",
        "tool-region",
        "tool-hand",
        "zoom-tool-toggle",
        FIT,
    ];
    let move_focus = move |e: KeyboardEvent| {
        if e.default_prevented() || e.ctrl_key() || e.meta_key() || e.alt_key() || e.shift_key() {
            return;
        }
        let target_is_tool = e
            .target()
            .and_then(|target| target.dyn_into::<Element>().ok())
            .is_some_and(|target| target.closest("button").ok().flatten().is_some());
        if !target_is_tool {
            return;
        }
        let index = match e.key().as_str() {
            "ArrowUp" => (active.get_untracked() + active_ids.len() - 1) % active_ids.len(),
            "ArrowDown" => (active.get_untracked() + 1) % active_ids.len(),
            "Home" => 0,
            "End" => active_ids.len() - 1,
            "Escape" if flyout.get_untracked() => {
                flyout.set(false);
                e.prevent_default();
                return;
            }
            _ => return,
        };
        e.prevent_default();
        focus(&format!("#{}", active_ids[index]));
    };
    let drag = RwSignal::new(None::<(i32, i32, i32)>);
    let move_resize = move |e: PointerEvent| {
        if let Some((id, x, initial)) = drag.get_untracked()
            && id == e.pointer_id()
        {
            set_width(initial.saturating_add(e.client_x().saturating_sub(x)));
        }
    };
    let end_resize = move |e: PointerEvent| {
        if drag
            .get_untracked()
            .is_some_and(|(id, _, _)| id == e.pointer_id())
        {
            drag.set(None);
        }
    };
    let pointermove = window_event_listener(ev::pointermove, move_resize);
    let pointerup = window_event_listener(ev::pointerup, move |e| {
        move_resize(e.clone());
        end_resize(e);
    });
    let pointercancel = window_event_listener(ev::pointercancel, end_resize);
    let blur = window_event_listener(ev::blur, move |_| {
        drag.set(None);
        flyout.set(false);
    });
    let outside = window_event_listener(ev::pointerdown, move |e| {
        if !flyout.get_untracked() {
            return;
        }
        let inside = hand_group.get_untracked().is_some_and(|el| {
            e.target()
                .and_then(|t| t.dyn_into::<web_sys::Node>().ok())
                .is_some_and(|node| el.contains(Some(&node)))
        });
        if !inside {
            flyout.set(false);
        }
    });
    on_cleanup(move || {
        cancel_hold();
        pointermove.remove();
        pointerup.remove();
        pointercancel.remove();
        blur.remove();
        outside.remove();
    });

    let hand_is_rotate = move || ui.studio.tool.get() == CanvasTool::Rotate;

    view! {
        <div id="canvas-tools" class="canvas-tools" class:expanded={move || width.get() >= 96}
            role="toolbar" aria-orientation="vertical" aria-label="Canvas tools"
            style:width=move || format!("{}px", width.get()) on:keydown=move_focus>
            <button type="button" id="tool-select" aria-label="Select Tool (V)" title="Select Tool (V)" data-tooltip="Select Tool (V)"
                aria-pressed=move || (ui.studio.tool.get() == CanvasTool::Select).to_string()
                tabindex=move || if active.get() == 0 { "0" } else { "-1" }
                on:focus=move |_| active.set(0)
                on:click=move |_| { flyout.set(false); ui.studio.set_tool(CanvasTool::Select); }
                on:dblclick=move |_| { flyout.set(false); ui.studio.set_tool(CanvasTool::Select); }>
                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d=SELECT_ICON/></svg>
                <span class="tool-label">"Select"</span>
            </button>

            <button type="button" id="tool-region" aria-label="Region Tool (R)" title="Region Tool (R)" data-tooltip="Region Tool (R)"
                aria-pressed=move || (ui.studio.tool.get() == CanvasTool::Region).to_string()
                tabindex=move || if active.get() == 1 { "0" } else { "-1" }
                on:focus=move |_| active.set(1)
                on:click=move |_| { flyout.set(false); ui.studio.set_tool(CanvasTool::Region); }
                on:dblclick=move |_| { flyout.set(false); ui.studio.set_tool(CanvasTool::Region); }>
                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d=REGION_ICON/></svg>
                <span class="tool-label">"Region"</span>
            </button>

            <div class="tool-slot-nested" node_ref=hand_group
                attr:data-tooltip-suppress=move || flyout.get().then_some("true")
                on:contextmenu=move |e| {
                    e.prevent_default();
                    flyout.update(|v| *v = !*v);
                }>
                <button type="button" id="tool-hand"
                    aria-label=move || if hand_is_rotate() { "Rotate View Tool (Shift+R)" } else { "Hand Tool (H)" }
                    title=move || if flyout.get() { "" } else if hand_is_rotate() { "Rotate View Tool (Shift+R) · Double-click to reset 0°" } else { "Hand Tool (H) · Double-click to Fit View" }
                    data-tooltip=move || if flyout.get() { "" } else if hand_is_rotate() { "Rotate View Tool (Shift+R)" } else { "Hand Tool (H)" }
                    aria-pressed=move || matches!(ui.studio.tool.get(), CanvasTool::Hand | CanvasTool::Rotate).to_string()
                    tabindex=move || if active.get() == 2 { "0" } else { "-1" }
                    on:focus=move |_| active.set(2)
                    on:pointerdown=move |e: PointerEvent| {
                        if e.button() != 0 {
                            return;
                        }
                        long_pressed.set(false);
                        cancel_hold();
                        let t = gloo_timers::callback::Timeout::new(300, move || {
                            long_pressed.set(true);
                            flyout.set(true);
                        });
                        hold_timer.set_value(Some(t));
                    }
                    on:pointerup=move |_| cancel_hold()
                    on:pointerleave=move |_| cancel_hold()
                    on:pointercancel=move |_| cancel_hold()
                    on:click=move |_| {
                        if long_pressed.get_untracked() {
                            long_pressed.set(false);
                            return;
                        }
                        if ui.studio.tool.get_untracked() != CanvasTool::Rotate {
                            ui.studio.set_tool(CanvasTool::Hand);
                        }
                    }
                    on:dblclick=move |_| {
                        cancel_hold();
                        flyout.set(false);
                        if ui.studio.tool.get_untracked() == CanvasTool::Rotate {
                            ui.edit_extract(|c| c.rotation_deg = 0.0);
                        } else {
                            ui.studio.fit_view();
                        }
                    }>
                    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                        <path d=move || if hand_is_rotate() { ROTATE_ICON } else { HAND_ICON }/>
                    </svg>
                    <span class="tool-label">{move || if hand_is_rotate() { "Rotate" } else { "Hand" }}</span>
                </button>
                <button type="button" id="tool-hand-flyout-btn" class="tool-sub-disclosure"
                    aria-label="More Hand and Rotate View tools"
                    aria-haspopup="menu"
                    aria-expanded=move || flyout.get().to_string()
                    data-tooltip=move || if flyout.get() { "" } else { "Hold or right-click for Rotate View Tool" }
                    on:click=move |e| {
                        e.stop_propagation();
                        flyout.update(|v| *v = !*v);
                    }>
                    <svg viewBox="0 0 6 6" fill="currentColor" aria-hidden="true"><path d="M6 6H0L6 0Z"/></svg>
                </button>
                <Show when=move || flyout.get()>
                    <div id="tool-hand-flyout" class="tool-flyout" role="menu" aria-label="Hand tool group">
                        <button type="button" role="menuitemradio" id="tool-hand-item"
                            aria-checked=move || (ui.studio.tool.get() == CanvasTool::Hand).to_string()
                            on:click=move |_| {
                                flyout.set(false);
                                ui.studio.set_tool(CanvasTool::Hand);
                            }>
                            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d=HAND_ICON/></svg>
                            <span>"Hand Tool"</span>
                            <kbd>"H"</kbd>
                        </button>
                        <button type="button" role="menuitemradio" id="tool-rotate"
                            aria-checked=move || (ui.studio.tool.get() == CanvasTool::Rotate).to_string()
                            on:click=move |_| {
                                flyout.set(false);
                                ui.studio.set_tool(CanvasTool::Rotate);
                            }
                            on:dblclick=move |_| {
                                flyout.set(false);
                                ui.edit_extract(|c| c.rotation_deg = 0.0);
                            }>
                            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d=ROTATE_ICON/></svg>
                            <span>"Rotate View Tool"</span>
                            <kbd>"Shift+R"</kbd>
                        </button>
                    </div>
                </Show>
            </div>

            <button type="button" id="zoom-tool-toggle" aria-label="Zoom Tool (Z)" title="Zoom Tool (Z)" data-tooltip="Zoom Tool (Z)"
                aria-pressed=move || (ui.studio.tool.get() == CanvasTool::Zoom).to_string()
                tabindex=move || if active.get() == 3 { "0" } else { "-1" }
                on:focus=move |_| active.set(3)
                on:click=move |_| { flyout.set(false); ui.studio.set_tool(CanvasTool::Zoom); }
                on:dblclick=move |_| { flyout.set(false); ui.studio.set_tool(CanvasTool::Zoom); }>
                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d=ZOOM_ICON/></svg>
                <span class="tool-label">"Zoom"</span>
            </button>

            <span class="tool-sep" role="separator" aria-hidden="true"></span>
            <button type="button" id=FIT aria-label="Fit View Tool (Ctrl+0)" title="Fit View Tool (Ctrl+0)" data-tooltip="Fit View Tool (Ctrl+0)"
                tabindex=move || if active.get() == 4 { "0" } else { "-1" }
                on:focus=move |_| active.set(4)
                on:click=move |_| { flyout.set(false); ui.studio.fit_view(); }>
                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M9 3H3v6m12-6h6v6m0 6v6h-6m-6 0H3v-6M7 8h10v8H7Z"/></svg>
                <span class="tool-label">"Fit"</span>
            </button>
            <div id="canvas-tools-resize" class="canvas-tools-resize" role="separator" aria-orientation="vertical"
                aria-label="Resize tools panel" aria-controls="canvas-tools" aria-valuemin="48" aria-valuemax="168"
                aria-valuenow=move || width.get().to_string() tabindex="0"
                on:pointerdown=move |e: PointerEvent| {
                    if e.button() != 0 || !e.is_primary() { return; }
                    drag.set(Some((e.pointer_id(), e.client_x(), width.get_untracked())));
                    if let Some(el) = e.current_target().and_then(|t| t.dyn_into::<Element>().ok()) {
                        let _ = el.set_pointer_capture(e.pointer_id());
                    }
                }
                on:dblclick=move |_| set_width(if width.get_untracked() >= 96 { 52 } else { 132 })
                on:keydown=move |e: KeyboardEvent| {
                    let value = match e.key().as_str() {
                        "ArrowLeft" => width.get_untracked() - 4,
                        "ArrowRight" => width.get_untracked() + 4,
                        "Home" => 48,
                        "End" => 168,
                        "Enter" => if width.get_untracked() >= 96 { 52 } else { 132 },
                        _ => return,
                    };
                    e.prevent_default();
                    set_width(value);
                }></div>
        </div>
    }
}
