//! Stage-two CI helper for the Next.js + TypeScript frontend (`frontend/`).
//! Scrubs native LLVM coverage overrides from child `pnpm` builds and runs
//! `install --frozen-lockfile`, `oxlint`, `oxfmt --check`, `tsc --noEmit`,
//! `vitest run`, and `next build` (`output: 'export'`).

use crate::ci_guard::{self, Guard};
use std::error::Error;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const STATIC_SCRUB_KEYS: &[&str] = &[
    "RUSTFLAGS",
    "CARGO_ENCODED_RUSTFLAGS",
    "RUSTC_WRAPPER",
    "RUSTC_WORKSPACE_WRAPPER",
    "LLVM_PROFILE_FILE",
    "CARGO_LLVM_COV",
    "CARGO_LLVM_COV_SHOW_ENV",
];

/// Computes the exact environment variable keys to remove from child frontend
/// commands so native LLVM instrumentation never leaks into Node/pnpm builds.
pub(crate) fn frontend_env_plan<'a>(existing_keys: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut remove: Vec<String> = STATIC_SCRUB_KEYS.iter().map(|s| (*s).to_string()).collect();
    for key in existing_keys {
        if key.starts_with("__CARGO_LLVM_COV_") && !remove.iter().any(|k| k == key) {
            remove.push(key.to_string());
        }
    }
    remove
}

fn pnpm_program() -> &'static str {
    if cfg!(windows) { "pnpm.cmd" } else { "pnpm" }
}

fn run_step(name: &'static str, root: &std::path::Path, args: &[&str], e2e: bool) -> Result<()> {
    let mut command = std::process::Command::new(pnpm_program());
    command.args(args).current_dir(root.join("frontend"));
    let env_keys: Vec<String> = std::env::vars_os()
        .filter_map(|(k, _)| k.into_string().ok())
        .collect();
    for key in frontend_env_plan(env_keys.iter().map(String::as_str)) {
        command.env_remove(key);
    }
    if e2e {
        command.env("NEXT_PUBLIC_NVSF_E2E", "1");
    }
    ci_guard::run(
        Guard {
            name,
            wall_s: 600,
            idle_s: 180,
            capture: None,
            progress: None,
            stall: false,
        },
        command,
    )?
    .require_success(name)
}

pub(crate) fn run(e2e: bool) -> Result<()> {
    let root = ci_guard::root();
    run_step(
        "frontend-install",
        &root,
        &["install", "--frozen-lockfile"],
        e2e,
    )?;
    if !e2e {
        run_step("frontend-format", &root, &["run", "format:check"], false)?;
        run_step("frontend-lint", &root, &["run", "lint"], false)?;
        run_step("frontend-typecheck", &root, &["run", "typecheck"], false)?;
        run_step("frontend-test", &root, &["run", "test"], false)?;
    }
    run_step(
        if e2e {
            "frontend-e2e"
        } else {
            "frontend-production"
        },
        &root,
        &["run", "build"],
        e2e,
    )
}

pub(crate) fn contracts() -> Result<()> {
    let sample = [
        "RUSTFLAGS",
        "CARGO_ENCODED_RUSTFLAGS",
        "__CARGO_LLVM_COV_TEST",
        "PATH",
    ];
    let removed = frontend_env_plan(sample.into_iter());
    if !removed.iter().any(|k| k == "RUSTFLAGS")
        || !removed.iter().any(|k| k == "__CARGO_LLVM_COV_TEST")
        || removed.iter().any(|k| k == "PATH")
    {
        return Err("Frontend environment scrub plan failed validation".into());
    }
    Ok(())
}
