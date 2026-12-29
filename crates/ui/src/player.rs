use crate::{
    player_media::{self, ScrubPreview},
    roi_editor::RoiCanvas,
    state::Ui,
    studio_state::{CanvasTool, format_playback_rate},
    zoom_tool,
};
use leptos::{ev, prelude::*};
use wasm_bindgen::JsCast;

fn now_ms() -> Option<u64> {
    web_sys::window()
        .and_then(|window| window.performance())
        .map(|clock| clock.now())
        .filter(|now| now.is_finite() && *now >= 0.0)
        .map(|now| now as u64)
}

impl Ui {
    pub(crate) fn duration(self) -> Option<u64> {
        self.source.with(|s| s.as_ref()?.media.duration_ms)
    }

    pub(crate) fn preview_controls_available(self) -> bool {
        !self.closing.get()
            && !self.busy.get()
            && !self.studio.initial.get()
            && self.source.with(Option::is_some)
            && (self.route.get() != "Review" || self.review_source_linked())
    }

    pub(crate) fn toggle_play(self) {
        let Some(now) = now_ms() else {
            playback_clock_failed(self);
            return;
        };
        if self.studio.playing.get_untracked() {
            if let Some(position) = player_media::pause(self) {
                self.seek(position);
                return;
            }
            self.studio.playing.set(false);
            let end = self.duration().unwrap_or(0).saturating_sub(1);
            if let Some(position) = self
                .studio
                .transport
                .try_update(|transport| {
                    transport.pause(now, end, self.studio.playback_rate.get_untracked())
                })
                .flatten()
            {
                self.time.set(position);
            }
            self.pump_preview();
        } else if self.preview_controls_available() && self.duration().is_some_and(|end| end > 1) {
            let position = self.studio.transport.try_update(|transport| {
                transport.play(
                    now,
                    self.time.get_untracked(),
                    self.config.with_untracked(|c| c.start_ms),
                    self.duration().unwrap_or(0).saturating_sub(1),
                )
            });
            if let Some(position) = position {
                self.time.set(position);
            }
            self.studio.scrubbing.set(false);
            self.studio.playing.set(true);
            if !player_media::start(self) {
                self.pump_preview();
            }
        }
    }

    pub(crate) fn stop_playback(self) {
        self.seek_start();
    }

    pub(crate) fn seek_start(self) {
        self.seek(self.config.with_untracked(|c| c.start_ms));
    }

    pub(crate) fn seek_end(self) {
        if let Some(end) = self.config.with_untracked(|c| c.end_ms).or(self.duration()) {
            self.seek(end);
        }
    }

    pub(crate) fn step_frame(self, direction: i8) {
        if self.preview_controls_available() {
            let native_time = player_media::pause(self);
            self.studio.playing.set(false);
            self.studio.scrubbing.set(false);
            self.studio.transport.update(|transport| {
                if let Some(time) = native_time {
                    transport.follow_native(time);
                }
                transport.step(direction);
            });
            self.pump_preview();
        }
    }

    pub(crate) fn step(self, delta: i64) {
        if self.preview_controls_available() {
            self.studio.playing.set(false);
            let position = self
                .studio
                .transport
                .with_untracked(|transport| transport.position());
            self.seek(position.saturating_add_signed(delta));
        }
    }

    pub(crate) fn step_preserving(self, delta: i64) {
        if self.preview_controls_available() {
            let resume = self.studio.playing.get_untracked();
            let position = self
                .studio
                .transport
                .with_untracked(|transport| transport.position());
            self.seek_preserving(position.saturating_add_signed(delta), resume);
        }
    }

    pub(crate) fn mark_range(self, end: bool) {
        if self.preview_controls_available() {
            let Some(time) = self
                .studio
                .transport
                .with_untracked(|transport| transport.displayed())
            else {
                return;
            };
            if end {
                if time <= self.studio.timeline_in.get_untracked() {
                    self.error
                        .set(Some("Mark Out must be after Mark In.".into()));
                } else {
                    self.studio.timeline_out.set(Some(time));
                }
            } else {
                self.studio.timeline_in.set(time);
                if self
                    .studio
                    .timeline_out
                    .get_untracked()
                    .is_some_and(|end| end <= time)
                {
                    self.studio.timeline_out.set(None);
                }
            }
        }
    }

