pub(crate) const MIN: u32 = 1;
pub(crate) const MAX: u32 = 10_000;
#[cfg(target_arch = "wasm32")]
pub(crate) const PRESETS: [u32; 11] = [1, 12, 25, 50, 100, 150, 200, 300, 400, 800, 1600];
const LEVELS: [u32; 19] = [
    1, 5, 10, 12, 25, 50, 75, 100, 150, 200, 300, 400, 600, 800, 1200, 1600, 3200, 6400, 10_000,
];

pub(crate) fn next_zoom(current: u32, steps: i8) -> u32 {
    let levels = LEVELS.into_iter();
    let mut zoom = current.clamp(MIN, MAX);
    for _ in 0..steps.unsigned_abs() {
        zoom = if steps > 0 {
            levels.clone().find(|&level| level > zoom).unwrap_or(MAX)
        } else {
            levels.clone().rfind(|&level| level < zoom).unwrap_or(MIN)
        };
    }
    if steps == 0 { 100 } else { zoom }
}

pub(crate) fn scrubby_zoom(start_zoom: u32, delta_x_px: f64) -> u32 {
    let delta = if delta_x_px.is_nan() { 0.0 } else { delta_x_px };
    if start_zoom == 0 {
        return MIN;
    }
    (f64::from(start_zoom) * (delta * 0.0065).exp())
        .round()
        .clamp(f64::from(MIN), f64::from(MAX)) as u32
}

fn wheel_zoom(current: u32, delta: f64) -> u32 {
    if !delta.is_finite() || delta == 0.0 {
        return current;
    }
    let start = f64::from(current);
    let scaled = (start * (-delta.clamp(-100.0, 100.0) * 0.002).exp()).round();
    let target = if delta < 0.0 {
        scaled.max(start + 1.0)
    } else {
        scaled.min(start - 1.0)
    };
    target.clamp(f64::from(MIN), f64::from(MAX)) as u32
}

fn anchored_scroll(point: f64, at: f64, frame: f64, viewport: f64) -> f64 {
    (point * frame - at).clamp(0.0, (frame - viewport).max(0.0))
}

#[cfg(target_arch = "wasm32")]
mod dom {
    use super::*;
    use crate::{helpers, state::Ui, studio_state::CanvasTool};
    use leptos::{ev, prelude::*};
    use web_sys::{MouseEvent, WheelEvent};

    pub(crate) type Div = NodeRef<leptos::html::Div>;

    #[derive(Clone, Copy)]
    struct Layout {
        origin: (f64, f64),
        frame: [f64; 4],
        base: (f64, f64),
    }

    impl Layout {
        fn read(viewport: Div, frame: &web_sys::Element, zoom: u32) -> Option<Self> {
            let viewport = viewport.get_untracked()?;
            let area = viewport.get_bounding_client_rect();
            let picture = frame.get_bounding_client_rect();
            let scale = f64::from(zoom) / 100.0;
            Some(Self {
                origin: (
                    area.left() + f64::from(viewport.client_left()),
                    area.top() + f64::from(viewport.client_top()),
                ),
                frame: [
                    picture.left(),
                    picture.top(),
                    picture.width(),
                    picture.height(),
                ],
                base: (picture.width() / scale, picture.height() / scale),
            })
        }

        fn point(self, e: &MouseEvent) -> Option<(f64, f64)> {
            helpers::frame_point(f64::from(e.client_x()), f64::from(e.client_y()), self.frame)
        }

        fn anchor(self, e: &MouseEvent) -> Option<Anchor> {
            let point = self.point(e)?;
            let offset = (
                f64::from(e.client_x()) - self.origin.0,
                f64::from(e.client_y()) - self.origin.1,
            );
            Some(Anchor {
                layout: self,
                point,
                offset,
            })
        }
    }

    #[derive(Clone, Copy)]
    struct Anchor {
        layout: Layout,
        point: (f64, f64),
        offset: (f64, f64),
    }

