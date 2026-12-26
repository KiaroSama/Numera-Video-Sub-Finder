use crate::{Error, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Time(i64);

impl Time {
    pub fn from_pts(pts: i64, numerator: i64, denominator: i64) -> Result<Self> {
        if numerator <= 0 || denominator <= 0 {
            return Err(Error::Invalid("time base must be positive".into()));
        }
        let value = i128::from(pts)
            .checked_mul(i128::from(numerator))
            .and_then(|v| v.checked_mul(1_000_000))
            .ok_or(Error::Overflow)?
            / i128::from(denominator);
        Ok(Self(i64::try_from(value).map_err(|_| Error::Overflow)?))
    }

    pub fn micros(self) -> i64 {
        self.0
    }

    pub fn relative_ms(self, origin: Self) -> Result<u64> {
        let delta = self.0.checked_sub(origin.0).ok_or(Error::Overflow)?;
        if delta < 0 {
            return Err(Error::Invalid("presentation time precedes origin".into()));
        }
        u64::try_from(delta / 1000).map_err(|_| Error::Overflow)
    }
}

pub fn format_time(ms: u64) -> String {
    format!(
        "{:02}:{:02}:{:02},{:03}",
        ms / 3_600_000,
        ms / 60_000 % 60,
        ms / 1000 % 60,
        ms % 1000
    )
}

pub fn format_timecode(ms: u64) -> String {
    format!(
        "{:02}:{:02}:{:02}.{:03}",
        ms / 3_600_000,
        ms / 60_000 % 60,
        ms / 1000 % 60,
        ms % 1000
    )
}

pub fn parse_time(value: &str) -> Result<u64> {
    let values: Vec<_> = value.split([':', ',']).collect();
    if values.len() != 4
        || values[3].len() != 3
        || values
            .iter()
            .any(|v| v.is_empty() || !v.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err(Error::Invalid("invalid SRT timecode".into()));
    }
    let n: Vec<u64> = values
        .iter()
        .map(|v| v.parse::<u64>().map_err(|_| Error::Overflow))
        .collect::<Result<_>>()?;
    if n[1] >= 60 || n[2] >= 60 || n[3] >= 1000 {
        return Err(Error::Invalid("timecode component out of range".into()));
    }
    n[0].checked_mul(3_600_000)
        .and_then(|v| v.checked_add(n[1] * 60_000 + n[2] * 1000 + n[3]))
        .ok_or(Error::Overflow)
}

/// Parses human-friendly timecodes (`HH:MM:SS.mmm`, `HH:MM:SS`, `MM:SS.mmm`,
/// `MM:SS`, `12.5s`, `1500ms`) and raw millisecond integers into milliseconds.
pub fn parse_flexible_timecode(raw: &str) -> Result<u64> {
    let s = raw.trim();
    if s.is_empty() {
        return Err(Error::Invalid("Timecode cannot be empty".into()));
    }
    if let Some(ms_str) = s.strip_suffix("ms") {
        return ms_str
            .trim()
            .parse::<u64>()
            .map_err(|_| Error::Invalid("Milliseconds must be a non-negative integer".into()));
    }
    if s.bytes().all(|b| b.is_ascii_digit()) {
        return s
            .parse::<u64>()
            .map_err(|_| Error::Invalid("Timecode is too large".into()));
    }
    let err_msg = || {
        Error::Invalid("Use HH:MM:SS.mmm, MM:SS, 12.5s, or milliseconds (e.g. 00:05:30.000)".into())
    };
    let (main, ms) = if let Some(sec_only) = s.strip_suffix('s') {
        let trimmed = sec_only.trim();
        let (sec_part, frac_part) = match trimmed.split_once('.') {
            Some((a, b)) => (a, Some(b)),
            None => (trimmed, None),
        };
        if sec_part.is_empty() || !sec_part.bytes().all(|b| b.is_ascii_digit()) {
            return Err(err_msg());
        }
        let secs = sec_part.parse::<u64>().map_err(|_| Error::Overflow)?;
        let ms = parse_frac_ms(frac_part)?;
        return secs
            .checked_mul(1000)
            .and_then(|v| v.checked_add(ms))
            .ok_or(Error::Overflow);
    } else if !s.contains(':') {
        let (sec_part, frac_part) = match s.split_once(['.', ',']) {
            Some((a, b)) => (a, Some(b)),
            None => return Err(err_msg()),
        };
        if sec_part.is_empty() || !sec_part.bytes().all(|b| b.is_ascii_digit()) {
            return Err(err_msg());
        }
        let secs = sec_part.parse::<u64>().map_err(|_| Error::Overflow)?;
        let ms = parse_frac_ms(frac_part)?;
        return secs
            .checked_mul(1000)
            .and_then(|v| v.checked_add(ms))
            .ok_or(Error::Overflow);
    } else {
        let (hms, frac) = match s.split_once(['.', ',']) {
            Some((a, b)) => (a, Some(b)),
            None => (s, None),
        };
        (hms, parse_frac_ms(frac)?)
    };
    let parts: Vec<&str> = main.split(':').collect();
    if !matches!(parts.len(), 2 | 3)
        || parts
            .iter()
            .any(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err(err_msg());
    }
    let vals: Vec<u64> = parts
        .iter()
        .map(|p| p.parse::<u64>().map_err(|_| Error::Overflow))
        .collect::<Result<_>>()?;
    let (h, m, sec) = if vals.len() == 3 {
        (vals[0], vals[1], vals[2])
    } else {
        (0, vals[0], vals[1])
    };
    if m >= 60 || sec >= 60 {
        return Err(Error::Invalid(
            "Minutes and seconds must be below 60".into(),
        ));
    }
    h.checked_mul(3_600_000)
        .and_then(|v| v.checked_add(m.checked_mul(60_000)?))
        .and_then(|v| v.checked_add(sec.checked_mul(1000)?))
        .and_then(|v| v.checked_add(ms))
        .ok_or(Error::Overflow)
}

fn parse_frac_ms(frac: Option<&str>) -> Result<u64> {
    let Some(f) = frac else {
        return Ok(0);
    };
    if f.is_empty() || f.len() > 3 || !f.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Error::Invalid(
            "Fractional seconds must use 1 to 3 ASCII digits".into(),
        ));
    }
    let val = f.parse::<u64>().map_err(|_| Error::Overflow)?;
    Ok(match f.len() {
        1 => val * 100,
        2 => val * 10,
        _ => val,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_flexible_timecodes_across_hours_minutes_seconds_and_ms() {
        assert_eq!(parse_flexible_timecode("0").unwrap(), 0);
        assert_eq!(parse_flexible_timecode("1500").unwrap(), 1500);
        assert_eq!(parse_flexible_timecode("1500ms").unwrap(), 1500);
        assert_eq!(parse_flexible_timecode("12.5s").unwrap(), 12_500);
        assert_eq!(parse_flexible_timecode("12.5").unwrap(), 12_500);
        assert_eq!(parse_flexible_timecode("02:05").unwrap(), 125_000);
        assert_eq!(parse_flexible_timecode("02:05.5").unwrap(), 125_500);
        assert_eq!(parse_flexible_timecode("02:05.52").unwrap(), 125_520);
        assert_eq!(parse_flexible_timecode("1:00:00").unwrap(), 3_600_000);
        assert_eq!(parse_flexible_timecode("01:15:11.077").unwrap(), 4_511_077);
        assert_eq!(parse_flexible_timecode("01:15:11,077").unwrap(), 4_511_077);
        assert_eq!(format_timecode(4_511_077), "01:15:11.077");
        for bad in ["", "00:60:00", "01:02:99", "01:02.1234", "abc", "1:2:3:4"] {
            assert!(parse_flexible_timecode(bad).is_err(), "accepted {bad:?}");
        }
    }
}
