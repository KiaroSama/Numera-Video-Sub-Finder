use crate::{
    state::Ui,
    timeline_edit::{self, DragKind},
    timeline_viewport::TimelineViewport,
    undo::RegionId,
};
use leptos::{ev, html, prelude::*};
use nvsf_core::{ExtractConfig, Rect, TimelineSegment};
use std::sync::Arc;
use wasm_bindgen::JsCast;
use web_sys::{MouseEvent, PointerEvent};

pub(crate) type Div = NodeRef<html::Div>;

pub(crate) fn seekable(ui: Ui) -> bool {
    ui.preview_controls_available() && ui.duration().is_some_and(|duration| duration > 0)
}

pub(crate) fn editable(ui: Ui) -> bool {
    seekable(ui) && !ui.active() && !ui.review_loading.get()
}

#[derive(Clone)]
struct ClipDrag {
    config: Arc<ExtractConfig>,
    index: usize,
    kind: DragKind,
    start_ms: u64,
    start_x: i32,
    generation: u64,
}

#[derive(Clone)]
struct RegionDrag {
    id: RegionId,
    orig: Rect,
    kind: DragKind,
    start_ms: u64,
    start_x: i32,
    generation: u64,
}

pub(crate) use crate::timeline_layers::{PlayheadDragMode, classify_playhead_drag};

#[derive(Clone)]
struct PlayheadDrag {
    generation: u64,
    start_x: i32,
    start_y: i32,
    start_span: u64,
    anchor_ms: u64,
    mode: PlayheadDragMode,
    was_playing: bool,
}

#[derive(Clone)]
enum Drag {
    Playhead(PlayheadDrag),
    Clip(ClipDrag),
    Region(RegionDrag),
}

fn shift_region_window(orig: Rect, kind: DragKind, delta_ms: i64, duration_ms: u64) -> Rect {
    let min_len = 50_u64.min(duration_ms.max(1));
    let s0 = orig.start_ms.unwrap_or(0) as i128;
    let e0 = orig.end_ms.unwrap_or(duration_ms).min(duration_ms) as i128;
    let dur = duration_ms.max(1) as i128;
    let d = i128::from(delta_ms);
    let (ns, ne) = match kind {
        DragKind::Move => {
            let len = (e0 - s0).max(i128::from(min_len));
            let s = (s0 + d).clamp(0, (dur - len).max(0));
            (s as u64, (s + len).min(dur) as u64)
        }
        DragKind::TrimStart => {
            let max_s = (e0 - i128::from(min_len)).max(0);
            ((s0 + d).clamp(0, max_s) as u64, e0.max(0) as u64)
        }
        DragKind::TrimEnd => {
            let min_e = (s0 + i128::from(min_len)).min(dur);
            (s0.max(0) as u64, (e0 + d).clamp(min_e, dur) as u64)
        }
    };
    orig.with_window(Some(ns), Some(ne)).unwrap_or(orig)
}

#[derive(Clone, Copy)]
pub(crate) struct Gestures {
    ui: Ui,
    bounds: Div,
    scroller: Div,
    viewport: RwSignal<TimelineViewport>,
    selected: RwSignal<Option<usize>>,
    razor: RwSignal<bool>,
    snap: RwSignal<bool>,
    drag: RwSignal<Option<Drag>>,
    active_pointer: RwSignal<Option<i32>>,
    mouse_active: RwSignal<bool>,
    draft: RwSignal<Option<(Vec<TimelineSegment>, usize)>>,
    region_draft: RwSignal<Option<(RegionId, Rect)>>,
    razor_consumed_ms: RwSignal<f64>,
}

