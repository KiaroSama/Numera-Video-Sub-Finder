#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TimelineViewport {
    pub start_ms: u64,
    pub span_ms: u64,
}

impl TimelineViewport {
    pub(crate) fn fit(duration_ms: u64) -> Self {
        Self {
            start_ms: 0,
            span_ms: duration_ms.max(1),
        }
    }

    pub(crate) fn min_span_ms(duration_ms: u64, fps: Option<f64>) -> u64 {
        let frame_ms = fps
            .filter(|f| f.is_finite() && *f > 0.0)
            .map(|f| (1000.0 / f).round().max(1.0) as u64)
            .unwrap_or(33);
        let floor = frame_ms.saturating_mul(8).max(1);
        floor.min(duration_ms.max(1))
    }

    pub(crate) fn clamped(self, duration_ms: u64, fps: Option<f64>) -> Self {
        let dur = duration_ms.max(1);
        let min_span = Self::min_span_ms(dur, fps);
        let span_ms = self.span_ms.clamp(min_span, dur);
        let max_start = dur.saturating_sub(span_ms);
        let start_ms = self.start_ms.min(max_start);
        Self { start_ms, span_ms }
    }

    pub(crate) fn end_ms(self) -> u64 {
        self.start_ms.saturating_add(self.span_ms)
    }

    pub(crate) fn is_fit(self, duration_ms: u64) -> bool {
        self.span_ms >= duration_ms.max(1)
    }

    pub(crate) fn zoom_factor(self, duration_ms: u64) -> f64 {
        duration_ms.max(1) as f64 / self.span_ms.max(1) as f64
    }

    /// Maps slider 0..=1000 logarithmically from full video (0) to min_span_ms (1000).
    pub(crate) fn slider_to_span(slider: u32, duration_ms: u64, fps: Option<f64>) -> u64 {
        let dur = duration_ms.max(1);
        let min_span = Self::min_span_ms(dur, fps);
        if dur <= min_span {
            return dur;
        }
        let t = (slider.min(1000) as f64) / 1000.0;
        let ratio = (min_span as f64) / (dur as f64);
        ((dur as f64) * ratio.powf(t))
            .round()
            .clamp(min_span as f64, dur as f64) as u64
    }

    pub(crate) fn span_to_slider(span_ms: u64, duration_ms: u64, fps: Option<f64>) -> u32 {
        let dur = duration_ms.max(1);
        let min_span = Self::min_span_ms(dur, fps);
        if dur <= min_span {
            return 0;
        }
        let clamped = span_ms.clamp(min_span, dur) as f64;
        let ratio = (min_span as f64) / (dur as f64);
        let t = (clamped / (dur as f64)).ln() / ratio.ln();
        (t * 1000.0).round().clamp(0.0, 1000.0) as u32
    }

    /// Zooms to `new_span` centering `anchor_ms` (e.g. CTI) in the middle (`0.5`) of the timeline,
    /// clamped cleanly to `0..=duration - span`.
    pub(crate) fn zoom_around_anchor(
        self,
        anchor_ms: u64,
        new_span: u64,
        duration_ms: u64,
        fps: Option<f64>,
    ) -> Self {
        let dur = duration_ms.max(1);
        let min_span = Self::min_span_ms(dur, fps);
        let span = new_span.clamp(min_span, dur);
        let anchor = anchor_ms.min(dur);
        let desired_start = anchor as f64 - 0.5 * span as f64;
        let max_start = dur.saturating_sub(span) as f64;
        Self {
            start_ms: desired_start.round().clamp(0.0, max_start) as u64,
            span_ms: span,
        }
    }

    pub(crate) fn pan_by_ms(self, delta_ms: i64, duration_ms: u64, fps: Option<f64>) -> Self {
        let next_start = if delta_ms >= 0 {
            self.start_ms.saturating_add(delta_ms as u64)
        } else {
            self.start_ms.saturating_sub(delta_ms.unsigned_abs())
        };
        Self {
            start_ms: next_start,
            span_ms: self.span_ms,
        }
        .clamped(duration_ms, fps)
    }

