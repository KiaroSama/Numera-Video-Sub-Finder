use super::Native;
use crate::ci_guard::Result;
use serde_json::{Value, json};

pub(super) fn validate_manifest(manifest: &Value, lock: &Value) -> Result<()> {
    if lock["ffmpeg_preview_decode"] != json!({"linux":["cuda","vaapi"],"windows":["d3d11va"]})
        || lock["linux_video_dependencies"]
            != json!({"ffnvcodec":"13.1.15.0","libva":"2.24.1",
                "libdrm_minimum":"2.4.75","libdrm_soname":"libdrm.so.2"})
    {
        return Err(
            "Native preview decode requirements or Linux video pins changed without review.".into(),
        );
    }
    let dependencies = manifest["dependencies"]
        .as_array()
        .ok_or("Native manifest dependencies are absent.")?;
    let mut ffmpeg = dependencies
        .iter()
        .filter(|value| value["name"] == "ffmpeg");
    let dependency = ffmpeg.next().ok_or("FFmpeg dependency is absent.")?;
    if ffmpeg.next().is_some() || dependency["default-features"] != false {
        return Err("FFmpeg requires one explicit dependency with defaults disabled.".into());
    }
    let features = dependency["features"]
        .as_array()
        .ok_or("FFmpeg feature selection is absent.")?;
    for name in ["nvcodec", "vaapi"] {
        let selected = features
            .iter()
            .filter(|value| value.as_str() == Some(name) || value["name"] == name)
            .collect::<Vec<_>>();
        if selected.len() != 1 || *selected[0] != json!({"name":name,"platform":"linux"}) {
            return Err(
                format!("FFmpeg {name} must be selected exactly once on Linux only.").into(),
            );
        }
    }
    Ok(())
}

#[cfg(windows)]
pub(super) fn stage(_: &mut Native, _: &Value) -> Result<Option<Value>> {
    Ok(None)
}

