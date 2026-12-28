//! Fixed viewport-aware tooltip portal (#37).
//!
//! Renders one shared `#studio-tooltip` outside clipped overflow containers so
//! every `data-tooltip` control shows reliably on hover or keyboard focus.
//! Native `title` is temporarily stashed while `#studio-tooltip` is visible so
//! WebView2 never renders a duplicate OS tooltip on top of it.

use leptos::{ev, prelude::*};
use wasm_bindgen::JsCast;

#[derive(Clone, Debug, PartialEq)]
struct TipState {
    text: String,
    left: f64,
    top: f64,
}

fn find_tip_target(target: Option<web_sys::EventTarget>) -> Option<(web_sys::Element, String)> {
    let el = target?.dyn_into::<web_sys::Element>().ok()?;
    let host = el.closest("[data-tooltip]").ok().flatten()?;
    let text = host.get_attribute("data-tooltip")?.trim().to_owned();
    if text.is_empty() {
        return None;
    }
    Some((host, text))
}

fn stash_native_title(el: &web_sys::Element) {
    if let Some(title) = el.get_attribute("title") {
        let _ = el.set_attribute("data-nvsf-orig-title", &title);
        let _ = el.remove_attribute("title");
    }
}

fn restore_native_title(el: &web_sys::Element) {
    if let Some(title) = el.get_attribute("data-nvsf-orig-title") {
        let _ = el.set_attribute("title", &title);
        let _ = el.remove_attribute("data-nvsf-orig-title");
    }
}

fn compute_position(anchor: &web_sys::Element, text: &str) -> TipState {
    let rect = anchor.get_bounding_client_rect();
    let win = web_sys::window();
    let vw = win
        .as_ref()
        .and_then(|w| w.inner_width().ok())
        .and_then(|v| v.as_f64())
        .unwrap_or(1280.0);
    let vh = win
        .as_ref()
        .and_then(|w| w.inner_height().ok())
        .and_then(|v| v.as_f64())
        .unwrap_or(720.0);
    // Estimate pill width cleanly to keep tooltips inside the viewport on first paint.
    let est_w = ((text.chars().count() as f64) * 7.2 + 20.0).clamp(56.0, 320.0);
    let est_h = 28.0;
    let in_left_rail = anchor
        .closest("#canvas-tools, #tools-dock")
        .ok()
        .flatten()
        .is_some();
    let (raw_left, raw_top) = if in_left_rail {
        (
            rect.right() + 10.0,
            rect.top() + (rect.height() - est_h) * 0.5,
        )
    } else if rect.bottom() + 8.0 + est_h <= vh - 8.0 {
        (
            rect.left() + (rect.width() - est_w) * 0.5,
            rect.bottom() + 8.0,
        )
    } else {
        (
            rect.left() + (rect.width() - est_w) * 0.5,
            rect.top() - est_h - 8.0,
        )
    };
    let left = raw_left.clamp(8.0, (vw - est_w - 8.0).max(8.0));
    let top = raw_top.clamp(8.0, (vh - est_h - 8.0).max(8.0));
    TipState {
        text: text.to_owned(),
        left,
        top,
    }
}

#[component]
pub(crate) fn TooltipPortal() -> impl IntoView {
    let tip = RwSignal::new(None::<TipState>);
    let active_el = StoredValue::new_local(None::<web_sys::Element>);
    let show = move |el: web_sys::Element, text: String| {
        active_el.update_value(|slot| {
            if let Some(prev) = slot.take()
                && !prev.is_same_node(Some(&el))
            {
                restore_native_title(&prev);
            }
            stash_native_title(&el);
            tip.set(Some(compute_position(&el, &text)));
            *slot = Some(el);
        });
    };
    let hide = move || {
        active_el.update_value(|slot| {
            if let Some(prev) = slot.take() {
                restore_native_title(&prev);
            }
        });
        tip.set(None);
    };

    let on_over = window_event_listener(ev::pointerover, move |e| {
        if let Some((el, text)) = find_tip_target(e.target()) {
            show(el, text);
        }
    });
    let on_out = window_event_listener(ev::pointerout, move |e| {
        if let Some((from_el, _)) = find_tip_target(e.target()) {
            let stayed = find_tip_target(e.related_target())
                .is_some_and(|(next_el, _)| next_el.is_same_node(Some(&from_el)));
            if !stayed {
                hide();
            }
        }
    });
    let on_focus = window_event_listener(ev::focusin, move |e| {
        if let Some((el, text)) = find_tip_target(e.target()) {
            show(el, text);
        }
    });
    let on_blur = window_event_listener(ev::focusout, move |_| hide());
    let on_down = window_event_listener(ev::pointerdown, move |_| hide());
    let on_esc = window_event_listener(ev::keydown, move |e| {
        if e.key() == "Escape" {
            hide();
        }
    });
    let on_scroll = window_event_listener(ev::scroll, move |_| hide());
    let on_win_blur = window_event_listener(ev::blur, move |_| hide());

    on_cleanup(move || {
        hide();
        on_over.remove();
        on_out.remove();
        on_focus.remove();
        on_blur.remove();
        on_down.remove();
        on_esc.remove();
        on_scroll.remove();
        on_win_blur.remove();
    });

    view! {
        <Show when=move || tip.with(Option::is_some)>
            <div
                id="studio-tooltip"
                class="studio-tooltip"
                role="tooltip"
                style=move || {
                    tip.get()
                        .map(|t| format!("left:{:.1}px;top:{:.1}px;", t.left, t.top))
                        .unwrap_or_default()
                }
            >
                {move || tip.get().map(|t| t.text).unwrap_or_default()}
            </div>
        </Show>
    }
}
