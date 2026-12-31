//! Hosted CI subcommands ported from stage-one PowerShell helpers into Rust.

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    error::Error,
    fs::File,
    io::Read,
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn invoke_guard(
    name: &str,
    wall_s: u32,
    idle_s: u32,
    exe: &str,
    args: &[&str],
    capture: Option<&Path>,
) -> Result<()> {
    invoke_guard_in_dir(name, wall_s, idle_s, exe, args, capture, None)
}

pub(crate) fn invoke_guard_in_dir(
    name: &str,
    wall_s: u32,
    idle_s: u32,
    exe: &str,
    args: &[&str],
    capture: Option<&Path>,
    workdir: Option<&Path>,
) -> Result<()> {
    invoke_guard_with_env(name, wall_s, idle_s, exe, args, capture, workdir, &[], &[])
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn invoke_guard_with_env(
    name: &str,
    wall_s: u32,
    idle_s: u32,
    exe: &str,
    args: &[&str],
    capture: Option<&Path>,
    workdir: Option<&Path>,
    remove_env: &[String],
    set_env: &[(&str, &str)],
) -> Result<()> {
    let mut command = Command::new(exe);
    command.args(args);
    for key in remove_env {
        command.env_remove(key);
    }
    for (key, value) in set_env {
        command.env(key, value);
    }
    if let Some(dir) = workdir {
        command.current_dir(dir);
    }
    crate::ci_guard::run(
        crate::ci_guard::Guard {
            name,
            wall_s,
            idle_s,
            capture,
            progress: None,
            stall: false,
        },
        command,
    )?
    .require_success(name)
}

pub(crate) fn parse_suite_output(name: &str, text: &str) -> Result<u64> {
    let mut matched = 0_usize;
    let mut total_passed = 0_u64;
    for line in text.lines() {
        let Some(rest) = line.trim().strip_prefix("test result: ok. ") else {
            continue;
        };
        let parts: Vec<&str> = rest.split(';').map(str::trim).collect();
        if parts.len() < 5 {
            continue;
        }
        let passed = parts[0]
            .strip_suffix(" passed")
            .ok_or_else(|| format!("Malformed passed count: {name}"))?
            .parse::<u64>()?;
        let failed = parts[1]
            .strip_suffix(" failed")
            .ok_or_else(|| format!("Malformed failed count: {name}"))?
            .parse::<u64>()?;
        let ignored = parts[2]
            .strip_suffix(" ignored")
            .ok_or_else(|| format!("Malformed ignored count: {name}"))?
            .parse::<u64>()?;
        let _measured = parts[3]
            .strip_suffix(" measured")
            .ok_or_else(|| format!("Malformed measured count: {name}"))?
            .parse::<u64>()?;
        let filtered = parts[4]
            .strip_suffix(" filtered out")
            .ok_or_else(|| format!("Malformed filtered count: {name}"))?
            .parse::<u64>()?;
        if failed != 0 || ignored != 0 || filtered != 0 {
            return Err(format!("Failed/ignored/filtered required tests: {name}").into());
        }
        total_passed = total_passed.saturating_add(passed);
        matched += 1;
    }
    if matched == 0 {
        return Err(format!("No actual libtest result: {name}").into());
    }
    if total_passed == 0 {
        return Err(format!("Zero-test suite: {name}").into());
    }
    Ok(total_passed)
}

pub fn ci_tests(target_id: &str) -> Result<()> {
    let reports = Path::new(".ci-work/packages/reports");
    let captures = Path::new(".ci-work/captures");
    std::fs::create_dir_all(reports)?;
    std::fs::create_dir_all(captures)?;

    let suites: &[(&str, &[&str])] = &[
        (
            "media-native",
            &[
                "test",
                "--locked",
                "-p",
                "nvsf-media-native",
                "--",
                "--test-threads=2",
            ],
        ),
        (
            "core-app-xtask",
            &[
                "test",
                "--locked",
                "--no-fail-fast",
                "-p",
                "nvsf-core",
                "-p",
                "nvsf-app",
                "-p",
                "xtask",
                "--",
                "--test-threads=2",
            ],
        ),
        (
            "desktop",
            &[
                "test",
                "--locked",
                "-p",
                "nvsf-desktop",
                "--features",
                "e2e",
                "--",
                "--test-threads=2",
            ],
        ),
        (
            "cli",
            &[
                "test",
                "--locked",
                "-p",
                "nvsf-cli",
                "-p",
                "nvsf-uninstaller",
                "--",
                "--test-threads=2",
            ],
        ),
    ];

    let mut rows: Vec<Value> = Vec::with_capacity(suites.len());
    let mut sum_tests = 0_u64;
    for &(name, args) in suites {
        let capture = captures.join(format!("tests-{name}.txt"));
        invoke_guard(
            &format!("test-{name}"),
            1200,
            180,
            "cargo",
            args,
            Some(&capture),
        )
        .map_err(|_| format!("Required suite failed: {name}"))?;
        let text = std::fs::read_to_string(&capture)?;
        let passed = parse_suite_output(name, &text)?;
        sum_tests = sum_tests.saturating_add(passed);
        rows.push(json!({
            "id": name,
            "tests": passed,
            "failed": 0,
            "skipped": 0,
            "passed": true
        }));
    }

    let source_sha = std::env::var("GITHUB_SHA")?;
    let record = json!({
        "schema": 1,
        "source_sha": source_sha,
        "target": target_id,
        "passed": true,
        "tests": sum_tests,
        "failed": 0,
        "skipped": 0,
        "suites": rows
    });
    std::fs::write(
        reports.join(format!("{target_id}-suites.json")),
        serde_json::to_vec_pretty(&record)?,
    )?;
    Ok(())
}

pub fn virtual_desktop(executable: &Path, arguments_json: &str) -> Result<()> {
    if !cfg!(target_os = "linux") || std::env::var("GITHUB_ACTIONS").as_deref() != Ok("true") {
        return Err("Virtual desktop verification requires a hosted Linux runner".into());
    }
    let mut wm = Command::new("openbox")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| "Window manager failed startup")?;
    if let Some(mut out) = wm.stdout.take() {
        std::thread::spawn(move || {
            let _ = std::io::copy(&mut out, &mut std::io::sink());
        });
    }
    if let Some(mut err) = wm.stderr.take() {
        std::thread::spawn(move || {
            let _ = std::io::copy(&mut err, &mut std::io::sink());
        });
    }

    let run_result: Result<()> = (|| {
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut ready = false;
        while Instant::now() < deadline {
            let status = Command::new("wmctrl")
                .arg("-m")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
            if status.is_ok_and(|s| s.success()) {
                ready = true;
                break;
            }
            if wm.try_wait()?.is_some() {
                return Err("Window manager exited before readiness".into());
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        if !ready {
            return Err("Window manager readiness deadline exceeded".into());
        }
        let argv: Vec<String> = serde_json::from_str(arguments_json)?;
        let status = Command::new(executable).args(&argv).status()?;
        if !status.success() {
            return Err("Native production GUI verification failed".into());
        }
        Ok(())
    })();

    if wm.try_wait()?.is_none() {
        let _ = wm.kill();
    }
    let cleanup_deadline = Instant::now() + Duration::from_secs(3);
    let mut exited = false;
    while Instant::now() < cleanup_deadline {
        if wm.try_wait()?.is_some() {
            exited = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    if !exited {
        return Err("Owned window manager cleanup failed".into());
    }
    run_result
}

pub(crate) fn sha256_hex(path: &Path) -> Result<(u64, String)> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0_u8; 65536];
    let mut total = 0_u64;
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        total += n as u64;
        hasher.update(&buf[..n]);
    }
    let digest = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    Ok((total, digest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cargo_libtest_summary_with_trailing_duration() {
        let sample = "running 3 tests\ntest result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s\n";
        assert_eq!(parse_suite_output("sample", sample).expect("ok"), 3);
        let bad = "test result: ok. 2 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.01s\n";
        assert!(parse_suite_output("sample", bad).is_err());
    }
}
