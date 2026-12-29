use crate::{
    helpers,
    player_media::ScrubPreview,
    state::Ui,
    timeline_edit::{self, DragKind},
    timeline_gestures::{Gestures, PlayheadDragMode, editable, seekable},
    timeline_layers,
    timeline_viewport::TimelineViewport,
};
use leptos::{html, prelude::*};
use nvsf_core::{MAX_TIMELINE_SEGMENTS, TimelineSegment};
use wasm_bindgen::JsCast;

fn selected_segment(ui: Ui, selected: RwSignal<Option<usize>>) -> Option<TimelineSegment> {
    ui.config
        .with(|config| config.timeline.get(selected.get()?).cloned())
}

fn publish(
    ui: Ui,
    selected: RwSignal<Option<usize>>,
    index: Option<usize>,
    segment: TimelineSegment,
) {
    if !editable(ui) {
        return;
    }
    match ui.config.with_untracked(|config| {
        timeline_edit::replace(config, index, segment, ui.duration().unwrap_or(0))
    }) {
        Ok((timeline, index)) => {
            ui.edit_extract(|config| timeline_edit::apply(config, timeline));
            selected.set(Some(index));
            ui.error.set(None);
        }
        Err(error) => ui.error.set(Some(error)),
    }
}

fn edit_selected(
    ui: Ui,
    selected: RwSignal<Option<usize>>,
    change: impl FnOnce(&mut TimelineSegment),
) {
    let Some(index) = selected.get_untracked() else {
        return;
    };
    let Some(mut segment) = untrack(|| selected_segment(ui, selected)) else {
        return;
    };
    change(&mut segment);
    publish(ui, selected, Some(index), segment);
}

