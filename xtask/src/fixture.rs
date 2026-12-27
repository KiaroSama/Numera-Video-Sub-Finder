use nvsf_core::{Cue, export_srt, parse_srt};
use sha2::{Digest, Sha256};
use std::{error::Error, io::Read, path::Path, process::Command, time::Duration};

pub fn provision_models(root: &Path) -> Result<(), Box<dyn Error>> {
    let model_dir = root.join("models");
    std::fs::create_dir_all(&model_dir)?;
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(180))
        .build()?;
    for (manifest, subdir, suffix) in [
        ("ci/models.json", "", "onnx"),
        ("ci/tessdata.json", "tessdata", "traineddata"),
    ] {
        let json: serde_json::Value = serde_json::from_slice(&std::fs::read(manifest)?)?;
        let rows = json["models"].as_array().ok_or("Missing model inventory")?;
        for row in rows {
            let id = row["id"].as_str().ok_or("Missing model id")?;
            let hash = row["sha256"].as_str().ok_or("Missing model hash")?;
            let bytes = row["bytes"].as_u64().ok_or("Missing model size")?;
            let dir = model_dir.join(subdir);
            std::fs::create_dir_all(&dir)?;
            let output = dir.join(format!("{id}.{suffix}"));
            if output.is_file() && sha(&output)? == hash {
                continue;
            }
            let url = row["url"].as_str().ok_or("Missing model URL")?;
            let backoffs = [2u64, 5, 10];
            let mut data = Vec::new();
            let mut attempt = 0usize;
            loop {
                data.clear();
                let resp = client.get(url).send();
                let result = match resp {
                    Ok(r) => {
                        let status = r.status();
                        if status.is_server_error() || status.as_u16() == 429 {
                            if attempt < backoffs.len() {
                                std::thread::sleep(Duration::from_secs(backoffs[attempt]));
                                attempt += 1;
                                continue;
                            }
                            return Err(format!("HTTP {status} for {url}").into());
                        }
                        let ok = r.error_for_status()?;
                        ok.take(bytes + 1)
                            .read_to_end(&mut data)
                            .map_err(Into::into)
                    }
                    Err(e) => Err(Box::new(e) as Box<dyn Error>),
                };
                match result {
                    Ok(_) => break,
                    Err(_) if attempt < backoffs.len() => {
                        std::thread::sleep(Duration::from_secs(backoffs[attempt]));
                        attempt += 1;
                    }
                    Err(e) => return Err(e),
                }
            }
            if data.len() as u64 != bytes
                || Sha256::digest(&data)
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<String>()
                    != hash
            {
                return Err("Model download integrity failed".into());
            }
            std::fs::write(output, data)?;
        }
    }
    Ok(())
}

pub fn generate(ffmpeg: &Path, output: &Path) -> Result<(), Box<dyn Error>> {
    std::fs::create_dir_all(output)?;
    crate::subtitle_interop::verify(ffmpeg, output)?;
    let font = crate::multilingual::provision_font(output, "latin")?;
    crate::extraction_witness::generate_regions(ffmpeg, output, &font)?;
    let cues = vec![
        Cue::new(1, 0, 0, 2000, "Hello world".into())?,
        Cue::new(2, 0, 3000, 5000, "Hello world".into())?,
        Cue::new(3, 0, 5000, 6000, "16".into())?,
    ];
    std::fs::write(
        output.join("en.expected.srt"),
        export_srt(&cues, false, false)?,
    )?;
    let subtitle = output.join("en.txt");
    std::fs::write(&subtitle, "Hello world")?;
    let escape = |p: &Path| {
        p.to_string_lossy()
            .replace('\\', "/")
            .replace(':', "\\:")
            .replace('\'', "\\'")
    };
    let filter = format!(
        "drawtext=fontfile='{}':textfile='{}':fontsize=40:fontcolor=white:borderw=2:x=(w-tw)/2:y=h-70:enable='lt(t,2)+gte(t,3)*lt(t,5)',drawtext=fontfile='{}':text='16':fontsize=40:fontcolor=white:borderw=2:x=(w-tw)/2:y=h-70:enable='gte(t,5)'",
        escape(&font),
        escape(&subtitle),
        escape(&font)
    );
    let mut c = Command::new(ffmpeg);
    c.args([
        "-nostdin",
        "-hide_banner",
        "-loglevel",
        "error",
        "-filter_threads",
        "2",
        "-f",
        "lavfi",
        "-i",
        "color=c=0x17202a:s=640x360:r=10:d=6",
        "-vf",
        &filter,
        "-c:v",
        "mpeg4",
        "-g",
        "10",
        "-threads",
        "2",
        "-q:v",
        "2",
        "-y",
    ])
    .arg(output.join("en.mp4"));
    bounded(&mut c, Duration::from_secs(30))?;
    crate::extraction_witness::generate_timeline(ffmpeg, output)?;
    let mut contrast = Command::new(ffmpeg);
    contrast
        .args([
            "-nostdin",
            "-hide_banner",
            "-loglevel",
            "error",
            "-filter_threads",
            "2",
            "-f",
            "lavfi",
            "-i",
            "color=c=0xb82a36:s=320x240:r=10:d=1",
            "-c:v",
            "mpeg4",
            "-threads",
            "2",
            "-q:v",
            "2",
            "-n",
        ])
        .arg(output.join("source-a.mp4"));
    bounded(&mut contrast, Duration::from_secs(10))?;
    std::fs::write(
        output.join("CORPUS_STATUS.json"),
        serde_json::to_vec_pretty(
            &serde_json::json!({"synthetic":true,"real_world_quality":"NOT_RUN","language":"en","purpose":"timing/recognition smoke, not held-out qualification"}),
        )?,
    )?;
    Ok(())
}

