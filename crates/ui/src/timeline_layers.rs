#[cfg(any(target_arch = "wasm32", test))]
use nvsf_core::Rect;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlayheadDragMode {
    Undecided,
    Scrub,
    Zoom,
}

/// Pure hysteresis axis-lock so horizontal CTI scrubbing never accidentally freezes into zoom.
pub(crate) fn classify_playhead_drag(
    mode: PlayheadDragMode,
    dx_abs: i32,
    dy_abs: i32,
) -> PlayheadDragMode {
    if mode != PlayheadDragMode::Undecided {
        return mode;
    }
    if dx_abs >= 4 && f64::from(dx_abs) >= f64::from(dy_abs) * 1.25 {
        PlayheadDragMode::Scrub
    } else if dy_abs >= 14 && f64::from(dy_abs) > f64::from(dx_abs) * 1.8 {
        PlayheadDragMode::Zoom
    } else {
        PlayheadDragMode::Undecided
    }
}

/// Chooses the default timed window when creating a new region/exclusion layer in the timeline.
pub(crate) fn default_new_layer_window(
    in_ms: u64,
    out_ms: Option<u64>,
    cti_ms: u64,
    duration_ms: u64,
) -> (Option<u64>, Option<u64>) {
    if duration_ms == 0 {
        return (None, None);
    }
    let has_io = in_ms > 0 || out_ms.is_some();
    if has_io {
        let start = in_ms.min(duration_ms.saturating_sub(1));
        let end = out_ms.unwrap_or(duration_ms).min(duration_ms);
        if end > start {
            return (Some(start), Some(end));
        }
    }
    let start = cti_ms.min(duration_ms.saturating_sub(1));
    let end = start.saturating_add(10_000).min(duration_ms).max(start + 1);
    (Some(start), Some(end.min(duration_ms)))
}

#[cfg(target_arch = "wasm32")]
mod dom {
    use super::*;
    use crate::{state::Ui, undo::RegionId};
    use leptos::prelude::*;
    use nvsf_core::ExtractConfig;

    pub(crate) struct LayerItem {
        pub id: RegionId,
        pub label: String,
        pub start_ms: Option<u64>,
        pub end_ms: Option<u64>,
        pub timed: bool,
    }

    pub(crate) fn all_layers(config: &ExtractConfig) -> Vec<LayerItem> {
        let mut items = Vec::with_capacity(config.regions.len() + config.exclusions.len());
        for (i, r) in config.regions.iter().enumerate() {
            items.push(LayerItem {
                id: RegionId {
                    excluded: false,
                    index: i,
                },
                label: format!("R{}", i + 1),
                start_ms: r.start_ms,
                end_ms: r.end_ms,
                timed: r.is_timed(),
            });
        }
        for (i, r) in config.exclusions.iter().enumerate() {
            items.push(LayerItem {
                id: RegionId {
                    excluded: true,
                    index: i,
                },
                label: format!("E{}", i + 1),
                start_ms: r.start_ms,
                end_ms: r.end_ms,
                timed: r.is_timed(),
            });
        }
        items
    }

