fn tick_step(pixels_per_unit: f64) -> f64 {
    let desired = 80.0 / pixels_per_unit;
    let decade = 10_f64.powf(desired.log10().floor());
    [1.0, 2.0, 5.0, 10.0]
        .into_iter()
        .map(|step| step * decade)
        .find(|&step| step >= desired)
        .unwrap_or(10.0 * decade)
}

#[cfg(target_arch = "wasm32")]
mod dom {
    use super::tick_step;
    use crate::{state::Ui, studio_state::CanvasGuide, zoom_tool::Div};
    use leptos::{ev, prelude::*};
    use std::fmt::Write;
    use wasm_bindgen::{JsCast, closure::Closure};
    use web_sys::{Element, PointerEvent, ResizeObserver};

    #[derive(Clone, Copy)]
    struct Geometry {
        view: [f64; 4],
        frame: [f64; 4],
    }

    fn measure(el: &Element, frame: &Element) -> Option<Geometry> {
        let origin = |el: &Element| {
            let rect = el.get_bounding_client_rect();
            let x = rect.left() + f64::from(el.client_left());
            let y = rect.top() + f64::from(el.client_top());
            (x, y)
        };
        let (x, y) = origin(el);
        let (left, top) = origin(&el.parent_element()?);
        let rect = frame.get_bounding_client_rect();
        let dimensions = (f64::from(el.client_width()), f64::from(el.client_height()));
        Some(Geometry {
            view: [x - left, y - top, dimensions.0, dimensions.1],
            frame: [rect.left() - x, rect.top() - y, rect.width(), rect.height()],
        })
    }

    fn box_style([x, y, width, height]: [f64; 4]) -> String {
        format!("left:{x}px;top:{y}px;width:{width}px;height:{height}px")
    }

    fn source_size(ui: Ui, x_axis: bool) -> f64 {
        ui.source.with(|source| {
            let Some(media) = source.as_ref().map(|source| &source.media) else {
                return 0.0;
            };
            f64::from(if x_axis { media.width } else { media.height })
        })
    }

    fn ticks(ui: Ui, geometry: Geometry, horizontal: bool) -> Option<impl IntoView> {
        let Geometry { view, frame } = geometry;
        let axis = if horizontal { 0 } else { 1 };
        let (origin, visible, size) = (frame[axis], view[axis + 2], frame[axis + 2]);
        let total = source_size(ui, horizontal);
        if total <= 0.0 || visible <= 0.0 || size <= 0.0 {
            return None;
        }
        let unit = ui.studio.ruler_unit.get();
        let converted = unit.per_pixel(total);
        let scale = size / (converted * total);
        let minor = tick_step(scale) / 5.0;
        let spacing = minor * scale;
        let start = (-origin / spacing).ceil().max(0.0) as i64;
        let end = ((visible - origin).min(size) / spacing).floor() as i64;
        let (mut major_path, mut minor_path) = (String::new(), String::new());
        let mut labels = Vec::new();
        for i in start..=end {
            let at = origin + i as f64 * spacing;
            let (path, inner) = if i % 5 == 0 {
                let value = unit.format(i as f64 * minor / converted, total);
                let placement = if horizontal {
                    format!("translate({} 12)", at + 3.0)
                } else {
                    format!("translate(12 {}) rotate(-90)", at + 3.0)
                };
                labels.push(
                    leptos::svg::text()
                        .attr("class", "ruler-label")
                        .attr("fill", "currentColor")
                        .attr("text-anchor", if horizontal { "start" } else { "end" })
                        .attr("transform", placement)
                        .child(value),
                );
                (&mut major_path, 15)
            } else {
                (&mut minor_path, 20)
            };
            let _ = if horizontal {
                write!(path, "M{at:.2} {inner}V24")
            } else {
                write!(path, "M{inner} {at:.2}H24")
            };
        }
        Some(view! {
            <svg><path class="ruler-minor" fill="none" stroke="currentColor" d=minor_path/>
                <path class="ruler-major" fill="none" stroke="currentColor" d=major_path/>{labels}
            </svg>
        })
    }

