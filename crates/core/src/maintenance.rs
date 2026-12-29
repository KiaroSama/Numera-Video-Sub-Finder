use crate::{Error, Result};
use serde::{Deserialize, Serialize};

/// Optional user-defined `#RRGGBB` palette overrides.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CustomPalette {
    pub bg: String,
    pub surface: String,
    pub text: String,
    pub accent: String,
}

impl Default for CustomPalette {
    fn default() -> Self {
        Self {
            bg: "#101216".into(),
            surface: "#181c23".into(),
            text: "#eef1f6".into(),
            accent: "#2d7ff9".into(),
        }
    }
}

pub fn is_valid_hex_color(value: &str) -> bool {
    value.len() == 7
        && value.starts_with('#')
        && value.bytes().skip(1).all(|b| b.is_ascii_hexdigit())
}

fn hex_luminance(value: &str) -> Option<f64> {
    if !is_valid_hex_color(value) {
        return None;
    }
    let r = u8::from_str_radix(&value[1..3], 16).ok()? as f64 / 255.0;
    let g = u8::from_str_radix(&value[3..5], 16).ok()? as f64 / 255.0;
    let b = u8::from_str_radix(&value[5..7], 16).ok()? as f64 / 255.0;
    let linear = |c: f64| {
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    Some(0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b))
}

/// WCAG 2.2 contrast ratio between two `#RRGGBB` colors.
pub fn contrast_ratio(a: &str, b: &str) -> Option<f64> {
    let la = hex_luminance(a)?;
    let lb = hex_luminance(b)?;
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    Some((hi + 0.05) / (lo + 0.05))
}

impl CustomPalette {
    pub fn validate(&self) -> Result<()> {
        for (name, hex) in [
            ("bg", &self.bg),
            ("surface", &self.surface),
            ("text", &self.text),
            ("accent", &self.accent),
        ] {
            if !is_valid_hex_color(hex) {
                return Err(Error::Invalid(format!(
                    "custom_palette.{name} must be a #RRGGBB hex color"
                )));
            }
        }
        Ok(())
    }
}

pub fn normalize_surface(surface: &str) -> &str {
    match surface {
        "black" => "obsidian",
        "medium-gray" => "slate",
        other => other,
    }
}

pub fn normalize_accent(accent: &str) -> &str {
    match accent {
        "blue" => "cobalt",
        other => other,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Preferences {
    pub schema: u32,
    pub enabled: bool,
    pub last_attempt: Option<u64>,
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_surface")]
    pub surface: String,
    #[serde(default = "default_palette")]
    pub palette: String,
    #[serde(default = "default_accent")]
    pub accent: String,
    #[serde(default = "default_font_size")]
    pub font_size: u16,
    #[serde(default = "default_true")]
    pub snap_to_guides: bool,
    #[serde(default = "default_guide_color")]
    pub guide_color: String,
    #[serde(default = "default_true")]
    pub timeline_follow_cti: bool,
    #[serde(default = "default_true")]
    pub start_maximized: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub projects_dir: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temp_dir: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_dir: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exports_dir: Option<String>,
    #[serde(default = "default_true")]
    pub gpu_decode: bool,
    #[serde(default = "default_true")]
    pub prefer_high_performance_gpu: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_palette: Option<CustomPalette>,
}

fn default_theme() -> String {
    "dark".into()
}

fn default_surface() -> String {
    "dark".into()
}

fn default_palette() -> String {
    "graphite".into()
}

fn default_accent() -> String {
    "crimson".into()
}

fn default_font_size() -> u16 {
    14
}

fn default_guide_color() -> String {
    "#38bdf8".into()
}

fn default_true() -> bool {
    true
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            schema: 1,
            enabled: true,
            last_attempt: None,
            theme: default_theme(),
            surface: default_surface(),
            palette: default_palette(),
            accent: default_accent(),
            font_size: default_font_size(),
            snap_to_guides: true,
            guide_color: default_guide_color(),
            timeline_follow_cti: true,
            start_maximized: true,
            projects_dir: None,
            temp_dir: None,
            cache_dir: None,
            exports_dir: None,
            gpu_decode: true,
            prefer_high_performance_gpu: true,
            custom_palette: None,
        }
    }
}

impl Preferences {
    pub fn validate(&self) -> Result<()> {
        if self.schema != 1 {
            return Err(Error::Invalid("unsupported preferences schema".into()));
        }
        if !matches!(self.theme.as_str(), "dark" | "light") {
            return Err(Error::Invalid(
                "theme must be either 'dark' or 'light'".into(),
            ));
        }
        if !matches!(
            normalize_surface(&self.surface),
            "obsidian" | "midnight" | "dark" | "slate" | "silver" | "light"
        ) {
            return Err(Error::Invalid(
                "surface must be one of 'obsidian', 'midnight', 'dark', 'slate', 'silver', or 'light'".into(),
            ));
        }
        if !matches!(
            self.palette.as_str(),
            "graphite"
                | "nord"
                | "tokyo-night"
                | "catppuccin"
                | "dracula"
                | "rose-pine"
                | "warm"
                | "high-contrast"
                | "custom"
        ) {
            return Err(Error::Invalid(
                "palette must be one of 'graphite', 'nord', 'tokyo-night', 'catppuccin', 'dracula', 'rose-pine', 'warm', 'high-contrast', or 'custom'".into(),
            ));
        }
        if !matches!(
            normalize_accent(&self.accent),
            "crimson"
                | "cobalt"
                | "emerald"
                | "amber"
                | "violet"
                | "cyan"
                | "coral"
                | "gold"
                | "custom"
        ) {
            return Err(Error::Invalid(
                "accent must be one of 'crimson', 'cobalt', 'emerald', 'amber', 'violet', 'cyan', 'coral', 'gold', or 'custom'".into(),
            ));
        }
        if let Some(custom) = &self.custom_palette {
            custom.validate()?;
        } else if self.palette == "custom" || self.accent == "custom" {
            return Err(Error::Invalid(
                "custom_palette hex values are required when palette or accent is 'custom'".into(),
            ));
        }
        if !is_valid_hex_color(&self.guide_color) {
            return Err(Error::Invalid(
                "guide_color must be a #RRGGBB hex color".into(),
            ));
        }
        if !(12..=18).contains(&self.font_size) {
            return Err(Error::Invalid(
                "font_size must be between 12 and 18 pixels".into(),
            ));
        }
        for (name, dir) in [
            ("projects_dir", &self.projects_dir),
            ("temp_dir", &self.temp_dir),
            ("cache_dir", &self.cache_dir),
            ("exports_dir", &self.exports_dir),
        ] {
            if let Some(value) = dir
                && (value.trim().is_empty() || value.contains('\0') || value.len() > 1024)
            {
                return Err(Error::Invalid(format!(
                    "{name} must be a valid non-empty directory path"
                )));
            }
        }
        Ok(())
    }

