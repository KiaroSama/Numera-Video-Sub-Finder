use super::{artifact_contract, test_result};

#[test]
fn sanitizer_receipt_binds_discovered_cases_to_actual_binary_and_complete_execution() {
    let source = "a".repeat(40);
    let good = super::fixture(&source);
    super::validate_report(&good, &source).unwrap();
    let directory = tempfile::tempdir().unwrap();
    let listing = directory.path().join("native-list.stdout");
    std::fs::write(&listing, super::fixture_listing()).unwrap();
    super::validate_list(&good, &listing).unwrap();
    std::fs::write(
        &listing,
        super::fixture_listing().replace("geometry_regression", "another_case"),
    )
    .unwrap();
    assert!(super::validate_list(&good, &listing).is_err());
    for (path, value) in [
        ("/source_sha", serde_json::json!("b".repeat(40))),
        ("/native_inventory/tests", serde_json::json!(2)),
        ("/native_inventory/unfiltered", serde_json::json!(false)),
        ("/native_inventory/cases", serde_json::json!([])),
        ("/suites/0/binary_sha256", serde_json::json!("c".repeat(64))),
        ("/suites/0/tests", serde_json::json!(2)),
        ("/suites/0/expected_tests", serde_json::json!(2)),
        ("/suites/0/filtered", serde_json::json!(1)),
        ("/suites/0/skipped", serde_json::json!(1)),
        ("/tests", serde_json::json!(9)),
    ] {
        let mut bad = good.clone();
        *bad.pointer_mut(path).unwrap() = value;
        assert!(
            super::validate_report(&bad, &source).is_err(),
            "Accepted {path}"
        );
    }
}

#[test]
fn cargo_records_allow_non_json_build_output_only() {
    artifact_contract(None).expect("actual mixed-output contract");
}

#[test]
fn sanitizer_discovers_all_current_cases_without_accepting_partial_or_fabricated_lists() {
    use super::inventory::{REQUIRED, native_tests};
    let base = REQUIRED
        .iter()
        .map(|name| format!("{name}: test\n"))
        .collect::<String>();
    let good = format!("{base}\n2 tests, 0 benchmarks\n");
    assert_eq!(native_tests(&good).unwrap().len(), 2);
    let grown = format!("{base}new_regression: test\n\n3 tests, 0 benchmarks\n");
    let count = native_tests(&grown).unwrap().len() as u64;
    assert_eq!(count, 3);
    assert!(test_result("native-abi-geometry", "test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.1s", Some(count)).is_err());
    for bad in [
        String::new(),
        "0 tests, 0 benchmarks\n".to_owned(),
        good.replace("2 tests", "1 test"),
        good.replace("0 benchmarks", "1 benchmark"),
        format!("{base}{base}\n4 tests, 0 benchmarks\n"),
        format!("{}: test\n\n1 test, 0 benchmarks\n", REQUIRED[0]),
        format!("{good}unexpected: test\n"),
        good.replace(": test", ": benchmark"),
    ] {
        assert!(native_tests(&bad).is_err(), "Accepted {bad:?}");
    }
}

#[test]
fn sanitizer_summary_rejects_duplicate_runs_and_unexpected_filtering() {
    let text = "test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 9 filtered out; finished in 0.1s";
    assert_eq!(
        test_result("callbacks", text, Some(3)).expect("callbacks"),
        (3, 9)
    );
    assert!(test_result("geometry", text, None).is_err());
    assert!(test_result("callbacks", &format!("{text}\n{text}"), Some(3)).is_err());

    let native = "test result: ok. 20 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.1s";
    assert_eq!(
        test_result("native-abi-geometry", native, Some(20)).unwrap(),
        (20, 0)
    );
    let stale = "test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.1s";
    assert!(test_result("native-abi-geometry", stale, Some(20)).is_err());
    for changed in [
        native.replace("0 failed", "1 failed"),
        native.replace("0 ignored", "1 ignored"),
        native.replace("0 measured", "1 measured"),
        native.replace("0 filtered out", "1 filtered out"),
    ] {
        assert!(test_result("native-abi-geometry", &changed, Some(20)).is_err());
    }
}
