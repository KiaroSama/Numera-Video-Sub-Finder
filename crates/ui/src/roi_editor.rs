use nvsf_core::Rect;

pub(crate) fn resize_rect_with_modifiers(
    orig: Rect,
    edges: (i8, i8),
    point: (f64, f64),
    shift: bool,
    alt: bool,
    frame_aspect: f64,
) -> Rect {
    let (ex, ey) = (f64::from(edges.0), f64::from(edges.1));
    let (cx, cy) = (orig.x + orig.width / 2.0, orig.y + orig.height / 2.0);
    if !(shift && ex != 0.0 && ey != 0.0) && !alt {
        let delta = (
            point.0 - cx - ex * orig.width / 2.0,
            point.1 - cy - ey * orig.height / 2.0,
        );
        return crate::roi_geometry::transform(orig, delta, edges).unwrap_or(orig);
    }
    let room = |anchor: f64, edge: f64| if edge < 0.0 { anchor } else { 1.0 - anchor };
    let (ax, ay) = if alt {
        (cx, cy)
    } else {
        (cx - ex * orig.width / 2.0, cy - ey * orig.height / 2.0)
    };
    let (dx, dy) = ((point.0 - ax) * ex, (point.1 - ay) * ey);
    let max_span = |anchor: f64, edge: f64| {
        if alt {
            2.0 * anchor.min(1.0 - anchor)
        } else {
            room(anchor, edge)
        }
    };
    let (max_w, max_h) = (max_span(ax, ex), max_span(ay, ey));
    let factor = if alt { 2.0 } else { 1.0 };
    let (width, height) = if shift && ex != 0.0 && ey != 0.0 {
        let aspect = if frame_aspect.is_finite() && frame_aspect > 0.0 {
            frame_aspect
        } else {
            16.0 / 9.0
        };
        let base_w = orig.width * aspect;
        let base_h = orig.height;
        let max = (max_w / orig.width).min(max_h / orig.height);
        let min = (0.02 / orig.width).max(0.02 / orig.height).min(max);
        // Project the pointer onto the original diagonal in pixel space.
        let scale = factor * (dx * aspect * base_w + dy * base_h) / base_w.hypot(base_h).powi(2);
        let scale = scale.clamp(min, max);
        (orig.width * scale, orig.height * scale)
    } else {
        let span = |edge, original, delta: f64, limit: f64| {
            if edge == 0.0 {
                original
            } else {
                (delta * factor).clamp(0.02_f64.min(limit), limit)
            }
        };
        (
            span(ex, orig.width, dx, max_w),
            span(ey, orig.height, dy, max_h),
        )
    };
    let start = |anchor, edge: f64, span, original| {
        if edge == 0.0 {
            original
        } else if alt {
            anchor - span / 2.0
        } else if edge < 0.0 {
            anchor - span
        } else {
            anchor
        }
    };
    let x: f64 = start(ax, ex, width, orig.x);
    let y: f64 = start(ay, ey, height, orig.y);
    Rect::new(x.max(0.0), y.max(0.0), width, height).unwrap_or(orig)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check_rect(actual: Rect, expected: [f64; 4]) {
        assert!(actual.validate().is_ok());
        for (value, expected) in [actual.x, actual.y, actual.width, actual.height]
            .into_iter()
            .zip(expected)
        {
            assert!((value - expected).abs() < 1e-9, "{actual:?}");
        }
    }

    #[test]
    fn alt_resizes_about_the_center_at_frame_bounds_and_minimum_size() {
        let orig = Rect::new(0.2, 0.25, 0.4, 0.5).unwrap();
        for (edges, point, expected) in [
            ((1, 0), (0.95, 0.4), [0.0, 0.25, 0.8, 0.5]),
            ((1, -1), (0.7, 0.1), [0.1, 0.1, 0.6, 0.8]),
            ((-1, 0), (0.6, 0.5), [0.39, 0.25, 0.02, 0.5]),
        ] {
            check_rect(
                resize_rect_with_modifiers(orig, edges, point, false, true, 1.0),
                expected,
            );
        }
    }

    #[test]
    fn shift_keeps_the_opposite_corner_and_pixel_ratio_when_clamped() {
        let orig = Rect::new(0.2, 0.3, 0.4, 0.2).unwrap();
        for (edges, point, expected) in [
            ((1, 1), (1.0, 1.0), [0.2, 0.3, 0.8, 0.4]),
            ((-1, -1), (0.0, 0.0), [0.0, 0.2, 0.6, 0.3]),
            ((1, -1), (0.1, 0.8), [0.2, 0.48, 0.04, 0.02]),
        ] {
            check_rect(
                resize_rect_with_modifiers(orig, edges, point, true, false, 4.0 / 3.0),
                expected,
            );
        }
        check_rect(
            resize_rect_with_modifiers(orig, (1, 0), (0.9, 1.0), true, false, 1.0),
            [0.2, 0.3, 0.7, 0.2],
        );
    }

    #[test]
    fn shift_alt_keeps_center_and_pixel_ratio_at_each_limit() {
        let orig = Rect::new(0.2, 0.3, 0.4, 0.2).unwrap();
        for (point, expected) in [
            ((0.9, 0.9), [0.0, 0.2, 0.8, 0.4]),
            ((0.1, 0.1), [0.38, 0.39, 0.04, 0.02]),
        ] {
            check_rect(
                resize_rect_with_modifiers(orig, (1, 1), point, true, true, 16.0 / 9.0),
                expected,
            );
        }
    }

    #[test]
    fn normal_resize_changes_only_the_handle_axes() {
        let orig = Rect::new(0.2, 0.3, 0.4, 0.2).unwrap();
        check_rect(
            resize_rect_with_modifiers(orig, (-1, 0), (0.1, 0.9), false, false, 1.0),
            [0.1, 0.3, 0.5, 0.2],
        );
    }
}