pub fn smoke(cli: &Path, fixture_dir: &Path, data_root: &Path) -> Result<(), Box<dyn Error>> {
    let cli = cli.canonicalize()?;
    let input = fixture_dir.join("en.mp4").canonicalize()?;
    let label = if cli.to_string_lossy().contains("relocated") {
        "en.package"
    } else {
        "en.actual"
    };
    let output = fixture_dir.join(format!("{label}.srt"));
    let mut c = Command::new(&cli);
    clean_runtime_environment(&mut c);
    c.arg("--data-root")
        .arg(data_root)
        .args(["extract", "--input"])
        .arg(&input)
        .arg("--output")
        .arg(&output)
        .args([
            "--language",
            "en",
            "--device",
            "cpu",
            "--quality",
            "accurate",
            "--overwrite",
        ]);
    let capture = fixture_dir.join(format!("{label}.cli.log"));
    let mut child = crate::process::OwnedProcess::spawn(&mut c, &capture)?;
    child.wait_code(
        &capture,
        Duration::from_secs(180),
        Duration::from_secs(60),
        2,
    )?;
    let completed = nvsf_app::storage::load_project(&output.with_extension("nvsf.json"))?;
    if !completed.completed || !completed.cues.iter().any(|cue| !cue.reviewed) {
        return Err("CLI review-needed exit must accompany a completed unreviewed project".into());
    }
    let actual = parse_srt(&std::fs::read_to_string(&output)?)?;
    if actual.is_empty() {
        return Err("Real ONNX extraction produced no fixture cues".into());
    }
    if !actual
        .iter()
        .any(|c| c.text.to_lowercase().contains("hello"))
    {
        let observed: Vec<_> = actual.iter().take(10).map(|cue| &cue.text).collect();
        return Err(format!(
            "OCR failed to recognize known visible Hello text; synthetic observations={observed:?}; evidence={}",
            output.display()
        ).into());
    }
    if actual.iter().any(|c| c.end_ms <= c.start_ms) {
        return Err("Invalid extracted timing".into());
    }
    if actual
        .iter()
        .filter(|c| c.text.to_lowercase().contains("hello"))
        .count()
        < 2
    {
        return Err("Repeated appearance after absence was merged or lost".into());
    }
    let mut invalid = Command::new(&cli);
    clean_runtime_environment(&mut invalid);
    invalid.args([
        "extract",
        "--input",
        "missing-video",
        "--output",
        "out.srt",
        "--language",
        "xx",
    ]);
    if bounded(&mut invalid, Duration::from_secs(10)).is_ok() {
        return Err("Invalid input incorrectly succeeded".into());
    }
    if label == "en.actual" {
        bulk_encoding(&cli, &input, fixture_dir, data_root)?;
        crate::extraction_witness::verify(&input, data_root, fixture_dir)?;
    }
    println!(
        "Actual native CLI/FFmpeg/ONNX English synthetic smoke passed; real en/fa/ja quality still unqualified"
    );
    Ok(())
}