    pub(crate) fn set_start(self, start: u64) {
        if self
            .config
            .with_untracked(|c| c.end_ms)
            .is_some_and(|end| start >= end)
            || self.duration().is_some_and(|duration| start >= duration)
        {
            self.error
                .set(Some("Start must be before the end of the range".into()));
            return;
        }
        self.edit_extract(|c| c.start_ms = start);
    }

    pub(crate) fn set_end(self, end: Option<u64>) {
        if end.is_some_and(|end| {
            end <= self.config.with_untracked(|c| c.start_ms)
                || self.duration().is_some_and(|duration| end > duration)
        }) {
            self.error
                .set(Some("End must be after Start and within the video".into()));
            return;
        }
        self.edit_extract(|c| c.end_ms = end);
    }

    pub(crate) fn change_zoom(self, delta: i8) {
        if delta == 0 {
            self.studio.fit_view();
        } else {
            let current = self.studio.zoom.get_untracked();
            self.studio
                .set_zoom_percent(zoom_tool::next_zoom(current, delta));
        }
    }
}

type FrameRequest = StoredValue<Option<AnimationFrameRequestHandle>>;

pub(crate) fn watch_playback(ui: Ui) {
    let frame = StoredValue::new(None::<AnimationFrameRequestHandle>);
    Effect::new(move |_| {
        if let Some(handle) = frame.try_update_value(Option::take).flatten() {
            handle.cancel();
        }
        if ui.studio.playing.get() {
            schedule_playback(ui, frame);
        } else if ui.studio.native_playing.get_untracked()
            && let Some(time) = player_media::pause(ui)
        {
            ui.seek(time);
        }
    });
    Effect::watch(
        move || ui.route.get(),
        move |_, _, _| {
            if ui.studio.playing.get_untracked() || ui.studio.scrubbing.get_untracked() {
                ui.stop_video_motion();
            }
        },
        false,
    );
    on_cleanup(move || {
        if let Some(handle) = frame.try_update_value(Option::take).flatten() {
            handle.cancel();
        }
    });
}

fn schedule_playback(ui: Ui, frame: FrameRequest) {
    match request_animation_frame_with_handle(move || {
        frame.set_value(None);
        if !ui.studio.playing.get_untracked() {
            return;
        }
        if !matches!(ui.route.get_untracked().as_str(), "Extract" | "Review")
            || !ui.preview_controls_available()
        {
            ui.stop_video_motion();
            return;
        }
        let end = ui.duration().unwrap_or(0).saturating_sub(1);
        if player_media::tick(ui, end) {
            if ui.studio.playing.get_untracked() {
                schedule_playback(ui, frame);
            }
            return;
        }
        let Some(now) = now_ms() else {
            playback_clock_failed(ui);
            return;
        };
        let rate = ui.studio.playback_rate.get_untracked();
        if let Some((position, ended)) = ui
            .studio
            .transport
            .try_update(|transport| {
                if !transport.has_clock() {
                    transport.play(
                        now,
                        ui.time.get_untracked(),
                        ui.config.with_untracked(|c| c.start_ms),
                        end,
                    );
                }
                transport.tick(now, end, rate)
            })
            .flatten()
        {
            ui.time.set(position);
            if ended {
                ui.studio.playing.set(false);
            }
            ui.pump_preview();
        }
        if ui.studio.playing.get_untracked() {
            schedule_playback(ui, frame);
        }
    }) {
        Ok(handle) => frame.set_value(Some(handle)),
        Err(_) => playback_clock_failed(ui),
    }
}

impl Ui {
    fn stop_video_motion(self) {
        player_media::pause(self);
        self.studio.playing.set(false);
        self.studio.scrubbing.set(false);
        self.studio
            .transport
            .update(|transport| transport.seek(self.time.get_untracked()));
        self.pump_preview();
    }
}

fn playback_clock_failed(ui: Ui) {
    ui.stop_video_motion();
    ui.error
        .set(Some("Monotonic playback clock is unavailable".into()));
}