    pub(crate) fn add_new_layer(ui: Ui, excluded: bool) {
        let dur = ui.duration().unwrap_or(0);
        let (s, e) = default_new_layer_window(
            ui.studio.timeline_in.get_untracked(),
            ui.studio.timeline_out.get_untracked(),
            ui.time.get_untracked(),
            dur,
        );
        let base = if excluded {
            Rect::new_timed(0.05, 0.05, 0.25, 0.14, s, e)
        } else {
            Rect::new_timed(0.05, 0.72, 0.90, 0.22, s, e)
        };
        match base {
            Ok(rect) => {
                ui.add_region(excluded, rect);
                let kind = if excluded { "exclusion" } else { "region" };
                ui.push_notice(format!("Added {kind} layer on the timeline."));
            }
            Err(err) => ui.error.set(Some(err.to_string())),
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub(crate) use dom::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_window_uses_io_marks_or_ten_seconds_at_cti() {
        assert_eq!(default_new_layer_window(0, None, 0, 0), (None, None));
        assert_eq!(
            default_new_layer_window(5_000, Some(20_000), 1_000, 60_000),
            (Some(5_000), Some(20_000))
        );
        assert_eq!(
            default_new_layer_window(0, None, 15_000, 60_000),
            (Some(15_000), Some(25_000))
        );
        assert_eq!(
            default_new_layer_window(0, None, 58_000, 60_000),
            (Some(58_000), Some(60_000))
        );
        let rect = Rect::new_timed(0.0, 0.7, 1.0, 0.3, Some(1_000), Some(5_000)).unwrap();
        assert!(rect.is_timed());
    }

    #[test]
    fn playhead_drag_axis_lock_separates_scrub_from_zoom() {
        assert_eq!(
            classify_playhead_drag(PlayheadDragMode::Undecided, 2, 2),
            PlayheadDragMode::Undecided
        );
        assert_eq!(
            classify_playhead_drag(PlayheadDragMode::Undecided, 6, 3),
            PlayheadDragMode::Scrub
        );
        assert_eq!(
            classify_playhead_drag(PlayheadDragMode::Undecided, 4, 20),
            PlayheadDragMode::Zoom
        );
        // Once locked, opposite jitter must not flip modes.
        assert_eq!(
            classify_playhead_drag(PlayheadDragMode::Scrub, 0, 100),
            PlayheadDragMode::Scrub
        );
        assert_eq!(
            classify_playhead_drag(PlayheadDragMode::Zoom, 100, 0),
            PlayheadDragMode::Zoom
        );
    }
}

#[cfg(target_arch = "wasm32")]
pub(crate) use zoom_ui::TimelineZoomFit;

#[cfg(target_arch = "wasm32")]
mod zoom_ui {
    use crate::{state::Ui, timeline_gestures::Gestures, timeline_viewport::TimelineViewport};
    use leptos::{html, prelude::*};

    /// `#timeline-fit` button that fits on single click (delayed so double-click never resets)
    /// and accepts typed zoom factors (`2`, `2x`, `250%`, `fit`) on double-click (#40).
    #[component]
    pub(crate) fn TimelineZoomFit(
        ui: Ui,
        viewport: RwSignal<TimelineViewport>,
        gestures: Gestures,
        zoom_label: Signal<String>,
    ) -> impl IntoView {
        let editing = RwSignal::new(false);
        let draft = RwSignal::new(String::new());
        let input_ref = NodeRef::<html::Input>::new();
        let fit_timer = StoredValue::new_local(None::<gloo_timers::callback::Timeout>);
        on_cleanup(move || {
            fit_timer.update_value(|slot| {
                slot.take();
            });
        });

        let dur = move || ui.duration().unwrap_or(1).max(1);
        let fps = move || ui.source.with(|s| s.as_ref().and_then(|s| s.media.fps));
        let zoom_to_span = move |next_span: u64| {
            let anchor = ui.time.get_untracked();
            let d = dur();
            let f = fps();
            viewport.update(|vp| *vp = vp.zoom_around_anchor(anchor, next_span, d, f));
        };

        let open_edit = move || {
            fit_timer.update_value(|slot| {
                slot.take();
            });
            draft.set(format!(
                "{:.2}",
                viewport.get_untracked().zoom_factor(dur())
            ));
            editing.set(true);
            request_animation_frame(move || {
                if let Some(el) = input_ref.get_untracked() {
                    let _ = el.focus();
                    el.select();
                }
            });
        };

        let commit = move || {
            if !editing.get_untracked() {
                return;
            }
            let raw = draft.get_untracked();
            editing.set(false);
            let cleaned = raw.trim().to_ascii_lowercase();
            if cleaned.is_empty() {
                return;
            }
            if cleaned == "fit" {
                gestures.cancel();
                viewport.set(TimelineViewport::fit(dur()));
                return;
            }
            let factor = if let Some(pct) = cleaned.strip_suffix('%') {
                pct.trim().parse::<f64>().ok().map(|v| v / 100.0)
            } else {
                cleaned
                    .trim_end_matches(['x', '×'])
                    .trim()
                    .parse::<f64>()
                    .ok()
            };
            if let Some(f) = factor
                && f.is_finite()
                && f > 0.0
            {
                let d = dur();
                let min_span = TimelineViewport::min_span_ms(d, fps());
                let target_span = ((d as f64) / f).round().clamp(min_span as f64, d as f64) as u64;
                gestures.cancel();
                zoom_to_span(target_span);
            } else {
                ui.push_notice("Enter a timeline zoom like 2, 2x, 250%, or fit.");
            }
        };

        view! {
            <Show when=move || editing.get() fallback=move || view! {
                <button type="button" id="timeline-fit"
                    title="Click to fit the whole video · Double-click to type a zoom factor (e.g. 2, 2x, 250%)"
                    data-tooltip="Click to fit · Double-click to type zoom (2, 2x, 250%)"
                    on:click=move |event| {
                        if event.detail() >= 2 {
                            fit_timer.update_value(|slot| {
                                slot.take();
                            });
                            return;
                        }
                        fit_timer.update_value(|slot| {
                            let _ = slot.take();
                            let t = gloo_timers::callback::Timeout::new(220, move || {
                                gestures.cancel();
                                viewport.set(TimelineViewport::fit(dur()));
                            });
                            *slot = Some(t);
                        });
                    }
                    on:dblclick=move |event| {
                        event.prevent_default();
                        event.stop_propagation();
                        open_edit();
                    }>
                    {move || zoom_label.get()}" · Fit"
                </button>
            }>
                <input id="timeline-zoom-input" node_ref=input_ref
                    type="text" class="timeline-zoom-input mono"
                    aria-label="Custom timeline zoom factor"
                    spellcheck="false" autocomplete="off"
                    prop:value=move || draft.get()
                    on:input=move |e| draft.set(event_target_value(&e))
                    on:keydown=move |e| {
                        e.stop_propagation();
                        match e.key().as_str() {
                            "Enter" => {
                                e.prevent_default();
                                commit();
                            }
                            "Escape" => {
                                e.prevent_default();
                                editing.set(false);
                            }
                            _ => {}
                        }
                    }
                    on:blur=move |_| commit()/>
            </Show>
        }
    }
}
