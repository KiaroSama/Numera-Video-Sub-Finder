use crate::{Error, ExtractConfig, Result};
use serde::{Deserialize, Serialize};

pub const MAX_TIMELINE_SEGMENTS: usize = 256;

/// A half-open interval in the original video's millisecond timebase.
/// With a nonempty timeline, gaps and disabled intervals are excluded from OCR.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TimelineSegment {
    pub start_ms: u64,
    pub end_ms: u64,
    pub enabled: bool,
    /// Negate RGB values before OCR; this does not reverse source timestamps.
    pub invert: bool,
}

impl std::str::FromStr for TimelineSegment {
    type Err = Error;

    fn from_str(value: &str) -> Result<Self> {
        let invalid = || {
            Error::Invalid(
                "segment must be START_MS:END_MS:ocr|invert|skip with start < end".into(),
            )
        };
        let mut fields = value.split(':');
        let start_ms = fields
            .next()
            .ok_or_else(invalid)?
            .parse()
            .map_err(|_| invalid())?;
        let end_ms = fields
            .next()
            .ok_or_else(invalid)?
            .parse()
            .map_err(|_| invalid())?;
        let (enabled, invert) = match fields.next() {
            Some("ocr") => (true, false),
            Some("invert") => (true, true),
            Some("skip") => (false, false),
            _ => return Err(invalid()),
        };
        if fields.next().is_some() || start_ms >= end_ms {
            return Err(invalid());
        }
        Ok(Self {
            start_ms,
            end_ms,
            enabled,
            invert,
        })
    }
}

/// One policy-constant part of a decoded frame's presentation interval.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimelineSlice {
    pub start_ms: u64,
    pub end_ms: u64,
    pub segment: Option<usize>,
    pub enabled: bool,
    pub invert: bool,
}

impl ExtractConfig {
    pub fn validate_timeline(&self) -> Result<()> {
        if self.timeline.len() > MAX_TIMELINE_SEGMENTS {
            return Err(Error::Invalid(
                "at most 256 timeline segments are allowed".into(),
            ));
        }
        let mut previous_end = 0;
        for segment in &self.timeline {
            if segment.start_ms >= segment.end_ms || segment.start_ms < previous_end {
                return Err(Error::Invalid(
                    "timeline segments must be sorted, non-overlapping, and have start < end"
                        .into(),
                ));
            }
            previous_end = segment.end_ms;
        }
        Ok(())
    }

    pub fn timeline_segment_at(&self, at_ms: u64) -> Option<usize> {
        let next = self
            .timeline
            .partition_point(|segment| segment.start_ms <= at_ms);
        next.checked_sub(1)
            .filter(|&index| at_ms < self.timeline[index].end_ms)
    }

    /// Split a decoded interval without rounding policy boundaries to frame PTS.
    /// Callers admit configuration once with `validate` before processing frames.
    pub fn timeline_slices(&self, start_ms: u64, end_ms: u64) -> Vec<TimelineSlice> {
        let mut cursor = start_ms.max(self.start_ms);
        let end = end_ms.min(self.end_ms.unwrap_or(u64::MAX));
        if cursor >= end {
            return Vec::new();
        }
        if self.timeline.is_empty() {
            return vec![TimelineSlice {
                start_ms: cursor,
                end_ms: end,
                segment: None,
                enabled: true,
                invert: false,
            }];
        }
        let mut slices = Vec::new();
        let mut index = self
            .timeline
            .partition_point(|segment| segment.end_ms <= cursor);
        while cursor < end {
            let segment = self.timeline.get(index);
            let (until, owner, enabled, invert) = match segment {
                Some(segment) if cursor < segment.start_ms => {
                    (end.min(segment.start_ms), None, false, false)
                }
                Some(segment) => (
                    end.min(segment.end_ms),
                    Some(index),
                    segment.enabled,
                    segment.invert,
                ),
                None => (end, None, false, false),
            };
            // Invalid external data must never make this bounded helper spin.
            if until <= cursor {
                break;
            }
            slices.push(TimelineSlice {
                start_ms: cursor,
                end_ms: until,
                segment: owner,
                enabled,
                invert,
            });
            cursor = until;
            if segment.is_some_and(|segment| cursor >= segment.end_ms) {
                index += 1;
            }
        }
        slices
    }

    /// Split frame slices further at any timed region or exclusion boundary so
    /// OCR regions appear and disappear cleanly at millisecond boundaries.
    pub fn timed_region_slices(&self, start_ms: u64, end_ms: u64) -> Vec<TimelineSlice> {
        let base = self.timeline_slices(start_ms, end_ms);
        let has_timed = self
            .regions
            .iter()
            .chain(&self.exclusions)
            .any(|rect| rect.is_timed());
        if !has_timed || base.is_empty() {
            return base;
        }
        let mut cuts = Vec::new();
        for rect in self.regions.iter().chain(&self.exclusions) {
            if let Some(s) = rect.start_ms {
                cuts.push(s);
            }
            if let Some(e) = rect.end_ms {
                cuts.push(e);
            }
        }
        cuts.sort_unstable();
        cuts.dedup();
        let mut out = Vec::with_capacity(base.len());
        for slice in base {
            let mut cursor = slice.start_ms;
            for &cut in &cuts {
                if cut <= cursor {
                    continue;
                }
                if cut >= slice.end_ms {
                    break;
                }
                out.push(TimelineSlice {
                    start_ms: cursor,
                    end_ms: cut,
                    ..slice
                });
                cursor = cut;
            }
            if cursor < slice.end_ms {
                out.push(TimelineSlice {
                    start_ms: cursor,
                    end_ms: slice.end_ms,
                    ..slice
                });
            }
        }
        out
    }
}
