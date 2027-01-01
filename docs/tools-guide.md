# Tools & Workflow Guide

Numera Video Sub Finder keeps every canvas tool, timeline action, and preference reachable from both the mouse and the keyboard. You can also open this reference inside the app from **Help → Tools & workflow guide** (`Shift+F1`).

## Canvas Tools (Left Dock)

| Tool | Shortcut | How to use it |
| --- | --- | --- |
| **Select Tool** | `V` | Click any subtitle region (`R1`, `R2`, …) or exclusion box (`E1`, …) to select it. Drag inside to move it, or drag any of the 8 edge/corner handles to resize. Hold `Shift` to preserve aspect ratio, or `Alt` to resize from the center. |
| **Region Tool** | `R` | Drag across the video frame to draw a new subtitle OCR region. Press `E` (or check **Exclude region**) to draw an exclusion mask instead so watermarks, logos, and tickers are ignored. |
| **Hand Tool** | `H` | Drag to pan across a zoomed video frame. Double-click to Fit View. Hold down `300 ms`, right-click, or click the corner triangle to switch to **Rotate View Tool** (`Shift+R`). You can also pan with the middle mouse button from any tool. |
| **Zoom Tool** | `Z` | Click to zoom in (`+` inside the magnifier cursor), hold `Alt` and click to zoom out (`−` inside the magnifier cursor), or drag horizontally for scrubby zoom. Clicking the empty pasteboard zooms around the frame center. `Ctrl+Wheel` zooms toward the pointer. |
| **Fit View Tool** | `Ctrl+0` | Resets zoom to 100%, recenters the video frame, and briefly confirms the reset with a HUD readout. |

## Stage Guides, Rulers & Empty Stage

- **Clickable empty stage:** When no video is loaded, click anywhere inside the empty preview frame to open the native file picker, or drag and drop videos/folders directly onto the window.
- **Photoshop-style Guides (`G`):** Toggles action-safe (5%), title-safe (10%), center crosshair markers, active region edge guides, and dragged full-viewport guides that span the frame and pasteboard. Drag from **any of the four viewport edges** (top, bottom, left, right) to create a guide, or use **View → New Horizontal Guide / New Vertical Guide**.
- **Magnetic Snapping:** Toggle **Snap to Guides** in **View** or **Edit → Preferences → Workspace & Guides**. Hold `Ctrl` while dragging to temporarily bypass snapping.
- **Rulers (`Ctrl+R`):** Displays rulers in `px`, `mm`, `cm`, `in`, `pt`, `pc`, or `%`. Double-click a guide to remove it.
- **Program metadata:** The top-right bar next to the video filename shows resolution, frame rate (`fps`), and codec.

## Virtualized 1-Frame Timeline

- **High-contrast Blue CTI:** Uses a thick `#00D4FF` (dark surfaces) or `#0057D9` (light surfaces) needle and pentagon cap with a contrast halo so it stands out clearly against video frames and crimson clips.
- **Axis-locked CTI scrub vs. zoom:** Dragging horizontally scrubs smoothly across frames without accidentally zooming. Steeper vertical drags engage gentle scrub-zoom (down to zoom in toward `HH:MM:SS:FF`, up to zoom out toward Fit).
- **Center-on-zoom & Follow CTI:** Zooming automatically centers the CTI inside the timeline. Toggle **Follow CTI** on the timeline bar (or in Preferences) to auto-scroll the viewport as playback advances.
- **Vertical resize:** Drag the horizontal divider beneath the video stage upward to expand the timeline workspace into the freed space.
- **OCR segments & layers (`V` / `C`):** Use **Mark In** (`I`) and **Mark Out** (`O`) then **Add I/O range** to create clips, or click **+ Region Layer** / **+ Exclusion** to add timed layers directly on the timeline. Switch to **Razor Tool (`C`)** to split clips; toggle **OCR enabled** or **Invert colors** per clip.

## Timed Regions & Exclusions

Every subtitle region (`R1..R8`) and exclusion (`E1..E32`) supports an optional active time window (`HH:MM:SS.mmm`):

1. Select a region card in the right-hand **Recognition** panel.
2. Enter **Start** and **End** as `HH:MM:SS.mmm`, `MM:SS`, `12.5s`, or raw milliseconds, or click **In = CTI**, **Out = CTI**, or **Full video**.
3. Inactive regions dim to a dotted outline in Preview at the current playhead time and appear as dedicated `R1`/`E1` bars inside the timeline.
4. From the CLI, append `@start..end` to any `--roi` or `--exclude` value (for example `--roi 0.05,0.72,0.9,0.2@10000..45000` or `@00:01:30.000..00:02:00.000`). Open-ended windows like `@10000..` or `@..45000` are also supported.

## Preferences, Surfaces, Palettes & Typography

Open **Edit → Preferences…** (`Ctrl+,`) to configure the 2-column workspace dialog:

- **Appearance:** Choose from 6 surfaces (`Obsidian`, `Midnight`, `Dark`, `Slate`, `Silver`, `Light`), 8 palettes (`Graphite`, `Nord`, `Tokyo Night`, `Catppuccin`, `Dracula`, `Rosé Pine`, `Warm`, `High Contrast`) plus a custom `#RRGGBB` palette builder, 8 WCAG AA accents (`Crimson`, `Cobalt`, `Emerald`, `Amber`, `Violet`, `Cyan`, `Coral`, `Gold`), and adjustable UI font size (`12–18 px`) backed by static hinted fonts (`Inter`, `JetBrains Mono`, `Vazirmatn`). Defaults follow your OS light/dark theme on first launch.
- **Workspace & Guides:** Toggle **Start maximized**, **Snap to guides**, **Follow CTI during playback**, and the default ruler unit.
- **Folders & Cache:** Set default folders for Projects, Temp, Preview & Cache, and Exports (displayed without Windows `\\?\` prefixes), reset to portable defaults, or clear temp & cache files.
- **GPU & Performance:** Toggle hardware video decoding (CUDA/NVDEC/D3D11VA/VideoToolbox/VAAPI; animated GIF, APNG, and WebP always decode on CPU for frame accuracy) and strict GPU verification for OCR extraction.
- **Updates:** Check GitHub Releases on demand (also available from **Help → Check for updates**).
- **Donate & GitHub:** Open **Help → Donate** to copy any wallet address matching the official README table or click the official repository link (`https://github.com/KiaroSama/Numera-Video-Sub-Finder`) to open it in your default browser. The same link is available under **Help → GitHub Repository** and **Help → About**.

## Language Packs (123 A–Z ISO Languages)

Open **Models → Additional language packs** or use the right-hand **Subtitle language** searchable dropdown, sorted alphabetically by clean English name with unique ISO 639-1 / BCP-47 codes and native names. The CLI mirrors every operation via `nvsf languages list|install|verify|import|export|remove`.

## Supported Media Formats

Numera Video Sub Finder supports 30 video and animated image extensions: `mp4`, `mkv`, `mov`, `avi`, `webm`, `m4v`, `ts`, `mts`, `m2ts`, `mpg`, `mpeg`, `wmv`, `flv`, `f4v`, `ogv`, `ogg`, `3gp`, `3g2`, `vob`, `asf`, `divx`, `xvid`, `mxf`, `rm`, `rmvb`, `nut`, `y4m`, `gif`, `apng`, and `webp`. Run `nvsf formats` from the CLI to inspect the full list as JSON.
