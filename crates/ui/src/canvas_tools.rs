use crate::{menubar::focus, state::Ui, studio_state::CanvasTool};
use leptos::{ev, prelude::*};
use wasm_bindgen::JsCast;
use web_sys::{Element, KeyboardEvent, PointerEvent};

const TOOLS: [(&str, &str, &str, CanvasTool, &str); 4] = [
    (
        "tool-select",
        "Select",
        "Select Tool (V)",
        CanvasTool::Select,
        "M4 3v15l4-4 4 7 3-2-4-7h6Z",
    ),
    (
        "tool-region",
        "Region",
        "Region Tool (R)",
        CanvasTool::Region,
        "M4 9V4h5m6 0h5v5m0 6v5h-5m-6 0H4v-5M9 12h6m-3-3v6",
    ),
    (
        "tool-hand",
        "Hand",
        "Hand Tool (H)",
        CanvasTool::Hand,
        "M8 13V6a1.5 1.5 0 0 1 3 0v6-8a1.5 1.5 0 0 1 3 0v8-6a1.5 1.5 0 0 1 3 0v6-3a1.5 1.5 0 0 1 3 0v6a6 6 0 0 1-6 6h-1a5 5 0 0 1-4-2l-5-5a1.5 1.5 0 0 1 2-2Z",
    ),
    (
        "zoom-tool-toggle",
        "Zoom",
        "Zoom Tool (Z)",
        CanvasTool::Zoom,
        "M15.5 15.5 21 21M17 10.5a6.5 6.5 0 1 1-13 0 6.5 6.5 0 0 1 13 0Z",
    ),
];
const FIT: &str = "tool-reset-view";

#[component]
pub(crate) fn CanvasTools(ui: Ui) -> impl IntoView {
    let width = ui.studio.tools_width;
    let set_width = move |value: i32| width.set(value.clamp(48, 168));
    let active = RwSignal::new(0_usize);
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
            "ArrowUp" => (active.get_untracked() + TOOLS.len()) % (TOOLS.len() + 1),
            "ArrowDown" => (active.get_untracked() + 1) % (TOOLS.len() + 1),
            "Home" => 0,
            "End" => TOOLS.len(),
            _ => return,
        };
        e.prevent_default();
        focus(&format!("#{}", TOOLS.get(index).map_or(FIT, |tool| tool.0)));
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
    let blur = window_event_listener(ev::blur, move |_| drag.set(None));
    on_cleanup(move || {
        pointermove.remove();
        pointerup.remove();
        pointercancel.remove();
        blur.remove();
    });

    view! {
        <div id="canvas-tools" class="canvas-tools" class:expanded={move || width.get() >= 96}
            role="toolbar" aria-orientation="vertical" aria-label="Canvas tools"
            style:width=move ||format!("{}px", width.get()) on:keydown=move_focus>
            {TOOLS.into_iter().enumerate().map(|(index, (id, label, title, tool, icon))| view! {
                <button type="button" id=id aria-label=title title=title data-tooltip=title
                    aria-pressed=move ||(ui.studio.tool.get()==tool).to_string()
                    tabindex=move ||if active.get()==index {"0"} else {"-1"}
                    on:focus=move |_|active.set(index)
                    on:click=move |_|match tool {
                        CanvasTool::Select => ui.studio.set_tool(tool),
                        CanvasTool::Region => ui.studio.toggle_region_tool(),
                        CanvasTool::Hand => ui.studio.toggle_hand_tool(),
                        CanvasTool::Zoom => ui.studio.toggle_zoom_tool(),
                    }>
                    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d=icon/></svg>
                    <span class="tool-label">{label}</span>
                </button>
            }).collect_view()}
            <span class="tool-sep" role="separator" aria-hidden="true"></span>
            <button type="button" id=FIT aria-label="Fit View Tool (Ctrl+0)" title="Fit View Tool (Ctrl+0)" data-tooltip="Fit View Tool (Ctrl+0)"
                tabindex=move ||if active.get()==TOOLS.len() {"0"} else {"-1"}
                on:focus=move |_|active.set(TOOLS.len()) on:click=move |_|ui.studio.fit_view()>
                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M9 3H3v6m12-6h6v6m0 6v6h-6m-6 0H3v-6M7 8h10v8H7Z"/></svg>
                <span class="tool-label">"Fit"</span>
            </button>
            <div id="canvas-tools-resize" class="canvas-tools-resize" role="separator" aria-orientation="vertical"
                aria-label="Resize tools panel" aria-controls="canvas-tools" aria-valuemin="48" aria-valuemax="168"
                aria-valuenow=move ||width.get().to_string() tabindex="0"
                on:pointerdown=move |e: PointerEvent| {
                    if e.button() != 0 || !e.is_primary() { return; }
                    drag.set(Some((e.pointer_id(),e.client_x(),width.get_untracked())));
                    if let Some(el) = e.current_target().and_then(|t|t.dyn_into::<Element>().ok()) {
                        let _ = el.set_pointer_capture(e.pointer_id());
                    }
                }
                on:dblclick=move |_|set_width(if width.get_untracked() >= 96 {52} else {132})
                on:keydown=move |e: KeyboardEvent| {
                    let value = match e.key().as_str() {
                        "ArrowLeft" => width.get_untracked() - 4,
                        "ArrowRight" => width.get_untracked() + 4,
                        "Home" => 48,
                        "End" => 168,
                        "Enter" => if width.get_untracked() >= 96 {52} else {132},
                        _ => return,
                    };
                    e.prevent_default();
                    set_width(value);
                }></div>
        </div>
    }
}
