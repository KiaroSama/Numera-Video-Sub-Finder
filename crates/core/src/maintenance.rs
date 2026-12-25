use crate::{Error, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Preferences {
    pub schema: u32,
    pub enabled: bool,
    pub last_attempt: Option<u64>,
    #[serde(default = "default_accent")]
    pub accent: String,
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

fn default_accent() -> String {
    "crimson".into()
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
            accent: default_accent(),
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
        if !matches!(self.accent.as_str(), "crimson" | "blue") {
            return Err(Error::Invalid(
                "accent must be either 'crimson' or 'blue'".into(),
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
        assert!(prefs.due(100_000, false));
        prefs.last_attempt = Some(100_000);
        assert!(!prefs.due(100_010, false));
        assert!(prefs.due(100_010, true));
        assert!(prefs.due(200_000, false));

        let mut bad = prefs.clone();
        bad.schema = 2;
        assert!(bad.validate().is_err());

        let mut bad = prefs.clone();
        bad.accent = "green".into();
        assert!(bad.validate().is_err());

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

        assert!(newer_stable("0.9.1", "0.9.2").unwrap());
        assert!(!newer_stable("0.9.2", "0.9.2").unwrap());
        assert!(!newer_stable("0.9.1", "0.9.2-rc.1").unwrap());
        assert!(newer_stable("bad", "0.9.2").is_err());

        assert!(authorize_install(true, false, false, true).is_ok());
        assert!(authorize_install(false, false, false, true).is_err());
        assert!(authorize_install(true, true, false, true).is_err());
        assert!(authorize_install(true, false, true, true).is_err());
        assert!(authorize_install(true, false, false, false).is_err());
    }
}