#[cfg(target_arch = "wasm32")]
mod dom {
    use super::*;
    use crate::{
        helpers, player_media::SourceVideo, roi_geometry, state::Ui, studio_state::CanvasTool,
        undo::RegionId, zoom_tool,
    };
    use leptos::{ev, prelude::*};
    use web_sys::MouseEvent;

    fn editing_tool(tool: CanvasTool) -> bool {
        matches!(tool, CanvasTool::Select | CanvasTool::Region)
    }

    const HANDLES: [(&str, (i8, i8)); 8] = [
        ("nw", (-1, -1)),
        ("n", (0, -1)),
        ("ne", (1, -1)),
        ("e", (1, 0)),
        ("se", (1, 1)),
        ("s", (0, 1)),
        ("sw", (-1, 1)),
        ("w", (-1, 0)),
    ];
    const GUIDES: [(&str, (i8, i8)); 4] = [
        ("HSL1", (0, -1)),
        ("HSL2", (0, 1)),
        ("VSL1", (-1, 0)),
        ("VSL2", (1, 0)),
    ];

    #[derive(Clone, Copy)]
    enum Gesture {
        Draw(bool),
        Edit(RegionId, Rect, (i8, i8)),
    }

    #[derive(Clone, Copy)]
    pub(crate) struct Drag {
        gesture: Gesture,
        start: (f64, f64),
        current: (f64, f64),
        shift: bool,
        alt: bool,
        frame_aspect: f64,
    }

    impl Drag {
        fn new(gesture: Gesture, start: (f64, f64), frame_aspect: f64) -> Self {
            Self {
                gesture,
                start,
                current: start,
                shift: false,
                alt: false,
                frame_aspect,
            }
        }

        fn update(&mut self, point: (f64, f64), event: &MouseEvent) {
            self.current = point;
            self.shift = event.shift_key();
            self.alt = event.alt_key();
        }

