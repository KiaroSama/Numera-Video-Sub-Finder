#[cfg(target_arch = "wasm32")]
use crate::{
    ipc,
    project_save::SetupSnapshot,
    roi_editor::Drag,
    state::Ui,
    undo::{ExtractEdit, History, RegionId},
};
#[cfg(target_arch = "wasm32")]
use {
    leptos::prelude::*,
    nvsf_core::{ExtractConfig, Project, Rect},
    serde_json::json,
    wasm_bindgen_futures::spawn_local,
};

#[cfg(target_arch = "wasm32")]
pub(crate) const PLAYBACK_RATES: [f64; 11] =
    [0.1, 0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 2.0, 4.0, 8.0, 10.0];

#[cfg(target_arch = "wasm32")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CanvasTool {
    Select,
    Region,
    Hand,
    Rotate,
    Zoom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RulerUnit {
    Px,
    Mm,
    Cm,
    In,
    Pt,
    Pc,
    Percent,
}

impl RulerUnit {
    pub(crate) const ALL: [Self; 7] = [
        Self::Px,
        Self::Mm,
        Self::Cm,
        Self::In,
        Self::Pt,
        Self::Pc,
        Self::Percent,
    ];

    pub(crate) fn code(self) -> &'static str {
        ["px", "mm", "cm", "in", "pt", "pc", "%"][self as usize]
    }

    #[cfg(target_arch = "wasm32")]
    pub(crate) fn next(self) -> Self {
        Self::ALL[(self as usize + 1) % Self::ALL.len()]
    }

    pub(crate) fn label(self) -> &'static str {
        [
            "Pixels",
            "Millimeters",
            "Centimeters",
            "Inches",
            "Points",
            "Picas",
            "Percent",
        ][self as usize]
    }

    pub(crate) fn format(self, px: f64, total_px: f64) -> String {
        let amount = format!("{:.3}", px * self.per_pixel(total_px));
        let value = amount.trim_end_matches('0').trim_end_matches('.');
        let gap = if self == Self::Percent { "" } else { " " };
        format!("{value}{gap}{}", self.code())
    }

    pub(crate) fn per_pixel(self, total_px: f64) -> f64 {
        match self {
            Self::Px => 1.0,
            Self::Mm => 25.4 / 96.0,
            Self::Cm => 2.54 / 96.0,
            Self::In => 1.0 / 96.0,
            Self::Pt => 72.0 / 96.0,
            Self::Pc => 6.0 / 96.0,
            Self::Percent => 100.0 / total_px.max(1.0),
        }
    }
}

#[cfg(target_arch = "wasm32")]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CanvasGuide {
    pub id: u64,
    pub horizontal: bool,
    pub position: f64,
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn format_playback_rate(rate: f64) -> String {
    let decimal = format!("{rate:.2}");
    format!("{}×", decimal.trim_end_matches('0').trim_end_matches('.'))
}