fn enable_pan(
    ui: Ui,
    viewport: zoom_tool::Div,
) -> (impl Fn(web_sys::MouseEvent) + Copy, Signal<bool>) {
    let drag = RwSignal::new(None::<(i16, i32, i32, i32, i32)>);
    let motion = window_event_listener(ev::mousemove, move |e| {
        if let Some((button, x, y, left, top)) = drag.get_untracked() {
            let mask = if button == 0 { 1 } else { 4 };
            if e.buttons() & mask == 0
                || (button == 0 && ui.studio.tool.get_untracked() != CanvasTool::Hand)
            {
                drag.set(None);
            } else if let Some(el) = viewport.get_untracked() {
                el.set_scroll_left(left.saturating_add(x.saturating_sub(e.client_x())));
                el.set_scroll_top(top.saturating_add(y.saturating_sub(e.client_y())));
            }
        }
    });
    let release = window_event_listener(ev::mouseup, move |e| {
        if drag
            .get_untracked()
            .is_some_and(|(button, ..)| e.button() == button)
        {
            drag.set(None);
        }
    });
    let blur = window_event_listener(ev::blur, move |_| drag.set(None));
    Effect::new(move |_| {
        ui.route.get();
        ui.studio.zoom.get();
        ui.studio.tool.get();
        ui.studio.source_generation.get();
        drag.set(None);
    });
    on_cleanup(move || {
        motion.remove();
        release.remove();
        blur.remove();
    });
    let begin = move |e: web_sys::MouseEvent| {
        if e.button() != 1
            && !(e.button() == 0 && ui.studio.tool.get_untracked() == CanvasTool::Hand)
        {
            return;
        }
        if ui.studio.zoom.get_untracked() > 100
            && !ui.closing.get_untracked()
            && let Some(el) = viewport.get_untracked()
        {
            e.prevent_default();
            ui.studio.roi_drag.set(None);
            drag.set(Some((
                e.button(),
                e.client_x(),
                e.client_y(),
                el.scroll_left(),
                el.scroll_top(),
            )));
        }
    };
    (begin, Signal::derive(move || drag.get().is_some()))
}

