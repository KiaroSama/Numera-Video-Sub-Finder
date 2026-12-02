#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Request {
    epoch: u64,
    serial: u64,
    pub(crate) at_ms: u64,
}

#[derive(Default)]
pub(crate) struct Completion {
    pub(crate) released: bool,
    pub(crate) current: bool,
}

/// Coalesces hover positions while preserving ownership of an outstanding decode.
#[derive(Default)]
pub(crate) struct ThumbnailQueue {
    epoch: u64,
    serial: u64,
    desired: Option<u64>,
    pending: bool,
    active: Option<Request>,
}

impl ThumbnailQueue {
    pub(crate) fn request(&mut self, at_ms: u64) -> bool {
        if self.desired == Some(at_ms)
            && (self.pending
                || self
                    .active
                    .is_some_and(|request| request.epoch == self.epoch && request.at_ms == at_ms))
        {
            return false;
        }
        self.desired = Some(at_ms);
        self.pending = !self
            .active
            .is_some_and(|request| request.epoch == self.epoch && request.at_ms == at_ms);
        self.pending
    }

    pub(crate) fn cached(&mut self, at_ms: u64) {
        self.desired = Some(at_ms);
        self.pending = false;
    }

    pub(crate) fn hide(&mut self) {
        self.desired = None;
        self.pending = false;
    }

    pub(crate) fn leave(&mut self) {
        self.epoch = self.epoch.wrapping_add(1);
        self.hide();
        // The active request retains the shared worker slot until it completes.
    }

    pub(crate) fn take_request(&mut self) -> Option<Request> {
        if self.active.is_some() || !self.pending {
            return None;
        }
        let at_ms = self.desired?;
        self.serial = self.serial.wrapping_add(1);
        let request = Request {
            epoch: self.epoch,
            serial: self.serial,
            at_ms,
        };
        self.pending = false;
        self.active = Some(request);
        Some(request)
    }

    pub(crate) fn finish(&mut self, request: Request) -> Completion {
        if self.active != Some(request) {
            return Completion::default();
        }
        self.active = None;
        let current = request.epoch == self.epoch && self.desired == Some(request.at_ms);
        if current {
            self.pending = false;
        }
        Completion {
            released: true,
            current,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slow_decode_drains_the_latest_hover_without_overlapping_requests() {
        let mut queue = ThumbnailQueue::default();
        assert!(queue.request(250));
        let first = queue.take_request().unwrap();
        for at_ms in [500, 750, 1000] {
            assert!(queue.request(at_ms));
            assert!(queue.take_request().is_none());
        }
        assert!(!queue.request(1000));
        let completed = queue.finish(first);
        assert!(completed.released && !completed.current);
        let latest = queue.take_request().unwrap();
        assert_eq!(latest.at_ms, 1000);
        assert!(!queue.request(1000));
        assert!(queue.finish(latest).current);
        assert!(queue.take_request().is_none());
    }

    #[test]
    fn leave_and_source_changes_keep_ownership_but_reject_old_publication() {
        let mut queue = ThumbnailQueue::default();
        queue.request(250);
        let old = queue.take_request().unwrap();
        queue.leave();
        queue.request(250);
        assert!(queue.take_request().is_none());
        let completed = queue.finish(old);
        assert!(completed.released && !completed.current);
        let replacement = queue.take_request().unwrap();
        let duplicate = queue.finish(old);
        assert!(!duplicate.released && !duplicate.current);
        assert!(queue.take_request().is_none());
        assert!(queue.finish(replacement).current);
    }

    #[test]
    fn failure_retries_only_after_another_hover_event() {
        let mut queue = ThumbnailQueue::default();
        queue.request(250);
        let failed = queue.take_request().unwrap();
        assert!(queue.finish(failed).current);
        assert!(queue.take_request().is_none());
        assert!(queue.request(250));
        let retried = queue.take_request().unwrap();
        assert_ne!(failed, retried);
        assert!(queue.finish(retried).current);
    }

    #[test]
    fn returning_to_the_active_bucket_does_not_queue_a_duplicate_or_retry_loop() {
        let mut queue = ThumbnailQueue::default();
        queue.request(250);
        let active = queue.take_request().unwrap();
        queue.request(500);
        queue.request(250);
        assert!(queue.finish(active).current);
        assert!(queue.take_request().is_none());
        assert!(queue.request(250));
        assert!(queue.take_request().is_some());
    }

    #[test]
    fn reentering_the_same_bucket_reuses_the_decode_already_in_flight() {
        let mut queue = ThumbnailQueue::default();
        assert!(queue.request(250));
        let active = queue.take_request().unwrap();
        assert!(queue.request(500));
        queue.hide();
        assert!(!queue.request(250));
        assert!(queue.finish(active).current);
        assert!(queue.take_request().is_none());
        assert!(queue.request(250)); // A failed decode can still be retried on the next move.
    }

    #[test]
    fn returning_to_a_cached_hover_cancels_pending_work() {
        let mut queue = ThumbnailQueue::default();
        queue.request(250);
        let first = queue.take_request().unwrap();
        queue.request(500);
        queue.cached(750);
        assert!(!queue.finish(first).current);
        assert!(queue.take_request().is_none());
        queue.request(1000);
        let next = queue.take_request().unwrap();
        queue.leave();
        assert!(!queue.finish(next).current);
        assert!(queue.take_request().is_none());
    }
}
