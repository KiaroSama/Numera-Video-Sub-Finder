//! Photoshop-style Rotate View Tool helpers for rotating vertical or tilted subtitles
//! so Region Tool selection aligns 1:1 with the rotated crop sent to OCR.

/// Normalize an arbitrary degree angle into `[-180.0, 180.0]`.
pub(crate) fn normalize_deg(deg: f64) -> f64 {
    if !deg.is_finite() {
        return 0.0;
    }
    let mut a = deg % 360.0;
    if a > 180.0 {
        a -= 360.0;
    }
    if a < -180.0 {
        a += 360.0;
    }
    if a.abs() < 0.05 { 0.0 } else { a }
}

/// Snap an angle to 15-degree increments (and exact cardinal 0/90/-90/180) when `snap` is true.
pub(crate) fn snap_angle(deg: f64, snap: bool) -> f64 {
    let a = normalize_deg(deg);
    if !snap {
        return (a * 10.0).round() / 10.0;
    }
    let snapped = (a / 15.0).round() * 15.0;
    normalize_deg(snapped)
}

/// Format an angle for the canvas compass HUD and player status pill.
pub(crate) fn format_angle(deg: f64) -> String {
    let a = normalize_deg(deg);
    if (a - a.round()).abs() < 0.05 {
        format!("{:.0}°", a.round())
    } else {
        format!("{a:.1}°")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_and_snaps_rotation_angles() {
        assert_eq!(normalize_deg(0.0), 0.0);
        assert_eq!(normalize_deg(270.0), -90.0);
        assert_eq!(normalize_deg(-270.0), 90.0);
        assert_eq!(normalize_deg(f64::NAN), 0.0);
        assert_eq!(snap_angle(13.2, true), 15.0);
        assert_eq!(snap_angle(88.0, true), 90.0);
        assert_eq!(snap_angle(-92.0, true), -90.0);
        assert_eq!(snap_angle(23.46, false), 23.5);
        assert_eq!(format_angle(90.0), "90°");
        assert_eq!(format_angle(-12.5), "-12.5°");
    }
}
