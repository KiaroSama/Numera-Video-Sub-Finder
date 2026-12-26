//! Right-to-left millisecond-upwards masked timecode input (`HH:MM:SS.mmm`).
//!
//! Typing digits shifts them left from the milliseconds place so users never
//! enter bare raw integers like `154320:59:15.555`.

pub const MAX_DIGITS: usize = 9; // HH (2) + MM (2) + SS (2) + mmm (3)

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeMask {
    /// Right-aligned decimal digits (length <= MAX_DIGITS). Empty means `00:00:00.000`.
    digits: String,
}

impl Default for TimeMask {
    fn default() -> Self {
        Self::new()
    }
}

impl TimeMask {
    pub fn new() -> Self {
        Self {
            digits: String::new(),
        }
    }

    pub fn from_ms(ms: u64) -> Self {
        let total_secs = ms / 1000;
        let millis = ms % 1000;
        let secs = total_secs % 60;
        let mins = (total_secs / 60) % 60;
        let hours = (total_secs / 3600).min(99);
        let raw = format!("{hours:02}{mins:02}{secs:02}{millis:03}");
        Self::from_raw_digits(&raw)
    }

    fn from_raw_digits(raw: &str) -> Self {
        let mut digits: String = raw.chars().filter(char::is_ascii_digit).collect();
        if digits.len() > MAX_DIGITS {
            let keep_from = digits.len() - MAX_DIGITS;
            digits.drain(..keep_from);
        }
        let trimmed = digits.trim_start_matches('0').to_owned();
        Self { digits: trimmed }
    }

    pub fn digits(&self) -> &str {
        &self.digits
    }

    /// Push a single ASCII digit `'0'..='9'`, shifting left from milliseconds upwards.
    pub fn push_digit(&mut self, ch: char) -> bool {
        if !ch.is_ascii_digit() {
            return false;
        }
        if self.digits.is_empty() && ch == '0' {
            return true;
        }
        if self.digits.len() >= MAX_DIGITS {
            self.digits.remove(0);
        }
        self.digits.push(ch);
        let trimmed = self.digits.trim_start_matches('0');
        if trimmed.len() != self.digits.len() {
            self.digits = trimmed.to_owned();
        }
        true
    }

    /// Pop the rightmost digit (milliseconds ones place), shifting right.
    pub fn pop_digit(&mut self) -> bool {
        self.digits.pop().is_some()
    }

    pub fn clear(&mut self) {
        self.digits.clear();
    }

    /// Always formats as `HH:MM:SS.mmm`.
    pub fn formatted(&self) -> String {
        let padded = format!("{:0>MAX_DIGITS$}", self.digits);
        let hh = &padded[0..2];
        let mm = &padded[2..4];
        let ss = &padded[4..6];
        let mmm = &padded[6..9];
        format!("{hh}:{mm}:{ss}.{mmm}")
    }

    /// Convert current digits to milliseconds, carrying `SS >= 60` and `MM >= 60` upward.
    pub fn to_ms(&self) -> u64 {
        let padded = format!("{:0>MAX_DIGITS$}", self.digits);
        let hh: u64 = padded[0..2].parse().unwrap_or(0);
        let mm: u64 = padded[2..4].parse().unwrap_or(0);
        let ss: u64 = padded[4..6].parse().unwrap_or(0);
        let mmm: u64 = padded[6..9].parse().unwrap_or(0);
        hh * 3_600_000 + mm * 60_000 + ss * 1_000 + mmm
    }

    /// Commit and clamp to `[0, max_ms]`, normalizing overflowed seconds/minutes.
    pub fn commit_clamped(&mut self, max_ms: Option<u64>) -> u64 {
        let raw = self.to_ms();
        let clamped = max_ms.map_or(raw, |limit| raw.min(limit));
        *self = Self::from_ms(clamped);
        clamped
    }