#[cfg(not(windows))]
pub(super) fn stage(native: &mut Native, lock: &Value) -> Result<Option<Value>> {
    use crate::{
        ci_guard::unlinked,
        ci_native_helpers::{json as read_json, path_text, sha},
    };
    use std::{fs, path::Path};

    let status_path = native.work.join("installed/vcpkg/status");
    bounded_regular(&status_path, 1024 * 1024)?;
    let status = fs::read_to_string(status_path)?;
    let mut ports = serde_json::Map::new();
    for name in ["ffnvcodec", "libva"] {
        let expected = lock["linux_video_dependencies"][name]
            .as_str()
            .ok_or("Linux video dependency version is absent.")?;
        let recipe = native.vcpkg.join("ports").join(name);
        if read_json(&recipe.join("vcpkg.json"))?["version"] != expected
            || !installed_port(&status, name, &native.target.triplet, expected)
        {
            return Err(format!(
                "Pinned Linux video dependency {name} differs from its installed registry version."
            )
            .into());
        }
        let notice = native.notices.join(name).join("copyright");
        bounded_regular(&notice, 1024 * 1024)?;
        ports.insert(
            name.to_owned(),
            json!({"version":expected,
            "recipe_sha256":sha(&recipe.join("portfile.cmake"))?,
            "manifest_sha256":sha(&recipe.join("vcpkg.json"))?,
            "copyright_sha256":sha(&notice)?}),
        );
    }
    let (multiarch, deb_arch) = match native.target.arch.as_str() {
        "x64" => ("x86_64-linux-gnu", "amd64"),
        "arm64" => ("aarch64-linux-gnu", "arm64"),
        _ => return Err("Unsupported Linux video dependency architecture.".into()),
    };
    native.run.run(
        "libdrm-minimum-version",
        "pkg-config",
        ["--atleast-version=2.4.75", "libdrm"],
        (30, 10),
    )?;
    let version = native.run.capture(
        "libdrm-upstream-version",
        "pkg-config",
        ["--modversion", "libdrm"],
        (30, 10),
    )?;
    if !numeric_version(&version) {
        return Err("Invalid system libdrm pkg-config version.".into());
    }
    let libdir = native.run.capture(
        "libdrm-library-directory",
        "pkg-config",
        ["--variable=libdir", "libdrm"],
        (30, 10),
    )?;
    let expected_dir = fs::canonicalize(Path::new("/usr/lib").join(multiarch))?;
    if !Path::new(&libdir).is_absolute() || fs::canonicalize(&libdir)? != expected_dir {
        return Err("libdrm must resolve to the target Ubuntu system-library directory.".into());
    }
    let source = fs::canonicalize(expected_dir.join("libdrm.so.2"))?;
    if source.parent() != Some(expected_dir.as_path())
        || !source
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(drm_filename)
    {
        return Err("System libdrm SONAME resolved outside the approved library family.".into());
    }
    let bytes = bounded_regular(&source, 16 * 1024 * 1024)?;
    super::platform::media_machine(&source, &native.target.arch)?;
    if native.run.capture(
        "libdrm-soname",
        "patchelf",
        ["--print-soname", path_text(&source)?],
        (30, 10),
    )? != "libdrm.so.2"
    {
        return Err("Unexpected system libdrm SONAME.".into());
    }
    let package = format!("libdrm2:{deb_arch}");
    let package_record = native.run.capture(
        "libdrm-package-identity",
        "dpkg-query",
        [
            "-W",
            "-f=${Package}\t${Version}\t${Architecture}\t${db:Status-Status}",
            &package,
        ],
        (30, 10),
    )?;
    let identity = package_record.split('\t').collect::<Vec<_>>();
    if identity.len() != 4
        || identity[0] != "libdrm2"
        || identity[2] != deb_arch
        || identity[3] != "installed"
        || identity[1].is_empty()
        || identity[1].len() > 128
    {
        return Err(
            "libdrm must belong to the installed target-architecture libdrm2 package.".into(),
        );
    }
    let owned = native.run.capture(
        "libdrm-package-members",
        "dpkg-query",
        ["-L", &package],
        (30, 10),
    )?;
    let copyright = fs::canonicalize("/usr/share/doc/libdrm2/copyright")?;
    if !copyright.starts_with("/usr/share/doc/")
        || !owned.lines().any(|entry| Path::new(entry) == source)
        || !owned
            .lines()
            .any(|entry| fs::canonicalize(entry).is_ok_and(|path| path == copyright))
    {
        return Err("System libdrm library or copyright is not in its package inventory.".into());
    }
    bounded_regular(&copyright, 1024 * 1024)?;
    let destination = native.runtimes.join("libdrm.so.2");
    match unlinked(&destination) {
        Ok(metadata) if metadata.is_file() && sha(&destination)? == sha(&source)? => (),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            fs::copy(&source, &destination)?;
        }
        _ => return Err("Conflicting owned libdrm SONAME file.".into()),
    }
    let notices = native.notices.join("libdrm");
    fs::create_dir_all(&notices)?;
    fs::copy(&copyright, notices.join("copyright"))?;
    let drm = json!({"source":"Ubuntu 24.04 libdrm2 system package",
        "upstream_version":version,"package_version":identity[1],"architecture":deb_arch,
        "runtime_file":"libdrm.so.2","bytes_before_relocation":bytes,
        "sha256_before_relocation":sha(&source)?,"copyright_sha256":sha(&copyright)?});
    fs::write(
        notices.join("provenance.json"),
        serde_json::to_vec_pretty(&drm)?,
    )?;
    ports.insert("libdrm".to_owned(), drm);
    native.run.log("INFO", "Staged pinned Linux video dependencies and package-owned libdrm; GPU drivers remain host-provided and device execution is not qualified.")?;
    Ok(Some(Value::Object(ports)))
}