#[cfg(target_arch = "wasm32")]
#[derive(Clone, Copy)]
pub(crate) struct Studio {
    pub(crate) zoom: RwSignal<u32>,
    pub(crate) tools_width: RwSignal<i32>,
    pub(crate) fit_mode: RwSignal<bool>,
    pub(crate) show_rulers: RwSignal<bool>,
    pub(crate) ruler_unit: RwSignal<RulerUnit>,
    pub(crate) canvas_guides: RwSignal<Vec<CanvasGuide>>,
    pub(crate) next_guide_id: RwSignal<u64>,
    pub(crate) donate_open: RwSignal<bool>,
    pub(crate) surface: RwSignal<String>,
    pub(crate) palette: RwSignal<String>,
    pub(crate) accent: RwSignal<String>,
    pub(crate) font_size: RwSignal<u16>,
    pub(crate) snap_to_guides: RwSignal<bool>,
    pub(crate) guide_color: RwSignal<String>,
    pub(crate) timeline_follow_cti: RwSignal<bool>,
    pub(crate) snapped_guide: RwSignal<Option<u64>>,
    pub(crate) volume: RwSignal<f64>,
    pub(crate) rotate_flyout: RwSignal<bool>,
    pub(crate) preferences_open: RwSignal<bool>,
    pub(crate) tools_guide_open: RwSignal<bool>,
    pub(crate) tool: RwSignal<CanvasTool>,
    pub(crate) zoom_hud: RwSignal<Option<u32>>,
    pub(crate) zoom_tool: RwSignal<bool>,
    pub(crate) focus_mode: RwSignal<bool>,
    pub(crate) guides: RwSignal<bool>,
    pub(crate) exclusion_mode: RwSignal<bool>,
    pub(crate) loading_video: RwSignal<bool>,
    pub(crate) extract_baseline: RwSignal<Option<SetupSnapshot>>,
    pub(crate) playback_rate: RwSignal<f64>,
    pub(crate) audio_enabled: RwSignal<bool>,
    pub(crate) setup_saved: RwSignal<bool>,
    pub(crate) native_video_ready: RwSignal<bool>,
    pub(crate) native_scrub_frame: RwSignal<Option<(u64, f64, u64)>>,
    pub(crate) native_playing: RwSignal<bool>,
    pub(crate) scrubbing: RwSignal<bool>,
    pub(crate) thumbnail_busy: RwSignal<bool>,
    pub(crate) extract_video: crate::player_media::VideoRef,
    pub(crate) review_video: crate::player_media::VideoRef,
    pub(crate) playing: RwSignal<bool>,
    pub(crate) initial: RwSignal<bool>,
    pub(crate) roi: RwSignal<Option<RegionId>>,
    pub(crate) roi_drag: RwSignal<Option<Drag>>,
    pub(crate) shortcuts: RwSignal<bool>,
    pub(crate) menu_open: RwSignal<Option<usize>>,
    pub(crate) close_open: RwSignal<bool>,
    pub(crate) transport: RwSignal<crate::transport::Transport>,
    pub(crate) frame_duration: RwSignal<Option<u64>>,
    pub(crate) timeline_in: RwSignal<u64>,
    pub(crate) timeline_out: RwSignal<Option<u64>>,
    history: RwSignal<History<ExtractEdit>>,
    pub(crate) source_generation: RwSignal<u64>,
}

#[cfg(target_arch = "wasm32")]
impl Studio {
    pub(crate) fn new() -> Self {
        Self {
            zoom: RwSignal::new(100),
            tools_width: RwSignal::new(52),
            fit_mode: RwSignal::new(true),
            show_rulers: RwSignal::new(false),
            ruler_unit: RwSignal::new(RulerUnit::Px),
            canvas_guides: RwSignal::new(Vec::new()),
            next_guide_id: RwSignal::new(1),
            donate_open: RwSignal::new(false),
            surface: RwSignal::new("dark".into()),
            palette: RwSignal::new("graphite".into()),
            accent: RwSignal::new("crimson".into()),
            font_size: RwSignal::new(14),
            snap_to_guides: RwSignal::new(true),
            guide_color: RwSignal::new("#38bdf8".into()),
            timeline_follow_cti: RwSignal::new(true),
            snapped_guide: RwSignal::new(None),
            volume: RwSignal::new(1.0),
            rotate_flyout: RwSignal::new(false),
            preferences_open: RwSignal::new(false),
            tools_guide_open: RwSignal::new(false),
            tool: RwSignal::new(CanvasTool::Select),
            zoom_hud: RwSignal::new(None),
            zoom_tool: RwSignal::new(false),
            focus_mode: RwSignal::new(false),
            guides: RwSignal::new(true),
            exclusion_mode: RwSignal::new(false),
            loading_video: RwSignal::new(false),
            extract_baseline: RwSignal::new(None),
            playback_rate: RwSignal::new(1.0),
            audio_enabled: RwSignal::new(false),
            setup_saved: RwSignal::new(false),
            native_video_ready: RwSignal::new(false),
            native_scrub_frame: RwSignal::new(None),
            native_playing: RwSignal::new(false),
            scrubbing: RwSignal::new(false),
            thumbnail_busy: RwSignal::new(false),
            extract_video: NodeRef::new(),
            review_video: NodeRef::new(),
            playing: RwSignal::new(false),
            initial: RwSignal::new(false),
            roi: RwSignal::new(None),
            roi_drag: RwSignal::new(None),
            shortcuts: RwSignal::new(false),
            menu_open: RwSignal::new(None),
            close_open: RwSignal::new(false),
            transport: RwSignal::new(crate::transport::Transport::default()),
            frame_duration: RwSignal::new(None),
            timeline_in: RwSignal::new(0),
            timeline_out: RwSignal::new(None),
            history: RwSignal::new(History::default()),
            source_generation: RwSignal::new(0),
        }
    }

