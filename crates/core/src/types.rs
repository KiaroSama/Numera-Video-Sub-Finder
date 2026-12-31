use crate::{Error, Rect, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cue {
    pub id: u64,
    pub track: u32,
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
    pub raw_text: String,
    pub confidence: Option<f32>,
    pub reviewed: bool,
    pub edited: bool,
    pub crop: Option<String>,
}

fn valid_cue_text(text: &str) -> bool {
    if text.trim().is_empty() || text.len() > 65_536 || text.contains('\0') {
        return false;
    }
    // SRT removes CRs; body separators and boundary newlines would create extra blocks.
    let normalized = text.replace('\r', "");
    !normalized.contains("\n\n") && !normalized.starts_with('\n') && !normalized.ends_with('\n')
}

impl Cue {
    pub fn new(id: u64, track: u32, start_ms: u64, end_ms: u64, text: String) -> Result<Self> {
        if end_ms <= start_ms || !valid_cue_text(&text) {
            return Err(Error::Invalid(
                "cue needs nonempty bounded text and end > start".into(),
            ));
        }
        Ok(Self {
            id,
            track,
            start_ms,
            end_ms,
            raw_text: text.clone(),
            text,
            confidence: None,
            reviewed: false,
            edited: false,
            crop: None,
        })
    }
    pub fn validate(&self) -> Result<()> {
        if self.end_ms <= self.start_ms
            || !valid_cue_text(&self.text)
            || self.raw_text.len() > 65_536
            || self.raw_text.contains('\0')
            || self
                .confidence
                .is_some_and(|v| !v.is_finite() || !(0.0..=1.0).contains(&v))
        {
            return Err(Error::Invalid(
                "cue contains invalid interval, text or confidence".into(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timed_region_capacity_and_overlap_sweep_line() {
        let sequential: Vec<Rect> = (0..16)
            .map(|i| {
                Rect::new_timed(
                    0.1,
                    0.8,
                    0.8,
                    0.12,
                    Some(i * 10_000),
                    Some(i * 10_000 + 5_000),
                )
                .unwrap()
            })
            .collect();
        assert_eq!(max_concurrent_regions(&sequential), 1);

        let touching = vec![
            Rect::new_timed(0.1, 0.8, 0.8, 0.12, Some(0), Some(5_000)).unwrap(),
            Rect::new_timed(0.1, 0.8, 0.8, 0.12, Some(5_000), Some(10_000)).unwrap(),
        ];
        assert_eq!(max_concurrent_regions(&touching), 1);

        let overlap_9: Vec<Rect> = (0..9)
            .map(|i| {
                Rect::new_timed(0.05, 0.1 * i as f64, 0.2, 0.08, Some(1000), Some(4000)).unwrap()
            })
            .collect();
        assert_eq!(max_concurrent_regions(&overlap_9), 9);

        let mut cfg = ExtractConfig {
            input: "a.mp4".into(),
            output: "a.srt".into(),
            regions: sequential,
            ..Default::default()
        };
        assert!(cfg.validate().is_ok());
        cfg.regions = overlap_9;
        assert!(cfg.validate().is_err());
    }
}

fn is_zero_rotation(value: &f64) -> bool {
    value.abs() <= f64::EPSILON
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExtractConfig {
    pub input: String,
    pub output: String,
    pub data_root: Option<String>,
    pub language: String,
    pub device: String,
    pub quality: String,
    pub regions: Vec<Rect>,
    pub exclusions: Vec<Rect>,
    pub start_ms: u64,
    pub end_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub timeline: Vec<crate::TimelineSegment>,
    #[serde(default, skip_serializing_if = "is_zero_rotation")]
    pub rotation_deg: f64,
    pub threads: usize,
    pub overwrite: bool,
    pub normalize_persian: bool,
    pub min_confidence: f32,
    pub gpu_required: bool,
    pub accelerator_required: bool,
}

impl Default for ExtractConfig {
    fn default() -> Self {
        Self {
            input: String::new(),
            output: String::new(),
            data_root: None,
            language: "en".into(),
            device: "auto".into(),
            quality: "balanced".into(),
            regions: vec![Rect::default()],
            exclusions: vec![],
            start_ms: 0,
            end_ms: None,
            timeline: Vec::new(),
            rotation_deg: 0.0,
            threads: 2,
            overwrite: false,
            normalize_persian: false,
            min_confidence: 0.7,
            gpu_required: false,
            accelerator_required: false,
        }
    }
}

pub const MAX_REGIONS: usize = 256;
pub const MAX_CONCURRENT_REGIONS: usize = 8;

/// Returns the peak number of regions active simultaneously at any millisecond.
pub fn max_concurrent_regions(regions: &[Rect]) -> usize {
    let mut events = Vec::with_capacity(regions.len() * 2);
    for r in regions {
        let start = r.start_ms.unwrap_or(0);
        let end = r.end_ms.unwrap_or(u64::MAX);
        if start < end {
            events.push((start, 1i32));
            events.push((end, -1i32));
        }
    }
    // End events (-1) sort before start events (+1) at equal timestamps (half-open intervals).
    events.sort_unstable();
    let mut active = 0i32;
    let mut peak = 0i32;
    for (_, delta) in events {
        active += delta;
        if active > peak {
            peak = active;
        }
    }
    peak.max(0) as usize
}

impl ExtractConfig {
    pub fn validate(&self) -> Result<()> {
        self.validate_paths(true)
    }

    fn validate_paths(&self, require_output: bool) -> Result<()> {
        self.validate_timeline()?;
        if self.input.is_empty()
            || (require_output && self.output.is_empty())
            || self.input == self.output
        {
            return Err(Error::Invalid(
                "distinct input/output paths required".into(),
            ));
        }
        if crate::languages::find(&self.language).is_none() {
            return Err(Error::Invalid(
                "choose a language from the official catalog".into(),
            ));
        }
        if !["cpu", "auto", "cuda", "directml"].contains(&self.device.as_str()) {
            return Err(Error::Invalid(
                "device must be cpu, auto, cuda or directml".into(),
            ));
        }
        if !["accurate", "balanced", "fast"].contains(&self.quality.as_str())
            || self.threads == 0
            || self.threads > 16
            || self.regions.is_empty()
            || self.regions.len() > MAX_REGIONS
            || self.exclusions.len() > 32
        {
            return Err(Error::Invalid(
                "invalid quality, region count or thread budget".into(),
            ));
        }
        for r in self.regions.iter().chain(&self.exclusions) {
            r.validate()?;
        }
        if max_concurrent_regions(&self.regions) > MAX_CONCURRENT_REGIONS {
            return Err(Error::Invalid(
                "at most 8 subtitle regions may overlap at the same timestamp".into(),
            ));
        }
        if self.end_ms.is_some_and(|end| end <= self.start_ms)
            || !self.min_confidence.is_finite()
            || !(0.0..=1.0).contains(&self.min_confidence)
        {
            return Err(Error::Invalid("invalid range/confidence".into()));
        }
        if !self.rotation_deg.is_finite() || !(-180.0..=180.0).contains(&self.rotation_deg) {
            return Err(Error::Invalid(
                "rotation_deg must be finite and between -180 and 180".into(),
            ));
        }
        if self.device == "cpu" && (self.gpu_required || self.accelerator_required) {
            return Err(Error::Invalid(
                "CPU contradicts required acceleration".into(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timed_region_capacity_and_overlap_sweep_line() {
        let sequential: Vec<Rect> = (0..16)
            .map(|i| {
                Rect::new_timed(
                    0.1,
                    0.8,
                    0.8,
                    0.12,
                    Some(i * 10_000),
                    Some(i * 10_000 + 5_000),
                )
                .unwrap()
            })
            .collect();
        assert_eq!(max_concurrent_regions(&sequential), 1);

        let touching = vec![
            Rect::new_timed(0.1, 0.8, 0.8, 0.12, Some(0), Some(5_000)).unwrap(),
            Rect::new_timed(0.1, 0.8, 0.8, 0.12, Some(5_000), Some(10_000)).unwrap(),
        ];
        assert_eq!(max_concurrent_regions(&touching), 1);

        let overlap_9: Vec<Rect> = (0..9)
            .map(|i| {
                Rect::new_timed(0.05, 0.1 * i as f64, 0.2, 0.08, Some(1000), Some(4000)).unwrap()
            })
            .collect();
        assert_eq!(max_concurrent_regions(&overlap_9), 9);

        let mut cfg = ExtractConfig {
            input: "a.mp4".into(),
            output: "a.srt".into(),
            regions: sequential,
            ..Default::default()
        };
        assert!(cfg.validate().is_ok());
        cfg.regions = overlap_9;
        assert!(cfg.validate().is_err());
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaInfo {
    pub width: u32,
    pub height: u32,
    pub duration_ms: Option<u64>,
    pub codec: String,
    pub time_base_num: i32,
    pub time_base_den: i32,
    pub subtitle_streams: usize,
    pub rotation: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fps: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Progress {
    pub stage: String,
    pub frames: u64,
    pub position_ms: u64,
    pub duration_ms: Option<u64>,
    pub cues: usize,
    pub provider: String,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ExportMode {
    #[default]
    Combined,
    PerRegion,
    Both,
}

impl ExportMode {
    pub fn parse(value: &str) -> Result<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "combined" | "single" => Ok(Self::Combined),
            "per-region" | "separate" | "regions" => Ok(Self::PerRegion),
            "both" | "all" => Ok(Self::Both),
            _ => Err(Error::Invalid(
                "Export mode must be combined, per-region, or both".into(),
            )),
        }
    }
}

/// A normalized ruler guide persisted inside a `.nvsf` project.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SavedGuide {
    pub horizontal: bool,
    pub position: f64,
}

impl SavedGuide {
    pub fn validate(self) -> Result<()> {
        if !self.position.is_finite() || !(0.0..=1.0).contains(&self.position) {
            return Err(Error::Invalid(
                "guide position must be finite and between 0 and 1".into(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timed_region_capacity_and_overlap_sweep_line() {
        let sequential: Vec<Rect> = (0..16)
            .map(|i| {
                Rect::new_timed(
                    0.1,
                    0.8,
                    0.8,
                    0.12,
                    Some(i * 10_000),
                    Some(i * 10_000 + 5_000),
                )
                .unwrap()
            })
            .collect();
        assert_eq!(max_concurrent_regions(&sequential), 1);

        let touching = vec![
            Rect::new_timed(0.1, 0.8, 0.8, 0.12, Some(0), Some(5_000)).unwrap(),
            Rect::new_timed(0.1, 0.8, 0.8, 0.12, Some(5_000), Some(10_000)).unwrap(),
        ];
        assert_eq!(max_concurrent_regions(&touching), 1);

        let overlap_9: Vec<Rect> = (0..9)
            .map(|i| {
                Rect::new_timed(0.05, 0.1 * i as f64, 0.2, 0.08, Some(1000), Some(4000)).unwrap()
            })
            .collect();
        assert_eq!(max_concurrent_regions(&overlap_9), 9);

        let mut cfg = ExtractConfig {
            input: "a.mp4".into(),
            output: "a.srt".into(),
            regions: sequential,
            ..Default::default()
        };
        assert!(cfg.validate().is_ok());
        cfg.regions = overlap_9;
        assert!(cfg.validate().is_err());
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    pub schema: u32,
    pub source_hash: String,
    pub config_hash: String,
    pub model_hash: String,
    pub config: ExtractConfig,
    pub media: MediaInfo,
    pub cues: Vec<Cue>,
    pub processed_ms: u64,
    #[serde(default)]
    pub active_appearances: Vec<Cue>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub guides: Vec<SavedGuide>,
    pub completed: bool,
    pub warnings: Vec<String>,
}

impl Project {
    pub fn is_setup(&self) -> bool {
        self.model_hash.is_empty()
            && !self.completed
            && self.processed_ms == 0
            && self.cues.is_empty()
            && self.active_appearances.is_empty()
    }

    pub fn validate(&self) -> Result<()> {
        if self.schema != 1 || self.cues.len() > 100_000 {
            return Err(Error::Invalid("unsupported/oversized project".into()));
        }
        if self.guides.len() > 64 {
            return Err(Error::Invalid("at most 64 guides are allowed".into()));
        }
        for guide in &self.guides {
            guide.validate()?;
        }
        self.config.validate_paths(!self.is_setup())?;
        let mut tracks = std::collections::HashSet::new();
        for cue in &self.active_appearances {
            cue.validate()?;
            if cue.track as usize >= self.config.regions.len()
                || !tracks.insert(cue.track)
                || cue.end_ms > self.processed_ms
                || self.completed
            {
                return Err(Error::Invalid("invalid checkpoint appearance".into()));
            }
        }
        let mut identities = std::collections::HashSet::with_capacity(self.cues.len());
        for cue in &self.cues {
            cue.validate()?;
            if !identities.insert(cue.id) {
                return Err(Error::Invalid("duplicate cue identity".into()));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timed_region_capacity_and_overlap_sweep_line() {
        let sequential: Vec<Rect> = (0..16)
            .map(|i| {
                Rect::new_timed(
                    0.1,
                    0.8,
                    0.8,
                    0.12,
                    Some(i * 10_000),
                    Some(i * 10_000 + 5_000),
                )
                .unwrap()
            })
            .collect();
        assert_eq!(max_concurrent_regions(&sequential), 1);

        let touching = vec![
            Rect::new_timed(0.1, 0.8, 0.8, 0.12, Some(0), Some(5_000)).unwrap(),
            Rect::new_timed(0.1, 0.8, 0.8, 0.12, Some(5_000), Some(10_000)).unwrap(),
        ];
        assert_eq!(max_concurrent_regions(&touching), 1);

        let overlap_9: Vec<Rect> = (0..9)
            .map(|i| {
                Rect::new_timed(0.05, 0.1 * i as f64, 0.2, 0.08, Some(1000), Some(4000)).unwrap()
            })
            .collect();
        assert_eq!(max_concurrent_regions(&overlap_9), 9);

        let mut cfg = ExtractConfig {
            input: "a.mp4".into(),
            output: "a.srt".into(),
            regions: sequential,
            ..Default::default()
        };
        assert!(cfg.validate().is_ok());
        cfg.regions = overlap_9;
        assert!(cfg.validate().is_err());
    }
}