impl Gestures {
    pub(crate) fn new(
        ui: Ui,
        bounds: Div,
        scroller: Div,
        viewport: RwSignal<TimelineViewport>,
        selected: RwSignal<Option<usize>>,
        razor: RwSignal<bool>,
        snap: RwSignal<bool>,
    ) -> Self {
        let this = Self {
            ui,
            bounds,
            scroller,
            viewport,
            selected,
            razor,
            snap,
            drag: RwSignal::new(None),
            active_pointer: RwSignal::new(None),
            mouse_active: RwSignal::new(false),
            draft: RwSignal::new(None),
            region_draft: RwSignal::new(None),
            razor_consumed_ms: RwSignal::new(f64::NEG_INFINITY),
        };
        let pointer_motion = window_event_listener(ev::pointermove, move |event| {
            if this.active_pointer.get_untracked() != Some(event.pointer_id()) {
                return;
            }
            if event.buttons() & 1 == 0 {
                this.finish();
                return;
            }
            this.update(event.client_x(), event.client_y());
        });
        let pointer_release = window_event_listener(ev::pointerup, move |event| {
            if this.active_pointer.get_untracked() == Some(event.pointer_id()) {
                this.update(event.client_x(), event.client_y());
                this.finish();
            }
        });
        // Synthetic MouseEvent fallback only when no real PointerEvent drag is active (WebDriver E2E).
        let mouse_motion = window_event_listener(ev::mousemove, move |event| {
            if this.mouse_active.get_untracked() && this.active_pointer.get_untracked().is_none() {
                if event.buttons() & 1 == 0 {
                    this.finish();
                    return;
                }
                this.update(event.client_x(), event.client_y());
            }
        });
        let mouse_release = window_event_listener(ev::mouseup, move |event| {
            if event.button() == 0
                && this.mouse_active.get_untracked()
                && this.active_pointer.get_untracked().is_none()
            {
                this.update(event.client_x(), event.client_y());
                this.finish();
            }
        });
        let cancel = window_event_listener(ev::pointercancel, move |event| {
            if this.active_pointer.get_untracked() == Some(event.pointer_id()) {
                this.cancel();
            }
        });
        let blur = window_event_listener(ev::blur, move |_| this.cancel());
        Effect::new(move |_| {
            ui.studio.source_generation.get();
            ui.route.get();
            this.cancel();
        });
        Effect::new(move |_| {
            let can_seek = seekable(ui);
            let can_edit = editable(ui);
            let should_cancel = ui.config.with(|config| {
                this.drag.with_untracked(|drag| match drag {
                    Some(Drag::Playhead(_)) => !can_seek,
                    Some(Drag::Clip(drag)) => !can_edit || config != drag.config.as_ref(),
                    Some(Drag::Region(_)) => !can_edit,
                    None => false,
                })
            });
            if should_cancel {
                this.cancel();
            }
        });
        on_cleanup(move || {
            pointer_motion.remove();
            pointer_release.remove();
            mouse_motion.remove();
            mouse_release.remove();
            cancel.remove();
            blur.remove();
        });
        this
    }

    pub(crate) fn playhead_mode(self) -> Option<PlayheadDragMode> {
        self.drag.with(|drag| match drag {
            Some(Drag::Playhead(p)) => Some(p.mode),
            _ => None,
        })
    }

    pub(crate) fn active(self) -> bool {
        self.drag.with(Option::is_some)
    }

    pub(crate) fn displayed(self, index: usize, original: TimelineSegment) -> TimelineSegment {
        self.draft.with(|draft| {
            draft
                .as_ref()
                .and_then(|(timeline, _)| timeline.get(index))
                .cloned()
                .unwrap_or(original)
        })
    }

    pub(crate) fn displayed_region(
        self,
        id: RegionId,
        fallback_start: u64,
        fallback_end: u64,
    ) -> (u64, u64) {
        self.region_draft.with(|draft| match draft {
            Some((cur, rect)) if *cur == id => (
                rect.start_ms.unwrap_or(0),
                rect.end_ms.unwrap_or(fallback_end),
            ),
            _ => (fallback_start, fallback_end),
        })
    }

    pub(crate) fn cancel(self) {
        let scrubbing = self.drag.with_untracked(|drag| match drag {
            Some(Drag::Playhead(p)) => Some((p.generation, p.was_playing)),
            _ => None,
        });
        self.drag.set(None);
        self.active_pointer.set(None);
        self.mouse_active.set(false);
        self.draft.set(None);
        self.region_draft.set(None);
        if let Some((generation, was_playing)) = scrubbing {
            self.finish_scrub(generation, was_playing);
        }
    }