    pub(crate) fn reset_extract(self) {
        self.history.set(History::default());
        self.roi.set(None);
        self.roi_drag.set(None);
    }

    pub(crate) fn reset_source(self) {
        self.transport
            .update(crate::transport::Transport::reset_source);
        self.frame_duration.set(None);
        self.timeline_in.set(0);
        self.timeline_out.set(None);
        self.source_generation.update(|generation| *generation += 1);
        self.initial.set(false);
        self.playing.set(false);
        self.native_video_ready.set(false);
        self.native_scrub_frame.set(None);
        self.native_playing.set(false);
        self.scrubbing.set(false);
        self.zoom_hud.set(None);
        self.fit_view();
        self.clear_canvas_guides();
    }

    pub(crate) fn set_tool(self, tool: CanvasTool) {
        self.roi_drag.set(None);
        self.zoom_hud.set(None);
        batch(|| {
            self.tool.set(tool);
            self.zoom_tool.set(tool == CanvasTool::Zoom);
        });
    }

    pub(crate) fn toggle_region_tool(self) {
        self.set_tool(CanvasTool::Region);
    }

    pub(crate) fn toggle_hand_tool(self) {
        self.set_tool(CanvasTool::Hand);
    }

    pub(crate) fn toggle_rotate_tool(self) {
        self.set_tool(CanvasTool::Rotate);
    }

    pub(crate) fn toggle_zoom_tool(self) {
        self.set_tool(CanvasTool::Zoom);
    }

    pub(crate) fn fit_view(self) {
        self.roi_drag.set(None);
        batch(|| {
            self.zoom.set(100);
            self.fit_mode.set(true);
            self.zoom_hud.set(Some(100));
        });
        if let Ok(Some(viewport)) = document().query_selector(".preview-viewport") {
            viewport.set_scroll_left(0);
            viewport.set_scroll_top(0);
        }
        request_animation_frame(move || {
            if let Ok(Some(viewport)) = document().query_selector(".preview-viewport") {
                viewport.set_scroll_left(0);
                viewport.set_scroll_top(0);
            }
        });
        gloo_timers::callback::Timeout::new(400, move || {
            if self.zoom_hud.try_get_untracked() == Some(Some(100))
                && self.fit_mode.try_get_untracked() == Some(true)
            {
                self.zoom_hud.set(None);
            }
        })
        .forget();
    }

    pub(crate) fn set_zoom_percent(self, percent: u32) {
        self.roi_drag.set(None);
        batch(|| {
            self.zoom.set(percent.clamp(1, 10_000));
            self.fit_mode.set(false);
        });
    }

    pub(crate) fn toggle_rulers(self) {
        self.show_rulers.update(|visible| *visible = !*visible);
    }

    pub(crate) fn set_ruler_unit(self, unit: RulerUnit) {
        self.ruler_unit.set(unit);
    }

    pub(crate) fn add_canvas_guide(self, horizontal: bool, position: f64) -> u64 {
        let id = self.next_guide_id.get_untracked();
        self.next_guide_id.set(id + 1);
        self.canvas_guides.update(|guides| {
            guides.push(CanvasGuide {
                id,
                horizontal,
                position: if position.is_finite() {
                    position.clamp(-2.0, 3.0)
                } else {
                    0.5
                },
            })
        });
        id
    }

    pub(crate) fn move_canvas_guide(self, id: u64, position: f64) {
        if !position.is_finite() {
            return;
        }
        self.canvas_guides.update(|guides| {
            if let Some(guide) = guides.iter_mut().find(|guide| guide.id == id) {
                guide.position = position.clamp(-2.0, 3.0);
            }
        });
    }

    pub(crate) fn remove_canvas_guide(self, id: u64) {
        self.canvas_guides
            .update(|guides| guides.retain(|guide| guide.id != id));
    }

    pub(crate) fn clear_canvas_guides(self) {
        self.canvas_guides.update(Vec::clear);
    }

