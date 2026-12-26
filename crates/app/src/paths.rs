use crate::{Result, fail};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Paths {
    pub root: PathBuf,
    pub models: PathBuf,
    pub projects: PathBuf,
    pub logs: PathBuf,
    pub runtimes: PathBuf,
    pub cache: PathBuf,
    pub temp: PathBuf,
    pub exports: Option<PathBuf>,
}

/// Strips Windows verbatim prefixes (`\\?\`, `\\?\UNC\`) for clean UI/CLI display.
pub fn display_path(path: &Path) -> String {
    let raw = path.to_string_lossy();
    if let Some(unc) = raw.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{unc}")
    } else if let Some(plain) = raw.strip_prefix(r"\\?\") {
        plain.to_owned()
    } else {
        raw.into_owned()
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct CacheStats {
    pub cache_dir: String,
    pub temp_dir: String,
    pub files: u64,
    pub bytes: u64,
}

impl Paths {
    pub fn new(data_root: Option<&Path>) -> Result<Self> {
        let exe = std::env::current_exe()?;
        let dir = exe
            .parent()
            .ok_or_else(|| fail("Executable has no resource directory"))?;
        let root = if let Some(root) = data_root {
            root.to_path_buf()
        } else if let Some(root) = std::env::var_os("NVSF_DATA_ROOT") {
            PathBuf::from(root)
        } else if dir.join("portable.flag").is_file() {
            dir.join("data")
        } else {
            dirs::data_local_dir()
                .ok_or_else(|| fail("No writable application data location; choose --data-root"))?
                .join("Numera Video Sub Finder")
        };
        std::fs::create_dir_all(&root)?;
        let root = root.canonicalize()?;
        let runtimes = std::env::var_os("NVSF_RUNTIME_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                let sibling = dir.join("runtimes");
                if sibling.is_dir() {
                    return sibling;
                }
                #[cfg(target_os = "linux")]
                if let Some(prefix) = dir.parent() {
                    let installed = prefix.join("lib/Numera Video Sub Finder/runtimes");
                    if installed.is_dir() {
                        return installed;
                    }
                }
                sibling
            });
        let mut paths = Self {
            models: root.join("models"),
            projects: root.join("projects"),
            logs: root.join("logs"),
            cache: root.join("cache"),
            temp: root.join("temp"),
            exports: None,
            root,
            runtimes,
        };
        for d in [
            &paths.models,
            &paths.projects,
            &paths.logs,
            &paths.cache,
            &paths.temp,
        ] {
            std::fs::create_dir_all(d)?;
        }
        if let Ok(prefs) = crate::updates::preferences(&paths) {
            paths.apply_preferences(&prefs);
        }
        crate::models::seed_bundled(&paths)?;
        if std::env::var_os("NVSF_RUNTIME_ROOT").is_none()
            && let Ok(Some(managed)) = crate::runtimes::managed(&paths)
        {
            paths.runtimes = managed;
        }
        Ok(paths)
    }

    pub fn apply_preferences(&mut self, prefs: &nvsf_core::maintenance::Preferences) {
        let resolve = |raw: &Option<String>| -> Option<PathBuf> {
            let trimmed = raw.as_deref()?.trim();
            if trimmed.is_empty() || trimmed.contains('\0') {
                return None;
            }
            let p = PathBuf::from(trimmed);
            if p.is_symlink() {
                return None;
            }
            std::fs::create_dir_all(&p).ok()?;
            p.canonicalize().ok()
        };
        if let Some(p) = resolve(&prefs.projects_dir) {
            self.projects = p;
        }
        if let Some(p) = resolve(&prefs.cache_dir) {
            self.cache = p;
        }
        if let Some(p) = resolve(&prefs.temp_dir) {
            self.temp = p;
        }
        self.exports = resolve(&prefs.exports_dir);
    }

    pub fn save_preferences(&mut self, prefs: &nvsf_core::maintenance::Preferences) -> Result<()> {
        prefs.validate()?;
        for (label, raw) in [
            ("Projects", &prefs.projects_dir),
            ("Temp", &prefs.temp_dir),
            ("Cache", &prefs.cache_dir),
            ("Exports", &prefs.exports_dir),
        ] {
            if let Some(value) = raw.as_deref() {
                let p = PathBuf::from(value.trim());
                if p.is_symlink() {
                    return Err(fail(format!("{label} directory must not be a symlink")));
                }
                std::fs::create_dir_all(&p)
                    .map_err(|e| fail(format!("{label} directory is not writable: {e}")))?;
            }
        }
        crate::updates::save_preferences(self, prefs)?;
        self.apply_preferences(prefs);
        Ok(())
    }

    pub fn cache_stats(&self) -> CacheStats {
        let mut files = 0u64;
        let mut bytes = 0u64;
        for dir in [&self.cache, &self.temp] {
            if let Ok(entries) = std::fs::read_dir(dir) {
                for entry in entries.flatten() {
                    if let Ok(meta) = entry.metadata()
                        && meta.is_file()
                    {
                        files = files.saturating_add(1);
                        bytes = bytes.saturating_add(meta.len());
                    }
                }
            }
        }
        CacheStats {
            cache_dir: display_path(&self.cache),
            temp_dir: display_path(&self.temp),
            files,
            bytes,
        }
    }

    /// Removes disposable files inside `cache` and `temp` only (never `models`, `projects`, or logs).
    pub fn clear_cache(&self) -> Result<CacheStats> {
        let mut removed_files = 0u64;
        let mut removed_bytes = 0u64;
        for dir in [&self.cache, &self.temp] {
            let Ok(canon_dir) = dir.canonicalize() else {
                continue;
            };
            let Ok(entries) = std::fs::read_dir(&canon_dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                let Ok(meta) = std::fs::symlink_metadata(&path) else {
                    continue;
                };
                if meta.file_type().is_symlink() {
                    continue;
                }
                if meta.is_file() {
                    let len = meta.len();
                    if std::fs::remove_file(&path).is_ok() {
                        removed_files = removed_files.saturating_add(1);
                        removed_bytes = removed_bytes.saturating_add(len);
                    }
                }
            }
        }
        Ok(CacheStats {
            cache_dir: display_path(&self.cache),
            temp_dir: display_path(&self.temp),
            files: removed_files,
            bytes: removed_bytes,
        })
    }

    pub fn use_bundled_runtimes(&mut self, bundled: &Path) -> Result<()> {
        if std::env::var_os("NVSF_RUNTIME_ROOT").is_none() {
            if bundled.is_dir() {
                let mut resources = self.clone();
                resources.runtimes = bundled.to_path_buf();
                crate::models::seed_bundled(&resources)?;
            }
            match crate::runtimes::managed(self) {
                Ok(Some(managed)) => self.runtimes = managed,
                _ if bundled.is_dir() => self.runtimes = bundled.to_path_buf(),
                _ => {}
            }
        }
        Ok(())
    }

    pub fn library(&self, name: &str) -> Result<libloading::Library> {
        let path = self.runtime(name)?;
        #[cfg(windows)]
        // SAFETY: explicit contained path; dependency search excludes caller CWD and PATH.
        let library = unsafe {
            use libloading::os::windows::{
                LOAD_LIBRARY_SEARCH_DEFAULT_DIRS, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, Library,
            };
            Library::load_with_flags(
                &path,
                LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_DEFAULT_DIRS,
            )
        }
        .map(Into::into);
        #[cfg(not(windows))]
        // SAFETY: explicit contained path; the signed package owns its native loader closure.
        let library = unsafe { libloading::Library::new(&path) };
        library.map_err(|e| fail(format!("Native runtime {name} could not load: {e}")))
    }

    pub fn runtime(&self, name: &str) -> Result<PathBuf> {
        if name.is_empty() || name.contains(['/', '\\', ':', '\0']) || name.contains("..") {
            return Err(fail("Invalid runtime resource name"));
        }
        let file = self.runtimes.join(name);
        if !file.is_file() {
            return Err(fail(format!(
                "Missing packaged runtime {name}; reinstall the matching native package"
            )));
        }
        let file = file.canonicalize()?;
        if !file.starts_with(self.runtimes.canonicalize()?) {
            return Err(fail("Runtime resource escapes package"));
        }
        Ok(file)
    }
}
