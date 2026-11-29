use super::{Native, platform};
use crate::ci_guard::Result;
use serde_json::{Value, json};
use std::process::Command;

fn admit(record: &Value) -> Result<()> {
    let vectors = record["vector_cases"].as_u64().unwrap_or(0);
    let matrices = record["matrix_cases"].as_u64().unwrap_or(0);
    let tests = record["tests"].as_u64().unwrap_or(0);
    if record["schema"] != 1
        || record["passed"] != true
        || record["failed"] != 0
        || record["skipped"] != 0
        || record["library_version"] != "5.5.5"
        || record["compiler"] != "msvc-arm64"
        || record["compiler_version"].as_u64().unwrap_or(0) == 0
        || record["neon_selected"] != true
        || record["scalar_vector_exact"] != true
        || record["output_guards"] != true
        || record["in_place"] != true
        || vectors != 12
        || !matches!(matrices, 42 | 84)
        || vectors.checked_add(matrices) != Some(tests)
        || record["sdot_exercised"].as_bool() != Some(matrices == 84)
    {
        return Err("Tesseract ARM64 SIMD receipt is missing actual bounded kernel parity.".into());
    }
    Ok(())
}

pub(super) fn verify(native: &mut Native) -> Result<Option<Value>> {
    if native.target.id != "windows-arm64" {
        return Ok(None);
    }
    let scratch = tempfile::Builder::new()
        .prefix("tesseract-simd-")
        .tempdir_in(&native.work)?;
    let executable = scratch.path().join("neon-check.exe");
    let mut build = Command::new("cl.exe");
    build
        .current_dir(scratch.path())
        .args([
            "/nologo",
            "/std:c++20",
            "/EHsc",
            "/O2",
            "/MD",
            "/fp:precise",
            "/DTESS_IMPORTS",
            "/DFAST_FLOAT",
        ])
        .arg(format!("/I{}", native.prefix.join("include").display()))
        .arg(format!(
            "/I{}",
            native.prefix.join("include/tesseract/ccutil").display()
        ))
        .arg(native.root.join("ci/ports/tesseract/neon-check.cpp"))
        .arg(format!("/Fe{}", executable.display()))
        .arg("/link")
        .arg(format!("/LIBPATH:{}", native.prefix.join("lib").display()))
        .arg("tesseract55.lib");
    native
        .run
        .log("INFO", "Building the actual-DLL native ARM64 NEON witness")?;
    native
        .run
        .command("tesseract-simd-build", build, (120, 60), false, None)?;
    platform::media_machine(&executable, &native.target.arch)?;
    let output =
        native
            .run
            .capture("tesseract-simd-run", &executable, [] as [&str; 0], (30, 10))?;
    let mut record: Value = serde_json::from_str(&output)?;
    admit(&record)?;
    record["source_sha"] = json!(native.source);
    record["target"] = json!(native.target.id);
    let file = tempfile::NamedTempFile::new_in(&native.notices)?;
    serde_json::to_writer_pretty(file.as_file(), &record)?;
    file.persist(native.notices.join("tesseract-simd.json"))?;
    native.run.log(
        "INFO",
        "Tesseract ARM64 actual-DLL SIMD parity and source-bound receipt admitted",
    )?;
    Ok(Some(record))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simd_admission_rejects_scalar_fallback_partial_counts_and_false_sdot_claims() {
        let valid = json!({"schema":1,"passed":true,"failed":0,"skipped":0,
            "library_version":"5.5.5","compiler":"msvc-arm64","compiler_version":195237025,
            "neon_selected":true,"scalar_vector_exact":true,"output_guards":true,"in_place":true,
            "vector_cases":12,"matrix_cases":42,"tests":54,"sdot_exercised":false});
        assert!(admit(&valid).is_ok());
        for (key, value) in [
            ("neon_selected", json!(false)),
            ("scalar_vector_exact", json!(false)),
            ("output_guards", json!(false)),
            ("in_place", json!(false)),
            ("skipped", json!(1)),
            ("vector_cases", json!(0)),
            ("matrix_cases", json!(41)),
            ("tests", json!(55)),
            ("sdot_exercised", json!(true)),
            ("library_version", json!("5.5.4")),
        ] {
            let mut bad = valid.clone();
            bad[key] = value;
            assert!(admit(&bad).is_err(), "Accepted inconsistent {key}");
        }
        let mut sdot = valid;
        sdot["matrix_cases"] = json!(84);
        sdot["tests"] = json!(96);
        sdot["sdot_exercised"] = json!(true);
        assert!(admit(&sdot).is_ok());
    }
}