#[cfg(any(not(windows), test))]
fn installed_port(status: &str, name: &str, triplet: &str, version: &str) -> bool {
    let normalized = status.replace("\r\n", "\n");
    let records = normalized
        .split("\n\n")
        .filter(|record| {
            record
                .lines()
                .any(|line| line == format!("Package: {name}"))
                && record
                    .lines()
                    .any(|line| line == format!("Architecture: {triplet}"))
                && !record.lines().any(|line| line.starts_with("Feature:"))
        })
        .collect::<Vec<_>>();
    records.len() == 1
        && records[0]
            .lines()
            .any(|line| line == format!("Version: {version}"))
        && records[0]
            .lines()
            .any(|line| line == "Status: install ok installed")
}

#[cfg(any(not(windows), test))]
fn numeric_version(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .split('.')
            .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
}

#[cfg(any(not(windows), test))]
fn drm_filename(name: &str) -> bool {
    name == "libdrm.so.2"
        || name
            .strip_prefix("libdrm.so.2.")
            .is_some_and(numeric_version)
}

#[cfg(not(windows))]
fn bounded_regular(path: &std::path::Path, maximum: u64) -> Result<u64> {
    let metadata = crate::ci_guard::unlinked(path)?;
    if !metadata.is_file() || !(1..=maximum).contains(&metadata.len()) {
        return Err(
            "Linux video dependency metadata or library exceeds its regular-file bound.".into(),
        );
    }
    Ok(metadata.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linux_preview_features_cannot_be_removed_or_leak_into_windows_arm64() {
        let root = crate::ci_guard::root();
        let manifest = crate::ci_native_helpers::json(&root.join("vcpkg.json")).unwrap();
        let lock = crate::ci_native_helpers::json(&root.join("ci/native-lock.json")).unwrap();
        validate_manifest(&manifest, &lock).unwrap();
        for name in ["nvcodec", "vaapi"] {
            let mut absent = manifest.clone();
            absent["dependencies"][0]["features"]
                .as_array_mut()
                .unwrap()
                .retain(|feature| feature["name"] != name);
            assert!(validate_manifest(&absent, &lock).is_err());
            for replacement in [json!(name), json!({"name":name,"platform":"windows"})] {
                let mut changed = manifest.clone();
                *changed["dependencies"][0]["features"]
                    .as_array_mut()
                    .unwrap()
                    .iter_mut()
                    .find(|feature| feature["name"] == name)
                    .unwrap() = replacement;
                assert!(validate_manifest(&changed, &lock).is_err());
            }
        }
        let mut changed = lock.clone();
        changed["ffmpeg_preview_decode"]["linux"] = json!([]);
        assert!(validate_manifest(&manifest, &changed).is_err());
        changed = lock.clone();
        changed["linux_video_dependencies"]["libdrm_soname"] = json!("libother.so.2");
        assert!(validate_manifest(&manifest, &changed).is_err());
    }

    #[test]
    fn video_dependency_admission_rejects_wrong_architecture_duplicates_and_driver_files() {
        let record = "Package: libva\nVersion: 2.24.1\nArchitecture: arm64-linux\nStatus: install ok installed\n";
        assert!(installed_port(record, "libva", "arm64-linux", "2.24.1"));
        assert!(!installed_port(record, "libva", "x64-linux", "2.24.1"));
        assert!(!installed_port(record, "libva", "arm64-linux", "2.24.0"));
        assert!(!installed_port(
            &format!("{record}\n{record}"),
            "libva",
            "arm64-linux",
            "2.24.1"
        ));
        assert!(!installed_port(
            &format!("{record}Feature: vaapi\n"),
            "libva",
            "arm64-linux",
            "2.24.1"
        ));
        assert!(!installed_port(
            &record.replace("install ok installed", "install ok half-installed"),
            "libva",
            "arm64-linux",
            "2.24.1"
        ));
        for name in ["libdrm.so.2", "libdrm.so.2.4.0"] {
            assert!(drm_filename(name));
        }
        for name in [
            "libdrm.so.3",
            "libdrm.so.2.",
            "libdrm.so.2.4/0",
            "libdrm_intel.so.2",
            "libcuda.so.1",
        ] {
            assert!(!drm_filename(name));
        }
    }
}