#[component]
pub(crate) fn Preview(ui: Ui, #[prop(optional)] editor: bool) -> impl IntoView {
    let viewport = NodeRef::<leptos::html::Div>::new();
    let (begin_pan, panning) = enable_pan(ui, viewport);
    let timeline = NodeRef::<leptos::html::Input>::new();
    let zoom_presets = || zoom_tool::PRESETS.into_iter().chain([3200, zoom_tool::MAX]);
    let hover = ScrubPreview::new(ui);
    let pan = move |x: i32, y: i32| {
        ui.studio.roi_drag.set(None);
        if let Some(element) = viewport.get_untracked() {
            element.set_scroll_left(element.scroll_left().saturating_add(x));
            element.set_scroll_top(element.scroll_top().saturating_add(y));
        }
    };
    let timeline_style = move || {
        let duration = ui.duration().unwrap_or(60_000).max(1);
        let percent = |position: u64| position.min(duration) as f64 / duration as f64 * 100.0;
        ui.config.with(|c| {
            format!(
                "--playhead:{}%;--range-in:{}%;--range-out:{}%",
                percent(ui.time.get()),
                percent(if editor {
                    ui.studio.timeline_in.get()
                } else {
                    c.start_ms
                }),
                percent(if editor {
                    ui.studio.timeline_out.get().unwrap_or(duration)
                } else {
                    c.end_ms.unwrap_or(duration)
                })
            )
        })
    };
    let disabled = move || !ui.preview_controls_available();
    let timeline_style = Signal::derive(timeline_style);
    let disabled = Signal::derive(disabled);
    let stage = view! {
        <div class="preview-shell" class:has-rulers=move ||editor&&ui.studio.show_rulers.get()
            dir="ltr" aria-busy=move ||if ui.preview_busy.get()||ui.studio.initial.get(){"true"}else{"false"}
            data-native-video=move ||ui.studio.native_video_ready.get().to_string()
            data-displayed-time-ms=move || ui.studio.transport.with(|transport| transport.displayed()).map(|time| time.to_string())
            data-frame-duration-ms=move || ui.studio.frame_duration.get().map(|duration| duration.to_string())>
            <Show when=move || (editor||ui.review_source_linked())&&!ui.preview_url.get().is_empty() fallback=move ||view! {
                <button type="button" id="preview-empty-open" class="preview-empty"
                    aria-label=if editor { "Open a video to preview" } else { "Link the original video to preview" }
                    disabled=move || ui.busy.get() || ui.closing.get()
                    on:click=move |_| if editor { ui.open_video(); } else { ui.pick_source(); }>
                    <svg viewBox="0 0 48 48" aria-hidden="true"><rect x="7" y="12" width="34" height="24" rx="3"/><path d="m20 18 10 6-10 6z"/></svg>
                    <strong>"No frame to display"</strong><p>{if editor {"Click, open, or drop a video to preview it."} else {"Click to link the original video."}}</p>
                </button>
            }>
                <div class="preview-viewport" class:zoomed={move || ui.studio.zoom.get() > 100} class:panning=move ||panning.get() node_ref=viewport tabindex="0" role="region" aria-label="Source frame viewport"
                    on:wheel=move |e|zoom_tool::wheel(ui,viewport,e) on:mousedown=begin_pan
                    on:auxclick={move |e| if e.button()==1 && ui.studio.zoom.get_untracked()>100 { e.prevent_default(); }}>
                    <RoiCanvas ui editor viewport panning/>
                </div>
            </Show>
            {editor.then(||view! { <crate::rulers::Rulers ui viewport/> })}
            <Show when=move ||!ui.studio.loading_video.get() && (ui.studio.initial.get() || ui.preview_busy.get() && !ui.studio.playing.get() && !ui.studio.scrubbing.get())>
                <span class="preview-loading" role="status">"Decoding frame…"</span>
            </Show>
            {editor.then(||view! { <crate::extract::FocusHud ui/> })}
        </div>
    }.into_any();
    view! {
        {if editor {view! {
            <crate::extract::VideoStage>
                <div class="stage-body">{stage}</div>
            </crate::extract::VideoStage>
        }.into_any()} else {stage}}
        {editor.then(||view! {
            <Show when=move ||ui.studio.loading_video.get()>
                <div id="video-drop-loader" class="drop-spinner-bar" role="status" aria-live="polite">
                    <span class="drop-spinner" aria-hidden="true">
                        {(0..8).map(|_|view!{<span class="spinner-dot"></span>}).collect_view()}
                    </span>
                    "Loading video and decoding preview frame…"
                </div>
            </Show>
        })}
        <crate::player_transport::PlayerTransport
            ui
            editor
            timeline
            hover
            timeline_style
            disabled
            speed=view! { <PlaybackSpeed ui editor/> }.into_any()
        />
        {editor.then(||view! { <crate::timeline_editor::TimelineEditor ui/> }.into_any())}
        {view! {
        <div class="stage-options">
        <div class="button-row preview-controls" role="group" aria-label="Preview navigation">
            <label>"Zoom"<span class="preview-zoom-control"
                on:dblclick=move |e| {
                    e.prevent_default();
                    if let Some(el) = e.current_target().and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                        && let Ok(Some(inp)) = el.query_selector(".preview-zoom-input")
                    {
                        let _ = inp.dyn_into::<web_sys::HtmlElement>().map(|h| h.focus());
                    }
                }>
                {
                    let zoom_editing = RwSignal::new(false);
                    let zoom_draft = RwSignal::new(String::new());
                    let zoom_input_ref = NodeRef::<leptos::html::Input>::new();
                    let open_zoom_edit = move || {
                        let initial = if ui.studio.fit_mode.get_untracked() {
                            "fit".to_owned()
                        } else {
                            format!("{}", ui.studio.zoom.get_untracked())
                        };
                        zoom_draft.set(initial);
                        zoom_editing.set(true);
                        request_animation_frame(move || {
                            if let Some(el) = zoom_input_ref.get_untracked() {
                                let _ = el.focus();
                                el.select();
                            }
                        });
                    };
                    let commit_zoom_edit = move || {
                        if !zoom_editing.get_untracked() {
                            return;
                        }
                        let raw = zoom_draft.get_untracked();
                        zoom_editing.set(false);
                        let trimmed = raw.trim().to_ascii_lowercase();
                        if trimmed.is_empty() {
                            return;
                        }
                        if trimmed == "fit" {
                            ui.studio.fit_view();
                            return;
                        }
                        let num = trimmed.trim_end_matches('%').trim();
                        if let Ok(parsed) = num.parse::<f64>()
                            && parsed.is_finite()
                        {
                            let clamped = parsed.round().clamp(zoom_tool::MIN as f64, zoom_tool::MAX as f64) as u32;
                            ui.studio.set_zoom_percent(clamped);
                        } else {
                            ui.push_notice("Enter a zoom percentage (1–10000%) or 'fit'.");
                        }
                    };
                    view! {
                        <select id={editor.then_some("preview-zoom")} aria-label="Preview zoom"
                            hidden=move || zoom_editing.get()
                            title=move || if ui.studio.fit_mode.get() { "Fit · 100% (double-click to type)" } else { "Double-click or press F2 to type a zoom percentage" }
                            data-tooltip="Double-click or press F2 to type a zoom percentage (1–10000% or fit)"
                            on:dblclick=move |e| {
                                e.prevent_default();
                                e.stop_propagation();
                                open_zoom_edit();
                            }
                            on:keydown=move |e| {
                                if e.key() == "F2" || (e.key() == "Enter" && !e.ctrl_key() && !e.alt_key()) {
                                    e.prevent_default();
                                    e.stop_propagation();
                                    open_zoom_edit();
                                }
                            }
                            on:change=move |e| match event_target_value(&e).as_str() {
                                "fit" => ui.studio.fit_view(),
                                value => if let Ok(value) = value.parse::<u32>() && (zoom_tool::MIN..=zoom_tool::MAX).contains(&value) {
                                    ui.studio.set_zoom_percent(value);
                                },
                            }>
                            <option value="fit" prop:selected=move ||ui.studio.fit_mode.get()>"Fit"</option>
                            {zoom_presets().map(|value| view! {
                                <option value=value.to_string() prop:selected=move ||!ui.studio.fit_mode.get() && ui.studio.zoom.get() == value>{format!("{value}%")}</option>
                            }).collect_view()}
                            {move || {
                                let value = ui.studio.zoom.get();
                                (!ui.studio.fit_mode.get() && !zoom_presets().any(|preset| preset == value)).then(||view! {
                                    <option value=value.to_string() selected=true>{format!("{value}%")}</option>
                                })
                            }}
                        </select>
                        <Show when=move || zoom_editing.get() fallback=move || view! {
                            <span class="preview-zoom-value mono" aria-hidden="true"
                                on:dblclick=move |e| {
                                    e.prevent_default();
                                    e.stop_propagation();
                                    open_zoom_edit();
                                }>
                                {move || if ui.studio.fit_mode.get() { "Fit · 100%".to_owned() } else { format!("{}%", ui.studio.zoom.get()) }}
                            </span>
                        }>
                            <input id={editor.then_some("preview-zoom-input")}
                                node_ref=zoom_input_ref
                                type="text"
                                class="preview-zoom-input mono"
                                aria-label="Custom preview zoom percentage"
                                spellcheck="false"
                                autocomplete="off"
                                prop:value=move || zoom_draft.get()
                                on:input=move |e| zoom_draft.set(event_target_value(&e))
                                on:keydown=move |e| {
                                    e.stop_propagation();
                                    match e.key().as_str() {
                                        "Enter" => {
                                            e.prevent_default();
                                            commit_zoom_edit();
                                        }
                                        "Escape" => {
                                            e.prevent_default();
                                            zoom_editing.set(false);
                                        }
                                        _ => {}
                                    }
                                }
                                on:blur=move |_| commit_zoom_edit()/>
                        </Show>
                    }
                }
            </span></label>
            <button aria-label="Pan preview left" disabled=move ||ui.studio.fit_mode.get() || ui.studio.zoom.get()<=100 on:click=move |_|pan(-120,0)>"Left"</button>
            <button aria-label="Pan preview right" disabled=move ||ui.studio.fit_mode.get() || ui.studio.zoom.get()<=100 on:click=move |_|pan(120,0)>"Right"</button>
            <button aria-label="Pan preview up" disabled=move ||ui.studio.fit_mode.get() || ui.studio.zoom.get()<=100 on:click=move |_|pan(0,-120)>"Up"</button>
            <button aria-label="Pan preview down" disabled=move ||ui.studio.fit_mode.get() || ui.studio.zoom.get()<=100 on:click=move |_|pan(0,120)>"Down"</button>
            {(!editor).then(||view! { <button title="Reset zoom (Ctrl+0)" on:click=move |_|ui.change_zoom(0)>"Reset view"</button> })}
            {editor.then(||view! {
                <button id="focus-mode-toggle" aria-pressed=move ||ui.studio.focus_mode.get().to_string()
                    title="Fullscreen focus mode (`)" on:click=move |_|ui.toggle_focus_mode()>"Focus"</button>
            })}
        </div>
        {editor.then(||view! {<div class="canvas-options">
            <label class="check draw-mode" title="Draw exclusion instead of subtitle region (E)"><input type="checkbox" prop:checked=move ||ui.studio.exclusion_mode.get() on:change=move |_|ui.toggle_exclusion_mode()/><span>"Exclude region"</span></label>
            <label class="check guides-toggle" title="Toggle guides (G)"><input type="checkbox" prop:checked=move ||ui.studio.guides.get() on:change=move |_|ui.toggle_guides()/><span>"Guides"</span></label>
        </div>})}
        </div>
        }.into_any()}
    }.into_any()
}