    /// Parse pasted text: accepts `HH:MM:SS.mmm`, `HH:MM:SS,mmm`, `MM:SS.mmm`, `HH:MM:SS`,
    /// or raw digit runs shifted from milliseconds upward.
    pub fn parse_paste(text: &str) -> Self {
        let trimmed = text.trim();
        if trimmed.contains(':') {
            let norm = trimmed.replace(',', ".");
            let (hms, ms_part) = norm
                .split_once('.')
                .map_or((norm.as_str(), ""), |(l, r)| (l, r));
            let parts: Vec<&str> = hms.split(':').collect();
            let (hh, mm, ss) = match parts.as_slice() {
                [h, m, s] => (
                    h.parse::<u64>().unwrap_or(0),
                    m.parse::<u64>().unwrap_or(0),
                    s.parse::<u64>().unwrap_or(0),
                ),
                [m, s] => (
                    0,
                    m.parse::<u64>().unwrap_or(0),
                    s.parse::<u64>().unwrap_or(0),
                ),
                _ => return Self::from_raw_digits(trimmed),
            };
            let ms = if ms_part.is_empty() {
                0
            } else {
                let mut padded = ms_part
                    .chars()
                    .filter(char::is_ascii_digit)
                    .take(3)
                    .collect::<String>();
                while padded.len() < 3 {
                    padded.push('0');
                }
                padded.parse::<u64>().unwrap_or(0)
            };
            return Self::from_ms(
                hh.saturating_mul(3_600_000)
                    .saturating_add(mm.saturating_mul(60_000))
                    .saturating_add(ss.saturating_mul(1_000))
                    .saturating_add(ms),
            );
        }
        Self::from_raw_digits(trimmed)
    }

    /// Process a full `input` event value (handles typing, backspace, paste, or clearing).
    pub fn apply_edit(&mut self, next_raw: &str) {
        if next_raw.trim().is_empty() {
            self.clear();
            return;
        }
        let next_digits: String = next_raw.chars().filter(char::is_ascii_digit).collect();
        let current_padded = format!("{:0>MAX_DIGITS$}", self.digits);
        if next_digits == current_padded {
            return;
        }
        if next_digits.len() == MAX_DIGITS + 1 && next_digits.starts_with(&current_padded) {
            if let Some(ch) = next_digits.chars().last() {
                self.push_digit(ch);
            }
            return;
        }
        if next_digits.len() == MAX_DIGITS - 1 && current_padded.starts_with(&next_digits) {
            self.pop_digit();
            return;
        }
        *self = Self::parse_paste(next_raw);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shifts_digits_from_milliseconds_upwards() {
        let mut mask = TimeMask::new();
        assert_eq!(mask.formatted(), "00:00:00.000");
        mask.push_digit('5');
        assert_eq!(mask.formatted(), "00:00:00.005");
        mask.push_digit('0');
        assert_eq!(mask.formatted(), "00:00:00.050");
        mask.push_digit('1');
        assert_eq!(mask.formatted(), "00:00:00.501");
        mask.push_digit('2');
        assert_eq!(mask.formatted(), "00:00:05.012");
        mask.pop_digit();
        assert_eq!(mask.formatted(), "00:00:00.501");
    }

    #[test]
    fn carries_and_clamps_without_invalid_hours() {
        let mut mask = TimeMask::parse_paste("00:01:90.500");
        assert_eq!(mask.commit_clamped(None), 150_500);
        assert_eq!(mask.formatted(), "00:02:30.500");
        assert_eq!(mask.commit_clamped(Some(60_000)), 60_000);
        assert_eq!(mask.formatted(), "00:01:00.000");
    }

    #[test]
    fn parses_pasted_formats_and_single_key_edits() {
        assert_eq!(
            TimeMask::parse_paste("01:02:03,45").formatted(),
            "00:00:00.000".replace("00:00:00.000", "01:02:03.450")
        );
        assert_eq!(TimeMask::parse_paste("12:34.5").formatted(), "00:12:34.500");
        assert_eq!(TimeMask::parse_paste("12345").formatted(), "00:00:12.345");
        let mut mask = TimeMask::new();
        mask.apply_edit("00:00:00.0005");
        assert_eq!(mask.formatted(), "00:00:00.005");
        mask.apply_edit("00:00:00.00");
        assert_eq!(mask.formatted(), "00:00:00.000");
    }
}