    impl Anchor {
        fn scroll(self, el: &web_sys::HtmlElement, width: f64, height: f64) {
            let vw = el.client_width();
            let vh = el.client_height();
            if el.scroll_width() > vw {
                let x = anchored_scroll(self.point.0, self.offset.0, width, f64::from(vw));
                el.set_scroll_left(x.round() as i32);
            }
            if el.scroll_height() > vh {
                let y = anchored_scroll(self.point.1, self.offset.1, height, f64::from(vh));
                el.set_scroll_top(y.round() as i32);
            }
        }
    }

    fn apply(ui: Ui, viewport: Div, anchor: Anchor, zoom: u32) {
        let generation = ui.studio.source_generation.get_untracked();
        ui.studio.set_zoom_percent(zoom);
        if let Some(el) = viewport.get_untracked() {
            let scale = f64::from(zoom) / 100.0;
            let (width, height) = anchor.layout.base;
            anchor.scroll(&el, width * scale, height * scale);
        }
        request_animation_frame(move || {
            if ui.studio.zoom.try_get_untracked() == Some(zoom)
                && ui.studio.fit_mode.try_get_untracked() == Some(false)
                && ui.studio.source_generation.try_get_untracked() == Some(generation)
                && let Some(el) = viewport.get_untracked()
                && let Ok(Some(frame)) = el.query_selector(".frame")
            {
                let rect = frame.get_bounding_client_rect();
                anchor.scroll(&el, rect.width(), rect.height());
            }
        });
    }

    pub(crate) fn wheel(ui: Ui, viewport: Div, e: WheelEvent) {
        if !(e.ctrl_key() || e.meta_key()) || e.delta_y() == 0.0 || ui.closing.get_untracked() {
            return;
        }
        e.prevent_default();
        let Some(frame) = viewport
            .get_untracked()
            .and_then(|el| el.query_selector(".frame").ok().flatten())
        else {
            return;
        };
        let zoom = ui.studio.zoom.get_untracked();
        let new = wheel_zoom(zoom, e.delta_y());
        if new != zoom
            && let Some(anchor) =
                Layout::read(viewport, &frame, zoom).and_then(|layout| layout.anchor(&e))
        {
            apply(ui, viewport, anchor, new);
            ui.studio.zoom_hud.set(Some(new));
            gloo_timers::callback::Timeout::new(350, move || {
                if ui.studio.zoom.try_get_untracked() == Some(new)
                    && ui.studio.zoom_hud.try_get_untracked() == Some(Some(new))
                {
                    ui.studio.zoom_hud.set(None);
                }
            })
            .forget();
        }
    }