#[component]
fn PlaybackSpeed(ui: Ui, editor: bool) -> impl IntoView {
    const PRESETS: [f64; 9] = [0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 2.0, 4.0, 10.0];
    let open = RwSignal::new(false);
    let trigger = NodeRef::<leptos::html::Button>::new();
    let control = NodeRef::<leptos::html::Div>::new();
    let slider = NodeRef::<leptos::html::Input>::new();
    Effect::new(move |_| {
        if open.get()
            && let Some(slider) = slider.get()
        {
            let _ = slider.focus();
        }
    });
    let close = move || {
        open.set(false);
        if let Some(trigger) = trigger.get_untracked() {
            let _ = trigger.focus();
        }
    };
    let outside = window_event_listener(ev::pointerdown, move |e| {
        if open.get_untracked()
            && let Some(control) = control.get_untracked()
            && !e
                .target()
                .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
                .is_some_and(|target| control.contains(Some(&target)))
        {
            open.set(false);
        }
    });
    on_cleanup(move || outside.remove());
    Effect::new(move |_| {
        ui.route.get();
        if !ui.preview_controls_available() || open.get_untracked() {
            open.set(false);
        }
    });
    view! {
        <div class="speed-control" node_ref=control on:keydown=move |e| {
            if e.key() == "Escape" && open.get_untracked() {
                e.prevent_default();
                e.stop_propagation();
                close();
            }
        }>
            <button id={editor.then_some("playback-rate")} type="button" class="speed-trigger" aria-haspopup="dialog"
                node_ref=trigger aria-controls={editor.then_some("speed-popover")} aria-expanded=move ||open.get().to_string()
                title="Playback speed (0.1× to 10×)" aria-label=move ||format!("Playback speed: {}",format_playback_rate(ui.studio.playback_rate.get()))
                disabled=move ||!ui.preview_controls_available() on:click=move |_|open.update(|value|*value = !*value)>
                {move ||format_playback_rate(ui.studio.playback_rate.get())}
            </button>
            <Show when=move ||open.get()>
                <div id={editor.then_some("speed-popover")} class="speed-popover" role="dialog" aria-label="Playback speed">
                    <div class="speed-heading"><strong>"Playback speed"</strong>
                        <span id={editor.then_some("playback-rate-value")} class="mono">{move ||format_playback_rate(ui.studio.playback_rate.get())}</span>
                    </div>
                    <input id={editor.then_some("playback-rate-slider")} class="speed-slider" type="range" min="0.1" max="10" step="0.05"
                        node_ref=slider aria-label="Playback speed slider" aria-valuetext=move ||format_playback_rate(ui.studio.playback_rate.get())
                        prop:value=move ||format!("{:.2}",ui.studio.playback_rate.get())
                        style=move ||format!("--speed-pct:{}%",(ui.studio.playback_rate.get()-0.1)/9.9*100.0)
                        on:input=move |event|if let Ok(rate)=event_target_value(&event).parse() { ui.set_playback_rate(rate); }/>
                    <div class="speed-ticks mono" aria-hidden="true">
                        {[0.1, 1.0, 2.0, 5.0, 10.0].into_iter().map(|rate| view! {
                            <span style:left=format!("{}%",(rate-0.1)/9.9*100.0)>{format_playback_rate(rate)}</span>
                        }).collect_view()}
                    </div>
                    <div class="speed-presets" role="group" aria-label="Preset speeds">
                        {PRESETS.into_iter().map(|rate|view! {
                            <button type="button" aria-pressed=move ||(ui.studio.playback_rate.get() == rate).to_string()
                                on:click=move |_|{ui.set_playback_rate(rate);close();}>{format_playback_rate(rate)}</button>
                        }).collect_view()}
                    </div>
                </div>
            </Show>
        </div>
    }
}
