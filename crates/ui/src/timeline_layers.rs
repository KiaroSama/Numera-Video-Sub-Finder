#[cfg(any(target_arch = "wasm32", test))]
use nvsf_core::Rect;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlayheadDragMode {
    Undecided,
    Scrub,
    Zoom,
}

/// Pure hysteresis axis-lock so horizontal CTI scrubbing never accidentally freezes into zoom.
pub(crate) fn classify_playhead_drag(
    mode: PlayheadDragMode,
    dx_abs: i32,
    dy_abs: i32,
) -> PlayheadDragMode {
    if mode != PlayheadDragMode::Undecided {
        return mode;
    }
    if dx_abs >= 4 && f64::from(dx_abs) >= f64::from(dy_abs) * 1.25 {
        PlayheadDragMode::Scrub
    } else if dy_abs >= 14 && f64::from(dy_abs) > f64::from(dx_abs) * 1.8 {
        PlayheadDragMode::Zoom
    } else {
        PlayheadDragMode::Undecided
    }
}

/// Chooses the default timed window when creating a new region/exclusion layer in the timeline.
pub(crate) fn default_new_layer_window(
    in_ms: u64,
    out_ms: Option<u64>,
    cti_ms: u64,
    duration_ms: u64,
) -> (Option<u64>, Option<u64>) {
    if duration_ms == 0 {
        return (None, None);
    }
    let has_io = in_ms > 0 || out_ms.is_some();
    if has_io {
        let start = in_ms.min(duration_ms.saturating_sub(1));
        let end = out_ms.unwrap_or(duration_ms).min(duration_ms);
        if end > start {
            return (Some(start), Some(end));
        }
    }
    let start = cti_ms.min(duration_ms.saturating_sub(1));
    let end = start.saturating_add(10_000).min(duration_ms).max(start + 1);
    (Some(start), Some(end.min(duration_ms)))
}

#[cfg(target_arch = "wasm32")]
mod dom {
    use super::*;
    use crate::{state::Ui, undo::RegionId};
    use leptos::prelude::*;
    use nvsf_core::ExtractConfig;

    pub(crate) struct LayerItem {
        pub id: RegionId,
        pub label: String,
        pub start_ms: Option<u64>,
        pub end_ms: Option<u64>,
        pub timed: bool,
    }

    pub(crate) fn all_layers(config: &ExtractConfig) -> Vec<LayerItem> {
        let mut items = Vec::with_capacity(config.regions.len() + config.exclusions.len());
        for (i, r) in config.regions.iter().enumerate() {
            items.push(LayerItem {
                id: RegionId {
                    excluded: false,
                    index: i,
                },
                label: format!("R{}", i + 1),
                start_ms: r.start_ms,
                end_ms: r.end_ms,
                timed: r.is_timed(),
            });
        }
        for (i, r) in config.exclusions.iter().enumerate() {
            items.push(LayerItem {
                id: RegionId {
                    excluded: true,
                    index: i,
                },
                label: format!("E{}", i + 1),
                start_ms: r.start_ms,
                end_ms: r.end_ms,
                timed: r.is_timed(),
            });
        }
        items
    }

    pub(crate) fn add_new_layer(ui: Ui, excluded: bool) {
        let dur = ui.duration().unwrap_or(0);
        let (s, e) = default_new_layer_window(
            ui.studio.timeline_in.get_untracked(),
            ui.studio.timeline_out.get_untracked(),
            ui.time.get_untracked(),
            dur,
        );
        let base = if excluded {
            Rect::new_timed(0.05, 0.05, 0.25, 0.14, s, e)
        } else {
            Rect::new_timed(0.05, 0.72, 0.90, 0.22, s, e)
        };
        match base {
            Ok(rect) => {
                ui.add_region(excluded, rect);
                let kind = if excluded { "exclusion" } else { "region" };
                ui.push_notice(format!("Added {kind} layer on the timeline."));
            }
            Err(err) => ui.error.set(Some(err.to_string())),
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub(crate) use dom::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_window_uses_io_marks_or_ten_seconds_at_cti() {
        assert_eq!(default_new_layer_window(0, None, 0, 0), (None, None));
        assert_eq!(
            default_new_layer_window(5_000, Some(20_000), 1_000, 60_000),
            (Some(5_000), Some(20_000))
        );
        assert_eq!(
            default_new_layer_window(0, None, 15_000, 60_000),
            (Some(15_000), Some(25_000))
        );
        assert_eq!(
            default_new_layer_window(0, None, 58_000, 60_000),
            (Some(58_000), Some(60_000))
        );
        let rect = Rect::new_timed(0.0, 0.7, 1.0, 0.3, Some(1_000), Some(5_000)).unwrap();
        assert!(rect.is_timed());
    }

    #[test]
    fn playhead_drag_axis_lock_separates_scrub_from_zoom() {
        assert_eq!(
            classify_playhead_drag(PlayheadDragMode::Undecided, 2, 2),
            PlayheadDragMode::Undecided
        );
        assert_eq!(
            classify_playhead_drag(PlayheadDragMode::Undecided, 6, 3),
            PlayheadDragMode::Scrub
        );
        assert_eq!(
            classify_playhead_drag(PlayheadDragMode::Undecided, 4, 20),
            PlayheadDragMode::Zoom
        );
        // Once locked, opposite jitter must not flip modes.
        assert_eq!(
            classify_playhead_drag(PlayheadDragMode::Scrub, 0, 100),
            PlayheadDragMode::Scrub
        );
        assert_eq!(
            classify_playhead_drag(PlayheadDragMode::Zoom, 100, 0),
            PlayheadDragMode::Zoom
        );
    }
}