    #[derive(Clone, Copy)]
    struct Drag {
        pointer: i32,
        guide: Option<CanvasGuide>,
        horizontal: bool,
        position: f64,
        offset: f64,
    }

    fn position(viewport: Div, e: &PointerEvent, horizontal: bool) -> Option<f64> {
        let el = viewport.get_untracked()?;
        let frame = el.query_selector(".frame").ok()??;
        let rect = frame.get_bounding_client_rect();
        let (client, start, size) = if horizontal {
            (e.client_y(), rect.top(), rect.height())
        } else {
            (e.client_x(), rect.left(), rect.width())
        };
        (size > 0.0).then(|| (f64::from(client) - start) / size)
    }

    fn snap_guide(ui: Ui, horizontal: bool, raw: f64, bypass: bool) -> f64 {
        if bypass || !ui.studio.snap_to_guides.get_untracked() {
            return raw;
        }
        let tol = 0.015;
        let mut best = raw;
        let mut best_d = tol;
        for target in [0.0, 0.5, 1.0] {
            let d = (target - raw).abs();
            if d <= best_d {
                best = target;
                best_d = d;
            }
        }
        ui.config.with_untracked(|c| {
            for rect in c.regions.iter().chain(&c.exclusions) {
                let edges = if horizontal {
                    [rect.y, rect.y + rect.height / 2.0, rect.y + rect.height]
                } else {
                    [rect.x, rect.x + rect.width / 2.0, rect.x + rect.width]
                };
                for target in edges {
                    let d = (target - raw).abs();
                    if d <= best_d {
                        best = target;
                        best_d = d;
                    }
                }
            }
        });
        best
    }

    fn in_viewport(viewport: Div, e: &PointerEvent) -> bool {
        viewport.get_untracked().is_some_and(|el| {
            let rect = el.get_bounding_client_rect();
            let (x, y) = (f64::from(e.client_x()), f64::from(e.client_y()));
            x >= rect.left() && x <= rect.right() && y >= rect.top() && y <= rect.bottom()
        })
    }

    /// Maps normalized frame coordinate to pixel offset inside the FULL viewport layer
    /// so every Photoshop-style guide spans edge-to-edge across frame AND empty pasteboard.
    fn guide_style(geometry: Geometry, horizontal: bool, pos: f64) -> String {
        if horizontal {
            let y = geometry.frame[1] + pos * geometry.frame[3];
            format!("top:{y:.2}px")
        } else {
            let x = geometry.frame[0] + pos * geometry.frame[2];
            format!("left:{x:.2}px")
        }
    }

    fn readout(ui: Ui, horizontal: bool, position: f64) -> String {
        let total = source_size(ui, !horizontal);
        let unit = ui.studio.ruler_unit.get();
        unit.format(position * total, total)
    }

