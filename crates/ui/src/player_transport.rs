use crate::{helpers, player_media, state::Ui};
use leptos::prelude::*;
use wasm_bindgen::JsCast;

fn icon_btn_svg(path: &'static str) -> impl IntoView {
    view! {
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75"
            stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d=path/>
        </svg>
    }
}

/// Editable timecode box shared by the player deck and timeline toolbar (#35).
#[component]
pub(crate) fn TimecodeInput(
    ui: Ui,
    id: Option<&'static str>,
    aria_label: &'static str,
    class_name: &'static str,
    value_text: Signal<String>,
    disabled: Signal<bool>,
) -> impl IntoView {
    let editing = RwSignal::new(false);
    let draft = RwSignal::new(String::new());
    let invalid = RwSignal::new(false);
    let input_ref = NodeRef::<leptos::html::Input>::new();

    let commit = move || {
        if !editing.get_untracked() {
            return;
        }
        let raw = draft.get_untracked();
        editing.set(false);
        match nvsf_core::time::parse_flexible_timecode(&raw) {
            Ok(ms) => {
                invalid.set(false);
                let target = ui.duration().map_or(ms, |d| ms.min(d.saturating_sub(1)));
                let resume = ui.studio.playing.get_untracked();
                ui.seek_preserving(target, resume);
            }
            Err(err) => {
                invalid.set(true);
                ui.push_notice(err.to_string());
            }
        }
    };

    view! {
        <input
            id=id
            node_ref=input_ref
            type="text"
            class=class_name
            class:tc-invalid=move || invalid.get()
            aria-label=aria_label
            aria-invalid=move || invalid.get().to_string()
            data-tooltip="Click to type a time (HH:MM:SS.mmm, MM:SS, 12.5s, or ms) and press Enter"
            spellcheck="false"
            autocomplete="off"
            inputmode="text"
            disabled=move || disabled.get() || ui.duration().is_none_or(|d| d < 2)
            prop:value=move || if editing.get() { draft.get() } else { value_text.get() }
            on:focus=move |_| {
                editing.set(true);
                invalid.set(false);
                draft.set(value_text.get_untracked());
                request_animation_frame(move || {
                    if let Some(el) = input_ref.get_untracked() {
                        el.select();
                    }
                });
            }
            on:input=move |e| {
                draft.set(event_target_value(&e));
                invalid.set(false);
            }
            on:keydown=move |e| {
                e.stop_propagation();
                match e.key().as_str() {
                    "Enter" => {
                        e.prevent_default();
                        commit();
                        if let Some(el) = e.target().and_then(|t| t.dyn_into::<web_sys::HtmlElement>().ok()) {
                            let _ = el.blur();
                        }
                    }
                    "Escape" => {
                        e.prevent_default();
                        editing.set(false);
                        invalid.set(false);
                        if let Some(el) = e.target().and_then(|t| t.dyn_into::<web_sys::HtmlElement>().ok()) {
                            let _ = el.blur();
                        }
                    }
                    _ => {}
                }
            }
            on:blur=move |_| commit()
        />
    }
}

