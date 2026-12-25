use crate::{Error, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_ms: Option<u64>,
}

impl Default for Rect {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.7,
            width: 1.0,
            height: 0.3,
            start_ms: None,
            end_ms: None,
        }
    }
}

impl Rect {
    pub fn new(x: f64, y: f64, width: f64, height: f64) -> Result<Self> {
        Self::new_timed(x, y, width, height, None, None)
    }

    pub fn new_timed(
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        start_ms: Option<u64>,
        end_ms: Option<u64>,
    ) -> Result<Self> {
        if ![x, y, width, height].iter().all(|v| v.is_finite())
            || x < 0.0
            || y < 0.0
            || width <= 0.0
            || height <= 0.0
            || x + width > 1.00000001
            || y + height > 1.00000001
        {
            return Err(Error::Invalid(
                "region must be finite, nonempty and inside the image".into(),
            ));
        }
        if let (Some(start), Some(end)) = (start_ms, end_ms)
            && start >= end
        {
            return Err(Error::Invalid(
                "region start_ms must be earlier than end_ms".into(),
            ));
        }
        Ok(Self {
            x,
            y,
            width,
            height,
            start_ms,
            end_ms,
        })
    }

    pub fn active_at(self, at_ms: u64) -> bool {
        self.start_ms.is_none_or(|start| at_ms >= start)
            && self.end_ms.is_none_or(|end| at_ms < end)
    }

    pub fn is_timed(self) -> bool {
        self.start_ms.is_some() || self.end_ms.is_some()
    }

    pub fn with_window(mut self, start_ms: Option<u64>, end_ms: Option<u64>) -> Result<Self> {
        self.start_ms = start_ms;
        self.end_ms = end_ms;
        self.validate()
    }

    pub fn validate(self) -> Result<Self> {
        Self::new_timed(
            self.x,
            self.y,
            self.width,
            self.height,
            self.start_ms,
            self.end_ms,
        )
    }

    pub fn pixels(self, width: u32, height: u32) -> Result<(u32, u32, u32, u32)> {
        self.validate()?;
        if width == 0 || height == 0 || u64::from(width) * u64::from(height) > 33_177_600 {
            return Err(Error::Invalid(
                "invalid or oversized image dimensions".into(),
            ));
        }
        let x = (self.x * f64::from(width)).round() as u32;
        let y = (self.y * f64::from(height)).round() as u32;
        let w = ((self.width * f64::from(width)).round() as u32).min(width.saturating_sub(x));
        let h = ((self.height * f64::from(height)).round() as u32).min(height.saturating_sub(y));
        if w == 0 || h == 0 {
            return Err(Error::Invalid("region contains no pixels".into()));
        }
        Ok((x, y, w, h))
    }
}

fn parse_window(raw: &str) -> Result<(Option<u64>, Option<u64>)> {
    let (start_raw, end_raw) = raw
        .split_once("..")
        .ok_or_else(|| Error::Invalid("region timing expects @START_MS..END_MS".into()))?;
    let parse_opt = |part: &str| -> Result<Option<u64>> {
        let trimmed = part.trim();
        if trimmed.is_empty() {
            Ok(None)
        } else {
            trimmed
                .parse::<u64>()
                .map(Some)
                .map_err(|_| Error::Invalid("region timing bounds must be whole ms".into()))
        }
    };
    let start_ms = parse_opt(start_raw)?;
    let end_ms = parse_opt(end_raw)?;
    if start_ms.is_none() && end_ms.is_none() {
        return Err(Error::Invalid(
            "region timing must specify start_ms and/or end_ms".into(),
        ));
    }
    Ok((start_ms, end_ms))
}

impl std::str::FromStr for Rect {
    type Err = Error;
    fn from_str(s: &str) -> Result<Self> {
        let (coords, window) = match s.split_once('@') {
            Some((c, w)) => (c, Some(parse_window(w)?)),
            None => (s, None),
        };
        let n: Vec<f64> = coords
            .split(',')
            .map(|s| {
                s.trim()
                    .parse()
                    .map_err(|_| Error::Invalid("ROI expects x,y,width,height".into()))
            })
            .collect::<Result<_>>()?;
        if n.len() != 4 {
            return Err(Error::Invalid("ROI expects four normalized values".into()));
        }
        let (start_ms, end_ms) = window.unwrap_or((None, None));
        Self::new_timed(n[0], n[1], n[2], n[3], start_ms, end_ms)
    }
}

#[cfg(test)]
mod tests {
    use super::Rect;

    #[test]
    fn parses_spaced_compact_and_timed_coordinates() {
        let spaced: Rect = "0.0000, 0.7000, 1.0000, 0.3000".parse().unwrap();
        let compact: Rect = "0,0.7,1,0.3".parse().unwrap();
        assert_eq!(spaced, compact);
        assert!(Rect::default().validate().is_ok());
        assert_eq!(
            serde_json::to_string(&compact).unwrap(),
            r#"{"x":0.0,"y":0.7,"width":1.0,"height":0.3}"#
        );
        let timed: Rect = "0,0.7,1,0.3@1000..5000".parse().unwrap();
        assert!(!compact.is_timed());
        assert!(timed.is_timed());
        assert_eq!(timed.start_ms, Some(1000));
        assert_eq!(timed.end_ms, Some(5000));
        assert!(!timed.active_at(999));
        assert!(timed.active_at(1000));
        assert!(timed.active_at(4999));
        assert!(!timed.active_at(5000));
        assert_eq!(compact.with_window(Some(1000), Some(5000)).unwrap(), timed);
        assert!(compact.with_window(Some(5000), Some(1000)).is_err());
        let open_end: Rect = "0,0.7,1,0.3@2000..".parse().unwrap();
        assert!(!open_end.active_at(1999));
        assert!(open_end.active_at(999_999));
        let open_start: Rect = "0,0.7,1,0.3@..2000".parse().unwrap();
        assert!(open_start.active_at(0));
        assert!(!open_start.active_at(2000));
        assert!("0, 0.7, 1".parse::<Rect>().is_err());
        assert!("0, 0.7, 1.2, 0.3".parse::<Rect>().is_err());
        assert!("0,0.7,1,0.3@5000..1000".parse::<Rect>().is_err());
        assert!("0,0.7,1,0.3@..".parse::<Rect>().is_err());
    }
}
