//! Post-extraction cue stabilization: suppresses single-frame noise blips and merges
//! consecutive near-identical cues caused by background motion or anti-aliasing jitter.

use nvsf_core::Cue;

const MAX_BLIP_MS: u64 = 120;
const MERGE_GAP_MS: u64 = 180;
const SIMILARITY_THRESHOLD: f32 = 0.88;

fn normalized(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

// Numeric content can distinguish otherwise near-identical subtitles. Compare
// complete Unicode numeric runs (including Persian and Arabic-Indic digits)
// before allowing an OCR jitter merge. Ignore punctuation outside those runs.
fn numeric_runs(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_numeric())
        .filter(|run| !run.is_empty())
}

fn similarity(a: &str, b: &str) -> f32 {
    if a == b {
        return 1.0;
    }
    let a_chars: Vec<char> = a.chars().collect();
    let b_chars: Vec<char> = b.chars().collect();
    let max_len = a_chars.len().max(b_chars.len());
    if max_len == 0 {
        return 1.0;
    }
    if a_chars.is_empty() || b_chars.is_empty() {
        return 0.0;
    }
    // Bounded Levenshtein distance (two rows, O(min(m, n)) memory).
    let (short, long) = if a_chars.len() <= b_chars.len() {
        (&a_chars, &b_chars)
    } else {
        (&b_chars, &a_chars)
    };
    let mut prev: Vec<usize> = (0..=short.len()).collect();
    let mut curr = vec![0usize; short.len() + 1];
    for (i, &lc) in long.iter().enumerate() {
        curr[0] = i + 1;
        for (j, &sc) in short.iter().enumerate() {
            let cost = usize::from(lc != sc);
            curr[j + 1] = (prev[j + 1] + 1).min(curr[j] + 1).min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    let dist = prev[short.len()];
    1.0 - (dist as f32 / max_len as f32)
}

/// Stabilize auto-extracted cues within each track while preserving edited/reviewed cues and their IDs.
#[cfg(test)]
pub fn stabilize_cues(cues: Vec<Cue>, quality: &str) -> Vec<Cue> {
    stabilize_cues_with_boundaries(cues, quality, &[])
}

/// Stabilize auto-extracted cues per contiguous `(track, boundary_bucket)` so explicit
/// `--segment` gaps or timed region windows are never merged across boundaries.
pub fn stabilize_cues_with_boundaries(
    cues: Vec<Cue>,
    quality: &str,
    boundaries_ms: &[u64],
) -> Vec<Cue> {
    if cues.is_empty() || quality == "accurate" {
        return cues;
    }
    let mut protected = Vec::new();
    let mut auto = Vec::new();
    let mut used_ids = std::collections::HashSet::new();
    for cue in cues {
        if cue.edited || cue.reviewed {
            used_ids.insert(cue.id);
            protected.push(cue);
        } else {
            auto.push(cue);
        }
    }
    let bucket_of = |ms: u64| boundaries_ms.partition_point(|&b| b <= ms);
    auto.sort_by_key(|c| (c.track, bucket_of(c.start_ms), c.start_ms, c.end_ms, c.id));
    let mut out: Vec<Cue> = Vec::with_capacity(auto.len() + protected.len());
    for cue in auto {
        let dur = cue.end_ms.saturating_sub(cue.start_ms);
        let norm_curr = normalized(&cue.text);
        if norm_curr.is_empty() {
            continue;
        }
        let curr_bucket = bucket_of(cue.start_ms);
        // Drop ultra-short single/noise transition blips (<= 80ms) before merging.
        let alpha_count = cue.text.chars().filter(|c| c.is_alphanumeric()).count();
        let tiny_noise = dur <= 80 && alpha_count <= 2;
        if let Some(prev) = out
            .last_mut()
            .filter(|p| p.track == cue.track && bucket_of(p.start_ms) == curr_bucket)
        {
            let gap = cue.start_ms.saturating_sub(prev.end_ms);
            let norm_prev = normalized(&prev.text);
            if gap <= MERGE_GAP_MS
                && numeric_runs(&norm_prev).eq(numeric_runs(&norm_curr))
                && similarity(&norm_prev, &norm_curr) >= SIMILARITY_THRESHOLD
            {
                prev.end_ms = prev.end_ms.max(cue.end_ms);
                let prev_conf = prev.confidence.unwrap_or(0.0);
                let curr_conf = cue.confidence.unwrap_or(0.0);
                if curr_conf > prev_conf {
                    prev.text = cue.text;
                    prev.raw_text = cue.raw_text;
                    prev.confidence = cue.confidence;
                    if cue.crop.is_some() {
                        prev.crop = cue.crop;
                    }
                }
                continue;
            }
            if tiny_noise && gap <= 120 && prev.end_ms.saturating_sub(prev.start_ms) >= 300 {
                continue;
            }
        }
        let low_conf = cue.confidence.is_some_and(|c| c < 0.65);
        if (dur <= MAX_BLIP_MS && low_conf) || tiny_noise {
            continue;
        }
        out.push(cue);
    }
    out.sort_by_key(|c| (c.start_ms, c.end_ms, c.track, c.id));
    let mut next_id = 1u64;
    for cue in &mut out {
        while used_ids.contains(&next_id) {
            next_id += 1;
        }
        cue.id = next_id;
        used_ids.insert(next_id);
        next_id += 1;
    }
    out.extend(protected);
    out.sort_by_key(|c| (c.start_ms, c.end_ms, c.track, c.id));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cue(id: u64, s: u64, e: u64, text: &str, conf: f32) -> Cue {
        Cue {
            id,
            track: 0,
            start_ms: s,
            end_ms: e,
            text: text.into(),
            raw_text: text.into(),
            confidence: Some(conf),
            reviewed: false,
            edited: false,
            crop: None,
        }
    }

    #[test]
    fn merges_near_identical_flicker_and_drops_short_noise() {
        let cues = vec![
            cue(1, 0, 200, "Hello world", 0.90),
            cue(2, 200, 400, "Hello world.", 0.96),
            cue(3, 440, 480, "I|", 0.35),
            cue(4, 1000, 2000, "Second line", 0.93),
        ];
        let out = stabilize_cues(cues, "balanced");
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].start_ms, 0);
        assert_eq!(out[0].end_ms, 400);
        assert_eq!(out[0].text, "Hello world.");
        assert_eq!(out[1].text, "Second line");
        assert_eq!(out[0].id, 1);
        assert_eq!(out[1].id, 2);
    }

    #[test]
    fn preserves_distinct_numeric_cues_in_balanced_and_fast_modes() {
        for quality in ["balanced", "fast"] {
            for (before, after) in [
                ("قطار از سکوی ۱۵ حرکت می‌کند", "قطار از سکوی ۱۶ حرکت می‌کند"),
                ("القطار يغادر المحطة ١٥ الآن", "القطار يغادر المحطة ١٦ الآن"),
                ("Train departs from platform 15", "Train departs from platform 16"),
                ("Train departs from platform 15", "Train departs from platform 5"),
                ("Train departs from platform 15", "Train departs from platform 1 5"),
                ("Flight 15 arrives at gate 16", "Flight 16 arrives at gate 15"),
            ] {
                assert!(
                    similarity(&normalized(before), &normalized(after)) >= SIMILARITY_THRESHOLD
                );
                let out = stabilize_cues(
                    vec![
                        cue(1, 100, 1200, before, 0.93),
                        cue(2, 1200, 2300, after, 0.96),
                    ],
                    quality,
                );
                assert_eq!(out.len(), 2, "{quality}: {before} / {after}");
                assert_eq!((out[0].start_ms, out[0].end_ms), (100, 1200));
                assert_eq!((out[1].start_ms, out[1].end_ms), (1200, 2300));
                assert_eq!(out[0].text, before);
                assert_eq!(out[1].text, after);
            }
        }
    }

    #[test]
    fn same_numeric_tokens_still_merge_punctuation_flicker() {
        for quality in ["balanced", "fast"] {
            let out = stabilize_cues(
                vec![
                    cue(1, 100, 1200, "Train departs from platform 15", 0.90),
                    cue(2, 1200, 2300, "Train departs from platform 15.", 0.96),
                ],
                quality,
            );
            assert_eq!(out.len(), 1);
            assert_eq!((out[0].start_ms, out[0].end_ms), (100, 2300));
            assert_eq!(out[0].text, "Train departs from platform 15.");
        }
    }

    #[test]
    fn accurate_mode_preserves_raw_observations() {
        let cues = vec![cue(1, 0, 100, "A", 0.9), cue(2, 100, 200, "A", 0.9)];
        assert_eq!(stabilize_cues(cues, "accurate").len(), 2);
    }

    #[test]
    fn preserves_edited_and_reviewed_cues_with_original_ids() {
        let mut edited = cue(9000, 0, 1, "Saved فارسی 日本", 0.2);
        edited.edited = true;
        let mut reviewed = cue(1, 500, 900, "Checked line", 0.5);
        reviewed.reviewed = true;
        let cues = vec![
            edited.clone(),
            reviewed.clone(),
            cue(2, 0, 300, "Auto OCR", 0.9),
            cue(3, 300, 600, "Auto OCR", 0.92),
        ];
        let out = stabilize_cues(cues, "fast");
        assert!(out.contains(&edited));
        assert!(out.contains(&reviewed));
        let auto: Vec<&Cue> = out.iter().filter(|c| !c.edited && !c.reviewed).collect();
        assert_eq!(auto.len(), 1);
        assert_eq!(auto[0].id, 2);
    }
}