#[component]
pub(crate) fn TimelineEditor(ui: Ui) -> impl IntoView {
    let selected = RwSignal::new(None::<usize>);
    let razor = RwSignal::new(false);
    let razor_hover_pct = RwSignal::new(None::<f64>);
    let snap = RwSignal::new(true);
    let viewport = RwSignal::new(TimelineViewport::fit(ui.duration().unwrap_or(1)));
    let scroller = NodeRef::<html::Div>::new();
    let bounds = NodeRef::<html::Div>::new();
    let hover = ScrubPreview::new(ui);

    let fps = move || ui.source.with(|s| s.as_ref().and_then(|s| s.media.fps));
    let dur = move || ui.duration().unwrap_or(1).max(1);

    let zoom_to_span = move |next_span: u64| {
        let anchor = ui.time.get_untracked();
        let d = dur();
        let f = fps();
        viewport.update(|vp| *vp = vp.zoom_around_anchor(anchor, next_span, d, f));
    };
    let zoom_by_factor = move |factor: f64| {
        let cur = viewport.get_untracked().span_ms as f64;
        zoom_to_span((cur * factor).round().max(1.0) as u64);
    };

    let move_hover = move |event: web_sys::PointerEvent| {
        if event.pointer_type() == "touch" || event.buttons() != 0 {
            hover.leave();
        } else if let Some((bounds_el, scroller_el)) =
            bounds.get_untracked().zip(scroller.get_untracked())
        {
            let x = f64::from(event.client_x());
            let ruler = bounds_el.get_bounding_client_rect();
            let visible = scroller_el.get_bounding_client_rect();
            if ruler.width() > 0.0 && visible.width() > 0.0 {
                let frac = ((x - ruler.left()) / ruler.width()).clamp(0.0, 1.0);
                let time = viewport.get_untracked().pct_to_time(frac, dur());
                let full_frac = time as f64 / dur() as f64;
                hover.move_at_fraction(ui, full_frac);
                hover.position_at((x - visible.left()) / visible.width());
            }
        }
    };

    let gestures = Gestures::new(ui, bounds, scroller, viewport, selected, razor, snap);
    let update_razor_hover = move |client_x: i32| {
        if !razor.get_untracked() {
            razor_hover_pct.set(None);
            return;
        }
        if let Some(at_ms) = gestures.razor_snap_time(client_x) {
            razor_hover_pct.set(Some(viewport.get_untracked().time_to_pct(at_ms)));
        } else {
            razor_hover_pct.set(None);
        }
    };

    Effect::new(move |_| {
        ui.studio.source_generation.get();
        let d = ui.duration().unwrap_or(1).max(1);
        selected.set(None);
        razor.set(false);
        viewport.set(TimelineViewport::fit(d));
    });

    let disabled = move || !editable(ui);
    let selected_disabled = move || disabled() || selected_segment(ui, selected).is_none();

    let change_time = move |event: web_sys::Event, end: bool| {
        gestures.cancel();
        let raw = event_target_value(&event);
        match nvsf_core::time::parse_flexible_timecode(&raw) {
            Ok(value) => edit_selected(ui, selected, |segment| {
                if end {
                    segment.end_ms = value;
                } else {
                    segment.start_ms = value;
                }
            }),
            Err(err) => ui.error.set(Some(err.to_string())),
        }
        if let Some(input) = event
            .target()
            .and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok())
        {
            let accepted = untrack(|| selected_segment(ui, selected)).map(|segment| {
                if end {
                    segment.end_ms
                } else {
                    segment.start_ms
                }
            });
            input.set_value(&accepted.map(helpers::time_label).unwrap_or_default());
        }
    };

    let add_range = move || {
        gestures.cancel();
        publish(
            ui,
            selected,
            None,
            TimelineSegment {
                start_ms: ui.studio.timeline_in.get_untracked(),
                end_ms: ui
                    .studio
                    .timeline_out
                    .get_untracked()
                    .unwrap_or(dur())
                    .min(dur()),
                enabled: true,
                invert: false,
            },
        );
    };
    let remove = move || {
        if !editable(ui) {
            return;
        }
        gestures.cancel();
        if let Some(index) = selected.get_untracked()
            && ui
                .config
                .with_untracked(|config| index < config.timeline.len())
        {
            ui.edit_extract(|config| {
                config.timeline.remove(index);
            });
            selected.set(None);
            ui.error.set(None);
        }
    };
    let split = move || {
        if let Some(index) = selected.get_untracked() {
            gestures.split(index, ui.time.get_untracked());
        }
    };

    let on_wheel = move |event: web_sys::WheelEvent| {
        if event.ctrl_key() || event.alt_key() || event.meta_key() {
            event.prevent_default();
            let factor = if event.delta_y() < 0.0 { 0.72 } else { 1.38 };
            zoom_by_factor(factor);
        } else if event.delta_x().abs() > 0.0 || event.shift_key() {
            let vp = viewport.get_untracked();
            if !vp.is_fit(dur()) {
                event.prevent_default();
                let raw = if event.delta_x().abs() > 0.0 {
                    event.delta_x()
                } else {
                    event.delta_y()
                };
                let delta_ms = (raw * vp.span_ms as f64 / 600.0).round() as i64;
                viewport.update(|cur| *cur = cur.pan_by_ms(delta_ms, dur(), fps()));
            }
        }
    };

    let keyboard = move |event: web_sys::KeyboardEvent| {
        let editing = event
            .target()
            .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
            .is_some_and(|target| {
                target
                    .closest("input, textarea, select, [contenteditable=true]")
                    .ok()
                    .flatten()
                    .is_some()
            });
        if editing
            || event.is_composing()
            || event.ctrl_key()
            || event.meta_key()
            || event.alt_key()
        {
            return;
        }
        let code = event.code();
        let key = event.key();
        let code = if code.is_empty() {
            key.as_str()
        } else {
            code.as_str()
        };
        match code {
            "KeyV" | "v" | "V" => {
                gestures.cancel();
                razor.set(false);
            }
            "KeyC" | "c" | "C" => {
                gestures.cancel();
                razor.set(true);
            }
            "Equal" | "NumpadAdd" | "+" | "=" => {
                gestures.cancel();
                zoom_by_factor(0.5);
            }
            "Minus" | "NumpadSubtract" | "-" => {
                gestures.cancel();
                zoom_by_factor(2.0);
            }
            "Delete" | "Backspace" => remove(),
            "Escape" => {
                gestures.cancel();
                razor.set(false);
            }
            _ => return,
        }
        event.prevent_default();
        event.stop_propagation();
    };

    let ruler_keyboard = move |event: web_sys::KeyboardEvent| {
        if event.is_composing() || event.ctrl_key() || event.meta_key() || event.alt_key() {
            return;
        }
        if !matches!(
            event.key().as_str(),
            "ArrowLeft" | "ArrowRight" | "Home" | "End"
        ) {
            return;
        }
        event.prevent_default();
        event.stop_propagation();
        if seekable(ui) {
            gestures.cancel();
            match event.key().as_str() {
                "ArrowLeft" if event.shift_key() => ui.step(-1000),
                "ArrowRight" if event.shift_key() => ui.step(1000),
                "ArrowLeft" => ui.step_frame(-1),
                "ArrowRight" => ui.step_frame(1),
                "Home" => ui.seek(0),
                "End" => ui.seek(dur().saturating_sub(1)),
                _ => {}
            }
        }
    };

    let slider_val = move || TimelineViewport::span_to_slider(viewport.get().span_ms, dur(), fps());
    let zoom_label = move || {
        let z = viewport.get().zoom_factor(dur());
        if z >= 100.0 {
            format!("{z:.0}×")
        } else if z >= 10.0 {
            format!("{z:.1}×")
        } else {
            format!("{z:.2}×")
        }
    };

    // Auto-scroll timeline to follow CTI during playback when enabled.
    Effect::new(move |_| {
        let cti = ui.time.get();
        if !ui.studio.timeline_follow_cti.get() {
            return;
        }
        if matches!(gestures.playhead_mode(), Some(PlayheadDragMode::Zoom)) {
            return;
        }
        let d = dur();
        let vp = viewport.get_untracked();
        if vp.is_fit(d) {
            return;
        }
        let lead_edge = vp
            .start_ms
            .saturating_add(vp.span_ms.saturating_mul(88) / 100);
        if cti < vp.start_ms || cti > lead_edge {
            let desired = cti.saturating_sub(vp.span_ms / 2);
            let next = TimelineViewport {
                start_ms: desired,
                span_ms: vp.span_ms,
            }
            .clamped(d, fps());
            if next != vp {
                viewport.set(next);
            }
        }
    });

    let region_layers = move || ui.config.with(timeline_layers::all_layers);

    view! {
        <section class="ocr-timeline" id="ocr-timeline-editor" aria-label="OCR editing timeline" dir="ltr"
            class:razor=move ||razor.get()
            class:dragging=move ||gestures.active()
            class:cti-scrubbing=move ||matches!(gestures.playhead_mode(), Some(PlayheadDragMode::Scrub))
            class:cti-zooming=move ||matches!(gestures.playhead_mode(), Some(PlayheadDragMode::Zoom))
            on:keydown=keyboard on:wheel=on_wheel>
            <div class="ocr-timeline-heading">
                <div class="ocr-sequence-title"><strong>"OCR timeline"</strong></div>
                <span class="ocr-sequence-status">{move || {
                    let vp = viewport.get();
                    if vp.tick_step_ms(fps()) < 1000 {
                        "Frame view (drag ruler vertically to zoom)".to_owned()
                    } else if ui.config.with(|c| c.timeline.is_empty()) {
                        "Whole extraction range".to_owned()
                    } else {
                        "Gaps are skipped".to_owned()
                    }
                }}</span>
            </div>
            <div class="ocr-timeline-toolbar">
                <div class="ocr-edit-tools" role="group" aria-label="Timeline tools">
                    <button type="button" id="timeline-select-tool" data-timeline-tool="select" title="Selection Tool (V)" disabled=disabled
                        aria-pressed=move ||(!razor.get()).to_string() on:click=move |_|{gestures.cancel();razor.set(false);}>
                        <svg viewBox="0 0 20 20" aria-hidden="true"><path d="m4 2 12 9-6 1-3 6Z"/></svg><span>"Select"</span><kbd>"V"</kbd>
                    </button>
                    <button type="button" id="timeline-razor-tool" data-timeline-tool="razor" title="Razor Tool (C): click an OCR clip to split it" disabled=disabled
                        aria-pressed=move ||razor.get().to_string() on:click=move |_|{gestures.cancel();razor.set(true);}>
                        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M11 16.586V19a1 1 0 0 1-1 1H2L18.37 3.63a1 1 0 1 1 3 3l-9.663 9.663a1 1 0 0 1-1.414 0L8 14"/></svg><span>"Razor"</span><kbd>"C"</kbd>
                    </button>
                    <button type="button" id="timeline-snap" title="Snap clip edges to the playhead" disabled=disabled
                        aria-pressed=move ||snap.get().to_string() on:click=move |_|snap.update(|value|*value = !*value)>"Snap"</button>
                    <button type="button" id="timeline-follow-cti" title="Scroll timeline automatically with CTI during playback"
                        aria-pressed=move ||ui.studio.timeline_follow_cti.get().to_string()
                        on:click=move |_|ui.set_timeline_follow_cti(!ui.studio.timeline_follow_cti.get_untracked())>"Follow CTI"</button>
                    <button type="button" id="timeline-new-region" title="Add a new timed subtitle region layer" disabled=disabled
                        on:click=move |_|timeline_layers::add_new_layer(ui, false)>"+ Region Layer"</button>
                    <button type="button" id="timeline-new-exclusion" title="Add a new timed exclusion layer" disabled=disabled
                        on:click=move |_|timeline_layers::add_new_layer(ui, true)>"+ Exclusion"</button>
                </div>
                <crate::player_transport::TimecodeInput
                    ui
                    id=Some("timeline-timecode")
                    aria_label="Timeline playhead"
                    class_name="tl-timecode mono"
                    value_text=Signal::derive(move || {
                        let t = ui.time.get();
                        if viewport.get().tick_step_ms(fps()) < 1000 {
                            TimelineViewport::format_tick(t, 40, fps())
                        } else {
                            helpers::time_label(t)
                        }
                    })
                    disabled=Signal::derive(disabled)
                />
                <div class="ocr-timeline-zoom" role="group" aria-label="Timeline zoom (anchored at CTI)">
                    <button type="button" aria-label="Zoom timeline out" title="Zoom out anchored at CTI (-)"
                        disabled=move || viewport.get().is_fit(dur())
                        on:click=move |_| { gestures.cancel(); zoom_by_factor(2.0); }>"−"</button>
                    <input id="timeline-zoom" type="range" min="0" max="1000" step="1"
                        aria-label="Timeline zoom level (logarithmic, down to single frame)"
                        prop:value=move || slider_val().to_string()
                        on:input=move |event| {
                            if let Ok(value) = event_target_value(&event).parse::<u32>() {
                                gestures.cancel();
                                zoom_to_span(TimelineViewport::slider_to_span(value, dur(), fps()));
                            }
                        }/>
                    <button type="button" aria-label="Zoom timeline in" title="Zoom in anchored at CTI (+)"
                        disabled=move || viewport.get().span_ms <= TimelineViewport::min_span_ms(dur(), fps())
                        on:click=move |_| { gestures.cancel(); zoom_by_factor(0.5); }>"+"</button>
                    <timeline_layers::TimelineZoomFit
                        ui
                        viewport
                        gestures
                        zoom_label=Signal::derive(zoom_label)
                    />
                </div>
            </div>
            <div class="ocr-timeline-workbench" id="ocr-timeline">
                <div class="ocr-track-headers">
                    <div class="ocr-ruler-header" aria-hidden="true">"SOURCE"</div>
                    <div class="ocr-track-header" aria-label="V1 · Video track" data-tooltip="V1 · Video track"><b>"V1"</b></div>
                    <div class="ocr-track-header ocr-track-header-edit"
                        aria-label="OCR1 · Scan window: the time range OCR reads"
                        data-tooltip="OCR1 · Scan window: the time range OCR reads. Split it to skip intros or invert colors.">
                        <b>"OCR1"</b>
                    </div>
                    <For each=region_layers key=|item|(item.id, item.start_ms, item.end_ms, item.timed) children=move |item| {
                        let tip = if item.id.excluded {
                            format!("{} · Exclusion box ignored during OCR", item.label)
                        } else if item.timed {
                            format!("{} · Region box for its timed range", item.label)
                        } else {
                            format!("{} · Region box for the whole video", item.label)
                        };
                        view! {
                            <div class="ocr-track-header-region" class:selected=move || ui.studio.roi.get() == Some(item.id)
                                aria-label=tip.clone()
                                data-tooltip=tip>
                                <b>{item.label}</b>
                            </div>
                        }
                    }/>
                </div>
                <div class="ocr-timeline-scroll" id="timeline-scroll" node_ref=scroller tabindex="0"
                    aria-label="Virtualized timeline; drag CTI horizontally to scrub, vertically to zoom">
                    <div class="ocr-timeline-canvas" node_ref=bounds style="width:100%"
                        on:mousedown=move |event| {
                            let is_empty_surface = event
                                .target()
                                .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                                .is_none_or(|el| {
                                    el.closest(".ocr-timeline-clip, .ocr-region-bar, .ocr-timeline-ruler, button, input, select, .tl-cti-cap")
                                        .ok()
                                        .flatten()
                                        .is_none()
                                });
                            if is_empty_surface {
                                hover.leave();
                                gestures.begin_mouse_playhead(event);
                            }
                        }
                        on:pointerdown=move |event| {
                            let is_empty_surface = event
                                .target()
                                .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                                .is_none_or(|el| {
                                    el.closest(".ocr-timeline-clip, .ocr-region-bar, .ocr-timeline-ruler, button, input, select, .tl-cti-cap")
                                        .ok()
                                        .flatten()
                                        .is_none()
                                });
                            if is_empty_surface {
                                hover.leave();
                                gestures.begin_pointer_playhead(event);
                            }
                        }>
                        <div class="ocr-timeline-ruler" id="timeline-ruler" role="slider"
                            tabindex=move || if seekable(ui) { "0" } else { "-1" }
                            aria-label="Source playhead"
                            aria-disabled=move || (!seekable(ui)).to_string()
                            aria-valuemin="0"
                            aria-valuemax=move || dur().saturating_sub(1).to_string()
                            aria-valuenow=move || ui.time.get().to_string()
                            aria-valuetext=move || helpers::time_label(ui.time.get())
                            on:mousedown=move |event| { hover.leave(); gestures.begin_mouse_playhead(event); }
                            on:pointerdown=move |event| { hover.leave(); gestures.begin_pointer_playhead(event); }
                            on:pointermove=move_hover on:pointerleave=move |_| hover.leave() on:keydown=ruler_keyboard>
                            <For each=move || {
                                let w = bounds.get().map_or(1200.0, |el| (el.client_width() as f64).max(320.0));
                                viewport.get().visible_ticks_for_width(fps(), w)
                            } key=|at| *at children=move |at| {
                                let w = bounds.get().map_or(1200.0, |el| (el.client_width() as f64).max(320.0));
                                let step = viewport.get().tick_step_ms_for_width(fps(), w);
                                let pct = move || viewport.get().time_to_pct(at);
                                view! {
                                    <span class="ocr-ruler-tick" class:tick-start=move || pct() < 1.0
                                        style:left=move || format!("{:.3}%", pct())>
                                        {TimelineViewport::format_tick(at, step, fps())}
                                    </span>
                                }
                            }/>
                            <For each=move || {
                                let w = bounds.get().map_or(1200.0, |el| (el.client_width() as f64).max(320.0));
                                viewport.get().minor_ticks_for_width(fps(), w)
                            } key=|at| *at children=move |at| {
                                let pct = move || viewport.get().time_to_pct(at);
                                view! {
                                    <span class="timeline-tick-minor" aria-hidden="true"
                                        style:left=move || format!("{:.3}%", pct())></span>
                                }
                            }/>
                        </div>
                        {move || {
                            let s = ui.studio.timeline_in.get();
                            let e = ui.studio.timeline_out.get().unwrap_or(dur());
                            viewport.get().span_style(s, e).map(|style| view! {
                                <div class="ocr-marked-range" aria-hidden="true" style=style></div>
                            })
                        }}
                        <div class="ocr-video-track">
                            <div class="ocr-source-clip">
                                <span dir="auto">{move || ui.source.with(|s| s.as_ref().map(|s| s.name.clone()).unwrap_or_else(|| "Open a video".into()))}</span>
                                <small class="mono">{move || helpers::time_label(dur())}</small>
                            </div>
                        </div>
                        <div class="ocr-timeline-track"
                            on:pointermove=move |e| update_razor_hover(e.client_x())
                            on:pointerleave=move |_| razor_hover_pct.set(None)>
                            <Show when=move || ui.config.with(|c| c.timeline.is_empty())>
                                {move || viewport.get().span_style(ui.studio.timeline_in.get(), ui.studio.timeline_out.get().unwrap_or(dur())).map(|style| view! {
                                    <button type="button" class="ocr-whole-range" style=style disabled=disabled
                                        on:pointerdown=move |e| {
                                            if razor.get_untracked() && e.is_primary() && e.button() == 0 {
                                                e.prevent_default();
                                                e.stop_propagation();
                                                gestures.split_whole_range(e.client_x());
                                            }
                                        }
                                        on:mousedown=move |e| {
                                            if razor.get_untracked() && e.button() == 0 {
                                                e.prevent_default();
                                                e.stop_propagation();
                                                gestures.split_whole_range(e.client_x());
                                            }
                                        }
                                        on:click=move |e| {
                                            if razor.get_untracked() {
                                                if e.detail() == 0 {
                                                    let start_ms = ui.studio.timeline_in.get_untracked();
                                                    let end_ms = ui.studio.timeline_out.get_untracked().unwrap_or(dur()).min(dur());
                                                    let cti = ui.time.get_untracked();
                                                    if cti > start_ms && cti < end_ms {
                                                        ui.edit_extract(|config| timeline_edit::apply(config, vec![
                                                            TimelineSegment { start_ms, end_ms: cti, enabled: true, invert: false },
                                                            TimelineSegment { start_ms: cti, end_ms, enabled: true, invert: false },
                                                        ]));
                                                        selected.set(Some(1));
                                                    }
                                                }
                                                return;
                                            }
                                            add_range();
                                        }>
                                        "Whole range · Add I/O range or click with Razor to split"
                                    </button>
                                })}
                            </Show>
                            <For each=move || ui.config.with(|c| (0..c.timeline.len()).collect::<Vec<_>>()) key=|index| *index children=move |index| {
                                let segment = move || {
                                    let original = ui.config.with(|c| c.timeline.get(index).cloned()).unwrap_or(TimelineSegment { start_ms: 0, end_ms: 1, enabled: true, invert: false });
                                    gestures.displayed(index, original)
                                };
                                let style = move || {
                                    let s = segment();
                                    viewport.get().span_style(s.start_ms, s.end_ms)
                                };
                                view! {
                                    <Show when=move || style().is_some()>
                                        <div class="ocr-timeline-clip"
                                            class:selected=move || selected.get() == Some(index)
                                            class:skipped=move || !segment().enabled
                                            class:inverted=move || segment().invert
                                            style=move || style().unwrap_or_default()>
                                            <button type="button" class="ocr-timeline-segment"
                                                class:skipped=move || !segment().enabled
                                                class:inverted=move || segment().invert
                                                aria-label=format!("OCR clip {}", index + 1)
                                                aria-pressed=move || (selected.get() == Some(index)).to_string()
                                                disabled=disabled
                                                on:mousedown=move |event| gestures.begin_mouse_clip(event, index, DragKind::Move)
                                                on:pointerdown=move |event| gestures.begin_clip(event, index, DragKind::Move)
                                                on:click=move |event| if event.detail() == 0 {
                                                    selected.set(Some(index));
                                                    if razor.get_untracked() { gestures.split(index, ui.time.get_untracked()); }
                                                }>
                                                <span class="ocr-clip-label">{format!("OCR {}", index + 1)}<small>{move || if !segment().enabled { "SKIP" } else if segment().invert { "INVERT" } else { "OCR" }}</small></span>
                                            </button>
                                            <button type="button" class="ocr-trim-handle start"
                                                aria-label=format!("Trim start of OCR clip {}", index + 1)
                                                disabled=disabled title="Drag to trim the start"
                                                on:mousedown=move |event| gestures.begin_mouse_clip(event, index, DragKind::TrimStart)
                                                on:pointerdown=move |event| gestures.begin_clip(event, index, DragKind::TrimStart)></button>
                                            <button type="button" class="ocr-trim-handle end"
                                                aria-label=format!("Trim end of OCR clip {}", index + 1)
                                                disabled=disabled title="Drag to trim the end"
                                                on:mousedown=move |event| gestures.begin_mouse_clip(event, index, DragKind::TrimEnd)
                                                on:pointerdown=move |event| gestures.begin_clip(event, index, DragKind::TrimEnd)></button>
                                        </div>
                                    </Show>
                                }
                            }/>
                        </div>
                        <For each=region_layers key=|item| (item.id, item.start_ms, item.end_ms, item.timed) children=move |item| {
                            let id = item.id;
                            let label = item.label;
                            let s0 = item.start_ms.unwrap_or(0);
                            let fixed_end = item.end_ms;
                            let bar_style = move || {
                                let e0 = fixed_end.unwrap_or_else(dur);
                                let (s, e) = gestures.displayed_region(id, s0, e0);
                                viewport.get().span_style(s, e)
                            };
                            let lbl_move = StoredValue::new(label.clone());
                            let lbl_text = StoredValue::new(label.clone());
                            let lbl_start = label.clone();
                            let lbl_end = label.clone();
                            let timed_label = if item.timed { "Timed" } else { "Full video" };
                            view! {
                                <div class="ocr-region-lane">
                                    <Show when=move || bar_style().is_some()>
                                        <div class="ocr-region-bar" class:excluded=id.excluded
                                            class:selected=move || ui.studio.roi.get() == Some(id)
                                            style=move || bar_style().unwrap_or_default()
                                            title=move || {
                                                let e0 = fixed_end.unwrap_or_else(dur);
                                                let (s, e) = gestures.displayed_region(id, s0, e0);
                                                format!("{} ({timed_label}): {} – {} (drag to move, edges to trim)", lbl_move.get_value(), helpers::time_label(s), helpers::time_label(e))
                                            }
                                            on:pointerdown=move |event| gestures.begin_region(event, id, DragKind::Move)>
                                            <button type="button" class="ocr-trim-handle start"
                                                aria-label=format!("Trim start of {lbl_start}")
                                                disabled=disabled
                                                on:pointerdown=move |event| gestures.begin_region(event, id, DragKind::TrimStart)></button>
                                            <span>{lbl_text.get_value()}" · "{move || {
                                                let e0 = fixed_end.unwrap_or_else(dur);
                                                let (s, e) = gestures.displayed_region(id, s0, e0);
                                                format!("{}–{}", helpers::time_label(s), helpers::time_label(e))
                                            }}</span>
                                            <button type="button" class="ocr-trim-handle end"
                                                aria-label=format!("Trim end of {lbl_end}")
                                                disabled=disabled
                                                on:pointerdown=move |event| gestures.begin_region(event, id, DragKind::TrimEnd)></button>
                                        </div>
                                    </Show>
                                </div>
                            }
                        }/>
                        <Show when=move || razor.get() && razor_hover_pct.get().is_some()>
                            <div class="tl-razor-guide" aria-hidden="true"
                                style:left=move || format!("clamp(0px, {:.4}%, 100%)", razor_hover_pct.get().unwrap_or(0.0))></div>
                        </Show>
                        <Show when=move || {
                            let p = viewport.get().time_to_pct(ui.time.get());
                            (-1.0..=101.0).contains(&p)
                        }>
                            <div class="ocr-timeline-playhead tl-playhead" aria-hidden="true"
                                style:left=move || format!("clamp(1px, {:.4}%, calc(100% - 1px))", viewport.get().time_to_pct(ui.time.get()))>
                                <span class="tl-cti-line"></span>
                                <button type="button" class="ocr-playhead-handle tl-cti-cap"
                                    title="Drag horizontally to scrub CTI, vertically to scrub-zoom" tabindex="-1"
                                    on:mousedown=move |event| { hover.leave(); gestures.begin_mouse_playhead(event); }
                                    on:pointerdown=move |event| { hover.leave(); gestures.begin_pointer_playhead(event); }
                                    on:pointermove=move_hover on:pointerleave=move |_| hover.leave()></button>
                            </div>
                        </Show>
                    </div>
                </div>
                <div class="tl-hover-layer">{hover.view(false)}</div>
            </div>
            <div class="ocr-timeline-actions">
                <span class="ocr-io-marks mono" title="Draft marks for the next OCR clip">
                    <b>"I"</b>{move || helpers::time_label(ui.studio.timeline_in.get())}
                    <b>"O"</b>{move || helpers::time_label(ui.studio.timeline_out.get().unwrap_or(dur()))}
                </span>
                <div class="button-row">
                    <button type="button" id="timeline-add" disabled=move || disabled() || ui.config.with(|c| c.timeline.len() >= MAX_TIMELINE_SEGMENTS) on:click=move |_| add_range()>"Add I/O range"</button>
                    <button type="button" id="timeline-split" disabled=selected_disabled on:click=move |_| split()>"Split"</button>
                    <button type="button" id="timeline-remove" disabled=selected_disabled on:click=move |_| remove()>"Remove"</button>
                    <button type="button" id="timeline-reset" disabled=move || disabled() || (ui.config.with(|c| c.timeline.is_empty()) && ui.studio.timeline_in.get() == 0 && ui.studio.timeline_out.get().is_none()) on:click=move |_| {
                        if editable(ui) {
                            gestures.cancel(); ui.edit_extract(|config| config.timeline.clear()); selected.set(None);
                            ui.studio.timeline_in.set(0); ui.studio.timeline_out.set(None);
                        }
                    }>"Whole range"</button>
                </div>
            </div>
            <div class="ocr-timeline-controls">
                <label>"Clip"
                    <select aria-label="Selected OCR segment" id="timeline-selection" disabled=move || disabled() || ui.config.with(|c| c.timeline.is_empty())
                        prop:value=move || selected.get().map(|index| index.to_string()).unwrap_or_default()
                        on:change=move |event| { gestures.cancel(); selected.set(event_target_value(&event).parse::<usize>().ok()); }>
                        <option value="">"Select a clip"</option>
                        <For each=move || ui.config.with(|c| c.timeline.iter().enumerate().map(|(i, s)| (i, s.start_ms, s.end_ms)).collect::<Vec<_>>())
                            key=|item| *item children=move |(index, start, end)| view! {
                                <option value=index.to_string()>{format!("{} · {}–{}", index + 1, helpers::time_label(start), helpers::time_label(end))}</option>
                            }/>
                    </select>
                </label>
                <label>"Start"<input type="text" id="timeline-start" placeholder="00:00:00.000"
                    title="Start time (HH:MM:SS.mmm, MM:SS, 12.5s, or ms)"
                    disabled=selected_disabled prop:value=move || selected_segment(ui, selected).map(|s| helpers::time_label(s.start_ms)).unwrap_or_default()
                    on:change=move |event| change_time(event, false)/></label>
                <label>"End"<input type="text" id="timeline-end" placeholder="00:00:10.000"
                    title="End time (HH:MM:SS.mmm, MM:SS, 12.5s, or ms)"
                    disabled=selected_disabled prop:value=move || selected_segment(ui, selected).map(|s| helpers::time_label(s.end_ms)).unwrap_or_default()
                    on:change=move |event| change_time(event, true)/></label>
                <label class="check"><input type="checkbox" id="timeline-enabled" disabled=selected_disabled
                    prop:checked=move || selected_segment(ui, selected).is_some_and(|s| s.enabled)
                    on:change=move |event| { gestures.cancel(); edit_selected(ui, selected, |segment| segment.enabled = event_target_checked(&event)); }/>"OCR enabled"</label>
                <label class="check"><input type="checkbox" id="timeline-invert" disabled=selected_disabled
                    prop:checked=move || selected_segment(ui, selected).is_some_and(|s| s.invert)
                    on:change=move |event| { gestures.cancel(); edit_selected(ui, selected, |segment| segment.invert = event_target_checked(&event)); }/>"Invert colors"</label>
            </div>
            <p class="ocr-timeline-help">"Drag CTI left/right to scrub, or straight down/up to zoom centered on CTI. C selects Razor Tool; V selects Selection Tool."</p>
        </section>
    }.into_any()
}