    pub(crate) fn enable_zoom_tool(
        ui: Ui,
        viewport: Div,
        frame: Div,
    ) -> impl Fn(MouseEvent) + Copy {
        let drag = RwSignal::new(None::<(Anchor, i32, u32, bool)>);
        let active = move || {
            ui.studio.tool.get_untracked() == CanvasTool::Zoom && !ui.closing.get_untracked()
        };
        let cancel = move || {
            if drag.try_update(Option::take).flatten().is_some() {
                ui.studio.zoom_hud.set(None);
            }
        };
        let movement = window_event_listener(ev::mousemove, move |e| {
            let Some((anchor, start_x, start_zoom, dragged)) = drag.get_untracked() else {
                return;
            };
            if !active() || e.buttons() & 1 == 0 {
                cancel();
                return;
            }
            let dx = f64::from(e.client_x()) - f64::from(start_x);
            if dragged || dx.abs() >= 4.0 {
                drag.set(Some((anchor, start_x, start_zoom, true)));
                let zoom = scrubby_zoom(start_zoom, dx);
                ui.studio.zoom_hud.set(Some(zoom));
                apply(ui, viewport, anchor, zoom);
            }
        });
        let release = window_event_listener(ev::mouseup, move |e| {
            if e.button() == 0
                && let Some((anchor, start_x, start_zoom, dragged)) =
                    drag.try_update(Option::take).flatten()
            {
                ui.studio.zoom_hud.set(None);
                if active() {
                    let dx = f64::from(e.client_x()) - f64::from(start_x);
                    let zoom = if dragged || dx.abs() >= 4.0 {
                        scrubby_zoom(start_zoom, dx)
                    } else {
                        next_zoom(start_zoom, if e.alt_key() { -1 } else { 1 })
                    };
                    apply(ui, viewport, anchor, zoom);
                }
            }
        });
        let blur = window_event_listener(ev::blur, move |_| cancel());
        Effect::new(move |_| {
            ui.studio.source_generation.get();
            ui.route.get();
            if ui.studio.tool.get() != CanvasTool::Zoom
                || ui.closing.get()
                || drag.get_untracked().is_some()
            {
                cancel();
            }
        });
        on_cleanup(move || {
            movement.remove();
            release.remove();
            blur.remove();
        });
        move |e: MouseEvent| {
            let zoom = ui.studio.zoom.get_untracked();
            if active()
                && e.button() == 0
                && let Some(anchor) = frame
                    .get_untracked()
                    .and_then(|el| Layout::read(viewport, &el, zoom))
                    .and_then(|layout| layout.anchor(&e))
            {
                e.prevent_default();
                drag.set(Some((anchor, e.client_x(), zoom, false)));
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub(crate) use dom::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scrubby_zoom_follows_horizontal_drag_and_stays_within_bounds() {
        assert!(scrubby_zoom(200, 30.0) > 200);
        assert!(scrubby_zoom(200, -30.0) < 200);
        assert_eq!(scrubby_zoom(200, 0.0), 200);
        assert_eq!(scrubby_zoom(200, f64::NAN), 200);
        assert_eq!(scrubby_zoom(0, 0.0), 1);
        assert_eq!(scrubby_zoom(200, -10_000.0), 1);
        assert_eq!(scrubby_zoom(200, 10_000.0), 10_000);
        assert_eq!(scrubby_zoom(100, 10.0), 107);
    }

    #[test]
    fn wheel_does_not_get_stuck_at_low_zoom() {
        assert_eq!(wheel_zoom(1, -100.0), 2);
        assert_eq!(wheel_zoom(2, 100.0), 1);
        assert_eq!(wheel_zoom(1, 100.0), 1);
        assert_eq!(wheel_zoom(10_000, -100.0), 10_000);
    }

    #[test]
    fn centered_axis_stays_at_zero_until_the_anchor_requires_scroll() {
        assert_eq!(anchored_scroll(0.25, 250.0, 600.0, 800.0), 0.0);
        assert_eq!(anchored_scroll(0.0, 100.0, 800.0, 800.0), 0.0);
        assert_eq!(anchored_scroll(0.25, 200.0, 804.0, 800.0), 1.0);
    }

    #[test]
    fn zoom_steps_cover_the_full_range_and_reset_to_fit() {
        assert_eq!(next_zoom(1, -1), 1);
        assert_eq!(next_zoom(1, 2), 10);
        assert_eq!(next_zoom(100, -1), 75);
        assert_eq!(next_zoom(1600, 2), 6400);
        assert_eq!(next_zoom(6400, 2), 10_000);
        assert_eq!(next_zoom(6400, 0), 100);
    }

    #[test]
    fn click_keeps_the_same_pixel_under_the_mouse_where_scroll_allows_it() {
        assert_eq!(anchored_scroll(0.25, 200.0, 1600.0, 800.0), 200.0);
        assert_eq!(anchored_scroll(0.0, 200.0, 1600.0, 800.0), 0.0);
        assert_eq!(anchored_scroll(1.0, 200.0, 1600.0, 800.0), 800.0);
        assert_eq!(next_zoom(285, -1), 200);
        assert_eq!(next_zoom(285, 1), 300);
    }
}