#[component]
pub(crate) fn PlayerTransport(
    ui: Ui,
    editor: bool,
    timeline: NodeRef<leptos::html::Input>,
    hover: player_media::ScrubPreview,
    timeline_style: Signal<String>,
    disabled: Signal<bool>,
    speed: AnyView,
) -> impl IntoView {
    let was_playing = RwSignal::new(false);
    let rotation_deg = move || ui.config.with(|c| c.rotation_deg);
    let duration_label = move || helpers::time_label(ui.duration().unwrap_or(0));
    let current_tc = Signal::derive(move || helpers::time_label(ui.time.get()));
    let scrub_hover = RwSignal::new(None::<(f64, u64)>);

    view! {
        <div class="transport nle-transport" dir="ltr" role="region" aria-label="Video playback controls">
            <div class="transport-scrub nle-scrub-row">
                <div class="transport-scrub-wrap nle-scrub-wrap" style=move || timeline_style.get()>
                    <div class="nle-scrub-rail" aria-hidden="true"></div>
                    <div class="nle-scrub-range-band" aria-hidden="true"></div>
                    <div class="nle-scrub-progress" aria-hidden="true"></div>
                    <Show when=move || scrub_hover.get().is_some()>
                        <div class="nle-scrub-bubble mono" aria-hidden="true"
                            style=move || {
                                let (pct, _) = scrub_hover.get().unwrap_or((0.0, 0));
                                format!("left: clamp(32px, {pct:.2}%, calc(100% - 32px));")
                            }>
                            {move || scrub_hover.get().map(|(_, ms)| helpers::time_label(ms)).unwrap_or_default()}
                        </div>
                    </Show>
                    <input id={editor.then_some("preview-timeline")}
                        aria-label="Preview position"
                        type="range" min="0" step="1"
                        style=move || timeline_style.get()
                        max=move || ui.duration().unwrap_or(60_000).saturating_sub(1).to_string()
                        node_ref=timeline
                        aria-valuetext=move || helpers::time_label(ui.time.get())
                        prop:value=move || ui.time.get().to_string()
                        disabled=move || disabled.get() || ui.duration().is_none_or(|d| d < 2)
                        on:pointerdown=move |_| {
                            was_playing.set(ui.studio.playing.get_untracked());
                            scrub_hover.set(None);
                            hover.leave();
                        }
                        on:input=move |e| {
                            hover.leave();
                            if let Ok(value) = event_target_value(&e).parse::<u64>() {
                                ui.scrub_preserving(value);
                            }
                        }
                        on:change=move |e| {
                            hover.leave();
                            let parsed = event_target_value(&e).parse::<u64>().ok();
                            let end = ui.duration().unwrap_or(0);
                            let resume = was_playing.get_untracked()
                                && parsed.is_none_or(|value| value.saturating_add(1) < end);
                            was_playing.set(false);
                            if let Some(value) = parsed {
                                ui.seek_preserving(value, resume);
                            } else if resume {
                                ui.resume_playback();
                            }
                        }
                        on:pointermove=move |e| {
                            if let Some(el) = timeline.get_untracked()
                                && let Some(dur) = ui.duration()
                                && dur > 1
                            {
                                let rect = el.get_bounding_client_rect();
                                if rect.width() > 0.0 {
                                    let frac = ((e.client_x() as f64 - rect.left()) / rect.width()).clamp(0.0, 1.0);
                                    let ms = (frac * (dur.saturating_sub(1) as f64)).round() as u64;
                                    scrub_hover.set(Some((frac * 100.0, ms)));
                                }
                            }
                            hover.move_to(ui, e, timeline);
                        }
                        on:pointerleave=move |_| {
                            scrub_hover.set(None);
                            hover.leave();
                        }
                        on:pointercancel=move |_| {
                            let resume = was_playing.get_untracked();
                            was_playing.set(false);
                            scrub_hover.set(None);
                            if ui.studio.scrubbing.get_untracked() {
                                ui.seek_preserving(ui.time.get_untracked(), resume);
                            }
                            hover.leave();
                        }
                        on:blur=move |_| {
                            scrub_hover.set(None);
                            hover.leave();
                        }/>
                    {hover.view(editor)}
                </div>
            </div>

            <div class="nle-deck" role="group" aria-label="Playback transport">
                <div class="nle-zone nle-zone-left">
                    <div class="nle-tc-group">
                        <TimecodeInput
                            ui
                            id=editor.then_some("player-timecode")
                            aria_label="Current playback time"
                            class_name="nle-timecode mono"
                            value_text=current_tc
                            disabled
                        />
                        <span class="nle-tc-sep" aria-hidden="true">"/"</span>
                        <span class="nle-duration mono" aria-label="Video duration">{duration_label}</span>
                    </div>
                    {editor.then(|| view! {
                        <div class="nle-marks">
                            <button type="button" id="set-start" class="nle-mark-btn"
                                title="Mark In (I)" data-tooltip="Set In mark at playhead (I)"
                                disabled=move || disabled.get()
                                on:click=move |_| ui.mark_range(false)>
                                <span class="nle-bracket" aria-hidden="true">"["</span>
                                <span>"In"</span>
                                <small class="mono">{move || helpers::time_label(ui.studio.timeline_in.get())}</small>
                            </button>
                            <button type="button" id="set-end" class="nle-mark-btn"
                                title="Mark Out (O)" data-tooltip="Set Out mark at playhead (O)"
                                disabled=move || disabled.get()
                                on:click=move |_| ui.mark_range(true)>
                                <span>"Out"</span>
                                <small class="mono">{move || helpers::time_label(ui.studio.timeline_out.get().unwrap_or_else(|| ui.duration().unwrap_or(0)))}</small>
                                <span class="nle-bracket" aria-hidden="true">"]"</span>
                            </button>
                        </div>
                    })}
                    <Show when={move || editor && rotation_deg().abs() > 0.05}>
                        <button type="button" id="preview-rotation-reset" class="nle-rotation-pill mono"
                            data-tooltip="Reset canvas rotation to 0°"
                            on:click=move |_| ui.edit_extract(|c| c.rotation_deg = 0.0)>
                            {move || crate::rotate_tool::format_angle(rotation_deg())}
                            <span aria-hidden="true">" ×"</span>
                        </button>
                    </Show>
                </div>

                <div class="nle-zone nle-zone-center">
                    <button type="button" class="nle-icon-btn"
                        title="Back 10s (J)" data-tooltip="Back 10 seconds (J)" aria-label="Jump back 10 seconds"
                        disabled=move || disabled.get()
                        on:click=move |_| ui.step_preserving(-10_000)>
                        {icon_btn_svg("M11 18l-8-6 8-6v12Zm10 0l-8-6 8-6v12Z")}
                        <span class="nle-btn-badge">"10"</span>
                    </button>
                    <button type="button" class="nle-icon-btn"
                        title="Back 1s (Shift+Left)" data-tooltip="Back 1 second (Shift+Left)" aria-label="Jump back 1 second"
                        disabled=move || disabled.get()
                        on:click=move |_| ui.step_preserving(-1_000)>
                        {icon_btn_svg("M15 18l-6-6 6-6")}
                        <span class="nle-btn-badge">"1"</span>
                    </button>
                    <button type="button" class="nle-icon-btn" data-testid="previous-frame"
                        title="Previous frame (Left)" data-tooltip="Previous frame (Left)" aria-label="Previous frame"
                        disabled=move || disabled.get()
                        on:click=move |_| ui.step_frame(-1)>
                        {icon_btn_svg("M6 5v14M18 5l-9 7 9 7V5Z")}
                    </button>
                    <span class="nle-divider" aria-hidden="true"></span>
                    <button type="button" id={editor.then_some("preview-play")}
                        class="transport-play nle-play-btn"
                        title="Play or pause (Space)" data-tooltip="Play / Pause (Space)"
                        aria-label=move || if ui.studio.playing.get() { "Pause" } else { "Play" }
                        aria-pressed=move || ui.studio.playing.get().to_string()
                        disabled=move || disabled.get() || ui.duration().is_none_or(|d| d < 2)
                        on:click=move |_| ui.toggle_play()>
                        <Show when=move || ui.studio.playing.get() fallback=|| view! {
                            <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M8.5 5.5v13l10.5-6.5Z"/></svg>
                        }>
                            <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M7 5.5h3.5v13H7Zm6.5 0H17v13h-3.5Z"/></svg>
                        </Show>
                    </button>
                    <button type="button" id={editor.then_some("preview-stop")} class="nle-icon-btn"
                        title="Stop (S)" data-tooltip="Stop playback (S)" aria-label="Stop playback"
                        disabled=move || disabled.get()
                        on:click=move |_| ui.stop_playback()>
                        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" aria-hidden="true">
                            <rect x="6" y="6" width="12" height="12" rx="2"/>
                        </svg>
                    </button>
                    <span class="nle-divider" aria-hidden="true"></span>
                    <button type="button" class="nle-icon-btn" data-testid="next-frame"
                        title="Next frame (Right)" data-tooltip="Next frame (Right)" aria-label="Next frame"
                        disabled=move || disabled.get()
                        on:click=move |_| ui.step_frame(1)>
                        {icon_btn_svg("M18 5v14M6 5l9 7-9 7V5Z")}
                    </button>
                    <button type="button" class="nle-icon-btn"
                        title="Forward 1s (Shift+Right)" data-tooltip="Forward 1 second (Shift+Right)" aria-label="Jump forward 1 second"
                        disabled=move || disabled.get()
                        on:click=move |_| ui.step_preserving(1_000)>
                        {icon_btn_svg("M9 6l6 6-6 6")}
                        <span class="nle-btn-badge">"1"</span>
                    </button>
                    <button type="button" class="nle-icon-btn"
                        title="Forward 10s (L)" data-tooltip="Forward 10 seconds (L)" aria-label="Jump forward 10 seconds"
                        disabled=move || disabled.get()
                        on:click=move |_| ui.step_preserving(10_000)>
                        {icon_btn_svg("M3 6l8 6-8 6V6Zm10 0l8 6-8 6V6Z")}
                        <span class="nle-btn-badge">"10"</span>
                    </button>
                </div>

                <div class="nle-zone nle-zone-right">
                    <button id={editor.then_some("preview-audio")} type="button" class="preview-audio nle-icon-btn"
                        title="Mute / Unmute (M)" data-tooltip="Mute / Unmute (M)" aria-label="Preview audio"
                        aria-pressed=move || ui.studio.audio_enabled.get().to_string()
                        disabled=move || disabled.get()
                        on:click=move |_| {
                            ui.toggle_audio();
                            player_media::sync_volume(ui);
                        }>
                        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75"
                            stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                            <path d="M3 9v6h4l5 4V5L7 9Z"/>
                            <path d={move || if ui.studio.audio_enabled.get() && ui.studio.volume.get() > 0.01 {
                                "M15.5 8.5a5 5 0 0 1 0 7m3-9.5a8.5 8.5 0 0 1 0 12"
                            } else {
                                "m16 9 6 6m0-6-6 6"
                            }}/>
                        </svg>
                    </button>
                    <input id={editor.then_some("preview-volume")} class="nle-volume-slider"
                        type="range" min="0" max="100" step="1"
                        aria-label="Preview volume"
                        title=move || format!("Volume {}%", (ui.studio.volume.get() * 100.0).round() as u32)
                        disabled=move || disabled.get()
                        prop:value=move || ((ui.studio.volume.get() * 100.0).round() as u32).to_string()
                        on:input=move |e| {
                            if let Ok(pct) = event_target_value(&e).parse::<f64>() {
                                let v = (pct / 100.0).clamp(0.0, 1.0);
                                ui.studio.volume.set(v);
                                if v > 0.01 && !ui.studio.audio_enabled.get_untracked() {
                                    ui.studio.audio_enabled.set(true);
                                }
                                player_media::sync_volume(ui);
                            }
                        }/>
                    <span class="nle-speed-pill">{speed}</span>
                </div>
            </div>
        </div>
    }
}