fn bulk_encoding(cli: &Path, input: &Path, root: &Path, data: &Path) -> Result<(), Box<dyn Error>> {
    let output_dir = root.join("bulk-encoding");
    std::fs::create_dir(&output_dir)?;
    let log = nvsf_app::logging::Log::new(&nvsf_app::Paths::new(Some(data))?, "nvsf-ci");
    log.event(
        "INFO",
        "BULK-ENCODING",
        "Checking BOM/CRLF through the actual isolated worker",
    );
    let mut command = Command::new(cli);
    clean_runtime_environment(&mut command);
    command
        .arg("--data-root")
        .arg(data)
        .args(["bulk", "--input"])
        .arg(input)
        .arg("--output-dir")
        .arg(&output_dir)
        .args([
            "--device",
            "cpu",
            "--quality",
            "fast",
            "--end-ms",
            "500",
            "--bom",
            "--crlf",
        ]);
    let capture = root.join("bulk-encoding.cli.log");
    let mut child = crate::process::OwnedProcess::spawn(&mut command, &capture)?;
    child.wait_code(
        &capture,
        Duration::from_secs(60),
        Duration::from_secs(30),
        2,
    )?;
    let output = output_dir.join("en.srt");
    let bytes = std::fs::read(&output)?;
    if !bytes.starts_with(b"\xef\xbb\xbf")
        || !bytes.windows(2).any(|pair| pair == b"\r\n")
        || bytes
            .iter()
            .enumerate()
            .any(|(index, byte)| *byte == b'\n' && (index == 0 || bytes[index - 1] != b'\r'))
    {
        return Err("Actual bulk worker did not preserve the requested BOM/CRLF encoding".into());
    }
    let cues = parse_srt(std::str::from_utf8(&bytes[3..])?)?;
    let project = nvsf_app::storage::load_project(&output.with_extension("nvsf.json"))?;
    if cues.is_empty() || !project.completed || project.config.overwrite {
        return Err(
            "Encoded bulk output must retain completed native recognition and no-overwrite policy"
                .into(),
        );
    }
    std::fs::write(
        root.join("bulk-encoding.json"),
        serde_json::to_vec_pretty(&serde_json::json!({
            "schema": 1, "source_sha": std::env::var("GITHUB_SHA")?, "passed": true,
            "actual_isolated_worker": true, "bom": true, "crlf": true,
            "overwrite": false, "cues": cues.len(), "bytes": bytes.len()
        }))?,
    )?;
    log.event(
        "INFO",
        "BULK-ENCODING",
        "Actual bulk isolated-worker BOM/CRLF acceptance passed",
    );
    println!(
        "Actual bulk isolated-worker BOM/CRLF acceptance passed: cues={} bytes={} overwrite=false",
        cues.len(),
        bytes.len()
    );
    Ok(())
}

pub fn clean_runtime_environment(command: &mut Command) {
    command.env_remove("LD_LIBRARY_PATH");
    let paths = std::env::var_os("PATH").unwrap_or_default();
    let clean: Vec<_> = std::env::split_paths(&paths)
        .filter(|p| {
            let p = p.to_string_lossy().replace('\\', "/");
            !p.contains(".ci-work/native") && !p.contains(".ci-work/runtimes")
        })
        .collect();
    if let Ok(path) = std::env::join_paths(clean) {
        command.env("PATH", path);
    }
    if command
        .get_program()
        .to_string_lossy()
        .contains("relocated")
    {
        command.env_remove("NVSF_RUNTIME_ROOT");
    }
}

pub fn bounded(command: &mut Command, timeout: Duration) -> Result<(), Box<dyn Error>> {
    std::fs::create_dir_all(".ci-work/captures")?;
    let capture = tempfile::NamedTempFile::new_in(".ci-work/captures")?;
    let mut child = crate::process::OwnedProcess::spawn(command, capture.path())?;
    child.wait(
        capture.path(),
        timeout,
        timeout.min(Duration::from_secs(60)),
    )
}
pub fn sha(path: &Path) -> Result<String, Box<dyn Error>> {
    let mut f = std::fs::File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn package_command_removes_loader_overrides_without_losing_unrelated_settings() {
        let mut command = Command::new("relocated/gui");
        command
            .env("LD_LIBRARY_PATH", "checkout/runtimes")
            .env("NVSF_RUNTIME_ROOT", "checkout/runtimes")
            .env("NVSF_DATA_ROOT", "isolated-data");
        clean_runtime_environment(&mut command);
        let environment: std::collections::BTreeMap<_, _> = command.get_envs().collect();
        for key in ["LD_LIBRARY_PATH", "NVSF_RUNTIME_ROOT"] {
            assert_eq!(environment.get(std::ffi::OsStr::new(key)), Some(&None));
        }
        assert_eq!(
            environment.get(std::ffi::OsStr::new("NVSF_DATA_ROOT")),
            Some(&Some(std::ffi::OsStr::new("isolated-data")))
        );
    }
}
