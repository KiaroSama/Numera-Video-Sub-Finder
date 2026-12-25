# Tools & Workflow Guide

Numera Video Sub Finder keeps every canvas tool, timeline action, and preference reachable from both the mouse and the keyboard. You can also open this reference inside the app from **Help → Tools & workflow guide** (`Shift+F1`).

## Canvas Tools (Left Dock)

| Tool | Shortcut | How to use it |
| --- | --- | --- |
| **Select** | `V` | Click any subtitle region (`R1`, `R2`, …) or exclusion box (`E1`, …) to select it. Drag inside to move it, or drag any of the 8 edge/corner handles to resize. Hold `Shift` to preserve aspect ratio, or `Alt` to resize from the center. |
| **Region** | `R` | Drag across the video frame to draw a new subtitle OCR region. Press `E` (or check **Exclude region**) to draw an exclusion mask instead so watermarks, logos, and tickers are ignored. |
| **Hand** | `H` | Drag to pan across a zoomed video frame. You can also pan with the middle mouse button from any tool. |
| **Zoom** | `Z` | Click to zoom in (`+` inside the magnifier cursor), hold `Alt` and click to zoom out (`−` inside the magnifier cursor), or drag horizontally for scrubby zoom. `Ctrl+Wheel` zooms toward the pointer. |
| **Fit** | `Ctrl+0` | Resets zoom to 100%, recenters the video frame, and briefly confirms the reset with a HUD readout. |

## Stage Guides, Rulers & Empty Stage

- **Clickable empty stage:** When no video is loaded, click anywhere inside the empty preview frame to open the native file picker, or drag and drop videos/folders directly onto the window.
- **Guides (`G`):** Toggles action-safe (5%), title-safe (10%), center crosshair markers, active region edge guides, and dragged ruler guides.
- **Rulers (`Ctrl+R`):** Displays rulers in `px`, `mm`, `cm`, `in`, `pt`, `pc`, or `%`. Drag from the top or left ruler onto the frame to create snap guides; double-click a guide to remove it.
- **Program metadata:** The top-right bar next to the video filename shows resolution, frame rate (`fps`), and codec.

## Virtualized 1-Frame Timeline

- **CTI Playhead scrubbing:** Click or drag horizontally on the timeline ruler or the CTI cap to scrub smoothly across the video.
- **Vertical drag scrub-zoom:** Press on the ruler or CTI cap and drag **down** to zoom in toward single-frame precision (`HH:MM:SS:FF` ticks), or drag **up** to zoom back out toward Fit.
- **CTI-anchored zoom:** The zoom slider (`0–1000` logarithmic scale), `−`/`+` buttons, `Ctrl`/`Alt`+Wheel, and `+`/`−` keys all keep the CTI pinned in place while zooming.
- **Vertical resize:** Drag the horizontal divider beneath the video stage upward to expand the timeline workspace into the freed space.
- **OCR segments (`V` / `C`):** Use **Mark In** (`I`) and **Mark Out** (`O`) then **Add I/O range** to create clips. Switch to **Razor (`C`)** to split clips; toggle **OCR enabled** or **Invert colors** per clip.

## Timed Regions & Exclusions

Every subtitle region (`R1..R8`) and exclusion (`E1..E32`) supports an optional active time window (`start_ms..end_ms`):

1. Select a region card in the right-hand **Recognition** panel.
2. Enter **Start (ms)** and **End (ms)**, or click **In=CTI**, **Out=CTI**, or **All** (whole video).
3. Inactive regions dim to a dotted outline in Preview at the current playhead time and appear as dedicated `R1`/`E1` bars inside the timeline.
4. From the CLI, append `@start_ms..end_ms` to any `--roi` or `--exclude` value (for example `--roi 0.05,0.72,0.9,0.2@10000..45000`). Open-ended windows like `@10000..` or `@..45000` are also supported.

## Preferences & Accent Themes

Open **Edit → Preferences…** (`Ctrl+,`) to configure:

- **General & Theme:** Switch between Dark and Light modes and pick a 100% cohesive accent theme — **Numera Crimson** (default) or **ArtCraft Blue**.
- **Folders & Cache:** Set Premiere-style default folders for Projects, Temp, Preview & Cache, and Exports, reset to portable defaults, or clear temp & cache files.
- **GPU & Performance:** Toggle hardware video decoding (CUDA/NVDEC/D3D11VA/VideoToolbox/VAAPI; animated GIF, APNG, and WebP always decode on CPU for frame accuracy) and strict GPU verification for OCR extraction.
- **Updates:** Check GitHub Releases on demand (also available from **Help → Check for updates**).

## Language Packs

Open **Models → Additional language packs** to install, verify, import, export, or **Remove** any installed optional `.traineddata` pack. The CLI mirrors every operation via `nvsf languages list|install|verify|import|export|remove`.

## Supported Media Formats

Numera Video Sub Finder supports 30 video and animated image extensions: `mp4`, `mkv`, `mov`, `avi`, `webm`, `m4v`, `ts`, `mts`, `m2ts`, `mpg`, `mpeg`, `wmv`, `flv`, `f4v`, `ogv`, `ogg`, `3gp`, `3g2`, `vob`, `asf`, `divx`, `xvid`, `mxf`, `rm`, `rmvb`, `nut`, `y4m`, `gif`, `apng`, and `webp`. Run `nvsf formats` from the CLI to inspect the full list as JSON.