    pub(crate) fn time_to_pct(self, time_ms: u64) -> f64 {
        let span = self.span_ms.max(1) as f64;
        ((time_ms as f64 - self.start_ms as f64) / span) * 100.0
    }

    pub(crate) fn span_style(self, start_ms: u64, end_ms: u64) -> Option<String> {
        let vis_end = self.end_ms();
        if end_ms <= self.start_ms || start_ms >= vis_end {
            return None;
        }
        let s = start_ms.max(self.start_ms);
        let e = end_ms.min(vis_end).max(s);
        let left = self.time_to_pct(s).clamp(0.0, 100.0);
        let right = self.time_to_pct(e).clamp(left, 100.0);
        Some(format!(
            "left:{left:.4}%;width:{:.4}%",
            (right - left).max(0.15)
        ))
    }

    pub(crate) fn pct_to_time(self, frac: f64, duration_ms: u64) -> u64 {
        let f = if frac.is_finite() {
            frac.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let ms = self.start_ms as f64 + f * self.span_ms as f64;
        (ms.round().max(0.0) as u64).min(duration_ms)
    }

    pub(crate) fn tick_step_ms(self, fps: Option<f64>) -> u64 {
        self.tick_step_ms_for_width(fps, 1200.0)
    }

    /// Choose a clean major tick interval targeting ~90 px between labeled timestamps.
    pub(crate) fn tick_step_ms_for_width(self, fps: Option<f64>, width_px: f64) -> u64 {
        let known_frame_ms = fps
            .filter(|f| f.is_finite() && *f > 0.0)
            .map(|f| (1000.0 / f).round().max(1.0) as u64);
        let frame_ms = known_frame_ms.unwrap_or(33);
        let desired_labels = (width_px.max(320.0) / 92.0).clamp(6.0, 32.0);
        let target = ((self.span_ms as f64) / desired_labels).ceil().max(1.0) as u64;
        if target <= frame_ms {
            return frame_ms.max(1);
        }
        const WALL_STEPS: [u64; 15] = [
            100, 250, 500, 1_000, 2_000, 5_000, 10_000, 15_000, 30_000, 60_000, 120_000, 300_000,
            600_000, 1_800_000, 3_600_000,
        ];
        if let Some(fms) = known_frame_ms {
            for step in [fms.saturating_mul(2), fms.saturating_mul(5)] {
                if step >= target && step < 100 {
                    return step.max(1);
                }
            }
        }
        WALL_STEPS
            .into_iter()
            .find(|&step| step >= target)
            .unwrap_or(3_600_000)
            .max(1)
    }

    #[cfg(test)]
    pub(crate) fn visible_ticks(self, fps: Option<f64>) -> Vec<u64> {
        self.visible_ticks_for_width(fps, 1200.0)
    }

    pub(crate) fn visible_ticks_for_width(self, fps: Option<f64>, width_px: f64) -> Vec<u64> {
        let step = self.tick_step_ms_for_width(fps, width_px).max(1);
        let first = (self.start_ms / step) * step;
        let end = self.end_ms();
        let mut ticks = Vec::new();
        let mut t = first;
        while t <= end && ticks.len() < 128 {
            if t >= self.start_ms {
                ticks.push(t);
            }
            match t.checked_add(step) {
                Some(next) if next > t => t = next,
                _ => break,
            }
        }
        ticks
    }

    /// Four minor sub-ticks between consecutive major ticks for ruler precision.
    pub(crate) fn minor_ticks_for_width(self, fps: Option<f64>, width_px: f64) -> Vec<u64> {
        let step = self.tick_step_ms_for_width(fps, width_px).max(1);
        if step < 4 {
            return Vec::new();
        }
        let minor = (step / 4).max(1);
        let first = (self.start_ms / minor) * minor;
        let end = self.end_ms();
        let mut out = Vec::new();
        let mut t = first;
        while t <= end && out.len() < 256 {
            if t >= self.start_ms && !t.is_multiple_of(step) {
                out.push(t);
            }
            match t.checked_add(minor) {
                Some(next) if next > t => t = next,
                _ => break,
            }
        }
        out
    }

    pub(crate) fn format_tick(ms: u64, step_ms: u64, fps: Option<f64>) -> String {
        if step_ms < 1000 {
            let eff_fps = fps.filter(|f| f.is_finite() && *f > 0.0).unwrap_or(30.0);
            let total_secs = ms / 1000;
            let frame = ((ms % 1000) as f64 * eff_fps / 1000.0).floor() as u64;
            format!(
                "{:02}:{:02}:{:02}:{:02}",
                total_secs / 3600,
                (total_secs / 60) % 60,
                total_secs % 60,
                frame
            )
        } else if ms >= 3_600_000 {
            format!(
                "{:02}:{:02}:{:02}",
                ms / 3_600_000,
                (ms / 60_000) % 60,
                (ms / 1000) % 60
            )
        } else {
            format!("{:02}:{:02}", ms / 60_000, (ms / 1000) % 60)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logarithmic_zoom_reaches_single_frame_detail_and_round_trips() {
        let duration = 3_600_000; // 1 hour
        let fps = Some(25.0); // 40ms frame
        assert_eq!(TimelineViewport::min_span_ms(duration, fps), 320); // 8 frames
        let full = TimelineViewport::slider_to_span(0, duration, fps);
        let frame_zoom = TimelineViewport::slider_to_span(1000, duration, fps);
        assert_eq!(full, duration);
        assert_eq!(frame_zoom, 320);
        assert_eq!(TimelineViewport::span_to_slider(full, duration, fps), 0);
        assert_eq!(
            TimelineViewport::span_to_slider(frame_zoom, duration, fps),
            1000
        );
    }

    #[test]
    fn cti_anchored_zoom_centers_cti_and_clamps_edges() {
        let dur = 100_000;
        let vp = TimelineViewport::fit(dur);
        let zoomed = vp.zoom_around_anchor(25_000, 20_000, dur, Some(30.0));
        assert_eq!(zoomed.span_ms, 20_000);
        // 25_000 centered inside 20_000 span => start = 15_000
        assert_eq!(zoomed.start_ms, 15_000);
        // Near end clamps smoothly to dur - span
        let near_end = zoomed.zoom_around_anchor(98_000, 20_000, dur, Some(30.0));
        assert_eq!(near_end.start_ms, 80_000);
        // Near start clamps smoothly to 0
        let near_start = zoomed.zoom_around_anchor(2_000, 20_000, dur, Some(30.0));
        assert_eq!(near_start.start_ms, 0);
    }

    #[test]
    fn visible_ticks_stay_bounded_and_format_frame_timecode() {
        let vp = TimelineViewport {
            start_ms: 10_000,
            span_ms: 320,
        };
        let ticks = vp.visible_ticks(Some(25.0));
        assert!(!ticks.is_empty() && ticks.len() <= 32);
        assert_eq!(
            TimelineViewport::format_tick(10_120, 40, Some(25.0)),
            "00:00:10:03"
        );
        assert_eq!(
            TimelineViewport::format_tick(65_000, 5_000, Some(25.0)),
            "01:05"
        );
    }

    #[test]
    fn clamps_pans_maps_spans_and_formats_edge_cases() {
        let dur = 10_000;
        let fps = Some(25.0);
        let too_small = TimelineViewport {
            start_ms: 9_950,
            span_ms: 10,
        }
        .clamped(dur, fps);
        assert_eq!(too_small.span_ms, 320);
        assert_eq!(too_small.end_ms(), dur);
        assert!(!too_small.is_fit(dur));
        assert!(too_small.zoom_factor(dur) > 10.0);

        let too_wide = TimelineViewport {
            start_ms: 5_000,
            span_ms: 99_999,
        }
        .clamped(dur, fps);
        assert_eq!(too_wide, TimelineViewport::fit(dur));
        assert!(too_wide.is_fit(dur));
        assert!((too_wide.zoom_factor(dur) - 1.0).abs() < 1e-6);

        // Short videos where duration <= min_span_ms keep fit bounds.
        assert_eq!(TimelineViewport::slider_to_span(500, 100, fps), 100);
        assert_eq!(TimelineViewport::span_to_slider(100, 100, fps), 0);
        let mid_span = TimelineViewport::slider_to_span(500, 100_000, fps);
        let round_tripped = TimelineViewport::span_to_slider(mid_span, 100_000, fps);
        assert!((495..=505).contains(&round_tripped));

        // Pan forward, backward, and clamp at both ends.
        let vp = TimelineViewport {
            start_ms: 2_000,
            span_ms: 2_000,
        };
        assert_eq!(vp.pan_by_ms(1_500, dur, fps).start_ms, 3_500);
        assert_eq!(vp.pan_by_ms(50_000, dur, fps).start_ms, 8_000);
        assert_eq!(vp.pan_by_ms(-1_000, dur, fps).start_ms, 1_000);
        assert_eq!(vp.pan_by_ms(-50_000, dur, fps).start_ms, 0);

        // Percentage/time and span_style mapping including clipped and off-screen spans.
        assert!((vp.time_to_pct(3_000) - 50.0).abs() < 1e-6);
        assert_eq!(vp.pct_to_time(0.0, dur), 2_000);
        assert_eq!(vp.pct_to_time(0.5, dur), 3_000);
        assert_eq!(vp.pct_to_time(1.0, dur), 4_000);
        assert_eq!(vp.pct_to_time(f64::NAN, dur), 2_000);
        assert_eq!(vp.pct_to_time(-2.0, dur), 2_000);
        assert_eq!(vp.pct_to_time(3.0, dur), 4_000);
        assert!(vp.span_style(0, 2_000).is_none());
        assert!(vp.span_style(4_000, 9_000).is_none());
        assert_eq!(
            vp.span_style(2_500, 3_500).as_deref(),
            Some("left:25.0000%;width:50.0000%")
        );
        assert_eq!(
            vp.span_style(1_000, 5_000).as_deref(),
            Some("left:0.0000%;width:100.0000%")
        );

        // Tick step sizing and formatting across frame, sub-second, minute, and hour ranges.
        assert_eq!(
            TimelineViewport {
                start_ms: 0,
                span_ms: 200
            }
            .tick_step_ms(fps),
            40
        );
        assert_eq!(
            TimelineViewport {
                start_ms: 0,
                span_ms: 2_000
            }
            .tick_step_ms(None),
            250
        );
        assert_eq!(
            TimelineViewport {
                start_ms: 0,
                span_ms: 100_000_000
            }
            .tick_step_ms(None),
            3_600_000
        );
        let fallback_ticks = TimelineViewport {
            start_ms: 0,
            span_ms: 60_000,
        }
        .visible_ticks(None);
        assert!(!fallback_ticks.is_empty() && fallback_ticks.len() <= 32);
        assert_eq!(
            TimelineViewport::format_tick(3_661_000, 60_000, None),
            "01:01:01"
        );
        assert_eq!(
            TimelineViewport::format_tick(1_500, 100, None),
            "00:00:01:15"
        );
    }

    #[test]
    fn dense_ruler_produces_major_and_minor_ticks_for_minute_span() {
        let vp = TimelineViewport {
            start_ms: 0,
            span_ms: 60_000,
        };
        assert!(vp.visible_ticks_for_width(None, 1200.0).len() >= 10);
        assert!(!vp.minor_ticks_for_width(None, 1200.0).is_empty());
    }
}
