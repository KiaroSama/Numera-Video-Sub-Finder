//! Subtitle quality control (QC) checks and batch cleanup helpers.
//!
//! Inspired by Subtitle Edit's Fix Common Errors and Aegisub's CPS indicator.

use crate::Cue;
use serde::{Deserialize, Serialize};

pub const MIN_DURATION_MS: u64 = 500;
pub const MAX_DURATION_MS: u64 = 7_000;
pub const HIGH_CPS_THRESHOLD: f32 = 20.0;
pub const DEFAULT_MIN_GAP_MS: u64 = 40;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CueQc {
    pub id: u64,
    pub duration_ms: u64,
    pub cps: f32,
    pub too_short: bool,
    pub too_long: bool,
    pub high_cps: bool,
    pub overlap: bool,
    pub duplicate_prev: bool,
    pub low_confidence: bool,
}

impl CueQc {
    pub fn has_issue(&self) -> bool {
        self.too_short
            || self.too_long
            || self.high_cps
            || self.overlap
            || self.duplicate_prev
            || self.low_confidence
    }

    pub fn summary_badges(&self) -> Vec<&'static str> {
        let mut badges = Vec::new();
        if self.overlap {
            badges.push("Overlap");
        }
        if self.duplicate_prev {
            badges.push("Duplicate");
        }
        if self.too_short {
            badges.push("Short");
        }
        if self.too_long {
            badges.push("Long");
        }
        if self.high_cps {
            badges.push("High CPS");
        }
        if self.low_confidence {
            badges.push("Low conf");
        }
        badges
    }
}