        fn rect_snapped(
            self,
            ui: Ui,
            bounds: NodeRef<leptos::html::Div>,
            bypass: bool,
        ) -> Option<(Rect, Option<u64>)> {
            let base = self.rect()?;
            let Gesture::Edit(_, _, edges) = self.gesture else {
                return Some((base, None));
            };
            if bypass
                || self.alt
                || self.shift
                || !ui.studio.guides.get_untracked()
                || !ui.studio.snap_to_guides.get_untracked()
            {
                return Some((base, None));
            }
            let rect_px = bounds.get_untracked()?.get_bounding_client_rect();
            let tol_x = if rect_px.width() > 0.0 {
                8.0 / rect_px.width()
            } else {
                0.015
            };
            let tol_y = if rect_px.height() > 0.0 {
                8.0 / rect_px.height()
            } else {
                0.015
            };
            let (mut h, mut v) = (Vec::new(), Vec::new());
            ui.studio.canvas_guides.with_untracked(|gs| {
                for g in gs {
                    if g.horizontal {
                        h.push((g.id, g.position));
                    } else {
                        v.push((g.id, g.position));
                    }
                }
            });
            Some(roi_geometry::snap_rect_to_guides(
                base, edges, &h, &v, tol_x, tol_y,
            ))
        }

        fn rect(self) -> Option<Rect> {
            match self.gesture {
                Gesture::Draw(_) => roi_geometry::rubber_band(self.start, self.current),
                Gesture::Edit(_, original, edges) => {
                    let delta = (self.current.0 - self.start.0, self.current.1 - self.start.1);
                    if edges == (0, 0) {
                        return roi_geometry::transform(original, delta, edges);
                    }
                    // Keep the grab offset for hits inside the handle and along an edge guide.
                    let point = (
                        original.x + f64::from(edges.0 + 1) * original.width / 2.0 + delta.0,
                        original.y + f64::from(edges.1 + 1) * original.height / 2.0 + delta.1,
                    );
                    Some(resize_rect_with_modifiers(
                        original,
                        edges,
                        point,
                        self.shift,
                        self.alt,
                        self.frame_aspect,
                    ))
                }
            }
        }
    }

    fn begin_edit(
        ui: Ui,
        bounds: NodeRef<leptos::html::Div>,
        e: &MouseEvent,
        id: RegionId,
        edges: (i8, i8),
    ) {
        if e.button() != 0
            || ui.closing.get_untracked()
            || !editing_tool(ui.studio.tool.get_untracked())
        {
            return;
        }
        e.stop_propagation();
        let Some(start) = frame_point(bounds, e) else {
            return;
        };
        let Some(rect) = ui
            .config
            .with_untracked(|c| id.list(c).get(id.index).copied())
        else {
            return;
        };
        let aspect = ui.source.with_untracked(|source| {
            source.as_ref().map_or(16.0 / 9.0, |source| {
                f64::from(source.media.width) / f64::from(source.media.height)
            })
        });
        ui.studio.roi.set(Some(id));
        ui.studio.roi_drag.set(Some(Drag::new(
            Gesture::Edit(id, rect, edges),
            start,
            aspect,
        )));
    }

    fn frame_point(bounds: NodeRef<leptos::html::Div>, e: &MouseEvent) -> Option<(f64, f64)> {
        let rect = bounds.get_untracked()?.get_bounding_client_rect();
        helpers::frame_point(
            f64::from(e.client_x()),
            f64::from(e.client_y()),
            [rect.left(), rect.top(), rect.width(), rect.height()],
        )
    }

    fn displayed(ui: Ui, id: RegionId, original: Rect) -> Rect {
        ui.studio.roi_drag.with(|drag| {
            drag.filter(|drag| matches!(drag.gesture, Gesture::Edit(current, _, _) if current==id))
                .and_then(Drag::rect)
                .unwrap_or(original)
        })
    }

    fn guide_style(rect: Rect, edges: (i8, i8)) -> String {
        let (axis, offset) = match edges {
            (0, -1) => ("top", rect.y),
            (0, 1) => ("top", rect.y + rect.height),
            (-1, 0) => ("left", rect.x),
            _ => ("left", rect.x + rect.width),
        };
        format!("{axis}:{}%", offset * 100.0)
    }

