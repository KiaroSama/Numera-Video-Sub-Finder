use crate::{helpers, ipc, state::Ui};
use gloo_timers::callback::Timeout;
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
    let time = video.current_time() * 1000.0;
    (time.is_finite() && time >= 0.0).then_some(time.round() as u64)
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
    if !playback_rate(ui, &video) {
        fallback(ui);
        return false;
    }
    let time = ui.time.get_untracked();
    let seconds = time as f64 / 1000.0;
    if video.ended() || (video.current_time() - seconds).abs() > 0.150 {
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
    let ready = move |_| {
        if route_matches(ui, editor, false)
            && let Some(video) = video_ref.get_untracked()
            && video.ready_state() >= 2
            && video.current_src() == video.src()
        {
            ui.studio.native_video_ready.set(true);
        }
    };
    Effect::new(move |_| {
        if route_matches(ui, editor, true) {
            ui.studio.native_video_ready.set(false);
        }
    });
    view! {
        <video class="source-video"
            class:visible=move || route_matches(ui, editor, true) && ui.studio.native_video_ready.get()
                && (ui.studio.native_playing.get() || ui.studio.scrubbing.get())
            node_ref=video_ref src=move ||url.get() muted=move ||!ui.studio.audio_enabled.get()
            prop:muted=move ||!ui.studio.audio_enabled.get() playsinline=true preload="metadata" aria-hidden="true"
            on:loadedmetadata=move |_| {
                if let Some(video) = video_ref.get_untracked() && video.ready_state() == 1 {
                    video.set_current_time(ui.time.get_untracked() as f64 / 1000.0);
                }
            }
            on:loadeddata=ready on:canplay=ready
            on:error=move |_| {
                if route_matches(ui, editor, false) && url.get_untracked().is_some() {
                    fallback(ui);
                }
            }></video>
    }
}

const THUMBNAIL_LIMIT: usize = 48;

type Hover = (u64, f64);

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

    fn insert(&mut self, time: u64, url: String) {
        self.0.push_front((time, url));
        if self.0.len() > THUMBNAIL_LIMIT
            && let Some((_, url)) = self.0.pop_back()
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
    image: RwSignal<Option<String>>,
    cache: StoredValue<Thumbnails>,
    timer: StoredValue<Option<Timeout>, LocalStorage>,
    request: RwSignal<Option<u64>>,
    loading: RwSignal<bool>,
}

impl ScrubPreview {
    pub(crate) fn new(ui: Ui) -> Self {
        let this = Self {
            hover: RwSignal::new(None),
            image: RwSignal::new(None),
            cache: StoredValue::new(Thumbnails::default()),
            timer: StoredValue::new_local(None),
            request: RwSignal::new(None),
            loading: RwSignal::new(false),
        };
        Effect::new(move |_| {
            ui.studio.source_generation.get();
            ui.route.get();
            this.leave();
            this.cache.set_value(Thumbnails::default());
        });
        this
    }

    pub(crate) fn leave(self) {
        self.hover.set(None);
        self.image.set(None);
        self.request.set(None);
        self.loading.set(false);
        self.timer.set_value(None);
    }

    pub(crate) fn move_to(self, ui: Ui, e: web_sys::PointerEvent, track: NodeRef<html::Input>) {
        let Some((track, duration)) = track.get_untracked().zip(ui.duration()) else {
            return;
        };
        if e.pointer_type() == "touch" || !ui.preview_controls_available() || duration < 2 {
            self.leave();
            return;
        }
        let rect = track.get_bounding_client_rect();
        if rect.width() <= 0.0 {
            return;
        }
        let fraction = ((f64::from(e.client_x()) - rect.left()) / rect.width()).clamp(0.0, 1.0);
        let time = (fraction * (duration - 1) as f64).round() as u64;
        let step = (duration / 240).max(250);
        let at = time / step * step;
        self.hover
            .set(Some((time, (fraction * 100.0).clamp(8.0, 92.0))));
        if self.request.get_untracked() == Some(at) {
            return;
        }
        self.request.set(Some(at));
        let cached = self.cache.try_update_value(|cache| cache.get(at)).flatten();
        let missing = cached.is_none();
        self.image.set(cached);
        self.loading.set(missing);
        self.timer.set_value(None);
        if missing {
            self.queue(ui, ui.studio.source_generation.get_untracked(), at);
        }
    }

    fn queue(self, ui: Ui, generation: u64, at: u64) {
        self.timer.set_value(Some(Timeout::new(35, move || {
            let Some(token) = ui
                .source
                .with_untracked(|s| s.as_ref().map(|s| s.token.clone()))
            else {
                return;
            };
            spawn_local(async move {
                let result = ipc::preview_thumbnail(&token, at).await;
                let current = ui.studio.source_generation.try_get_untracked() == Some(generation)
                    && self.request.try_get_untracked() == Some(Some(at));
                if current {
                    self.loading.set(false);
                }
                if let Ok(frame) = result {
                    if current
                        && self.cache.try_update_value(|cache| {
                            if cache.get(at).is_some() {
                                return false;
                            }
                            cache.insert(at, frame.url.clone());
                            true
                        }) == Some(true)
                    {
                        self.image.set(Some(frame.url));
                    } else {
                        let _ = web_sys::Url::revoke_object_url(&frame.url);
                    }
                }
            });
        })));
    }

    pub(crate) fn view(self, editor: bool) -> impl IntoView {
        view! {
            <Show when=move ||self.hover.get().is_some()>
                <div id={editor.then_some("scrub-preview")} class="scrub-preview" aria-hidden="true"
                    style:left=move || self.hover.get().map(|(_, left)|format!("clamp(min(85px, 50%), {left:.2}%, max(calc(100% - 85px), 50%))"))>
                    {move || self.image.get().map(|src|view! {<img class="scrub-preview-img" src=src alt="" draggable="false"/>})}
                    <span class="scrub-preview-time mono">{move || self.hover.get().map(|(time, _)|helpers::time_label(time))}</span>
                    <span class="sr-only">{move || if self.loading.get() { "Loading thumbnail" } else if self.image.get().is_none() { "Thumbnail unavailable" } else { "" }}</span>
                </div>
            </Show>
        }
    }
}
