#[cfg(target_arch = "wasm32")]
mod dom {
    use crate::{close_modal::StudioDialog, state::Ui};
    use leptos::prelude::*;

    #[component]
    pub(crate) fn ToolsGuideModal(ui: Ui) -> impl IntoView {
        let visible = ui.studio.tools_guide_open;
        let tools: [(&str, &str); 8] = [
            (
                "Select tool (V)",
                "Click a subtitle region or exclusion on the video frame to select it, drag inside to move it, or drag any of the 8 handles to resize. Hold Shift to keep proportions or Alt to resize from the center.",
            ),
            (
                "Region tool (R) & Exclude (E)",
                "Drag directly on the video frame to draw a new subtitle box. Press E or enable Exclude region to draw an exclusion mask that hides logos, watermarks, or tickers from OCR.",
            ),
            (
                "Hand tool (H)",
                "Pan smoothly around a zoomed video frame. You can also hold the middle mouse button with any tool active.",
            ),
            (
                "Zoom tool (Z / Alt+Z)",
                "Click to zoom in, hold Alt and click to zoom out (the magnifier cursor switches between + and −), or drag left/right for scrubby zoom. Ctrl+Wheel zooms around the cursor.",
            ),
            (
                "Fit (Ctrl+0) & Safe Guides (G)",
                "Fit resets zoom to 100% and centers the video frame in the stage. Guides toggles action-safe (5%), title-safe (10%), center crosshair, and active region edge guides.",
            ),
            (
                "Rulers & Dragged Guides (Ctrl+R)",
                "Show pixel, mm, cm, in, pt, pc, or % rulers. Drag from the top or left ruler onto the frame to place reusable snap guides; double-click a guide to remove it.",
            ),
            (
                "Timeline & 1-Frame Zoom",
                "Click or drag the CTI playhead horizontally on the ruler to scrub. Drag vertically down/up on the ruler to scrub-zoom straight down to single-frame detail (HH:MM:SS:FF). The zoom slider and +/- buttons anchor around the CTI.",
            ),
            (
                "Timed Regions & Exclusions",
                "Every region and exclusion can stay active for the whole video or only during a Start–End window. Use In=CTI / Out=CTI / All in the right panel, or drag region bars (R1, E1) inside the timeline.",
            ),
        ];
        view! {
            <StudioDialog id="tools-guide-modal" label="tools-guide-title" role="dialog"
                visible=visible on_cancel=move || visible.set(false)>
                <h2 id="tools-guide-title">"Tools & workflow guide"</h2>
                <p class="hint">"Every tool works with both mouse and keyboard. Open Edit → Preferences (Ctrl+,) to pick your accent theme, scratch folders, and GPU decoding options."</p>
                <div class="guide-grid">
                    {tools.into_iter().map(|(title, body)| view! {
                        <article class="guide-card">
                            <h4>{title}</h4>
                            <p>{body}</p>
                        </article>
                    }).collect_view()}
                </div>
                <p class="hint">"Full reference: docs/tools-guide.md · Supported formats include MP4, MKV, MOV, WebM, AVI, TS, FLV, GIF, APNG, and animated WebP."</p>
                <div class="dialog-actions">
                    <button type="button" autofocus on:click=move |_| visible.set(false)>"Close"</button>
                </div>
            </StudioDialog>
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub(crate) use dom::ToolsGuideModal;
