use crate::{
    helpers,
    player_media::ScrubPreview,
    state::Ui,
    timeline_edit::{self, DragKind},
    timeline_gestures::{Div, Gestures, editable, seekable},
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

fn zoom_to(zoom: RwSignal<u32>, scroller: Div, value: u32) {
    let value = value.clamp(1, 32);
    if value == zoom.get_untracked() {
        return;
    }
    let center = scroller
        .get_untracked()
        .map(|element| {
            (f64::from(element.scroll_left()) + f64::from(element.client_width()) / 2.0)
                / f64::from(element.scroll_width().max(1))
        })
        .unwrap_or(0.5);
    zoom.set(value);
    request_animation_frame(move || {
        if let Some(element) = scroller.get_untracked() {
            element.set_scroll_left(
                (center * f64::from(element.scroll_width())
                    - f64::from(element.client_width()) / 2.0)
                    .round() as i32,
            );
        }
    });
}

fn span_style(start: u64, end: u64, duration: u64) -> String {
    if duration == 0 {
        return "left:0%;width:100%".into();
    }
    let duration = duration as f64;
    format!(
        "left:{}%;width:{}%",
        start as f64 / duration * 100.0,
        end.saturating_sub(start) as f64 / duration * 100.0
    )
}

fn ruler_label(time: u64, step: u64) -> String {
    if step < 1000 {
        helpers::time_label(time)
    } else if time >= 3_600_000 {
        format!(
            "{:02}:{:02}:{:02}",
            time / 3_600_000,
            time / 60_000 % 60,
            time / 1000 % 60
        )
    } else {
        format!("{:02}:{:02}", time / 60_000, time / 1000 % 60)
    }
}

#[component]
pub(crate) fn TimelineEditor(ui: Ui) -> impl IntoView {
    crate::app::mount_trace("timeline");
    let selected = RwSignal::new(None::<usize>);
    let razor = RwSignal::new(false);
    let snap = RwSignal::new(true);
    let zoom = RwSignal::new(1u32);
    let scroller = NodeRef::<html::Div>::new();
    let bounds = NodeRef::<html::Div>::new();
    let hover = ScrubPreview::new(ui);
    let move_hover = move |event: web_sys::PointerEvent| {
        if event.pointer_type() == "touch" || event.buttons() != 0 {
            hover.leave();
        } else if let Some((bounds, scroller)) =
            bounds.get_untracked().zip(scroller.get_untracked())
        {
            let x = f64::from(event.client_x());
            let ruler = bounds.get_bounding_client_rect();
            let visible = scroller.get_bounding_client_rect();
            hover.move_at_fraction(ui, (x - ruler.left()) / ruler.width());
            hover.position_at((x - visible.left()) / visible.width());
        }
    };
    let gestures = Gestures::new(ui, bounds, scroller, selected, razor, snap);
    Effect::new(move |_| {
        ui.studio.source_generation.get();
        selected.set(None);
        zoom.set(1);
        razor.set(false);
        if let Some(element) = scroller.get_untracked() {
            element.set_scroll_left(0);
        }
    });
    let disabled = move || !editable(ui);
    let selected_disabled = move || disabled() || selected_segment(ui, selected).is_none();
    let change_time = move |event: web_sys::Event, end: bool| {
        gestures.cancel();
        match event_target_value(&event).parse::<u64>() {
            Ok(value) => edit_selected(ui, selected, |segment| {
                if end {
                    segment.end_ms = value;
                } else {
                    segment.start_ms = value;
                }
            }),
            Err(_) => ui.error.set(Some(
                "Enter a whole millisecond value for the clip boundary.".into(),
            )),
        }
        // A rejected edit must also restore the native input's displayed value.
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
            input.set_value(&accepted.map(|value| value.to_string()).unwrap_or_default());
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
                    .unwrap_or(ui.duration().unwrap_or(0))
                    .min(ui.duration().unwrap_or(0)),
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
                zoom_to(zoom, scroller, zoom.get_untracked().saturating_mul(2));
            }
            "Minus" | "NumpadSubtract" | "-" => {
                gestures.cancel();
                zoom_to(zoom, scroller, (zoom.get_untracked() / 2).max(1));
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
                "End" => ui.seek(ui.duration().unwrap_or(0).saturating_sub(1)),
                _ => {}
            }
        }
    };
    let step = Memo::new(move |_| {
        timeline_edit::ruler_step(ui.duration().unwrap_or(1).div_ceil(u64::from(zoom.get())))
    });
    view! {
        <section class="ocr-timeline" id="ocr-timeline-editor" aria-label="OCR editing timeline" dir="ltr"
            class:razor=move ||razor.get() class:dragging=move ||gestures.active() on:keydown=keyboard>
            <div class="ocr-timeline-heading">
                <div class="ocr-sequence-title"><strong>"OCR timeline"</strong></div>
                <span class="ocr-sequence-status">{move ||if ui.config.with(|c|c.timeline.is_empty()) {
                    "Whole extraction range"
                } else { "Gaps are skipped" }}</span>
            </div>
            <div class="ocr-timeline-toolbar">
                <div class="ocr-edit-tools" role="group" aria-label="Timeline tools">
                    <button type="button" id="timeline-select-tool" data-timeline-tool="select" title="Selection tool (V)" disabled=disabled
                        aria-pressed=move ||(!razor.get()).to_string() on:click=move |_|{gestures.cancel();razor.set(false);}>
                        <svg viewBox="0 0 20 20" aria-hidden="true"><path d="m4 2 12 9-6 1-3 6Z"/></svg><span>"Select"</span><kbd>"V"</kbd>
                    </button>
                    <button type="button" id="timeline-razor-tool" data-timeline-tool="razor" title="Razor tool (C): click an OCR clip to split it" disabled=disabled
                        aria-pressed=move ||razor.get().to_string() on:click=move |_|{gestures.cancel();razor.set(true);}>
                        <svg viewBox="0 0 20 20" aria-hidden="true"><path d="m3 12 9-9 5 5-9 9-5-1Zm5-1 3-3m-5 7 9-9"/></svg><span>"Razor"</span><kbd>"C"</kbd>
                    </button>
                    <button type="button" id="timeline-snap" title="Snap clip edges to the playhead" disabled=disabled
                        aria-pressed=move ||snap.get().to_string() on:click=move |_|snap.update(|value|*value=!*value)>"Snap"</button>
                </div>
                <output class="tl-timecode mono" aria-label="Timeline playhead">{move ||helpers::time_label(ui.time.get())}</output>
                <div class="ocr-timeline-zoom" role="group" aria-label="Timeline zoom">
                    <button type="button" aria-label="Zoom timeline out" title="Zoom out (-)" disabled=move ||zoom.get()==1
                        on:click=move |_|{gestures.cancel();zoom_to(zoom,scroller,(zoom.get_untracked()/2).max(1));}>"−"</button>
                    <input id="timeline-zoom" type="range" min="1" max="32" step="1" aria-label="Timeline zoom level"
                        prop:value=move ||zoom.get().to_string() on:input=move |event|{
                            if let Ok(value)=event_target_value(&event).parse() {gestures.cancel();zoom_to(zoom,scroller,value);}
                        }/>
                    <button type="button" aria-label="Zoom timeline in" title="Zoom in (+)" disabled=move ||zoom.get()==32
                        on:click=move |_|{gestures.cancel();zoom_to(zoom,scroller,zoom.get_untracked().saturating_mul(2));}>"+"</button>
                    <button type="button" id="timeline-fit" title="Fit the whole video" on:click=move |_|{gestures.cancel();zoom_to(zoom,scroller,1);}>
                        {move ||format!("{}×",zoom.get())}" · Fit"
                    </button>
                </div>
            </div>
            <div class="ocr-timeline-workbench" id="ocr-timeline">
                <div class="ocr-track-headers" aria-hidden="true">
                    <div class="ocr-ruler-header">"SOURCE"</div>
                    <div class="ocr-track-header"><b>"V1"</b><span>"Video"</span><small>"Source"</small></div>
                    <div class="ocr-track-header ocr-track-header-edit"><b>"OCR1"</b><span>"Subtitles"</span></div>
                </div>
                <div class="ocr-timeline-scroll" id="timeline-scroll" node_ref=scroller tabindex="0" aria-label="Scrollable timeline; V selects, C cuts, plus and minus zoom">
                    <div class="ocr-timeline-canvas" node_ref=bounds style:width=move ||format!("{}%",zoom.get()*100)>
                        <div class="ocr-timeline-ruler" id="timeline-ruler" role="slider" tabindex=move ||if seekable(ui){"0"}else{"-1"} aria-label="Source playhead"
                            aria-disabled=move ||(!seekable(ui)).to_string()
                            aria-valuemin="0" aria-valuemax=move ||ui.duration().unwrap_or(0).saturating_sub(1).to_string()
                            aria-valuenow=move ||ui.time.get().to_string() aria-valuetext=move ||helpers::time_label(ui.time.get())
                            style=move ||format!("--ruler-step:{}%",step.get() as f64/ui.duration().unwrap_or(1).max(1) as f64*100.0)
                            on:mousedown=move |event|{hover.leave();gestures.begin_playhead(event);}
                            on:pointerdown=move |event|{hover.leave();gestures.begin_pointer_playhead(event);}
                            on:pointermove=move_hover on:pointerleave=move |_|hover.leave() on:keydown=ruler_keyboard>
                            <For each=move ||{
                                let duration=ui.duration().unwrap_or(0);
                                let step=step.get().max(1);
                                (0..=(duration/step).min(2048)).map(|index|index*step).collect::<Vec<_>>()
                            } key=|at|*at children=move |at|view!{
                                <span class="ocr-ruler-tick" class:tick-start=move ||at == 0 style:left=move ||format!("{}%",at as f64/ui.duration().unwrap_or(1).max(1) as f64*100.0)>
                                    {move ||ruler_label(at,step.get())}
                                </span>
                            }/>
                        </div>
                        <div class="ocr-marked-range" aria-hidden="true" style=move ||span_style(
                            ui.studio.timeline_in.get(),
                            ui.studio.timeline_out.get().unwrap_or(ui.duration().unwrap_or(0)),
                            ui.duration().unwrap_or(0))></div>
                        <div class="ocr-video-track" aria-label="Read-only source video track">
                            <div class="ocr-source-clip">
                                <Show when=move ||!ui.preview_url.get().is_empty()>
                                    <img class="ocr-source-thumb" src=move ||ui.preview_url.get() alt="Representative source frame" draggable="false"/>
                                </Show>
                                <span dir="auto">{move ||ui.source.with(|source|source.as_ref().map(|source|source.name.clone()).unwrap_or_else(||"Open a video".into()))}</span>
                                <small class="mono">{move ||ui.duration().map(helpers::time_label).unwrap_or_default()}</small>
                            </div>
                        </div>
                        <div class="ocr-timeline-track" id="timeline-ocr-track" role="group" aria-label="Editable OCR clips">
                            <Show when=move ||ui.config.with(|config|config.timeline.is_empty())>
                                <button class="ocr-whole-range" type="button" disabled=disabled
                                    style=move ||ui.config.with(|config|span_style(config.start_ms,config.end_ms.unwrap_or(ui.duration().unwrap_or(0)),ui.duration().unwrap_or(0)))
                                    title="Create an editable OCR clip from the marked I/O range" on:click=move |_|add_range()>
                                    {move || if ui.duration().is_some() { "Whole range · Add an OCR clip to edit" } else { "Open a video to edit OCR clips" }}
                                </button>
                            </Show>
                            <For each=move ||ui.config.with(|config|config.timeline.iter().cloned().enumerate().collect::<Vec<_>>())
                                key=|(index,segment)|(*index,segment.start_ms,segment.end_ms,segment.enabled,segment.invert)
                                children=move |(index,segment)|{
                                    let original=StoredValue::new(segment);
                                    let displayed=move ||gestures.displayed(index,original.get_value());
                                    let label=move ||{
                                        let segment=displayed();
                                        format!("OCR clip {}: {} to {}, {}{}",index+1,helpers::time_label(segment.start_ms),helpers::time_label(segment.end_ms),
                                            if segment.enabled {"OCR enabled"}else{"Skipped"},if segment.invert {", inverted colors"}else{""})
                                    };
                                    view!{
                                        <div class="ocr-timeline-clip tl-clip" class:selected=move ||selected.get()==Some(index)
                                            class:inverted=move ||displayed().invert class:skipped=move ||!displayed().enabled
                                            style=move ||{let segment=displayed();span_style(segment.start_ms,segment.end_ms,ui.duration().unwrap_or(0))}>
                                            <button type="button" class="ocr-timeline-segment" class:inverted=move ||displayed().invert class:skipped=move ||!displayed().enabled
                                                disabled=disabled aria-label=label title=label aria-pressed=move ||(selected.get()==Some(index)).to_string()
                                                on:mousedown=move |event|gestures.begin_clip(event,index,DragKind::Move)
                                                on:click=move |event|if event.detail()==0 {selected.set(Some(index));if razor.get_untracked(){gestures.split(index,ui.time.get_untracked());}}>
                                                <span class="ocr-clip-label">{format!("OCR {}",index+1)}<small>{move ||if !displayed().enabled {"SKIP"}else if displayed().invert {"INVERT"}else{"OCR"}}</small></span>
                                            </button>
                                            <button type="button" class="ocr-trim-handle start" aria-label=format!("Trim start of OCR clip {}",index+1)
                                                disabled=disabled title="Drag to trim the start" on:mousedown=move |event|gestures.begin_clip(event,index,DragKind::TrimStart)
                                                on:click=move |event|if event.detail()==0 {selected.set(Some(index));crate::menubar::focus("#timeline-start");}></button>
                                            <button type="button" class="ocr-trim-handle end" aria-label=format!("Trim end of OCR clip {}",index+1)
                                                disabled=disabled title="Drag to trim the end" on:mousedown=move |event|gestures.begin_clip(event,index,DragKind::TrimEnd)
                                                on:click=move |event|if event.detail()==0 {selected.set(Some(index));crate::menubar::focus("#timeline-end");}></button>
                                        </div>
                                    }
                                }/>
                        </div>
                        <div class="ocr-timeline-playhead tl-playhead" aria-hidden="true"
                            style:left=move ||format!("clamp(1px, {}%, calc(100% - 1px))",ui.time.get().min(ui.duration().unwrap_or(1)) as f64/ui.duration().unwrap_or(1).max(1) as f64*100.0)>
                            <span class="tl-cti-line"></span>
                            <button type="button" class="ocr-playhead-handle tl-cti-cap" title="Drag the playhead" tabindex="-1"
                                on:mousedown=move |event|{hover.leave();gestures.begin_playhead(event);}
                                on:pointerdown=move |event|{hover.leave();gestures.begin_pointer_playhead(event);}
                                on:pointermove=move_hover on:pointerleave=move |_|hover.leave()></button>
                        </div>
                    </div>
                </div>
                <div class="tl-hover-layer">{hover.view(false)}</div>
            </div>
            <div class="ocr-timeline-actions">
                <span class="ocr-io-marks mono" title="Draft marks for the next OCR clip">
                    <b>"I"</b>{move ||helpers::time_label(ui.studio.timeline_in.get())}
                    <b>"O"</b>{move ||helpers::time_label(ui.studio.timeline_out.get().unwrap_or(ui.duration().unwrap_or(0)))}
                </span>
                <div class="button-row">
                    <button type="button" id="timeline-add" disabled=move ||disabled()||ui.config.with(|c|c.timeline.len()>=MAX_TIMELINE_SEGMENTS) on:click=move |_|add_range()>"Add I/O range"</button>
                    <button type="button" id="timeline-split" disabled=selected_disabled on:click=move |_|split()>"Split"</button>
                    <button type="button" id="timeline-remove" disabled=selected_disabled on:click=move |_|remove()>"Remove"</button>
                    <button type="button" id="timeline-reset" disabled=move ||disabled()||(ui.config.with(|c|c.timeline.is_empty())&&ui.studio.timeline_in.get()==0&&ui.studio.timeline_out.get().is_none()) on:click=move |_|{
                        if editable(ui) {
                            gestures.cancel();ui.edit_extract(|config|config.timeline.clear());selected.set(None);
                            ui.studio.timeline_in.set(0);ui.studio.timeline_out.set(None);
                        }
                    }>"Whole range"</button>
                </div>
            </div>
            <div class="ocr-timeline-controls">
                <label>"Clip"
                    <select aria-label="Selected OCR segment" id="timeline-selection" disabled=move ||disabled()||ui.config.with(|c|c.timeline.is_empty())
                        prop:value=move ||selected.get().map(|index|index.to_string()).unwrap_or_default()
                        on:change=move |event|{gestures.cancel();selected.set(event_target_value(&event).parse::<usize>().ok());}>
                        <option value="">"Select a clip"</option>
                        <For each=move ||ui.config.with(|c|c.timeline.iter().enumerate().map(|(i,s)|(i,s.start_ms,s.end_ms)).collect::<Vec<_>>())
                            key=|item|*item children=move |(index,start,end)|view!{
                                <option value=index.to_string()>{format!("{} · {}–{}",index+1,helpers::time_label(start),helpers::time_label(end))}</option>
                            }/>
                    </select>
                </label>
                <label>"Start (ms)"<input type="number" id="timeline-start" min="0" step="1" max=move ||ui.duration().unwrap_or(0).saturating_sub(1).to_string()
                    disabled=selected_disabled prop:value=move ||selected_segment(ui,selected).map(|s|s.start_ms.to_string()).unwrap_or_default()
                    on:change=move |event|change_time(event,false)/></label>
                <label>"End (ms)"<input type="number" id="timeline-end" min="1" step="1" max=move ||ui.duration().unwrap_or(0).to_string()
                    disabled=selected_disabled prop:value=move ||selected_segment(ui,selected).map(|s|s.end_ms.to_string()).unwrap_or_default()
                    on:change=move |event|change_time(event,true)/></label>
                <label class="check"><input type="checkbox" id="timeline-enabled" disabled=selected_disabled
                    prop:checked=move ||selected_segment(ui,selected).is_some_and(|s|s.enabled)
                    on:change=move |event|{gestures.cancel();edit_selected(ui,selected,|segment|segment.enabled=event_target_checked(&event));}/>"OCR enabled"</label>
                <label class="check"><input type="checkbox" id="timeline-invert" disabled=selected_disabled
                    prop:checked=move ||selected_segment(ui,selected).is_some_and(|s|s.invert)
                    on:change=move |event|{gestures.cancel();edit_selected(ui,selected,|segment|segment.invert=event_target_checked(&event));}/>"Invert colors"</label>
            </div>
            <p class="ocr-timeline-help">"Drag a clip to move it or its edges to trim. C cuts; V selects. I/O marks create clips. Ctrl+Z undoes an edit. Source timing stays unchanged."</p>
        </section>
    }
}
