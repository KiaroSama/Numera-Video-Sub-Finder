use std::{fs, os::unix::fs::PermissionsExt, process::Command};

const SHA: &str = "1111111111111111111111111111111111111111";
const MAIN: &str = include_str!("../../.github/workflows/verify.yml");
const FRESHNESS: &str = include_str!("../../.github/workflows/verification-status.yml");

fn script(workflow: &str, step: &str) -> String {
    workflow
        .split_once(step)
        .expect("named workflow step")
        .1
        .split_once("        run: |\n")
        .expect("workflow shell")
        .1
        .lines()
        .take_while(|line| line.starts_with("          ") || line.is_empty())
        .map(|line| line.strip_prefix("          ").unwrap_or(line))
        .collect::<Vec<_>>()
        .join("\n")
}

// Execute the production shell against an external recording CLI, without GitHub writes.
fn execute(script: &str, initial: &[String], mode: &str, sha: &str) -> (bool, Vec<Vec<String>>) {
    let root = tempfile::tempdir().expect("status fixture");
    let bin = root.path().join("bin");
    fs::create_dir(&bin).expect("CLI directory");
    let gh = bin.join("gh");
    fs::write(
        &gh,
        r#"#!/usr/bin/env bash
set -euo pipefail
log() { printf '[%s] [%s] [STATUS-TEST] %s\n' "$(date -u '+%Y-%m-%d %H:%M:%S UTC')" "$1" "$2" >&2; }
log DEBUG 'Recording a status metadata operation'
if [[ "$*" == *'--method POST'* ]]; then
  endpoint=''; state=''; context=''; target=''
  for arg in "$@"; do
    case "$arg" in
      repos/*/statuses/*) endpoint="$arg" ;;
      state=*) state="${arg#state=}" ;;
      context=*) context="${arg#context=}" ;;
      target_url=*) target="${arg#target_url=}" ;;
    esac
  done
  [[ -n "$endpoint" && -n "$context" && -n "$state" && -n "$target" ]]
  printf '%s\t%s\t%s\t%s\n' "$context" "$state" "$endpoint" "$target" >> "$CALLS"
  printf '%s\n' "$context" >> "$EXISTING"
  log INFO 'Recorded a status write'
elif [[ "$*" == 'api --paginate repos/example/numera/commits/'*'/statuses?per_page=100 --jq .[].context' ]]; then
  [[ "$MODE" != 'read-failure' ]] || { log ERROR 'Simulated metadata failure'; exit 42; }
  reads=0
  [[ ! -f "$READS" ]] || reads="$(cat "$READS")"
  reads=$((reads + 1)); printf '%s' "$reads" > "$READS"
  cat "$EXISTING"
  if [[ "$MODE" == 'concurrent-context' && "$reads" -ge 2 ]]; then
    printf '%s\n' 'Final verification / native / native (windows-x64, windows-2025, x86_64-pc-windows-msvc, windows, x64, x64-windows)'
    log WARNING 'Simulated another completed context before the next write'
  fi
else
  log ERROR 'Unexpected GitHub protocol'; exit 43
fi
"#,
    )
    .expect("recording CLI");
    fs::set_permissions(&gh, fs::Permissions::from_mode(0o755)).expect("CLI permission");
    let path = std::env::join_paths(std::iter::once(bin).chain(std::env::split_paths(
        &std::env::var_os("PATH").expect("runner PATH"),
    )))
    .expect("fixture PATH");
    let existing = root.path().join("existing");
    let calls = root.path().join("calls");
    fs::write(&existing, initial.join("\n") + "\n").expect("existing contexts");
    fs::write(&calls, "").expect("empty writes");
    let result = Command::new("bash")
        .args(["-c", script])
        .current_dir(root.path())
        .env("PATH", path)
        .env("EXISTING", existing)
        .env("CALLS", &calls)
        .env("READS", root.path().join("reads"))
        .envs([
            ("MODE", mode),
            ("SOURCE_SHA", sha),
            ("REPO", "example/numera"),
            ("RUN_ID", "42"),
        ])
        .output()
        .expect("run actual workflow shell");
    let records = fs::read_to_string(calls)
        .expect("recorded operations")
        .lines()
        .map(|line| line.split('\t').map(String::from).collect())
        .collect();
    (result.status.success(), records)
}

#[test]
fn push_statuses_cover_exactly_the_manual_contexts_without_replacing_existing_results() {
    let main = script(
        MAIN,
        "Publish pending commit statuses for all 14 main checks\n",
    );
    let pending = script(FRESHNESS, "Announce missing exact-source verification\n");
    let (ok, expected) = execute(&main, &[], "normal", SHA);
    assert!(ok);
    let contexts: Vec<String> = expected.iter().map(|record| record[0].clone()).collect();
    assert_eq!(contexts.len(), 14);
    assert_eq!(
        contexts
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        14
    );
    let (ok, actual) = execute(&pending, &[], "normal", SHA);
    assert!(ok);
    assert_eq!(
        actual.iter().map(|r| &r[0]).collect::<Vec<_>>(),
        contexts.iter().collect::<Vec<_>>()
    );
    for record in &actual {
        assert_eq!(record[1], "pending");
        assert_eq!(record[2], format!("repos/example/numera/statuses/{SHA}"));
        assert_eq!(
            record[3],
            "https://github.com/example/numera/actions/workflows/verify.yml"
        );
    }
    // The API projects context names, so pending, success and failure are equally preserved.
    let initial = contexts[..3].to_vec();
    let (ok, missing) = execute(&pending, &initial, "normal", SHA);
    assert!(ok);
    assert_eq!(
        missing.iter().map(|r| &r[0]).collect::<Vec<_>>(),
        contexts[3..].iter().collect::<Vec<_>>()
    );
    let (ok, none) = execute(&pending, &contexts, "normal", SHA);
    assert!(ok && none.is_empty());
    let (ok, concurrent) = execute(&pending, &[], "concurrent-context", SHA);
    assert!(ok);
    assert_eq!(concurrent.len(), 13);
    assert!(concurrent.iter().all(|r| r[0] != contexts[1]));
}

#[test]
fn metadata_failure_or_invalid_source_cannot_publish_passing_or_partial_fake_results() {
    let pending = script(FRESHNESS, "Announce missing exact-source verification\n");
    for (mode, sha) in [("read-failure", SHA), ("normal", "not-a-commit")] {
        let (ok, writes) = execute(&pending, &[], mode, sha);
        assert!(!ok && writes.is_empty());
    }
    // Both initial writers and the aggregate share a lock, including partial announce failure.
    for (workflow, count) in [(MAIN, 2), (FRESHNESS, 1)] {
        assert_eq!(workflow.matches("group: verification-contexts-${{ github.sha }}\n      cancel-in-progress: false\n      queue: max").count(), count);
    }
    assert!(MAIN.contains("needs: [announce, native, portable, dependencies, source-analysis]"));
}