    pub(crate) fn restore_canvas_guides(self, saved: &[nvsf_core::SavedGuide]) {
        let mut next_id = self.next_guide_id.get_untracked().max(1);
        let restored: Vec<CanvasGuide> = saved
            .iter()
            .filter(|g| g.position.is_finite() && (0.0..=1.0).contains(&g.position))
            .take(64)
            .map(|g| {
                let id = next_id;
                next_id += 1;
                CanvasGuide {
                    id,
                    horizontal: g.horizontal,
                    position: g.position,
                }
            })
            .collect();
        self.next_guide_id.set(next_id);
        self.canvas_guides.set(restored);
    }

    pub(crate) fn open_donate(self) {
        self.donate_open.set(true);
    }
}

#[cfg(target_arch = "wasm32")]
impl Ui {
    pub(crate) fn toggle_focus_mode(self) {
        if self.closing.get_untracked() {
            return;
        }
        let fullscreen = !self.studio.focus_mode.get_untracked();
        if fullscreen {
            self.route.set("Extract".into());
            self.close_notifications(false);
            self.studio.menu_open.set(None);
        }
        self.studio.focus_mode.set(fullscreen);
        crate::menubar::focus("#main-content");
        spawn_local(async move {
            if let Err(error) =
                ipc::call::<bool>("set_window_fullscreen", json!({"fullscreen": fullscreen})).await
                && !self.error.is_disposed()
            {
                self.error.set(Some(error));
            }
        });
    }

    pub(crate) fn toggle_zoom_tool(self) {
        self.studio.toggle_zoom_tool();
    }

    pub(crate) fn toggle_audio(self) {
        self.studio
            .audio_enabled
            .update(|enabled| *enabled = !*enabled);
    }

    pub(crate) fn toggle_guides(self) {
        self.studio.guides.update(|visible| *visible = !*visible);
    }

    pub(crate) fn toggle_exclusion_mode(self) {
        self.studio.roi_drag.set(None);
        self.studio
            .exclusion_mode
            .update(|active| *active = !*active);
    }

    pub(crate) fn set_playback_rate(self, rate: f64) {
        if rate.is_finite() {
            self.studio
                .playback_rate
                .set((rate.clamp(0.10, 10.00) * 100.0).round() / 100.0);
        }
    }

    pub(crate) fn adjust_playback_rate(self, delta: i8) {
        let current = self.studio.playback_rate.get_untracked();
        let rate = match delta.cmp(&0) {
            std::cmp::Ordering::Greater => PLAYBACK_RATES
                .into_iter()
                .filter(|&rate| rate > current)
                .nth(delta.unsigned_abs() as usize - 1)
                .unwrap_or(10.0),
            std::cmp::Ordering::Less => PLAYBACK_RATES
                .into_iter()
                .rev()
                .filter(|&rate| rate < current)
                .nth(delta.unsigned_abs() as usize - 1)
                .unwrap_or(0.1),
            std::cmp::Ordering::Equal => return,
        };
        self.set_playback_rate(rate);
    }

    pub(crate) fn open_project(self) {
        self.request::<Option<Project>>("pick_project", json!({}), move |project| {
            if let Some(project) = project {
                self.load(project);
            }
        });
    }

    pub(crate) fn open_video(self) {
        self.pick_video(false);
    }

    pub(crate) fn request_initial_frame(self) {
        let Some(token) = self
            .source
            .with_untracked(|s| s.as_ref().map(|s| s.token.clone()))
        else {
            return;
        };
        let generation = self.studio.source_generation.get_untracked();
        self.preview_busy.set(true);
        spawn_local(async move {
            let time = ipc::call::<u64>("preview_initial_frame", json!({"token": token}))
                .await
                .unwrap_or(0);
            if self.preview_busy.is_disposed() {
                return;
            }
            self.preview_busy.set(false);
            if self.studio.source_generation.get_untracked() == generation {
                self.studio.initial.set(false);
                self.seek(time);
            } else if self.studio.initial.get_untracked() {
                self.request_initial_frame();
            } else {
                self.seek(self.time.get_untracked());
            }
        });
    }

    pub(crate) fn review_source_linked(self) -> bool {
        self.source.with(|source| {
            source.as_ref().is_some_and(|source| {
                self.project.with(|project| {
                    project
                        .as_ref()
                        .is_some_and(|project| project.source_hash == source.fingerprint)
                })
            })
        })
    }

    pub(crate) fn can_extract(self) -> bool {
        !self.busy.get()
            && !self.closing.get()
            && !self.active()
            && !self.review_loading.get()
            && self.source.with(Option::is_some)
            && self.output.with(Option::is_some)
    }