    #[component]
    pub(crate) fn RoiCanvas(
        ui: Ui,
        editor: bool,
        viewport: zoom_tool::Div,
        panning: Signal<bool>,
    ) -> impl IntoView {
        let bounds = NodeRef::<leptos::html::Div>::new();
        let zoom_start = zoom_tool::enable_zoom_tool(ui, viewport, bounds);
        let alt = RwSignal::new(false);
        let inverted = move || {
            editor
                && ui.config.with(|config| {
                    config
                        .timeline_segment_at(ui.time.get())
                        .is_some_and(|index| {
                            config.timeline[index].enabled && config.timeline[index].invert
                        })
                })
        };
        let key_down = window_event_listener(ev::keydown, move |e| {
            if e.key() == "Alt" && ui.studio.tool.get_untracked() == CanvasTool::Zoom {
                e.prevent_default();
                alt.set(true);
            } else {
                alt.set(e.alt_key());
            }
        });
        let key_up = window_event_listener(ev::keyup, move |e| {
            if e.key() == "Alt" && ui.studio.tool.get_untracked() == CanvasTool::Zoom {
                e.prevent_default();
                alt.set(false);
            } else {
                alt.set(e.alt_key());
            }
        });
        let reset_alt = window_event_listener(ev::blur, move |_| alt.set(false));
        on_cleanup(move || {
            key_down.remove();
            key_up.remove();
            reset_alt.remove();
        });
        let moved = RwSignal::new(false);
        let rotate_drag = RwSignal::new(None::<(f64, f64, f64, f64, f64)>);
        let rotate_hud = RwSignal::new(None::<f64>);
        if editor {
            let rot_move = window_event_listener(ev::mousemove, move |e| {
                if e.buttons() & 1 == 0 {
                    if rotate_drag.get_untracked().is_some() {
                        rotate_drag.set(None);
                        rotate_hud.set(None);
                    }
                    return;
                }
                if let Some((cx, cy, start_a, start_deg, _)) = rotate_drag.get_untracked() {
                    let cur_a = (f64::from(e.client_y()) - cy).atan2(f64::from(e.client_x()) - cx);
                    let delta_deg = (cur_a - start_a).to_degrees();
                    let next = crate::rotate_tool::snap_angle(start_deg + delta_deg, e.shift_key());
                    rotate_hud.set(Some(next));
                    ui.config.update(|c| c.rotation_deg = next);
                }
            });
            let rot_up = window_event_listener(ev::mouseup, move |e| {
                if e.button() == 0
                    && let Some((_, _, _, start_deg, _)) = rotate_drag.get_untracked()
                {
                    rotate_drag.set(None);
                    let final_deg = rotate_hud.get_untracked().unwrap_or(start_deg);
                    rotate_hud.set(None);
                    if (final_deg - start_deg).abs() > 0.01 {
                        moved.set(true);
                        ui.edit_extract(|c| c.rotation_deg = final_deg);
                    }
                }
            });
            let rot_blur = window_event_listener(ev::blur, move |_| {
                rotate_drag.set(None);
                rotate_hud.set(None);
            });
            on_cleanup(move || {
                rot_move.remove();
                rot_up.remove();
                rot_blur.remove();
            });
            let movement = window_event_listener(ev::mousemove, move |e| {
                if e.buttons() & 1 == 0 {
                    if ui.studio.roi_drag.get_untracked().is_some() {
                        ui.studio.roi_drag.set(None);
                    }
                    return;
                }
                if let Some(mut drag) = ui.studio.roi_drag.get_untracked()
                    && let Some(point) = frame_point(bounds, &e)
                {
                    drag.update(point, &e);
                    let snapped = drag.rect_snapped(ui, bounds, e.ctrl_key());
                    ui.studio.snapped_guide.set(snapped.and_then(|(_, g)| g));
                    ui.studio.roi_drag.set(Some(drag));
                }
            });
            let release = window_event_listener(ev::mouseup, move |e| {
                if e.button() != 0 {
                    return;
                }
                if let Some(mut drag) = ui.studio.roi_drag.get_untracked() {
                    ui.studio.roi_drag.set(None);
                    ui.studio.snapped_guide.set(None);
                    if let Some(point) = frame_point(bounds, &e)
                        && editing_tool(ui.studio.tool.get_untracked())
                        && ui.route.get_untracked() == "Extract"
                        && !ui.closing.get_untracked()
                    {
                        drag.update(point, &e);
                        match drag.gesture {
                            Gesture::Draw(excluded) => {
                                if let Some(rect) = roi_geometry::draw(drag.start, drag.current) {
                                    moved.set(true);
                                    ui.add_region(excluded, rect);
                                }
                            }
                            Gesture::Edit(id, _, _) if drag.current != drag.start => {
                                if let Some((rect, _)) = drag.rect_snapped(ui, bounds, e.ctrl_key())
                                {
                                    moved.set(true);
                                    ui.update_region(id, rect);
                                }
                            }
                            Gesture::Edit(..) => {}
                        }
                    }
                }
            });
            let blur = window_event_listener(ev::blur, move |_| {
                ui.studio.roi_drag.set(None);
                ui.studio.snapped_guide.set(None);
            });
            on_cleanup(move || {
                movement.remove();
                release.remove();
                blur.remove();
            });
        }
        let regions = move |excluded| {
            let id = RegionId { excluded, index: 0 };
            let rectangles = if editor {
                ui.config.with(|c| id.list(c).to_vec())
            } else {
                ui.project.with(|project| {
                    project
                        .as_ref()
                        .map(|p| id.list(&p.config).to_vec())
                        .unwrap_or_default()
                })
            };
            rectangles.into_iter().enumerate().map(|(index,rect)| {
            let id = RegionId {excluded, index};
            let label = if excluded {format!("Exclude {}", index+1)} else {format!("R{}",index+1)};
            view! {
                <div class="roi" class:excluded=excluded class:editable=editor
                    class:selected=move ||editor&&ui.studio.roi.get()==Some(id)
                    class:roi-inactive=move ||!rect.active_at(ui.time.get())
                    style=move ||helpers::region_style(if editor {displayed(ui,id,rect)} else {rect})
                    on:mousedown=move |e|if editor {begin_edit(ui,bounds,&e,id,(0,0))}
                    on:dblclick=move |e|if editor {e.stop_propagation();}>
                    {if editor {
                        let name = if excluded {format!("Select exclusion {}",index+1)} else {format!("Select region {}",index+1)};
                        view! {<button type="button" class="roi-pick" aria-label=name aria-pressed=move ||if ui.studio.roi.get()==Some(id){"true"}else{"false"}
                            on:click=move |_|if editing_tool(ui.studio.tool.get_untracked()) {ui.studio.roi.set(Some(id));}>{label}</button>}.into_any()
                    } else {view! {<span class="roi-label">{label}</span>}.into_any()}}
                    {editor.then(||HANDLES.into_iter().map(|(name,edges)|view! {
                        <div class="roi-handle" data-handle=name aria-hidden="true"
                            on:mousedown=move |e|begin_edit(ui,bounds,&e,id,edges)></div>
                    }).collect_view())}
                </div>
            }
        }).collect_view()
        };
        view! {
            <div class="frame" class:editable=editor node_ref=bounds
                class:ocr-inverted=inverted data-ocr-inverted=move ||inverted().to_string()
                class:select-tool-active=move ||ui.studio.tool.get() == CanvasTool::Select
                class:tool-select=move ||ui.studio.tool.get() == CanvasTool::Select
                class:region-tool-active=move ||ui.studio.tool.get() == CanvasTool::Region
                class:tool-region=move ||ui.studio.tool.get() == CanvasTool::Region
                class:tool-exclude=move ||ui.studio.tool.get() == CanvasTool::Region && ui.studio.exclusion_mode.get()
                class:hand-tool-active=move ||ui.studio.tool.get() == CanvasTool::Hand
                class:rotate-tool-active=move ||ui.studio.tool.get() == CanvasTool::Rotate
                class:zoom-tool-active=move ||ui.studio.tool.get() == CanvasTool::Zoom
                class:panning=move ||panning.get()
                class:zoom-out=move ||ui.studio.tool.get() == CanvasTool::Zoom && alt.get()
                style=move ||ui.source.with(|s|s.as_ref().map(|s|{
                    let zoom = ui.studio.zoom.get();
                    let w = f64::from(s.media.width.max(1));
                    let h = f64::from(s.media.height.max(1));
                    let deg = if editor { ui.config.with(|c| c.rotation_deg) } else { 0.0 };
                    let rad = deg.to_radians();
                    let (sin, cos) = (rad.sin().abs(), rad.cos().abs());
                    let rw = (w * cos + h * sin).max(1.0);
                    let rh = (w * sin + h * cos).max(1.0);
                    let media_w = (w / rw) * 100.0;
                    let media_h = (h / rh) * 100.0;
                    format!(
                        "--frame-ratio:{:.6};--zoom-width:{zoom}%;--zoom-scale:{};--media-w:{media_w:.4}%;--media-h:{media_h:.4}%;--media-rotate:{deg:.2}deg",
                        rw / rh,
                        f64::from(zoom) / 100.0
                    )
                }).unwrap_or_default())
                on:mousemove=move |e| alt.set(e.alt_key())
                on:mousedown=move |e| {
                    if e.button() != 0 || ui.closing.get_untracked() { return; }
                    if e.detail() < 2 { moved.set(false); }
                    match ui.studio.tool.get_untracked() {
                        CanvasTool::Zoom => zoom_start(e),
                        CanvasTool::Rotate if editor && e.detail() < 2 => {
                            if let Some(el) = bounds.get_untracked() {
                                let r = el.get_bounding_client_rect();
                                let cx = r.left() + r.width() * 0.5;
                                let cy = r.top() + r.height() * 0.5;
                                let start_a = (f64::from(e.client_y()) - cy).atan2(f64::from(e.client_x()) - cx);
                                let start_deg = ui.config.with_untracked(|c| c.rotation_deg);
                                rotate_drag.set(Some((cx, cy, start_a, start_deg, 0.0)));
                                rotate_hud.set(Some(start_deg));
                                e.prevent_default();
                            }
                        }
                        CanvasTool::Select if editor => ui.studio.roi.set(None),
                        CanvasTool::Region if editor && e.detail() < 2 => {
                            if let Some(point) = frame_point(bounds, &e) {
                                ui.studio.roi.set(None);
                                ui.studio.roi_drag.set(Some(Drag::new(Gesture::Draw(ui.studio.exclusion_mode.get_untracked()), point, 16.0 / 9.0)));
                            }
                        }
                        _ => {}
                    }
                }
                on:dblclick=move |_| {
                    if ui.closing.get_untracked() { return; }
                    match ui.studio.tool.get_untracked() {
                        CanvasTool::Select if !moved.get_untracked() && ui.studio.roi_drag.get_untracked().is_none() => {
                            ui.toggle_focus_mode();
                        }
                        CanvasTool::Hand => ui.studio.fit_view(),
                        CanvasTool::Rotate if editor => {
                            rotate_drag.set(None);
                            rotate_hud.set(None);
                            ui.edit_extract(|c| c.rotation_deg = 0.0);
                        }
                        _ => {}
                    }
                }>
                <img class="source-frame" src=move ||ui.preview_url.get() alt=move ||if inverted(){"Color-inverted preview for OCR; original video is unchanged"}else{"Original decoded source frame"} draggable="false"/>
                <SourceVideo ui editor/>
                {editor.then(|| view! {
                    <Show when=move || ui.studio.guides.get()>
                        <div class="safe-guides-overlay" aria-hidden="true">
                            <div class="action-safe"></div>
                            <div class="title-safe"></div>
                            <div class="center-h"></div>
                            <div class="center-v"></div>
                        </div>
                    </Show>
                })}
                {move ||regions(false)}{move ||regions(true)}
                {editor.then(||view! {{move ||ui.studio.zoom_hud.get().map(|zoom|view! {
                    <span class="zoom-hud mono" aria-hidden="true">{format!("{zoom}%")}</span>
                })}})}
                {editor.then(||view! {{move ||rotate_hud.get().map(|deg|view! {
                    <span class="rotate-hud mono" role="status" aria-live="polite">{crate::rotate_tool::format_angle(deg)}</span>
                })}})}
                {editor.then(||view! {
                    {move || {
                        let id = ui.studio.roi.get().filter(|id| !id.excluded && ui.studio.guides.get())?;
                        let rect = ui.config.with(|c| id.list(c).get(id.index).copied())?;
                        Some(GUIDES.into_iter().map(|(name,edges)|view! {
                            <div class="roi-guide" class:vertical={edges.0 != 0} data-guide=name aria-hidden="true"
                                style=move ||guide_style(displayed(ui,id,rect),edges)
                                on:mousedown=move |e|begin_edit(ui,bounds,&e,id,edges)></div>
                        }).collect_view())
                    }}
                    {move || {
                        let drag = ui.studio.roi_drag.get()?;
                        let Gesture::Draw(excluded)=drag.gesture else {return None;};
                        let rect = drag.rect()?;
                        Some(view! {<div class="roi-draft" class:excluded=excluded style=helpers::region_style(rect)>
                            <span class="roi-label mono">{format!("{:.2} × {:.2}",rect.width,rect.height)}</span>
                        </div>})
                    }}
                })}
            </div>
        }
    }

