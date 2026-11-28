const MIN: u32 = 100;
const MAX: u32 = 800;
pub(crate) const PRESETS: [u32; 5] = [100, 150, 200, 300, 400];

pub(crate) fn next_zoom(current: u32, steps: i8) -> u32 {
    let levels = PRESETS.into_iter().chain([600, 800]);
    let mut zoom = current;
    for _ in 0..steps.unsigned_abs() {
        zoom = if steps > 0 {
            levels.clone().find(|&level| level > zoom).unwrap_or(MAX)
        } else {
            levels.clone().rfind(|&level| level < zoom).unwrap_or(MIN)
        };
    }
    if steps == 0 { MIN } else { zoom }
}

pub(crate) fn scrubby_zoom(start_zoom: u32, delta_x_px: f64) -> u32 {
    let delta = if delta_x_px.is_nan() { 0.0 } else { delta_x_px };
    if start_zoom == 0 {
        return MIN;
    }
    (f64::from(start_zoom) * (delta * 0.006).exp())
        .round()
        .clamp(f64::from(MIN), f64::from(MAX)) as u32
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
        view: [f64; 4],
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
                view: [
                    area.left(),
                    area.top(),
                    f64::from(viewport.client_width()),
                    f64::from(viewport.client_height()),
                ],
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
                f64::from(e.client_x()) - self.view[0],
                f64::from(e.client_y()) - self.view[1],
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
        fn target(self, zoom: u32) -> (u32, f64, f64) {
            let scale = f64::from(zoom) / 100.0;
            let (base_w, base_h) = self.layout.base;
            let [_, _, vw, vh] = self.layout.view;
            (
                zoom,
                anchored_scroll(self.point.0, self.offset.0, base_w * scale, vw),
                anchored_scroll(self.point.1, self.offset.1, base_h * scale, vh),
            )
        }
    }

    fn apply(ui: Ui, viewport: Div, (zoom, x, y): (u32, f64, f64)) {
        ui.studio.roi_drag.set(None);
        ui.studio.zoom.set(zoom);
        request_animation_frame(move || {
            if ui.studio.zoom.try_get_untracked() == Some(zoom)
                && let Some(el) = viewport.get_untracked()
            {
                el.set_scroll_left(x.round() as i32);
                el.set_scroll_top(y.round() as i32);
            }
        });
    }

    pub(crate) fn wheel(ui: Ui, viewport: Div, e: WheelEvent) {
        if !e.ctrl_key() || e.delta_y() == 0.0 {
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
        let new = (f64::from(zoom) * (-e.delta_y().clamp(-100.0, 100.0) * 0.002).exp())
            .round()
            .clamp(f64::from(MIN), f64::from(MAX)) as u32;
        if new != zoom
            && let Some(target) =
                Layout::read(viewport, &frame, zoom).and_then(|layout| layout.anchor(&e))
        {
            apply(ui, viewport, target.target(new));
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
                apply(ui, viewport, anchor.target(zoom));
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
                    apply(ui, viewport, anchor.target(zoom));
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
        assert_eq!(scrubby_zoom(0, 0.0), 100);
        assert_eq!(scrubby_zoom(200, -10_000.0), 100);
        assert_eq!(scrubby_zoom(200, 10_000.0), 800);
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
