use crate::{helpers, player_media, state::Ui};
use leptos::prelude::*;

fn icon_btn_svg(path: &'static str) -> impl IntoView {
    view! {
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75"
            stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d=path/>
        </svg>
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

    view! {
        <div class="transport nle-transport" dir="ltr" role="region" aria-label="Video playback controls">
            <div class="transport-scrub nle-scrub-row">
                <output class="nle-timecode mono" aria-label="Current playback time">
                    {move || helpers::time_label(ui.time.get())}
                </output>
                <div class="transport-scrub-wrap nle-scrub-wrap" style=move || timeline_style.get()>
                    <div class="nle-scrub-range-band" aria-hidden="true"></div>
                    <div class="nle-scrub-progress" aria-hidden="true"></div>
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
                        on:pointermove=move |e| hover.move_to(ui, e, timeline)
                        on:pointerleave=move |_| hover.leave()
                        on:pointercancel=move |_| {
                            let resume = was_playing.get_untracked();
                            was_playing.set(false);
                            if ui.studio.scrubbing.get_untracked() {
                                ui.seek_preserving(ui.time.get_untracked(), resume);
                            }
                            hover.leave();
                        }
                        on:blur=move |_| hover.leave()/>
                    {hover.view(editor)}
                </div>
                <span class="nle-duration mono" aria-label="Video duration">{duration_label}</span>
                <Show when={move || editor && rotation_deg().abs() > 0.05}>
                    <button type="button" id="preview-rotation-reset" class="nle-rotation-pill mono"
                        title="Reset canvas rotation to 0 degrees (double-click Rotate View Tool)"
                        on:click=move |_| ui.edit_extract(|c| c.rotation_deg = 0.0)>
                        {move || crate::rotate_tool::format_angle(rotation_deg())}
                        <span aria-hidden="true">" ×"</span>
                    </button>
                </Show>
            </div>

            <div class="nle-controls-row" role="group" aria-label="Playback transport">
                <div class="nle-btn-group">
                    <button type="button" class="nle-icon-btn" title="Jump back 10 seconds (J)" aria-label="Jump back 10 seconds"
                        disabled=move || disabled.get()
                        on:click=move |_| ui.step_preserving(-10_000)>
                        {icon_btn_svg("M11 19l-9-7 9-7v14Zm11 0l-9-7 9-7v14Z")}
                        <span class="nle-btn-sub">"10s"</span>
                    </button>
                    <button type="button" class="nle-icon-btn" title="Jump back 1 second (Shift+Left)" aria-label="Jump back 1 second"
                        disabled=move || disabled.get()
                        on:click=move |_| ui.step_preserving(-1_000)>
                        {icon_btn_svg("M15 18l-6-6 6-6")}
                        <span class="nle-btn-sub">"1s"</span>
                    </button>
                    <button type="button" class="nle-icon-btn" data-testid="previous-frame"
                        title="Previous frame (Left)" aria-label="Previous frame"
                        disabled=move || disabled.get()
                        on:click=move |_| ui.step_frame(-1)>
                        {icon_btn_svg("M6 5v14M19 5l-9 7 9 7V5Z")}
                    </button>
                </div>

                <div class="nle-btn-group nle-primary-group">
                    <button type="button" id={editor.then_some("preview-play")}
                        class="transport-play nle-play-btn"
                        title="Play or pause (Space)"
                        aria-label=move || if ui.studio.playing.get() { "Pause" } else { "Play" }
                        aria-pressed=move || ui.studio.playing.get().to_string()
                        disabled=move || disabled.get() || ui.duration().is_none_or(|d| d < 2)
                        on:click=move |_| ui.toggle_play()>
                        <Show when=move || ui.studio.playing.get() fallback=|| view! {
                            <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M7 4.5v15l12.5-7.5Z"/></svg>
                            <span>"Play"</span>
                        }>
                            <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M7 5h3.5v14H7Zm6.5 0H17v14h-3.5Z"/></svg>
                            <span>"Pause"</span>
                        </Show>
                    </button>
                    <button type="button" id={editor.then_some("preview-stop")} class="nle-icon-btn" title="Stop playback (S)" aria-label="Stop playback"
                        disabled=move || disabled.get()
                        on:click=move |_| ui.stop_playback()>
                        <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><rect x="6" y="6" width="12" height="12" rx="1.5"/></svg>
                    </button>
                </div>

                <div class="nle-btn-group">
                    <button type="button" class="nle-icon-btn" data-testid="next-frame"
                        title="Next frame (Right)" aria-label="Next frame"
                        disabled=move || disabled.get()
                        on:click=move |_| ui.step_frame(1)>
                        {icon_btn_svg("M18 5v14M5 5l9 7-9 7V5Z")}
                    </button>
                    <button type="button" class="nle-icon-btn" title="Jump forward 1 second (Shift+Right)" aria-label="Jump forward 1 second"
                        disabled=move || disabled.get()
                        on:click=move |_| ui.step_preserving(1_000)>
                        {icon_btn_svg("M9 6l6 6-6 6")}
                        <span class="nle-btn-sub">"1s"</span>
                    </button>
                    <button type="button" class="nle-icon-btn" title="Jump forward 10 seconds (L)" aria-label="Jump forward 10 seconds"
                        disabled=move || disabled.get()
                        on:click=move |_| ui.step_preserving(10_000)>
                        {icon_btn_svg("M2 5l9 7-9 7V5Zm11 0l9 7-9 7V5Z")}
                        <span class="nle-btn-sub">"10s"</span>
                    </button>
                </div>

                {editor.then(|| view! {
                    <div class="nle-btn-group nle-mark-group">
                        <button type="button" id="set-start" class="nle-text-btn" title="Mark timeline In (I)"
                            disabled=move || disabled.get()
                            on:click=move |_| ui.mark_range(false)>"[ In"</button>
                        <button type="button" id="set-end" class="nle-text-btn" title="Mark timeline Out (O)"
                            disabled=move || disabled.get()
                            on:click=move |_| ui.mark_range(true)>"Out ]"</button>
                    </div>
                })}

                <div class="nle-btn-group nle-audio-group">
                    <button id={editor.then_some("preview-audio")} type="button" class="preview-audio nle-icon-btn"
                        title="Mute or unmute (M)" aria-label="Preview audio"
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
                    {speed}
                </div>
            </div>
        </div>
    }
}