    pub(crate) fn start_extraction(self) {
        if let Some(queued) = self.current_queue() {
            self.begin(queued);
        }
    }

    pub(crate) fn edit_extract(self, edit: impl FnOnce(&mut ExtractConfig)) {
        if self.closing.get_untracked() {
            return;
        }
        let previous = self.config.with_untracked(ExtractEdit::snapshot);
        self.config.update(edit);
        if self.config.with_untracked(ExtractEdit::snapshot) != previous {
            self.studio.history.update(|history| history.push(previous));
        }
    }

    pub(crate) fn add_region(self, excluded: bool, rect: Rect) {
        let mut id = RegionId { excluded, index: 0 };
        id.index = self.config.with_untracked(|config| id.list(config).len());
        if id.index >= if excluded { 32 } else { 8 } {
            self.error.set(Some(
                "Region limit reached (8 subtitle regions or 32 exclusions)".into(),
            ));
            return;
        }
        if !self.closing.get_untracked() {
            self.edit_extract(|config| id.list_mut(config).push(rect));
            self.studio.roi.set(Some(id));
        }
    }

    pub(crate) fn update_region(self, id: RegionId, rect: Rect) {
        self.edit_extract(|config| {
            if let Some(old) = id.list_mut(config).get_mut(id.index) {
                *old = rect;
            }
        });
    }

    pub(crate) fn remove_region(self, id: RegionId) -> bool {
        if self.closing.get_untracked()
            || !self.config.with_untracked(|config| {
                let regions = id.list(config);
                id.index < regions.len() && (id.excluded || regions.len() > 1)
            })
        {
            return false;
        }
        self.studio.roi_drag.set(None);
        self.edit_extract(|config| {
            id.list_mut(config).remove(id.index);
        });
        self.studio.roi.set(None);
        true
    }

    pub(crate) fn remove_selected_region(self) -> bool {
        self.studio
            .roi
            .get_untracked()
            .is_some_and(|id| self.remove_region(id))
    }

    pub(crate) fn can_undo(self) -> bool {
        self.can_travel(false)
    }

    pub(crate) fn can_redo(self) -> bool {
        self.can_travel(true)
    }

    fn can_travel(self, redo: bool) -> bool {
        if self.busy.get() || self.closing.get() {
            return false;
        }
        match self.route.read().as_str() {
            "Extract" => self
                .studio
                .history
                .with(|h| if redo { h.can_redo() } else { h.can_undo() }),
            "Review" if self.review_editable() && !self.draft_dirty.get() => {
                self.revision.get();
                self.history
                    .with_value(|h| if redo { h.can_redo() } else { h.can_undo() })
            }
            _ => false,
        }
    }

    pub(crate) fn undo(self) {
        self.travel_workspace(false);
    }

    pub(crate) fn redo(self) {
        self.travel_workspace(true);
    }

    fn travel_workspace(self, redo: bool) {
        match self.route.get_untracked().as_str() {
            "Review" => self.travel(redo),
            "Extract" if self.can_travel(redo) => {
                let current = self.config.with_untracked(ExtractEdit::snapshot);
                let snapshot = self
                    .studio
                    .history
                    .try_update(|history| {
                        if redo {
                            history.redo(current)
                        } else {
                            history.undo(current)
                        }
                    })
                    .flatten();
                if let Some(snapshot) = snapshot {
                    self.studio.roi_drag.set(None);
                    self.studio.roi.set(None);
                    self.config.update(|config| snapshot.restore(config));
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod ruler_unit_tests {
    use super::RulerUnit;

    #[test]
    fn ruler_unit_labels_codes_and_formatting_cover_all_units() {
        let expected = [
            ("px", "Pixels"),
            ("mm", "Millimeters"),
            ("cm", "Centimeters"),
            ("in", "Inches"),
            ("pt", "Points"),
            ("pc", "Picas"),
            ("%", "Percent"),
        ];
        for (unit, (code, label)) in RulerUnit::ALL.iter().zip(expected) {
            assert_eq!(unit.code(), code);
            assert_eq!(unit.label(), label);
            assert!(unit.per_pixel(1000.0) > 0.0);
            assert!(!unit.format(96.0, 192.0).is_empty());
        }
    }
}
