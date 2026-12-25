use crate::{Result, fail};
use nvsf_core::{AppearanceTracker, Cue, ExtractConfig, Recognition, TimelineSlice};

#[derive(Default)]
pub(super) struct CachedRecognition {
    pub(super) signature: Vec<u8>,
    pub(super) candidate: Option<Recognition>,
    pub(super) last_ocr_ms: u64,
}

struct Track {
    appearance: AppearanceTracker,
    cache: CachedRecognition,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Policy {
    segment: Option<usize>,
    enabled: bool,
    invert: bool,
}

impl From<TimelineSlice> for Policy {
    fn from(slice: TimelineSlice) -> Self {
        Self {
            segment: slice.segment,
            enabled: slice.enabled,
            invert: slice.invert,
        }
    }
}

pub(super) struct Timeline {
    tracks: Vec<Track>,
    policy: Option<Policy>,
}

impl Timeline {
    pub(super) fn restore(
        config: &ExtractConfig,
        active: &[Cue],
        processed_ms: u64,
    ) -> Result<Self> {
        let mut tracks: Vec<_> = (0..config.regions.len())
            .map(|track| Track {
                appearance: AppearanceTracker::new(track as u32),
                cache: CachedRecognition::default(),
            })
            .collect();
        for cue in active {
            tracks
                .get_mut(cue.track as usize)
                .ok_or_else(|| fail("Checkpoint appearance track is outside selected regions"))?
                .appearance = AppearanceTracker::restore(cue.track, cue.clone())?;
        }
        // A checkpoint commits the end of a source frame. Its active appearance belongs
        // to the policy immediately before that exclusive endpoint, even at a boundary.
        let policy = if active.is_empty() {
            None
        } else {
            config
                .timeline_slices(processed_ms.saturating_sub(1), processed_ms)
                .last()
                .copied()
                .map(Policy::from)
        };
        Ok(Self { tracks, policy })
    }

    /// Emits completed appearances only after every enabled slice and region succeeds.
    /// The caller can then atomically commit one complete decoded frame to its checkpoint.
    pub(super) fn observe_frame(
        &mut self,
        config: &ExtractConfig,
        start_ms: u64,
        end_ms: u64,
        mut recognize: impl FnMut(
            usize,
            TimelineSlice,
            &mut CachedRecognition,
        ) -> Result<Option<Recognition>>,
    ) -> Result<Vec<Cue>> {
        let mut finished = Vec::new();
        for slice in config.timed_region_slices(start_ms, end_ms) {
            let policy = Policy::from(slice);
            if self.policy != Some(policy) {
                finished.extend(self.finish());
                self.policy = Some(policy);
                for track in &mut self.tracks {
                    track.cache = CachedRecognition::default();
                }
            }
            if !slice.enabled {
                continue;
            }
            for (index, track) in self.tracks.iter_mut().enumerate() {
                if !config.regions[index].active_at(slice.start_ms) {
                    if let Some(cue) = track.appearance.finish() {
                        finished.push(cue);
                    }
                    track.cache = CachedRecognition::default();
                    continue;
                }
                let candidate = recognize(index, slice, &mut track.cache)?;
                if let Some(cue) =
                    track
                        .appearance
                        .observe(slice.start_ms, slice.end_ms, candidate)?
                {
                    finished.push(cue);
                }
            }
        }
        Ok(finished)
    }

    pub(super) fn active(&self) -> Vec<Cue> {
        self.tracks
            .iter()
            .filter_map(|track| track.appearance.active().cloned())
            .collect()
    }

    pub(super) fn finish(&mut self) -> Vec<Cue> {
        self.tracks
            .iter_mut()
            .filter_map(|track| track.appearance.finish())
            .collect()
    }
}

#[cfg(test)]
#[path = "extraction_timeline_tests.rs"]
mod tests;