    #[component]
    pub(crate) fn Rulers(ui: Ui, viewport: Div) -> impl IntoView {
        let geometry = RwSignal::new(None::<Geometry>);
        Effect::new(move |_| {
            let Some(el) = viewport.get() else {
                return;
            };
            let Ok(Some(frame)) = el.query_selector(".frame") else {
                return;
            };
            geometry.set(measure(&el, &frame));
            let (scroll, picture) = (el.clone(), frame.clone());
            let callback =
                Closure::<dyn FnMut()>::new(move || geometry.set(measure(&scroll, &picture)));
            let listener = callback.as_ref().unchecked_ref();
            let observer = ResizeObserver::new(listener).ok();
            if let Some(observer) = &observer {
                observer.observe(&el);
                observer.observe(&frame);
            }
            let _ = el.add_event_listener_with_callback("scroll", listener);
            let cleanup = StoredValue::new_local((el, observer, callback));
            on_cleanup(move || {
                cleanup.with_value(|(el, observer, callback)| {
                    if let Some(observer) = observer {
                        observer.disconnect();
                    }
                    let listener = callback.as_ref().unchecked_ref();
                    let _ = el.remove_event_listener_with_callback("scroll", listener);
                })
            });
        });
        let drag = RwSignal::new(None::<Drag>);
        let begin = move |e: PointerEvent, horizontal, guide: Option<CanvasGuide>| {
            if e.button() == 0
                && e.is_primary()
                && !ui.closing.get_untracked()
                && let Some(raw) = position(viewport, &e, horizontal)
            {
                let value = guide.map_or(raw, |g| g.position);
                if guide.is_none() {
                    ui.studio.guides.set(true);
                }
                e.prevent_default();
                e.stop_propagation();
                drag.set(Some(Drag {
                    pointer: e.pointer_id(),
                    guide,
                    horizontal,
                    position: value,
                    offset: raw - value,
                }));
            }
        };
        let sample = move |e: &PointerEvent| {
            let mut state = drag.get_untracked()?;
            if state.pointer != e.pointer_id() {
                return None;
            }
            let raw = position(viewport, e, state.horizontal)? - state.offset;
            state.position = snap_guide(ui, state.horizontal, raw, e.ctrl_key());
            Some(state)
        };
        let over_ruler = |e: &PointerEvent| {
            document()
                .element_from_point(e.client_x() as f32, e.client_y() as f32)
                .is_some_and(|el| el.closest(".ruler").ok().flatten().is_some())
        };
        let movement = window_event_listener(ev::pointermove, move |e| {
            if let Some(state) = sample(&e) {
                drag.set(Some(state));
            }
        });
        let end = move |e: PointerEvent| {
            drag.update(|current| {
                *current = current.filter(|state| state.pointer != e.pointer_id())
            });
        };
        let release = window_event_listener(ev::pointerup, move |e| {
            if let Some(state) = sample(&e) {
                let inside_vp = in_viewport(viewport, &e) && !over_ruler(&e);
                match state.guide {
                    Some(guide) if !inside_vp => ui.studio.remove_canvas_guide(guide.id),
                    Some(guide) if (state.position - guide.position).abs() > 1e-9 => {
                        ui.studio.move_canvas_guide(guide.id, state.position)
                    }
                    None if inside_vp => {
                        ui.studio.add_canvas_guide(state.horizontal, state.position);
                    }
                    _ => {}
                }
            }
            end(e);
        });
        let cancel = window_event_listener(ev::pointercancel, end);
        let blur = window_event_listener(ev::blur, move |_| drag.set(None));
        Effect::new(move |_| {
            ui.studio.source_generation.get();
            ui.closing.get();
            drag.set(None);
        });
        on_cleanup(move || {
            movement.remove();
            release.remove();
            cancel.remove();
            blur.remove();
        });
        view! {
            <Show when=move ||ui.studio.show_rulers.get()>
                <button type="button" id="ruler-unit-btn" title="Change ruler units"
                    aria-label=move ||format!("Change ruler units (current: {})", ui.studio.ruler_unit.get().label())
                    on:click=move |_|ui.studio.set_ruler_unit(ui.studio.ruler_unit.get_untracked().next())>
                    {move ||ui.studio.ruler_unit.get().code()}
                </button>
                <svg id="ruler-top" class="ruler ruler-top" aria-hidden="true" on:pointerdown=move |e|begin(e,true,None)>
                    {move ||geometry.get().and_then(|value|ticks(ui,value,true))}
                </svg>
                <svg id="ruler-left" class="ruler ruler-left" aria-hidden="true" on:pointerdown=move |e|begin(e,false,None)>
                    {move ||geometry.get().and_then(|value|ticks(ui,value,false))}
                </svg>
            </Show>
            // Subtle 4-edge drag strips let users pull Photoshop-style guides from ANY side (top/bottom/left/right).
            <Show when=move || ui.source.with(Option::is_some)>
                <div class="guide-edge-strip top" aria-hidden="true" title="Drag down to add horizontal guide" on:pointerdown=move |e|begin(e,true,None)></div>
                <div class="guide-edge-strip bottom" aria-hidden="true" title="Drag up to add horizontal guide" on:pointerdown=move |e|begin(e,true,None)></div>
                <div class="guide-edge-strip left" aria-hidden="true" title="Drag right to add vertical guide" on:pointerdown=move |e|begin(e,false,None)></div>
                <div class="guide-edge-strip right" aria-hidden="true" title="Drag left to add vertical guide" on:pointerdown=move |e|begin(e,false,None)></div>
            </Show>
            <Show when=move || ui.studio.guides.get() && geometry.with(Option::is_some)>
                <div class="canvas-guides-layer" style=move ||geometry.get().map(|g| box_style(g.view))>
                    {move || {
                        let Some(g) = geometry.get() else { return Vec::new(); };
                        ui.studio.canvas_guides.get().into_iter().map(|guide| {
                            let horizontal = guide.horizontal;
                            let id = guide.id;
                            let moving = move || drag.get().filter(|state|state.guide.is_some_and(|cur|cur.id == id));
                            let remove = move ||ui.studio.remove_canvas_guide(id);
                            view! {
                                <div class="canvas-guide"
                                    class:horizontal=horizontal
                                    class:vertical=!horizontal
                                    class:snapped=move || ui.studio.snapped_guide.get() == Some(id)
                                    style=move ||guide_style(g, horizontal, moving().map_or(guide.position, |state|state.position))
                                    on:pointerdown=move |e|begin(e,horizontal,Some(guide))
                                    on:dblclick=move |_|remove()
                                    on:keydown=move |e|if matches!(e.key().as_str(), "Delete" | "Backspace") {
                                        e.prevent_default(); remove();
                                    }>
                                    <button type="button" class="canvas-guide-remove"
                                        aria-label=move ||format!("Remove {} guide at {}", if horizontal {"horizontal"} else {"vertical"},readout(ui,horizontal,guide.position))
                                        on:pointerdown=move |e|e.stop_propagation() on:click=move |_|remove()>"×"</button>
                                    {move ||moving().map(|state|view! {<span class="canvas-guide-readout" aria-hidden="true">{readout(ui,horizontal,state.position)}</span>})}
                                </div>
                            }
                        }).collect::<Vec<_>>()
                    }}
                    {move || {
                        let g = geometry.get()?;
                        drag.get().filter(|state|state.guide.is_none()).map(|state| view! {
                            <div class="canvas-guide draft" class:horizontal=state.horizontal class:vertical=!state.horizontal style=guide_style(g, state.horizontal, state.position)>
                                <span class="canvas-guide-readout" aria-hidden="true">{readout(ui,state.horizontal,state.position)}</span>
                            </div>
                        })
                    }}
                </div>
            </Show>
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub(crate) use dom::Rulers;

#[cfg(test)]
mod tests {
    use {super::tick_step, crate::studio_state::RulerUnit};

    #[test]
    fn ruler_units_use_96_dpi_and_the_axis_length() {
        for (unit, expected) in RulerUnit::ALL.into_iter().zip([
            "96 px", "25.4 mm", "2.54 cm", "1 in", "72 pt", "6 pc", "25%",
        ]) {
            assert_eq!(unit.format(96.0, 384.0), expected);
        }
        assert_eq!(RulerUnit::Percent.format(1.0, 0.0), "100%");
    }
    #[test]
    fn major_ticks_keep_useful_spacing_as_the_frame_scales() {
        assert_eq!(
            [0.1, 1.0, 40.0, 100.0].map(tick_step),
            [1000.0, 100.0, 2.0, 1.0]
        );
    }
}
