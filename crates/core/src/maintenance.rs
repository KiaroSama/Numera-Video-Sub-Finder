use crate::{Error, Result};
use serde::{Deserialize, Serialize};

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
            timeline_follow_cti: true,
            start_maximized: true,
            projects_dir: None,
            temp_dir: None,
            cache_dir: None,
            exports_dir: None,
            gpu_decode: true,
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
            self.surface.as_str(),
            "black" | "dark" | "medium-gray" | "light"
        ) {
            return Err(Error::Invalid(
                "surface must be one of 'black', 'dark', 'medium-gray', or 'light'".into(),
            ));
        }
        if !matches!(
            self.palette.as_str(),
            "graphite" | "nord" | "tokyo-night" | "warm" | "high-contrast"
        ) {
            return Err(Error::Invalid(
                "palette must be one of 'graphite', 'nord', 'tokyo-night', 'warm', or 'high-contrast'".into(),
            ));
        }
        if !matches!(
            self.accent.as_str(),
            "crimson" | "blue" | "emerald" | "amber" | "violet"
        ) {
            return Err(Error::Invalid(
                "accent must be one of 'crimson', 'blue', 'emerald', 'amber', or 'violet'".into(),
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
                "surface" => bad.surface = "midnight".into(),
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
