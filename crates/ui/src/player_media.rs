use crate::{
    helpers, ipc,
    state::Ui,
    thumbnail_queue::{ThumbnailDisplay, ThumbnailQueue},
    transport,
};
use gloo_timers::callback::{Interval, Timeout};
use leptos::{html, prelude::*};
use std::collections::VecDeque;
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::HtmlVideoElement;

pub(crate) type VideoRef = NodeRef<html::Video>;

fn route_matches(ui: Ui, editor: bool, tracked: bool) -> bool {
    let route = if tracked {
        ui.route.get()
    } else {
        ui.route.get_untracked()
    };
    route == if editor { "Extract" } else { "Review" }
}

pub(crate) fn active_video(ui: Ui) -> Option<HtmlVideoElement> {
    let video = match ui.route.get_untracked().as_str() {
        "Extract" => ui.studio.extract_video,
        "Review" => ui.studio.review_video,
        _ => return None,
    };
    video.get_untracked()
}

pub(crate) fn pause(ui: Ui) -> Option<u64> {
    let was_native = ui.studio.native_playing.get_untracked();
    ui.studio.native_playing.set(false);
    let time = was_native
        .then(|| active_video(ui).as_ref().and_then(video_time))
        .flatten();
    for reference in [ui.studio.extract_video, ui.studio.review_video] {
        if let Some(video) = reference.get_untracked() {
            let _ = video.pause();
        }
    }
    time
}

fn video_time(video: &HtmlVideoElement) -> Option<u64> {
    transport::media_time_ms(video.current_time())
}

// A paused webview can report a seek target before decoding the frame at that time.
const NATIVE_SCRUB_GRACE_MS: u32 = 80;

fn native_scrub_usable(ui: Ui, video: &HtmlVideoElement, time: u64) -> bool {
    let Some((generation, painted_at, at)) = ui.studio.native_scrub_frame.get_untracked() else {
        return false;
    };
    video.ready_state() >= 2
        && generation == ui.studio.source_generation.get_untracked()
        && (at == time && !video.seeking()
            || web_sys::window()
                .and_then(|window| window.performance())
                .is_some_and(|clock| clock.now() - painted_at <= f64::from(NATIVE_SCRUB_GRACE_MS)))
}

fn scrub_native(ui: Ui, time: u64) -> bool {
    if !ui.studio.native_video_ready.get_untracked() {
        return false;
    }
    let Some(video) = active_video(ui) else {
        return false;
    };
    if video_time(&video) != Some(time) {
        video.set_current_time(time as f64 / 1000.0);
    }
    native_scrub_usable(ui, &video, time)
}

fn playback_rate(ui: Ui, video: &HtmlVideoElement) -> bool {
    let rate = ui.studio.playback_rate.get_untracked();
    video.playback_rate() == rate
        || js_sys::Reflect::set(
            video.as_ref(),
            &JsValue::from_str("playbackRate"),
            &JsValue::from_f64(rate),
        )
        .unwrap_or(false)
}

fn fallback(ui: Ui) {
    pause(ui);
    ui.studio.native_video_ready.set(false);
    if ui.studio.scrubbing.get_untracked() {
        ui.scrub(ui.time.get_untracked());
    }
}

