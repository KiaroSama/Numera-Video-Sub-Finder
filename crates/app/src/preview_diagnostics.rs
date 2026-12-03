use crate::{Result, logging::Log};
use nvsf_core::media_abi::MediaDecodeStatus;

const TRANSITION_LIMIT: u8 = 8;

#[derive(Default)]
pub(super) struct DecodeDiagnostics {
    previous: Option<Option<MediaDecodeStatus>>,
    transitions: u8,
    suppressed: bool,
}

impl DecodeDiagnostics {
    pub(super) fn observe(&mut self, status: Result<Option<MediaDecodeStatus>>, log: &Log) {
        // Native errors may contain source paths or driver text. Only validated fixed categories
        // cross into the normal application log; missing/failed legacy status remains unknown.
        let status = status
            .ok()
            .flatten()
            .filter(|status| status.validate().is_ok());
        if self.previous == Some(status) {
            return;
        }
        self.previous = Some(status);
        if self.transitions >= TRANSITION_LIMIT {
            if !self.suppressed {
                self.suppressed = true;
                log.event(
                    "WARNING",
                    "DECODE",
                    "event=decode_status_limit further_transitions_suppressed=true",
                );
            }
            return;
        }
        self.transitions += 1;
        match status {
            Some(status) => {
                if let Ok(value) = serde_json::to_string(&status) {
                    log.event(
                        if status.fallback.is_some() {
                            "WARNING"
                        } else {
                            "INFO"
                        },
                        "DECODE",
                        &format!("event=decode_status status={value}"),
                    );
                }
            }
            None => log.event(
                "WARNING",
                "DECODE",
                "event=decode_status backend=unknown reason=status_unavailable",
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Paths, fail};
    use nvsf_core::media_abi::{DecodeBackend, DecodeFallback};

    fn status(backend: DecodeBackend, fallback: Option<DecodeFallback>) -> MediaDecodeStatus {
        MediaDecodeStatus {
            backend: Some(backend),
            fallback,
        }
    }

    #[test]
    fn daemon_fallback_is_observable_once_without_native_errors_or_source_paths() {
        let root = tempfile::tempdir().unwrap();
        let paths = Paths::new(Some(root.path())).unwrap();
        let log = Log::new(&paths, "preview-diagnostic-test");
        let mut diagnostics = DecodeDiagnostics::default();
        let gpu = status(DecodeBackend::Cuda, None);
        let fallback = status(DecodeBackend::Cpu, Some(DecodeFallback::DecodeError));
        for value in [gpu, gpu, fallback, fallback, fallback] {
            diagnostics.observe(Ok(Some(value)), &log);
        }
        diagnostics.observe(Err(fail("driver secret /private/source-name.mp4")), &log);
        diagnostics.observe(Ok(None), &log);
        let text = std::fs::read_to_string(log.path.as_ref().unwrap()).unwrap();
        let events: Vec<_> = text
            .lines()
            .filter(|line| line.contains("[DECODE]"))
            .collect();
        assert_eq!(events.len(), 3);
        assert!(events[0].contains("UTC] [INFO] [DECODE]"));
        assert!(events[0].contains(r#""backend":"cuda","fallback":null"#));
        assert!(events[1].contains("UTC] [WARNING] [DECODE]"));
        assert!(events[1].contains(r#""backend":"cpu","fallback":"decode_error"#));
        assert!(events[2].contains("backend=unknown reason=status_unavailable"));
        assert!(!text.contains("/private/") && !text.contains("driver secret"));
        assert!(events.iter().all(|line| line.len() < 256));
    }

    #[test]
    fn repeated_format_changes_have_a_fixed_diagnostic_budget() {
        let root = tempfile::tempdir().unwrap();
        let paths = Paths::new(Some(root.path())).unwrap();
        let log = Log::new(&paths, "preview-diagnostic-limit-test");
        let mut diagnostics = DecodeDiagnostics::default();
        for index in 0..1000 {
            let value = if index % 2 == 0 {
                status(DecodeBackend::Vaapi, None)
            } else {
                status(DecodeBackend::Cpu, Some(DecodeFallback::SoftwareFormat))
            };
            diagnostics.observe(Ok(Some(value)), &log);
        }
        let text = std::fs::read_to_string(log.path.as_ref().unwrap()).unwrap();
        assert_eq!(
            text.lines()
                .filter(|line| line.contains("event=decode_status status="))
                .count(),
            8
        );
        assert_eq!(text.matches("event=decode_status_limit").count(), 1);
    }
}
