//! Review Quality Control bar: CPS/duration/overlap/duplicate diagnostics,
//! one-click undoable cleanup, batch Find & Replace, timing shift (`±ms`),
//! and next-issue navigation (`Alt+N`).

use crate::state::Ui;
use leptos::prelude::*;
use nvsf_core::qc::{
    DEFAULT_MIN_GAP_MS, analyze_cues, find_replace_cues, fix_overlaps_and_merge_duplicates,
    shift_cues,
};

#[component]
pub(crate) fn ReviewQcBar(ui: Ui) -> impl IntoView {
    let find_text = RwSignal::new(String::new());
    let replace_text = RwSignal::new(String::new());
    let case_sensitive = RwSignal::new(false);
    let shift_ms = RwSignal::new(String::from("0"));
    let tools_open = RwSignal::new(false);

    let summary = Memo::new(move |_| {
        let min_conf = ui.config.with(|c| c.min_confidence);
        ui.project.with(|p| {
            let Some(project) = p.as_ref() else {
                return (0usize, 0usize, 0usize, 0usize);
            };
            let report = analyze_cues(&project.cues, min_conf);
            let issues = report.iter().filter(|r| r.has_issue()).count();
            let overlaps = report.iter().filter(|r| r.overlap).count();
            let dups = report.iter().filter(|r| r.duplicate_prev).count();
            let high_cps = report.iter().filter(|r| r.high_cps).count();
            (issues, overlaps, dups, high_cps)
        })
    });

    let jump_next_issue = move || {
        let min_conf = ui.config.with_untracked(|c| c.min_confidence);
        let current = ui.selected.get_untracked();
        let target = ui.project.with_untracked(|p| {
            let project = p.as_ref()?;
            let report = analyze_cues(&project.cues, min_conf);
            let start_idx = current
                .and_then(|id| project.cues.iter().position(|c| c.id == id))
                .map_or(0, |i| i + 1);
            let len = project.cues.len();
            (0..len).find_map(|offset| {
                let idx = (start_idx + offset) % len;
                let cue = project.cues.get(idx)?;
                let qc = report.get(idx)?;
                if qc.has_issue() || !cue.reviewed {
                    Some((cue.id, cue.start_ms))
                } else {
                    None
                }
            })
        });
        if let Some((id, start_ms)) = target {
            if ui.draft_dirty.get_untracked() {
                ui.error.set(Some(
                    "Apply or discard your current cue draft first.".into(),
                ));
                return;
            }
            ui.selected.set(Some(id));
            ui.seek(start_ms);
        } else {
            ui.push_notice("No unreviewed or flagged cues remaining.");
        }
    };

    let fix_all = move |_| {
        if !ui.review_editable() {
            return;
        }
        ui.edit(|cues| {
            let (next, count) = fix_overlaps_and_merge_duplicates(cues, DEFAULT_MIN_GAP_MS, 200);
            if count > 0 {
                *cues = next;
                Ok(())
            } else {
                Err(nvsf_core::Error::Invalid(
                    "No overlaps or duplicates to fix".into(),
                ))
            }
        });
    };

    let run_replace = move |_| {
        let needle = find_text.get_untracked();
        if needle.is_empty() || !ui.review_editable() {
            return;
        }
        let replacement = replace_text.get_untracked();
        let cs = case_sensitive.get_untracked();
        ui.edit(move |cues| {
            let (next, count) = find_replace_cues(cues, &needle, &replacement, cs);
            if count > 0 {
                *cues = next;
                Ok(())
            } else {
                Err(nvsf_core::Error::Invalid("No matches found".into()))
            }
        });
    };

    let run_shift = move |_| {
        if !ui.review_editable() {
            return;
        }
        let Ok(delta) = shift_ms.get_untracked().trim().parse::<i64>() else {
            ui.error.set(Some(
                "Enter shift in milliseconds (e.g. -250 or 500).".into(),
            ));
            return;
        };
        if delta == 0 {
            return;
        }
        let max_ms = ui
            .project
            .with_untracked(|p| p.as_ref().and_then(|p| p.media.duration_ms));
        ui.edit(move |cues| {
            let (next, count) = shift_cues(cues, delta, max_ms);
            if count > 0 {
                *cues = next;
                Ok(())
            } else {
                Err(nvsf_core::Error::Invalid("No cues shifted".into()))
            }
        });
    };

    view! {
        <div class="qc-bar" role="region" aria-label="Quality control and batch tools">
            <span class="muted">{move || {
                let (issues, overlaps, dups, high_cps) = summary.get();
                format!("QC: {issues} flagged · {overlaps} overlaps · {dups} dup · {high_cps} high CPS")
            }}</span>
            <button type="button" id="qc-next-issue" title="Jump to next flagged or unreviewed cue (Alt+N)"
                on:click=move |_| jump_next_issue()>"Next issue"</button>
            <button type="button" id="qc-fix-overlaps"
                disabled=move || !ui.review_editable() || summary.with(|s| s.1 == 0 && s.2 == 0)
                on:click=fix_all>"Fix overlaps & merge duplicates"</button>
            <button type="button" id="qc-toggle-tools"
                aria-expanded=move || tools_open.get().to_string()
                on:click=move |_| tools_open.update(|v| *v = !*v)>
                {move || if tools_open.get() { "Hide batch tools" } else { "Find / shift" }}
            </button>
            <Show when=move || tools_open.get()>
                <div class="qc-tools-row">
                    <input type="text" id="qc-find" placeholder="Find…" aria-label="Find text in cues"
                        prop:value=move || find_text.get()
                        on:input=move |e| find_text.set(event_target_value(&e)) />
                    <input type="text" id="qc-replace" placeholder="Replace…" aria-label="Replacement text"
                        prop:value=move || replace_text.get()
                        on:input=move |e| replace_text.set(event_target_value(&e)) />
                    <label class="inline-check">
                        <input type="checkbox" prop:checked=move || case_sensitive.get()
                            on:change=move |e| case_sensitive.set(event_target_checked(&e)) />
                        <span>"Match case"</span>
                    </label>
                    <button type="button" id="qc-replace-all" disabled=move || !ui.review_editable()
                        on:click=run_replace>"Replace all"</button>
                    <input type="number" id="qc-shift-ms" step="50" aria-label="Shift all cues by milliseconds"
                        prop:value=move || shift_ms.get()
                        on:input=move |e| shift_ms.set(event_target_value(&e)) />
                    <button type="button" id="qc-apply-shift" disabled=move || !ui.review_editable()
                        on:click=run_shift>"Shift ms"</button>
                </div>
            </Show>
        </div>
    }
}
