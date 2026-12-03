use crate::ci_guard::Result;
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub(super) const REQUIRED: &[&str] = &[
    "abi_tests::health_reports_real_versions_and_matching_native_abi",
    "decoder::tests::linked_h264_decoder_exposes_the_packaged_preview_accelerators",
];

pub(super) fn native_tests(text: &str) -> Result<Vec<String>> {
    if text.len() > 65536 {
        return Err("Native sanitizer test listing exceeded its byte bound.".into());
    }
    let mut cases = BTreeSet::new();
    let mut declared = None;
    for line in text.lines().filter(|line| !line.is_empty()) {
        if declared.is_some() {
            return Err("Unexpected output after native sanitizer test-list summary.".into());
        }
        if let Some(name) = line.strip_suffix(": test") {
            if name.len() > 256
                || !name.split("::").all(|part| {
                    !part.is_empty()
                        && part
                            .bytes()
                            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
                })
                || !cases.insert(name.to_owned())
                || cases.len() > 1024
            {
                return Err("Invalid or duplicate native sanitizer test-list case.".into());
            }
        } else {
            declared = line
                .strip_suffix(" tests, 0 benchmarks")
                .or_else(|| line.strip_suffix(" test, 0 benchmarks"))
                .and_then(|count| count.parse::<usize>().ok());
            if declared.is_none() {
                return Err("Unexpected native sanitizer test-list output or benchmark.".into());
            }
        }
    }
    if cases.is_empty()
        || declared != Some(cases.len())
        || REQUIRED.iter().any(|name| !cases.contains(*name))
    {
        return Err("Native sanitizer inventory is empty, inconsistent or missing a required ABI/decode case.".into());
    }
    Ok(cases.into_iter().collect())
}

pub(super) fn validate_report(record: &Value, source: &str) -> Result<()> {
    let inventory = &record["native_inventory"];
    let cases = inventory["cases"]
        .as_array()
        .ok_or("Missing sanitizer cases.")?;
    let cases = cases
        .iter()
        .map(|value| value.as_str().ok_or("Invalid sanitizer case."))
        .collect::<std::result::Result<BTreeSet<_>, _>>()?;
    if record["schema"] != 1
        || record["source_sha"] != source
        || record["target"] != "linux-x64"
        || record["profile"] != "actual-media-rust-ffi-asan"
        || record["sanitizer"] != "address"
        || record["instrumented_std"] != true
        || record["passed"] != true
        || record["failed"] != 0
        || record["skipped"] != 0
        || record["cleanup_verified"] != true
        || cases.is_empty()
        || inventory["tests"].as_u64() != Some(cases.len() as u64)
        || inventory["cases"].as_array().map(Vec::len) != Some(cases.len())
        || inventory["unfiltered"] != true
        || inventory["required_cases"] != json!(REQUIRED)
        || REQUIRED.iter().any(|name| !cases.contains(name))
        || ["binary_sha256", "list_sha256"].iter().any(|key| {
            inventory[key]
                .as_str()
                .is_none_or(|value| !crate::ci_native_helpers::lower_hex(value, 64))
        })
    {
        return Err("Incomplete or inconsistent sanitizer enumeration evidence.".into());
    }
    let suites = record["suites"]
        .as_array()
        .filter(|rows| rows.len() == 3)
        .ok_or("Missing sanitizer suites.")?;
    let mut total = 0;
    for (name, expected) in [
        ("native-abi-geometry", cases.len() as u64),
        ("callbacks", 3),
        ("display-geometry", 4),
    ] {
        let rows = suites
            .iter()
            .filter(|row| row["name"] == name)
            .collect::<Vec<_>>();
        if rows.len() != 1 {
            return Err("Missing or duplicate sanitizer suite.".into());
        }
        let row = rows[0];
        if row["tests"] != expected
            || row["expected_tests"] != expected
            || row["failed"] != 0
            || row["skipped"] != 0
            || row["filtered"].as_u64().is_none()
            || (name != "callbacks" && row["filtered"] != 0)
            || row["binary_sha256"]
                .as_str()
                .is_none_or(|value| !crate::ci_native_helpers::lower_hex(value, 64))
            || (name == "native-abi-geometry" && row["binary_sha256"] != inventory["binary_sha256"])
        {
            return Err("Sanitizer execution differs from enumerated binary/cases.".into());
        }
        total += expected;
    }
    if record["tests"] != total {
        return Err("Sanitizer total differs from its admitted suites.".into());
    }
    Ok(())
}

pub(super) fn validate_list(record: &Value, path: &std::path::Path) -> Result<()> {
    let metadata = crate::ci_guard::unlinked(path)?;
    if !metadata.is_file() || !(1..=65536).contains(&metadata.len()) {
        return Err("Native sanitizer listing is not a bounded regular file.".into());
    }
    let cases = native_tests(&std::fs::read_to_string(path)?)?;
    if record["native_inventory"]["list_sha256"] != crate::ci_native_helpers::sha(path)?
        || record["native_inventory"]["cases"] != json!(cases)
    {
        return Err("Raw sanitizer listing differs from its admitted receipt.".into());
    }
    Ok(())
}

#[cfg(test)]
pub(super) fn fixture_listing() -> String {
    format!(
        "{}: test\n{}: test\ngeometry_regression: test\n\n3 tests, 0 benchmarks\n",
        REQUIRED[0], REQUIRED[1]
    )
}

#[cfg(test)]
pub(super) fn fixture(source: &str) -> Value {
    use sha2::Digest;
    let cases = [REQUIRED[0], REQUIRED[1], "geometry_regression"];
    let listing_sha = sha2::Sha256::digest(fixture_listing().as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    let suites = [("native-abi-geometry",3),("callbacks",3),("display-geometry",4)].map(|(name, count)| json!({"name":name,"tests":count,"expected_tests":count,"failed":0,"skipped":0,"filtered":0,"binary_sha256":"a".repeat(64)}));
    json!({"schema":1,"source_sha":source,"target":"linux-x64","profile":"actual-media-rust-ffi-asan","sanitizer":"address","instrumented_std":true,"passed":true,"failed":0,"skipped":0,"cleanup_verified":true,"tests":10,"suites":suites,"native_inventory":{"tests":3,"cases":cases,"binary_sha256":"a".repeat(64),"list_sha256":listing_sha,"unfiltered":true,"required_cases":REQUIRED}})
}