    #[component]
    pub(crate) fn Regions(ui: Ui) -> impl IntoView {
        let value = RwSignal::new("0,0.7,1,0.3".to_string());
        let exclude = RwSignal::new(false);
        let rows = move |excluded| {
            ui.config.with(|c| {
        RegionId {excluded,index:0}.list(c).iter().copied().enumerate().map(|(index,rect)| {
            let id = RegionId {excluded,index};
            let number = index+1;
            let kind = if excluded { "Exclusion" } else { "Region" };
            let field = format!("{kind} {number} normalized coordinates");
            let remove = format!("Remove {} {number}",kind.to_ascii_lowercase());
            let remove_disabled = !excluded && c.regions.len() == 1;
            view! {
                <div class="region-row" class:selected=move ||ui.studio.roi.get()==Some(id)>
                    <div class="region-row-head">
                        <button class="region-select" type="button" aria-pressed=move ||if ui.studio.roi.get()==Some(id){"true"}else{"false"}
                            on:click=move |_|ui.studio.roi.set(Some(id))>{format!("{kind} {number}")}</button>
                        <button type="button" class="region-remove" aria-label=remove disabled=remove_disabled on:click=move |_|{ui.remove_region(id);}>"Remove"</button>
                    </div>
                    <input class="region-coords mono" aria-label=field prop:value=format!("{:.4}, {:.4}, {:.4}, {:.4}",rect.x,rect.y,rect.width,rect.height)
                        on:focus=move |_|ui.studio.roi.set(Some(id))
                        on:change={move |e|match event_target_value(&e).parse::<Rect>() {
                            Ok(mut next)=>{
                                if next.start_ms.is_none() { next.start_ms = rect.start_ms; }
                                if next.end_ms.is_none() { next.end_ms = rect.end_ms; }
                                ui.update_region(id,next);
                            },
                            Err(error)=>ui.error.set(Some(error.to_string())),
                        }}/>
                    <div class="region-timing">
                        <input type="text" inputmode="numeric" class="mono" placeholder="00:00:00.000" aria-label=format!("{kind} {number} start time")
                            title="Start time (HH:MM:SS.mmm, type digits from milliseconds upward)"
                            prop:value=rect.start_ms.map(|ms| nvsf_core::time_mask::TimeMask::from_ms(ms).formatted()).unwrap_or_default()
                            on:input=move |e| {
                                let v = event_target_value(&e);
                                if v.trim().is_empty() {
                                    if let Ok(next) = rect.with_window(None, rect.end_ms) {
                                        ui.update_region(id, next);
                                    }
                                } else {
                                    let mut mask = nvsf_core::time_mask::TimeMask::from_ms(rect.start_ms.unwrap_or(0));
                                    mask.apply_edit(&v);
                                    let max_ms = ui.source.with_untracked(|s| s.as_ref().and_then(|s| s.media.duration_ms));
                                    let clamped = mask.commit_clamped(max_ms);
                                    if let Ok(next) = rect.with_window(Some(clamped), rect.end_ms) {
                                        ui.update_region(id, next);
                                    }
                                }
                            }/>
                        <input type="text" inputmode="numeric" class="mono" placeholder="00:00:00.000" aria-label=format!("{kind} {number} end time")
                            title="End time (HH:MM:SS.mmm, type digits from milliseconds upward)"
                            prop:value=rect.end_ms.map(|ms| nvsf_core::time_mask::TimeMask::from_ms(ms).formatted()).unwrap_or_default()
                            on:input=move |e| {
                                let v = event_target_value(&e);
                                if v.trim().is_empty() {
                                    if let Ok(next) = rect.with_window(rect.start_ms, None) {
                                        ui.update_region(id, next);
                                    }
                                } else {
                                    let mut mask = nvsf_core::time_mask::TimeMask::from_ms(rect.end_ms.unwrap_or(0));
                                    mask.apply_edit(&v);
                                    let max_ms = ui.source.with_untracked(|s| s.as_ref().and_then(|s| s.media.duration_ms));
                                    let clamped = mask.commit_clamped(max_ms);
                                    if let Ok(next) = rect.with_window(rect.start_ms, Some(clamped)) {
                                        ui.update_region(id, next);
                                    }
                                }
                            }/>
                    </div>
                    <div class="region-timing-actions">
                        <button type="button" on:click=move |_| {
                            let now = ui.time.get_untracked();
                            let end = rect.end_ms.filter(|&e| e > now);
                            if let Ok(next) = rect.with_window(Some(now), end) {
                                ui.update_region(id, next);
                            }
                        }>"In = CTI"</button>
                        <button type="button" on:click=move |_| {
                            let now = ui.time.get_untracked();
                            let start = rect.start_ms.filter(|&s| s < now);
                            if let Ok(next) = rect.with_window(start, Some(now)) {
                                ui.update_region(id, next);
                            }
                        }>"Out = CTI"</button>
                        <button type="button" on:click=move |_| {
                            if let Ok(next) = rect.with_window(None, None) {
                                ui.update_region(id, next);
                            }
                        }>"Full video"</button>
                    </div>
                </div>
            }
        }).collect_view()
    })
        };
        view! {
            <details class="regions" open>
                <summary>"Regions and exclusions"</summary>
                <p class="hint">"Coordinates: x, y, width, height, each from 0 to 1."</p>
                <div class="region-list">{move ||rows(false)}</div>
                <div class="region-list">{move ||rows(true)}</div>
                <div class="region-add">
                    <label for="new-region" class="sr-only">"New normalized region coordinates"</label>
                    <input id="new-region" prop:value=move ||value.get() on:input=move |e|value.set(event_target_value(&e))/>
                    <label class="check"><input type="checkbox" on:change=move |e|exclude.set(event_target_checked(&e))/><span>"Exclude"</span></label>
                    <button type="button" on:click={move |_|match value.get_untracked().parse::<Rect>() {
                        Ok(rect)=>ui.add_region(exclude.get_untracked(),rect),
                        Err(error)=>ui.error.set(Some(error.to_string())),
                    }}>"Add region"</button>
                </div>
            </details>
        }.into_any()
    }
}

#[cfg(target_arch = "wasm32")]
pub(crate) use dom::{Drag, Regions, RoiCanvas};