pub fn normalized_text(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Compute CPS excluding whitespace and newlines (matches Subtitle Edit / Netflix convention).
pub fn cue_cps(cue: &Cue) -> f32 {
    let duration_ms = cue.end_ms.saturating_sub(cue.start_ms);
    if duration_ms == 0 {
        return 0.0;
    }
    let chars = cue.text.chars().filter(|c| !c.is_whitespace()).count();
    (chars as f32) * 1000.0 / (duration_ms as f32)
}

/// Compute QC status for every cue, comparing overlaps/duplicates within the same track.
pub fn analyze_cues(cues: &[Cue], min_confidence: f32) -> Vec<CueQc> {
    let mut prev_by_track: std::collections::BTreeMap<u32, &Cue> =
        std::collections::BTreeMap::new();
    let mut out = Vec::with_capacity(cues.len());
    for cue in cues {
        let duration_ms = cue.end_ms.saturating_sub(cue.start_ms);
        let cps = cue_cps(cue);
        let prev = prev_by_track.get(&cue.track).copied();
        let overlap = prev.is_some_and(|p| cue.start_ms < p.end_ms);
        let duplicate_prev = prev.is_some_and(|p| {
            let a = normalized_text(&p.text);
            let b = normalized_text(&cue.text);
            !a.is_empty() && a == b
        });
        let low_confidence = cue.confidence.is_some_and(|c| c < min_confidence);
        out.push(CueQc {
            id: cue.id,
            duration_ms,
            cps,
            too_short: duration_ms < MIN_DURATION_MS,
            too_long: duration_ms > MAX_DURATION_MS,
            high_cps: cps > HIGH_CPS_THRESHOLD,
            overlap,
            duplicate_prev,
            low_confidence,
        });
        prev_by_track.insert(cue.track, cue);
    }
    out
}

/// Fix overlaps (leaving `min_gap_ms` between adjacent cues on the same track) and merge
/// consecutive identical cues separated by at most `merge_gap_ms`. Returns `(fixed_cues, changes)`.
pub fn fix_overlaps_and_merge_duplicates(
    cues: &[Cue],
    min_gap_ms: u64,
    merge_gap_ms: u64,
) -> (Vec<Cue>, usize) {
    let mut ordered = cues.to_vec();
    ordered.sort_by_key(|c| (c.track, c.start_ms, c.end_ms, c.id));
    let mut result: Vec<Cue> = Vec::with_capacity(ordered.len());
    let mut changes = 0usize;
    for cue in ordered {
        if let Some(prev) = result.last_mut().filter(|p| p.track == cue.track) {
            let same_text = !normalized_text(&prev.text).is_empty()
                && normalized_text(&prev.text) == normalized_text(&cue.text);
            let close_enough = cue.start_ms <= prev.end_ms.saturating_add(merge_gap_ms);
            if same_text && close_enough {
                prev.end_ms = prev.end_ms.max(cue.end_ms);
                prev.reviewed &= cue.reviewed;
                prev.edited |= cue.edited;
                if let (Some(a), Some(b)) = (prev.confidence, cue.confidence) {
                    prev.confidence = Some(a.max(b));
                }
                changes += 1;
                continue;
            }
            if cue.start_ms < prev.end_ms.saturating_add(min_gap_ms) {
                let target_end = cue.start_ms.saturating_sub(min_gap_ms);
                if target_end > prev.start_ms {
                    prev.end_ms = target_end;
                    prev.edited = true;
                    changes += 1;
                }
            }
        }
        result.push(cue);
    }
    result.sort_by_key(|c| (c.start_ms, c.end_ms, c.track, c.id));
    (result, changes)
}

/// Shift every cue by `delta_ms` (positive delays, negative advances), clamped to `[0, max_ms]`.
pub fn shift_cues(cues: &[Cue], delta_ms: i64, max_ms: Option<u64>) -> (Vec<Cue>, usize) {
    let mut out = cues.to_vec();
    let mut changed = 0usize;
    for cue in &mut out {
        let dur = cue.end_ms.saturating_sub(cue.start_ms).max(1);
        let new_start = if delta_ms >= 0 {
            cue.start_ms.saturating_add(delta_ms as u64)
        } else {
            cue.start_ms.saturating_sub(delta_ms.unsigned_abs())
        };
        let mut new_end = new_start.saturating_add(dur);
        let clamped_start = if let Some(limit) = max_ms {
            new_end = new_end.min(limit);
            new_start.min(new_end.saturating_sub(1))
        } else {
            new_start
        };
        if clamped_start != cue.start_ms || new_end != cue.end_ms {
            cue.start_ms = clamped_start;
            cue.end_ms = new_end.max(clamped_start.saturating_add(1));
            cue.edited = true;
            changed += 1;
        }
    }
    (out, changed)
}

/// Batch find-and-replace across cues. Returns `(updated_cues, replacements)`.
pub fn find_replace_cues(
    cues: &[Cue],
    needle: &str,
    replacement: &str,
    case_sensitive: bool,
) -> (Vec<Cue>, usize) {
    if needle.is_empty() {
        return (cues.to_vec(), 0);
    }
    let mut out = cues.to_vec();
    let mut total = 0usize;
    for cue in &mut out {
        let (next, count) = replace_text(&cue.text, needle, replacement, case_sensitive);
        if count > 0 && !next.trim().is_empty() {
            cue.text = next;
            cue.edited = true;
            total += count;
        }
    }
    (out, total)
}

fn replace_text(
    text: &str,
    needle: &str,
    replacement: &str,
    case_sensitive: bool,
) -> (String, usize) {
    if case_sensitive {
        let count = text.matches(needle).count();
        return (text.replace(needle, replacement), count);
    }
    let lower_text = text.to_lowercase();
    let lower_needle = needle.to_lowercase();
    if lower_needle.is_empty() {
        return (text.to_owned(), 0);
    }
    let mut out = String::with_capacity(text.len());
    let mut count = 0usize;
    let mut cursor = 0usize;
    while let Some(found) = lower_text[cursor..].find(&lower_needle) {
        let start = cursor + found;
        let end = start + lower_needle.len();
        if text.is_char_boundary(start) && text.is_char_boundary(end) {
            out.push_str(&text[cursor..start]);
            out.push_str(replacement);
            cursor = end;
            count += 1;
        } else {
            break;
        }
    }
    out.push_str(&text[cursor..]);
    (out, count)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cue(id: u64, start_ms: u64, end_ms: u64, text: &str) -> Cue {
        Cue {
            id,
            track: 0,
            start_ms,
            end_ms,
            text: text.into(),
            raw_text: text.into(),
            confidence: Some(0.95),
            reviewed: false,
            edited: false,
            crop: None,
        }
    }

    #[test]
    fn detects_qc_issues_and_fixes_overlaps_and_duplicates() {
        let cues = vec![
            cue(1, 0, 1200, "Hello world"),
            cue(2, 1100, 2000, "hello   world"),
            cue(3, 1950, 2200, "Too fast subtitle line!"),
        ];
        let report = analyze_cues(&cues, 0.8);
        assert!(report[1].overlap && report[1].duplicate_prev);
        assert!(report[2].overlap && report[2].too_short && report[2].high_cps);

        let (fixed, changes) = fix_overlaps_and_merge_duplicates(&cues, 40, 200);
        assert_eq!(fixed.len(), 2);
        assert_eq!(changes, 2);
        assert!(fixed[0].end_ms <= fixed[1].start_ms.saturating_sub(40));
    }

    #[test]
    fn shifts_and_replaces_text() {
        let cues = vec![cue(1, 500, 1500, "Teh cat"), cue(2, 2000, 3000, "teh dog")];
        let (shifted, moved) = shift_cues(&cues, -800, Some(3500));
        assert_eq!(moved, 2);
        assert_eq!(shifted[0].start_ms, 0);
        assert_eq!(shifted[1].start_ms, 1200);
        let (replaced, count) = find_replace_cues(&shifted, "teh", "the", false);
        assert_eq!(count, 2);
        assert_eq!(replaced[0].text, "the cat");
        assert_eq!(replaced[1].text, "the dog");
    }
}