pub(crate) fn start(ui: Ui) -> bool {
    if !ui.studio.native_video_ready.get_untracked()
        || ui
            .studio
            .transport
            .with_untracked(|transport| transport.waiting_for_step())
    {
        return false;
    }
    let Some(video) = active_video(ui) else {
        return false;
    };
    video.set_muted(!ui.studio.audio_enabled.get_untracked());
    video.set_volume(ui.studio.volume.get_untracked().clamp(0.0, 1.0));
    if !playback_rate(ui, &video) {
        fallback(ui);
        return false;
    }
    let time = ui.time.get_untracked();
    let seconds = time as f64 / 1000.0;
    if transport::native_seek_required(video.current_time(), time, video.ended()) {
        video.set_current_time(seconds);
    }
    let Ok(play) = video.play() else {
        fallback(ui);
        return false;
    };
    ui.studio.native_playing.set(true);
    ui.studio
        .transport
        .update(|transport| transport.follow_native(time));
    let generation = ui.studio.source_generation.get_untracked();
    let route = ui.route.get_untracked();
    spawn_local(async move {
        if JsFuture::from(play).await.is_err()
            && ui.studio.source_generation.try_get_untracked() == Some(generation)
            && ui.route.try_get_untracked().as_ref() == Some(&route)
            && ui.studio.native_playing.get_untracked()
            && video.paused()
        {
            fallback(ui);
        }
    });
    true
}

pub(crate) fn tick(ui: Ui, end: u64) -> bool {
    if !ui.studio.native_playing.get_untracked() && !start(ui) {
        return false;
    }
    let Some(video) = active_video(ui) else {
        fallback(ui);
        return false;
    };
    if !playback_rate(ui, &video) {
        fallback(ui);
        return false;
    }
    if !video.seeking()
        && let Some(time) = video_time(&video)
    {
        if video.ended() || time >= end {
            ui.seek(end);
        } else if time != ui.time.get_untracked() {
            ui.studio
                .transport
                .update(|transport| transport.follow_native(time));
            ui.time.set(time);
        }
    }
    true
}

pub(crate) fn sync_volume(ui: Ui) {
    let muted = !ui.studio.audio_enabled.get_untracked();
    let vol = ui.studio.volume.get_untracked().clamp(0.0, 1.0);
    for reference in [ui.studio.extract_video, ui.studio.review_video] {
        if let Some(video) = reference.get_untracked() {
            video.set_muted(muted);
            video.set_volume(vol);
        }
    }
}

impl Ui {
    pub(crate) fn seek(self, time: u64) {
        self.seek_preserving(time, false);
    }

    pub(crate) fn resume_playback(self) {
        let Some(now) = web_sys::window()
            .and_then(|window| window.performance())
            .map(|clock| clock.now())
            .filter(|now| now.is_finite() && *now >= 0.0)
            .map(|now| now as u64)
        else {
            return;
        };
        if !self.preview_controls_available() || !self.duration().is_some_and(|end| end > 1) {
            return;
        }
        let end = self.duration().unwrap_or(0).saturating_sub(1);
        let position = self.time.get_untracked().min(end);
        self.studio.transport.update(|transport| {
            transport.play(
                now,
                position,
                self.config.with_untracked(|c| c.start_ms),
                end,
            );
        });
        self.studio.scrubbing.set(false);
        self.studio.playing.set(true);
        if !start(self) {
            self.pump_preview();
        }
    }

    pub(crate) fn seek_preserving(self, time: u64, resume: bool) {
        if self.closing.get_untracked()
            || (self.route.get_untracked() == "Review" && !self.review_source_linked())
        {
            return;
        }
        let Some(source) = self.source.get_untracked() else {
            return;
        };
        let time = source
            .media
            .duration_ms
            .map_or(time, |duration| time.min(duration.saturating_sub(1)));
        pause(self);
        self.time.set(time);
        self.studio.scrubbing.set(false);
        self.studio
            .transport
            .update(|transport| transport.seek(time));
        if resume {
            self.resume_playback();
        } else {
            self.studio.playing.set(false);
            self.pump_preview();
        }
    }

    pub(crate) fn scrub(self, time: u64) {
        self.scrub_preserving(time);
    }

    pub(crate) fn scrub_preserving(self, time: u64) {
        if !self.preview_controls_available() {
            return;
        }
        let time = self
            .duration()
            .map_or(time, |duration| time.min(duration.saturating_sub(1)));
        if !self.studio.scrubbing.get_untracked() {
            pause(self);
            self.studio.playing.set(false);
            self.studio.scrubbing.set(true);
        }
        self.time.set(time);
        if !scrub_native(self, time) {
            self.scrub_preview_frame(time);
        }
    }

