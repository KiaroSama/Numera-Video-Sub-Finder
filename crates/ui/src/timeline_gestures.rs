use crate::{
    state::Ui,
    timeline_edit::{self, DragKind},
};
use leptos::{ev, html, prelude::*};
use nvsf_core::{ExtractConfig, TimelineSegment};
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
enum Drag {
    Playhead(u64),
    Clip(ClipDrag),
}

#[derive(Clone, Copy)]
pub(crate) struct Gestures {
    ui: Ui,
    bounds: Div,
    scroller: Div,
    selected: RwSignal<Option<usize>>,
    razor: RwSignal<bool>,
    snap: RwSignal<bool>,
    drag: RwSignal<Option<Drag>>,
    playhead_pointer: RwSignal<Option<i32>>,
    draft: RwSignal<Option<(Vec<TimelineSegment>, usize)>>,
}

impl Gestures {
    pub(crate) fn new(
        ui: Ui,
        bounds: Div,
        scroller: Div,
        selected: RwSignal<Option<usize>>,
        razor: RwSignal<bool>,
        snap: RwSignal<bool>,
    ) -> Self {
        let this = Self {
            ui,
            bounds,
            scroller,
            selected,
            razor,
            snap,
            drag: RwSignal::new(None),
            playhead_pointer: RwSignal::new(None),
            draft: RwSignal::new(None),
        };
        let motion = window_event_listener(ev::mousemove, move |event| {
            if this.playhead_pointer.get_untracked().is_none()
                && this.drag.with_untracked(Option::is_some)
            {
                let available = this.drag.with_untracked(|drag| match drag {
                    Some(Drag::Playhead(_)) => seekable(ui),
                    _ => editable(ui),
                });
                if event.buttons() & 1 == 0 || !available {
                    this.cancel();
                } else {
                    event.prevent_default();
                    this.scroll_edge(event.client_x());
                    this.update(&event);
                }
            }
        });
        let release = window_event_listener(ev::mouseup, move |event| {
            if event.button() == 0
                && this.playhead_pointer.get_untracked().is_none()
                && this.drag.with_untracked(Option::is_some)
            {
                this.update(&event);
                this.finish();
            }
        });
        let pointer_motion = window_event_listener(ev::pointermove, move |event| {
            if this.playhead_pointer.get_untracked() == Some(event.pointer_id()) {
                this.scroll_edge(event.client_x());
                this.update(&event);
            }
        });
        let pointer_release = window_event_listener(ev::pointerup, move |event| {
            if this.playhead_pointer.get_untracked() == Some(event.pointer_id()) {
                this.update(&event);
                this.finish();
            }
        });
        let cancel = window_event_listener(ev::pointercancel, move |event| {
            if this.playhead_pointer.get_untracked() == Some(event.pointer_id()) {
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
                    None => false,
                })
            });
            if should_cancel {
                this.cancel();
            }
        });
        on_cleanup(move || {
            motion.remove();
            release.remove();
            pointer_motion.remove();
            pointer_release.remove();
            cancel.remove();
            blur.remove();
        });
        this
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

    pub(crate) fn cancel(self) {
        let scrubbing = self.drag.with_untracked(|drag| match drag {
            Some(Drag::Playhead(generation)) => Some(*generation),
            _ => None,
        });
        self.drag.set(None);
        self.playhead_pointer.set(None);
        self.draft.set(None);
        if let Some(generation) = scrubbing {
            self.finish_scrub(generation);
        }
    }

    fn finish_scrub(self, generation: u64) {
        if self.ui.studio.source_generation.get_untracked() != generation
            || self.ui.route.get_untracked() != "Extract"
        {
            return;
        }
        if seekable(self.ui) {
            self.ui.seek(self.ui.time.get_untracked());
        } else {
            self.ui.studio.scrubbing.set(false);
        }
    }

    pub(crate) fn begin_pointer_playhead(self, event: PointerEvent) {
        if !event.is_primary() || !self.start_playhead(&event) {
            return;
        }
        self.playhead_pointer.set(Some(event.pointer_id()));
        if let Some(element) = event
            .current_target()
            .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
        {
            let _ = element.set_pointer_capture(event.pointer_id());
        }
    }

    pub(crate) fn begin_playhead(self, event: MouseEvent) {
        self.start_playhead(&event);
    }

    fn start_playhead(self, event: &MouseEvent) -> bool {
        if event.button() != 0
            || !seekable(self.ui)
            || self.playhead_pointer.get_untracked().is_some()
        {
            return false;
        }
        event.prevent_default();
        event.stop_propagation();
        if let Some(element) = self
            .bounds
            .get_untracked()
            .and_then(|bounds| bounds.query_selector(".ocr-timeline-ruler").ok().flatten())
            .and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok())
        {
            let _ = element.focus();
        }
        self.drag.set(Some(Drag::Playhead(
            self.ui.studio.source_generation.get_untracked(),
        )));
        self.update(event);
        true
    }

    pub(crate) fn begin_clip(self, event: MouseEvent, index: usize, kind: DragKind) {
        if event.button() != 0 || !editable(self.ui) {
            return;
        }
        event.prevent_default();
        event.stop_propagation();
        if let Some(element) = self.scroller.get_untracked() {
            let _ = element.focus();
        }
        self.selected.set(Some(index));
        let Some(start_ms) = self.pointer_time(event.client_x()) else {
            return;
        };
        if self.razor.get_untracked() && kind == DragKind::Move {
            self.split(index, start_ms);
            return;
        }
        self.ui.seek(self.ui.time.get_untracked());
        self.drag.set(Some(Drag::Clip(ClipDrag {
            config: Arc::new(self.ui.config.get_untracked()),
            index,
            kind,
            start_ms,
            start_x: event.client_x(),
            generation: self.ui.studio.source_generation.get_untracked(),
        })));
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
        timeline_edit::pointer_time(
            f64::from(client_x),
            rect.left(),
            rect.width(),
            self.ui.duration()?,
        )
    }

    fn scroll_edge(self, client_x: i32) {
        let Some(scroller) = self.scroller.get_untracked() else {
            return;
        };
        let rect = scroller.get_bounding_client_rect();
        let x = f64::from(client_x);
        let delta = if x < rect.left() + 24.0 {
            -16
        } else if x > rect.right() - 24.0 {
            16
        } else {
            0
        };
        scroller.set_scroll_left(scroller.scroll_left().saturating_add(delta));
    }

    fn update(self, event: &MouseEvent) {
        let Some(at_ms) = self.pointer_time(event.client_x()) else {
            return;
        };
        match self.drag.get_untracked() {
            Some(Drag::Playhead(generation)) => {
                if self.ui.studio.source_generation.get_untracked() == generation
                    && self.ui.route.get_untracked() == "Extract"
                    && seekable(self.ui)
                {
                    self.ui.scrub(at_ms);
                } else {
                    self.cancel();
                }
            }
            Some(Drag::Clip(drag)) => {
                if event.client_x().abs_diff(drag.start_x) < 3
                    && self.draft.with_untracked(Option::is_none)
                {
                    return;
                }
                if !self.current(&drag) {
                    self.cancel();
                    return;
                }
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
                    (
                        self.ui.time.get_untracked(),
                        ((duration as f64 * 8.0 / width).round() as u64).max(1),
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
        self.drag.set(None);
        self.playhead_pointer.set(None);
        self.draft.set(None);
        match drag {
            Some(Drag::Playhead(generation)) => self.finish_scrub(generation),
            Some(Drag::Clip(drag)) if self.current(&drag) => {
                if let Some((timeline, index)) = draft {
                    self.ui
                        .edit_extract(|config| timeline_edit::apply(config, timeline));
                    self.selected.set(Some(index));
                    self.ui.error.set(None);
                }
            }
            _ => {}
        }
    }
}
