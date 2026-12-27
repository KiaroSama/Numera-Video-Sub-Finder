use crate::{Result, fail, storage::AtomicOutput};
use nvsf_core::{ExportMode, Project, export_ass, export_srt, export_txt, export_vtt};
use std::path::Path;

/// Retains every validated output and its admission policy until publication.
pub struct PreparedExport {
    outputs: Vec<(AtomicOutput, String)>,
}

fn format_hms_slug(ms: u64) -> String {
    let total_secs = ms / 1000;
    let s = total_secs % 60;
    let m = (total_secs / 60) % 60;
    let h = total_secs / 3600;
    format!("{h:02}-{m:02}-{s:02}")
}

/// Deterministic filename for a per-region export track.
///
/// Bounded regions use `<stem>_R{n}_{HH-MM-SS}_{HH-MM-SS}.{ext}` and full-video
/// regions use `<stem>_R{n}_full.{ext}` (`n` is 1-based).
pub fn region_export_filename(stem: &str, format: &str, track: u32, project: &Project) -> String {
    let num = track.saturating_add(1);
    let region = project.config.regions.get(track as usize);
    match region {
        Some(r) if r.start_ms.is_some() || r.end_ms.is_some() => {
            let start = r.start_ms.unwrap_or(0);
            let end = r.end_ms.or(project.media.duration_ms).unwrap_or(start);
            format!(
                "{stem}_R{num}_{}_{}.{format}",
                format_hms_slug(start),
                format_hms_slug(end)
            )
        }
        _ => format!("{stem}_R{num}_full.{format}"),
    }
}

fn render_cues(cues: &[nvsf_core::Cue], format: &str, bom: bool, crlf: bool) -> Result<String> {
    match format {
        "srt" => Ok(export_srt(cues, bom, crlf)?),
        "vtt" => Ok(export_vtt(cues)?),
        "ass" => Ok(export_ass(cues)?),
        "txt" => Ok(export_txt(cues, bom, crlf)?),
        _ => Err(fail("Choose srt, vtt, ass, txt or json")),
    }
}

impl PreparedExport {
    /// Binds the complete output set before asking whether existing entries may be replaced.
    pub fn for_confirmation(
        project: &Project,
        path: &Path,
        format: &str,
        bom: bool,
        crlf: bool,
    ) -> Result<(Self, bool)> {
        Self::for_confirmation_with_mode(project, path, format, bom, crlf, ExportMode::Combined)
    }

    pub fn for_confirmation_with_mode(
        project: &Project,
        path: &Path,
        format: &str,
        bom: bool,
        crlf: bool,
        mode: ExportMode,
    ) -> Result<(Self, bool)> {
        let prepared = prepare_export(project, path, format, true, bom, crlf, mode, |_| Ok(()))?;
        let requires_confirmation = prepared
            .outputs
            .iter()
            .any(|(output, _)| output.replaces_existing());
        Ok((prepared, requires_confirmation))
    }

    pub fn publish(mut self) -> Result<()> {
        // Write secondary outputs first and publish the primary output last.
        if self.outputs.len() > 1 {
            self.outputs.rotate_left(1);
        }
        for (output, text) in self.outputs {
            output.write(text.as_bytes())?;
        }
        Ok(())
    }
}

pub fn export_project(
    project: &Project,
    path: &Path,
    format: &str,
    overwrite: bool,
    bom: bool,
    crlf: bool,
) -> Result<()> {
    export_project_with_mode(
        project,
        path,
        format,
        overwrite,
        bom,
        crlf,
        ExportMode::Combined,
    )
}

pub fn export_project_with_mode(
    project: &Project,
    path: &Path,
    format: &str,
    overwrite: bool,
    bom: bool,
    crlf: bool,
    mode: ExportMode,
) -> Result<()> {
    export_project_checked_with_mode(
        project,
        path,
        format,
        overwrite,
        bom,
        crlf,
        mode,
        |_| Ok(()),
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn export_project_checked_with_mode(
    project: &Project,
    path: &Path,
    format: &str,
    overwrite: bool,
    bom: bool,
    crlf: bool,
    mode: ExportMode,
    admit: impl FnMut(&AtomicOutput) -> Result<()>,
) -> Result<()> {
    prepare_export(project, path, format, overwrite, bom, crlf, mode, admit)?.publish()
}

#[allow(clippy::too_many_arguments)]
fn prepare_export(
    project: &Project,
    path: &Path,
    format: &str,
    overwrite: bool,
    bom: bool,
    crlf: bool,
    mode: ExportMode,
    mut admit: impl FnMut(&AtomicOutput) -> Result<()>,
) -> Result<PreparedExport> {
    project.validate()?;
    let mut outputs = Vec::new();
    if format == "json" {
        outputs.push((path.to_path_buf(), serde_json::to_string_pretty(project)?));
    } else {
        let mut combined_cues = project.cues.clone();
        combined_cues.sort_by_key(|c| (c.start_ms, c.end_ms, c.track, c.id));
        if matches!(mode, ExportMode::Combined | ExportMode::Both) {
            outputs.push((
                path.to_path_buf(),
                render_cues(&combined_cues, format, bom, crlf)?,
            ));
        }
        if matches!(mode, ExportMode::PerRegion | ExportMode::Both) {
            let tracks: std::collections::BTreeSet<_> =
                project.cues.iter().map(|c| c.track).collect();
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .ok_or_else(|| fail("Track export needs a UTF-8 filename"))?;
            if tracks.is_empty() && mode == ExportMode::PerRegion {
                outputs.push((
                    path.to_path_buf(),
                    render_cues(&combined_cues, format, bom, crlf)?,
                ));
            } else {
                for track in tracks {
                    let cues: Vec<_> = combined_cues
                        .iter()
                        .filter(|c| c.track == track)
                        .cloned()
                        .collect();
                    let name = region_export_filename(stem, format, track, project);
                    outputs.push((
                        path.with_file_name(name),
                        render_cues(&cues, format, bom, crlf)?,
                    ));
                }
            }
        }
    }
    let mut prepared: Vec<(AtomicOutput, String)> = Vec::with_capacity(outputs.len());
    for (destination, text) in outputs {
        let output = match prepared.first() {
            Some((primary, _)) => primary.sibling(
                destination
                    .file_name()
                    .ok_or_else(|| fail("Missing export filename"))?,
            )?,
            None => AtomicOutput::new(&destination, overwrite)?,
        };
        output.protect_project_source(project)?;
        admit(&output)?;
        prepared.push((output, text));
    }
    Ok(PreparedExport { outputs: prepared })
}

#[cfg(test)]
#[path = "export_publication_tests.rs"]
mod publication_tests;