    fn scrub_preview_frame(self, time: u64) {
        // The transport keeps one JPEG decode in flight and only queues the latest position.
        self.studio
            .transport
            .update(|transport| transport.scrub(time));
        self.pump_preview();
    }

    pub(crate) fn pump_preview(self) {
        if self.closing.get_untracked()
            || self.preview_busy.get_untracked()
            || self.studio.initial.get_untracked()
        {
            return;
        }
        let Some(source) = self.source.get_untracked() else {
            return;
        };
        if self.route.get_untracked() == "Review" && !self.review_source_linked() {
            return;
        }
        let Some(request) = self
            .studio
            .transport
            .try_update(|transport| transport.take_request(&source.token))
            .flatten()
        else {
            return;
        };
        self.preview_busy.set(true);
        self.preview_generation
            .update(|generation| *generation += 1);
        let generation = self.preview_generation.get_untracked();
        spawn_local(async move {
            let preview =
                ipc::preview(&request.source, request.at_ms, request.step, request.fast()).await;
            let preview = match preview {
                Ok(frame) => decode_frame(frame).await,
                Err(error) => Err(error),
            };
            if self.preview_url.is_disposed() {
                if let Ok((frame, _)) = preview {
                    let _ = web_sys::Url::revoke_object_url(&frame.url);
                }
                return;
            }
            let token = self
                .source
                .with_untracked(|source| source.as_ref().map(|source| source.token.clone()));
            let token = (self.preview_generation.get_untracked() == generation)
                .then_some(token)
                .flatten();
            let completion = self
                .studio
                .transport
                .try_update(|transport| {
                    transport.finish(
                        &request,
                        token.as_deref(),
                        preview.as_ref().ok().map(|(frame, _)| frame.time_ms),
                    )
                })
                .unwrap_or_default();
            match preview {
                Ok((frame, decoded)) if completion.publish => {
                    let old = self.preview_url.get_untracked();
                    self.preview_url.set(frame.url);
                    // Keep the decoded image alive until the reactive src update paints.
                    request_animation_frame(move || drop(decoded));
                    self.studio.frame_duration.set(Some(frame.duration_ms));
                    if !self.studio.playing.get_untracked()
                        && !self.studio.scrubbing.get_untracked()
                    {
                        self.time.set(frame.time_ms);
                    }
                    if !old.is_empty() {
                        let _ = web_sys::Url::revoke_object_url(&old);
                    }
                }
                Ok((frame, _)) => {
                    let _ = web_sys::Url::revoke_object_url(&frame.url);
                }
                Err(error) if completion.current => {
                    self.studio.playing.set(false);
                    self.studio
                        .transport
                        .update(|transport| transport.stop_clock());
                    self.error.set(Some(error));
                }
                Err(_) => {}
            }
            if completion.released {
                self.preview_busy.set(false);
                if self.studio.initial.get_untracked() {
                    self.request_initial_frame();
                } else if self
                    .studio
                    .transport
                    .with_untracked(|transport| transport.has_pending())
                {
                    self.pump_preview();
                }
            }
        });
    }
}

async fn decode_frame(
    frame: ipc::SourceFrame,
) -> Result<(ipc::SourceFrame, web_sys::HtmlImageElement), String> {
    if let Ok(image) = web_sys::HtmlImageElement::new() {
        image.set_src(&frame.url);
        if JsFuture::from(image.decode()).await.is_ok() {
            return Ok((frame, image));
        }
    }
    let _ = web_sys::Url::revoke_object_url(&frame.url);
    Err("Could not decode the preview image".into())
}