    fn finish_scrub(self, generation: u64, was_playing: bool) {
        if self.ui.studio.source_generation.get_untracked() != generation
            || self.ui.route.get_untracked() != "Extract"
        {
            return;
        }
        if seekable(self.ui) {
            self.ui
                .seek_preserving(self.ui.time.get_untracked(), was_playing);
        } else {
            self.ui.studio.scrubbing.set(false);
        }
    }

    fn capture(event: &PointerEvent) {
        if let Some(element) = event
            .current_target()
            .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
        {
            let _ = element.set_pointer_capture(event.pointer_id());
        }
    }

    fn start_playhead(self, client_x: i32, client_y: i32) -> bool {
        if !seekable(self.ui) {
            return false;
        }
        if let Some(element) = self
            .bounds
            .get_untracked()
            .and_then(|bounds| bounds.query_selector(".ocr-timeline-ruler").ok().flatten())
            .and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok())
        {
            let _ = element.focus();
        }
        let at_ms = self
            .pointer_time(client_x)
            .unwrap_or_else(|| self.ui.time.get_untracked());
        let was_playing = self.ui.studio.playing.get_untracked();
        let vp = self.viewport.get_untracked();
        self.drag.set(Some(Drag::Playhead(PlayheadDrag {
            generation: self.ui.studio.source_generation.get_untracked(),
            start_x: client_x,
            start_y: client_y,
            start_span: vp.span_ms,
            anchor_ms: at_ms,
            mode: PlayheadDragMode::Undecided,
            was_playing,
        })));
        self.ui.scrub_preserving(at_ms);
        true
    }

    /// Unified Pointer Events playhead drag: horizontal moves CTI; vertical |dy| > 10px scrub-zooms around CTI.
    pub(crate) fn begin_pointer_playhead(self, event: PointerEvent) {
        if !event.is_primary()
            || event.button() != 0
            || self.active_pointer.get_untracked().is_some()
        {
            return;
        }
        if self.start_playhead(event.client_x(), event.client_y()) {
            event.prevent_default();
            event.stop_propagation();
            Self::capture(&event);
            self.active_pointer.set(Some(event.pointer_id()));
            self.mouse_active.set(false);
        }
    }

    /// Synthetic MouseEvent fallback (no-op if a PointerEvent already owns the drag).
    pub(crate) fn begin_mouse_playhead(self, event: MouseEvent) {
        if event.button() != 0
            || self.active_pointer.get_untracked().is_some()
            || self.drag.with_untracked(Option::is_some)
        {
            return;
        }
        if self.start_playhead(event.client_x(), event.client_y()) {
            event.prevent_default();
            event.stop_propagation();
            self.mouse_active.set(true);
        }
    }

    fn start_clip(self, client_x: i32, index: usize, kind: DragKind) -> bool {
        if !editable(self.ui) {
            return false;
        }
        if let Some(element) = self.scroller.get_untracked() {
            let _ = element.focus();
        }
        self.selected.set(Some(index));
        let Some(start_ms) = self.pointer_time(client_x) else {
            return false;
        };
        if self.razor.get_untracked() && kind == DragKind::Move {
            let now = web_sys::window()
                .and_then(|w| w.performance())
                .map_or(0.0, |p| p.now());
            // Guard against pointerdown+mousedown firing back-to-back and double-splitting.
            if now - self.razor_consumed_ms.get_untracked() < 250.0 {
                return false;
            }
            self.razor_consumed_ms.set(now);
            let seg_bounds = self
                .ui
                .config
                .with_untracked(|c| c.timeline.get(index).map(|s| (s.start_ms, s.end_ms)));
            let snapped = self
                .razor_snap_time_within(client_x, seg_bounds)
                .unwrap_or(start_ms);
            self.split(index, snapped);
            return false;
        }
        self.ui.seek(self.ui.time.get_untracked());
        self.drag.set(Some(Drag::Clip(ClipDrag {
            config: Arc::new(self.ui.config.get_untracked()),
            index,
            kind,
            start_ms,
            start_x: client_x,
            generation: self.ui.studio.source_generation.get_untracked(),
        })));
        true
    }

    pub(crate) fn begin_clip(self, event: PointerEvent, index: usize, kind: DragKind) {
        if !event.is_primary()
            || event.button() != 0
            || self.active_pointer.get_untracked().is_some()
        {
            return;
        }
        event.prevent_default();
        event.stop_propagation();
        if self.start_clip(event.client_x(), index, kind) {
            Self::capture(&event);
            self.active_pointer.set(Some(event.pointer_id()));
            self.mouse_active.set(false);
        }
    }

    pub(crate) fn begin_mouse_clip(self, event: MouseEvent, index: usize, kind: DragKind) {
        if event.button() != 0
            || self.active_pointer.get_untracked().is_some()
            || self.drag.with_untracked(Option::is_some)
        {
            return;
        }
        event.prevent_default();
        event.stop_propagation();
        if self.start_clip(event.client_x(), index, kind) {
            self.mouse_active.set(true);
        }
    }

    pub(crate) fn begin_region(self, event: PointerEvent, id: RegionId, kind: DragKind) {
        if !event.is_primary()
            || event.button() != 0
            || !editable(self.ui)
            || self.active_pointer.get_untracked().is_some()
        {
            return;
        }
        let Some(orig) = self
            .ui
            .config
            .with_untracked(|c| id.list(c).get(id.index).copied())
        else {
            return;
        };
        let Some(start_ms) = self.pointer_time(event.client_x()) else {
            return;
        };
        event.prevent_default();
        event.stop_propagation();
        self.ui.studio.roi.set(Some(id));
        Self::capture(&event);
        self.active_pointer.set(Some(event.pointer_id()));
        self.mouse_active.set(false);
        self.drag.set(Some(Drag::Region(RegionDrag {
            id,
            orig,
            kind,
            start_ms,
            start_x: event.client_x(),
            generation: self.ui.studio.source_generation.get_untracked(),
        })));
    }

    /// Computes the snapped cut timestamp (ms) for Razor mode preview.
    pub(crate) fn razor_snap_time(self, client_x: i32) -> Option<u64> {
        self.razor_snap_time_within(client_x, None)
    }

    /// Computes the snapped cut timestamp (ms) for Razor mode.
    /// Always snaps within 8 px of the CTI when strictly inside `bounds`;
    /// never snaps a razor cut onto the clicked clip's own start/end edge.
    fn razor_snap_time_within(self, client_x: i32, bounds: Option<(u64, u64)>) -> Option<u64> {
        let el = self.bounds.get_untracked()?;
        let rect = el.get_bounding_client_rect();
        if rect.width() <= 0.0 {
            return None;
        }
        let dur = self.ui.duration()?;
        let vp = self.viewport.get_untracked();
        let frac = ((f64::from(client_x) - rect.left()) / rect.width()).clamp(0.0, 1.0);
        let raw_ms = vp.pct_to_time(frac, dur);
        let px_per_ms = rect.width() / (vp.span_ms.max(1) as f64);
        let threshold_ms = (8.0 / px_per_ms.max(1e-6)).ceil() as u64;
        let strictly_inside = |t: u64| bounds.is_none_or(|(s, e)| t > s && t < e);

        let cti = self.ui.time.get_untracked();
        if raw_ms.abs_diff(cti) <= threshold_ms && strictly_inside(cti) {
            return Some(cti);
        }
        if self.snap.get_untracked() && bounds.is_none() {
            let mut best: Option<(u64, u64)> = None;
            self.ui.config.with_untracked(|cfg| {
                for seg in &cfg.timeline {
                    for edge in [seg.start_ms, seg.end_ms] {
                        let d = raw_ms.abs_diff(edge);
                        if d <= threshold_ms && best.is_none_or(|(bd, _)| d < bd) {
                            best = Some((d, edge));
                        }
                    }
                }
            });
            if let Some((_, edge)) = best {
                return Some(edge);
            }
        }
        Some(raw_ms)
    }

    /// Splits the implicit whole-range OCR track into two clips at the clicked pointer position.
    pub(crate) fn split_whole_range(self, client_x: i32) {
        if !editable(self.ui) {
            return;
        }
        let Some(dur) = self.ui.duration() else {
            return;
        };
        let now = web_sys::window()
            .and_then(|w| w.performance())
            .map_or(0.0, |p| p.now());
        if now - self.razor_consumed_ms.get_untracked() < 250.0 {
            return;
        }
        self.razor_consumed_ms.set(now);
        let start_ms = self.ui.studio.timeline_in.get_untracked();
        let end_ms = self
            .ui
            .studio
            .timeline_out
            .get_untracked()
            .unwrap_or(dur)
            .min(dur);
        let Some(at_ms) = self.razor_snap_time_within(client_x, Some((start_ms, end_ms))) else {
            return;
        };
        if at_ms <= start_ms || at_ms >= end_ms {
            self.ui.error.set(Some(
                "Click strictly inside the OCR window to split it.".into(),
            ));
            return;
        }
        let left = TimelineSegment {
            start_ms,
            end_ms: at_ms,
            enabled: true,
            invert: false,
        };
        let right = TimelineSegment {
            start_ms: at_ms,
            end_ms,
            enabled: true,
            invert: false,
        };
        self.cancel();
        self.ui
            .edit_extract(|config| timeline_edit::apply(config, vec![left, right]));
        self.selected.set(Some(1));
        self.ui.error.set(None);
    }

    pub(crate) fn split(self, index: usize, at_ms: u64) {
        if !editable(self.ui) {
            return;
        }
        self.cancel();
        match self
            .ui
            .config
            .with_untracked(|config| timeline_edit::split(config, index, at_ms))
        {
            Ok(timeline) => {
                self.ui
                    .edit_extract(|config| timeline_edit::apply(config, timeline));
                self.selected.set(Some(index + 1));
                self.ui.error.set(None);
            }
            Err(error) => self.ui.error.set(Some(error)),
        }
    }

    fn pointer_time(self, client_x: i32) -> Option<u64> {
        let rect = self.bounds.get_untracked()?.get_bounding_client_rect();
        if rect.width() <= 0.0 {
            return None;
        }
        let frac = ((f64::from(client_x) - rect.left()) / rect.width()).clamp(0.0, 1.0);
        Some(
            self.viewport
                .get_untracked()
                .pct_to_time(frac, self.ui.duration()?),
        )
    }

    fn fps(self) -> Option<f64> {
        self.ui
            .source
            .with_untracked(|s| s.as_ref().and_then(|s| s.media.fps))
    }

    fn update(self, client_x: i32, client_y: i32) {
        let drag = self.drag.get_untracked();
        match drag {
            Some(Drag::Playhead(mut p)) => {
                if self.ui.studio.source_generation.get_untracked() != p.generation
                    || self.ui.route.get_untracked() != "Extract"
                    || !seekable(self.ui)
                {
                    self.cancel();
                    return;
                }
                let dx_abs = (client_x - p.start_x).abs();
                let dy = client_y - p.start_y;
                p.mode = classify_playhead_drag(p.mode, dx_abs, dy.abs());
                match p.mode {
                    PlayheadDragMode::Zoom => {
                        // Drag down zooms IN smoothly toward single-frame detail; drag up zooms OUT toward Fit.
                        let dur = self.ui.duration().unwrap_or(1).max(1);
                        let factor = (-f64::from(dy) * 0.006).exp();
                        let next_span = (p.start_span as f64 * factor).round().max(1.0) as u64;
                        let fps = self.fps();
                        self.viewport.update(|vp| {
                            *vp = vp.zoom_around_anchor(p.anchor_ms, next_span, dur, fps);
                        });
                        self.drag.set(Some(Drag::Playhead(p)));
                    }
                    PlayheadDragMode::Scrub | PlayheadDragMode::Undecided => {
                        if let Some(at_ms) = self.pointer_time(client_x) {
                            p.anchor_ms = at_ms;
                            self.drag.set(Some(Drag::Playhead(p)));
                            self.ui.scrub(at_ms);
                        }
                    }
                }
            }
            Some(Drag::Clip(drag)) => {
                if client_x.abs_diff(drag.start_x) < 3 && self.draft.with_untracked(Option::is_none)
                {
                    return;
                }
                if !self.current(&drag) {
                    self.cancel();
                    return;
                }
                let Some(at_ms) = self.pointer_time(client_x) else {
                    return;
                };
                let delta = (i128::from(at_ms) - i128::from(drag.start_ms))
                    .clamp(i128::from(i64::MIN), i128::from(i64::MAX))
                    as i64;
                let duration = self.ui.duration().unwrap_or(0);
                let snap = self.snap.get_untracked().then(|| {
                    let width = self
                        .bounds
                        .get_untracked()
                        .map(|element| element.get_bounding_client_rect().width())
                        .unwrap_or(1.0)
                        .max(1.0);
                    let visible = self.viewport.get_untracked().span_ms.max(1);
                    (
                        self.ui.time.get_untracked(),
                        ((visible as f64 * 8.0 / width).round() as u64).max(1),
                    )
                });
                match timeline_edit::drag(
                    &drag.config,
                    drag.index,
                    drag.kind,
                    delta,
                    duration,
                    snap,
                ) {
                    Ok(draft) => self.draft.set(Some(draft)),
                    Err(error) => {
                        self.cancel();
                        self.ui.error.set(Some(error));
                    }
                }
            }
            Some(Drag::Region(drag)) => {
                if client_x.abs_diff(drag.start_x) < 2
                    && self.region_draft.with_untracked(Option::is_none)
                {
                    return;
                }
                if self.ui.studio.source_generation.get_untracked() != drag.generation
                    || !editable(self.ui)
                {
                    self.cancel();
                    return;
                }
                let Some(at_ms) = self.pointer_time(client_x) else {
                    return;
                };
                let delta = (i128::from(at_ms) - i128::from(drag.start_ms))
                    .clamp(i128::from(i64::MIN), i128::from(i64::MAX))
                    as i64;
                let duration = self.ui.duration().unwrap_or(1);
                let next = shift_region_window(drag.orig, drag.kind, delta, duration);
                self.region_draft.set(Some((drag.id, next)));
            }
            None => {}
        }
    }

    fn current(self, drag: &ClipDrag) -> bool {
        editable(self.ui)
            && self.ui.route.get_untracked() == "Extract"
            && self.ui.studio.source_generation.get_untracked() == drag.generation
            && self
                .ui
                .config
                .with_untracked(|config| config == drag.config.as_ref())
    }

    fn finish(self) {
        let drag = self.drag.get_untracked();
        let draft = self.draft.get_untracked();
        let region_draft = self.region_draft.get_untracked();
        self.drag.set(None);
        self.active_pointer.set(None);
        self.mouse_active.set(false);
        self.draft.set(None);
        self.region_draft.set(None);
        match drag {
            Some(Drag::Playhead(p)) => self.finish_scrub(p.generation, p.was_playing),
            Some(Drag::Clip(drag)) if self.current(&drag) => {
                if let Some((timeline, index)) = draft {
                    self.ui
                        .edit_extract(|config| timeline_edit::apply(config, timeline));
                    self.selected.set(Some(index));
                    self.ui.error.set(None);
                }
            }
            Some(Drag::Region(drag))
                if self.ui.studio.source_generation.get_untracked() == drag.generation
                    && editable(self.ui) =>
            {
                if let Some((id, next)) = region_draft {
                    self.ui.update_region(id, next);
                    self.ui.error.set(None);
                }
            }
            _ => {}
        }
    }
}