    pub fn due(&self, now: u64, manual: bool) -> bool {
        manual
            || (self.enabled
                && self
                    .last_attempt
                    .is_none_or(|last| now.saturating_sub(last) >= 86_400))
    }
}

pub fn newer_stable(current: &str, offered: &str) -> Result<bool> {
    let parse = |value: &str| {
        semver::Version::parse(value.strip_prefix('v').unwrap_or(value))
            .map_err(|_| Error::Invalid("invalid application release version".into()))
    };
    let current = parse(current)?;
    let offered = parse(offered)?;
    Ok(offered.pre.is_empty() && offered.cmp_precedence(&current).is_gt())
}

pub fn authorize_install(consent: bool, busy: bool, unsaved: bool, supported: bool) -> Result<()> {
    if !consent {
        return Err(Error::Invalid(
            "explicit update installation approval required".into(),
        ));
    }
    if busy {
        return Err(Error::Invalid(
            "wait for active jobs and resource operations to finish".into(),
        ));
    }
    if unsaved {
        return Err(Error::Invalid(
            "save current review edits before installing an update".into(),
        ));
    }
    if !supported {
        return Err(Error::Invalid(
            "this package requires manual installation of the verified download".into(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_preferences_and_maintenance_helpers() {
        let mut prefs = Preferences::default();
        assert!(prefs.validate().is_ok());
        assert_eq!(prefs.font_size, 14);
        assert!(prefs.snap_to_guides && prefs.timeline_follow_cti && prefs.start_maximized);
        assert!(prefs.due(100_000, false));
        prefs.last_attempt = Some(100_000);
        assert!(!prefs.due(100_010, false));
        assert!(prefs.due(100_010, true));
        assert!(prefs.due(200_000, false));

        // Backward-compatible deserialization of legacy schema-1 JSON
        let legacy: Preferences =
            serde_json::from_str(r#"{"schema":1,"enabled":true,"last_attempt":null}"#).unwrap();
        assert_eq!(legacy, Preferences::default());

        let mut bad = prefs.clone();
        bad.schema = 2;
        assert!(bad.validate().is_err());

        for field in ["theme", "surface", "palette", "accent"] {
            let mut bad = prefs.clone();
            match field {
                "theme" => bad.theme = "sepia".into(),
                "surface" => bad.surface = "glass".into(),
                "palette" => bad.palette = "neon".into(),
                _ => bad.accent = "pink".into(),
            }
            assert!(bad.validate().is_err(), "expected error for {field}");
        }

        for size in [0, 11, 19, 30] {
            let mut bad = prefs.clone();
            bad.font_size = size;
            assert!(
                bad.validate().is_err(),
                "expected error for font_size={size}"
            );
        }
        for (surface, palette, accent) in [
            ("black", "nord", "blue"),
            ("medium-gray", "tokyo-night", "violet"),
            ("light", "warm", "amber"),
            ("dark", "high-contrast", "emerald"),
        ] {
            let mut ok = prefs.clone();
            ok.surface = surface.into();
            ok.palette = palette.into();
            ok.accent = accent.into();
            ok.font_size = 16;
            assert!(ok.validate().is_ok());
        }

        for invalid in ["   ", "bad\0dir"] {
            let mut bad = prefs.clone();
            bad.projects_dir = Some(invalid.into());
            assert!(bad.validate().is_err());
        }
        let mut bad = prefs.clone();
        bad.temp_dir = Some("a".repeat(1025));
        assert!(bad.validate().is_err());
        let mut ok_dirs = prefs.clone();
        ok_dirs.cache_dir = Some("C:/cache".into());
        ok_dirs.exports_dir = Some("C:/exports".into());
        assert!(ok_dirs.validate().is_ok());

        assert!(newer_stable("0.9.2", "0.9.3").unwrap());
        assert!(!newer_stable("0.9.3", "0.9.3").unwrap());
        assert!(!newer_stable("0.9.2", "0.9.3-rc.1").unwrap());
        assert!(newer_stable("bad", "0.9.3").is_err());

        assert!(authorize_install(true, false, false, true).is_ok());
        assert!(authorize_install(false, false, false, true).is_err());
        assert!(authorize_install(true, true, false, true).is_err());
        assert!(authorize_install(true, false, true, true).is_err());
        assert!(authorize_install(true, false, false, false).is_err());
    }
}