#[component]
pub(crate) fn SourceVideo(ui: Ui, editor: bool) -> impl IntoView {
    let video_ref = if editor {
        ui.studio.extract_video
    } else {
        ui.studio.review_video
    };
    let url = Memo::new(move |_| {
        if route_matches(ui, editor, true) {
            ui.source
                .with(|s| ipc::media_stream_url(&s.as_ref()?.token))
        } else {
            None
        }
    });
    let scrub_visible = RwSignal::new(false);
    let ready = move |_| {
        if route_matches(ui, editor, false)
            && let Some(video) = video_ref.get_untracked()
            && video.ready_state() >= 2
            && video.current_src() == video.src()
        {
            if !ui.studio.native_video_ready.get_untracked() {
                ui.studio.native_video_ready.set(true);
            }
            if !video.seeking()
                && let Some(at) = video_time(&video)
                && let Some(clock) = web_sys::window().and_then(|window| window.performance())
            {
                ui.studio.native_scrub_frame.set(Some((
                    ui.studio.source_generation.get_untracked(),
                    clock.now(),
                    at,
                )));
                if ui.studio.scrubbing.get_untracked() && at == ui.time.get_untracked() {
                    scrub_visible.set(true);
                    ui.studio
                        .transport
                        .update(|transport| transport.follow_native(at));
                }
            }
        }
    };
    Effect::new(move |_| {
        url.get();
        if route_matches(ui, editor, true) {
            ui.studio.native_video_ready.set(false);
            ui.studio.native_scrub_frame.set(None);
        }
    });
    let watchdog = StoredValue::new_local(None::<Interval>);
    Effect::new(move |_| {
        let native = route_matches(ui, editor, true) && ui.studio.native_video_ready.get();
        watchdog.set_value(None);
        if !native || !ui.studio.scrubbing.get() {
            // Keep the last native frame until the lossless still replaces it.
            if !native || !ui.preview_busy.get() {
                scrub_visible.set(false);
            }
            return;
        }
        let check = move || {
            if !route_matches(ui, editor, false) || !ui.studio.scrubbing.get_untracked() {
                return;
            }
            let time = ui.time.get_untracked();
            let usable = video_ref
                .get_untracked()
                .is_some_and(|video| native_scrub_usable(ui, &video, time));
            if scrub_visible.get_untracked() && !usable {
                scrub_visible.set(false);
                ui.scrub_preview_frame(time);
            } else if usable && !scrub_visible.get_untracked() {
                scrub_visible.set(true);
            }
        };
        check();
        watchdog.set_value(Some(Interval::new(NATIVE_SCRUB_GRACE_MS / 2, check)));
    });
    view! {
        <video class="source-video"
            class:visible=move || route_matches(ui, editor, true) && ui.studio.native_video_ready.get()
                && (ui.studio.native_playing.get() || (scrub_visible.get() && (ui.studio.scrubbing.get() || ui.preview_busy.get())))
            node_ref=video_ref src=move ||url.get() muted=move ||!ui.studio.audio_enabled.get()
            prop:muted=move ||!ui.studio.audio_enabled.get() playsinline=true preload="metadata" aria-hidden="true"
            on:loadedmetadata=move |_| {
                if let Some(video) = video_ref.get_untracked() && video.ready_state() == 1 {
                    video.set_current_time(ui.time.get_untracked() as f64 / 1000.0);
                }
            }
            on:loadeddata=ready on:canplay=ready on:seeked=ready
            on:error=move |_| {
                if route_matches(ui, editor, false) && url.get_untracked().is_some() {
                    fallback(ui);
                }
            }></video>
    }
}

const THUMBNAIL_LIMIT: usize = 48;

type Hover = (u64, f64);

#[derive(Clone)]
struct ThumbnailContext {
    generation: u64,
    route: String,
    token: String,
}

impl ThumbnailContext {
    fn current(&self, ui: Ui) -> bool {
        ui.studio.source_generation.try_get_untracked() == Some(self.generation)
            && ui.route.try_get_untracked().as_ref() == Some(&self.route)
    }
}

#[derive(Default)]
struct Thumbnails(VecDeque<(u64, String)>);

impl Thumbnails {
    fn get(&mut self, time: u64) -> Option<String> {
        let index = self.0.iter().position(|(key, _)| *key == time)?;
        let entry = self.0.remove(index)?;
        let url = entry.1.clone();
        self.0.push_front(entry);
        Some(url)
    }

    fn insert(&mut self, time: u64, url: String, displayed: Option<&str>) {
        self.0.push_front((time, url));
        if self.0.len() > THUMBNAIL_LIMIT
            && let Some(index) = self
                .0
                .iter()
                .rposition(|(_, url)| Some(url.as_str()) != displayed)
            && let Some((_, url)) = self.0.remove(index)
        {
            let _ = web_sys::Url::revoke_object_url(&url);
        }
    }
}

impl Drop for Thumbnails {
    fn drop(&mut self) {
        for (_, url) in &self.0 {
            let _ = web_sys::Url::revoke_object_url(url);
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct ScrubPreview {
    hover: RwSignal<Option<Hover>>,
    display: RwSignal<ThumbnailDisplay>,
    cache: StoredValue<Thumbnails>,
    timer: StoredValue<Option<Timeout>, LocalStorage>,
    requests: RwSignal<ThumbnailQueue>,
    context: StoredValue<Option<ThumbnailContext>>,
    ready: RwSignal<bool>,
}

impl ScrubPreview {
    pub(crate) fn new(ui: Ui) -> Self {
        let this = Self {
            hover: RwSignal::new(None),
            display: RwSignal::new(ThumbnailDisplay::default()),
            cache: StoredValue::new(Thumbnails::default()),
            timer: StoredValue::new_local(None),
            requests: RwSignal::new(ThumbnailQueue::default()),
            context: StoredValue::new(None),
            ready: RwSignal::new(false),
        };
        Effect::new(move |_| {
            ui.studio.source_generation.get();
            this.leave();
            this.requests.update(ThumbnailQueue::leave);
            this.display.set(ThumbnailDisplay::default());
            this.cache.set_value(Thumbnails::default());
        });
        Effect::new(move |_| {
            ui.route.get();
            this.leave();
            this.requests.update(ThumbnailQueue::leave);
        });
        Effect::new(move |_| {
            if this.ready.get() && !ui.studio.thumbnail_busy.get() {
                this.pump(ui);
            }
        });
        this
    }

    pub(crate) fn leave(self) {
        self.hover.set(None);
        self.requests.update(ThumbnailQueue::hide);
        self.context.set_value(None);
        self.ready.set(false);
        self.display.update(ThumbnailDisplay::hide);
        self.timer.set_value(None);
    }

    pub(crate) fn move_to(self, ui: Ui, e: web_sys::PointerEvent, track: NodeRef<html::Input>) {
        if e.pointer_type() == "touch" {
            self.leave();
        } else if let Some(track) = track.get_untracked() {
            let rect = track.get_bounding_client_rect();
            self.move_at_fraction(ui, (f64::from(e.client_x()) - rect.left()) / rect.width());
        }
    }

    pub(crate) fn move_at_fraction(self, ui: Ui, fraction: f64) {
        let Some(duration) = ui.duration().filter(|duration| *duration >= 2) else {
            self.leave();
            return;
        };
        if !fraction.is_finite() || !ui.preview_controls_available() {
            self.leave();
            return;
        }
        let fraction = fraction.clamp(0.0, 1.0);
        let time = (fraction * (duration - 1) as f64).round() as u64;
        let step = (duration / 240).max(250);
        let at = time / step * step;
        self.hover.set(Some((time, fraction * 100.0)));
        let cached = self.cache.try_update_value(|cache| cache.get(at)).flatten();
        if let Some(url) = cached {
            self.requests.update(|queue| queue.cached(at));
            self.display
                .update(|display| display.complete(true, Some(url)));
            self.ready.set(false);
            self.timer.set_value(None);
        } else {
            self.display.update(ThumbnailDisplay::request);
            if self.requests.try_update(|queue| queue.request(at)) == Some(true) {
                self.queue(ui);
            }
        }
    }

    pub(crate) fn position_at(self, fraction: f64) {
        self.hover.update(|hover| {
            if let Some((_, left)) = hover {
                *left = fraction.clamp(0.0, 1.0) * 100.0;
            }
        });
    }

    fn queue(self, ui: Ui) {
        if self.ready.get_untracked() || self.timer.with_value(Option::is_some) {
            return;
        }
        let Some(token) = ui
            .source
            .with_untracked(|s| s.as_ref().map(|s| s.token.clone()))
        else {
            self.leave();
            return;
        };
        let context = ThumbnailContext {
            generation: ui.studio.source_generation.get_untracked(),
            route: ui.route.get_untracked(),
            token,
        };
        self.context.set_value(Some(context.clone()));
        self.ready.set(false);
        self.timer.set_value(Some(Timeout::new(35, move || {
            self.timer.set_value(None);
            if context.current(ui) {
                self.ready.set(true);
            }
        })));
    }

    fn pump(self, ui: Ui) {
        if ui.studio.thumbnail_busy.get_untracked() {
            return;
        }
        let Some(context) = self.context.get_value() else {
            return;
        };
        if !context.current(ui) || !ui.preview_controls_available() {
            self.leave();
            return;
        }
        let Some(request) = self
            .requests
            .try_update(ThumbnailQueue::take_request)
            .flatten()
        else {
            self.ready.set(false);
            return;
        };
        self.ready.set(false);
        ui.studio.thumbnail_busy.set(true);
        spawn_local(async move {
            let result = ipc::preview_thumbnail(&context.token, request.at_ms).await;
            let completion = self
                .requests
                .try_update(|queue| queue.finish(request))
                .unwrap_or_default();
            let valid = completion.released && context.current(ui);
            let current = valid && completion.current;
            match result {
                Ok(frame) => {
                    if valid
                        && self.cache.try_update_value(|cache| {
                            if cache.get(request.at_ms).is_some() {
                                return false;
                            }
                            let displayed =
                                self.display.with_untracked(|display| display.image.clone());
                            cache.insert(request.at_ms, frame.url.clone(), displayed.as_deref());
                            true
                        }) == Some(true)
                    {
                        let _ = self
                            .display
                            .try_update(|display| display.complete(current, Some(frame.url)));
                    } else {
                        let _ = web_sys::Url::revoke_object_url(&frame.url);
                    }
                }
                Err(_) => {
                    let _ = self
                        .display
                        .try_update(|display| display.complete(current, None));
                }
            }
            // Both mounted preview routes share one native thumbnail worker.
            // Release even if this component was disposed while the IPC was running.
            let _ = ui.studio.thumbnail_busy.try_set(false);
        });
    }

    pub(crate) fn view(self, editor: bool) -> impl IntoView {
        view! {
            <Show when=move ||self.hover.get().is_some()>
                <div id={editor.then_some("scrub-preview")} class="scrub-preview" aria-hidden="true"
                    style:left=move || self.hover.get().map(|(_, left)|format!("clamp(min(85px, 50%), {left:.2}%, max(calc(100% - 85px), 50%))"))>
                    <img class="scrub-preview-img" src=move ||self.display.with(|display| display.image.clone()) hidden=move ||self.display.with(|display| display.image.is_none()) alt="" draggable="false"/>
                    <span class="scrub-preview-time mono">{move || self.hover.get().map(|(time, _)|helpers::time_label(time))}</span>
                    <span class="scrub-preview-state" hidden=move ||self.display.with(|display| display.image.is_some())>
                        {move ||if self.display.with(|display| display.loading) { "Loading thumbnail" } else { "Thumbnail unavailable" }}
                    </span>
                </div>
            </Show>
        }
    }
}
