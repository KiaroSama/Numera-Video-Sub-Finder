# Numera Video Sub Finder User Guide (0 to 100)

This guide walks through every part of Numera Video Sub Finder v1.0.0, from installing the app and setting up GPU acceleration to drawing subtitle regions, editing the timeline, reviewing OCR output, exporting files, and automating batch jobs from the terminal.

## 1. What the app does

Numera Video Sub Finder extracts burned-in (hardcoded) subtitles from video files completely offline. It reads frames using native FFmpeg decoding, detects text regions with RapidOCR/ONNX Runtime, recognizes text with Tesseract or downloaded language packs, and exports clean `SRT`, `ASS`, `VTT`, or `TXT` files.

### Understanding `OCR1` vs `R1` / `R2` on the timeline

- **`OCR1` (Scan window):** The global time track that controls *when* extraction runs and *how* frames are processed. Split `OCR1` to mark intros, outros, or ad breaks as **Skip**, or toggle **Invert** on segments with dark text over bright backgrounds.
- **`R1`, `R2` (Spatial subtitle boxes) & `E1`, `E2` (Exclusion boxes):** These lanes control *where* on the video frame OCR looks. Each box is either **Box · Full** (active across the entire video) or **Box · Timed** (active only between the start and end handles you drag on the timeline).

## 2. System requirements & GPU acceleration

- **Operating systems:** 64-bit Windows 10/11 (x64 or ARM64) or 64-bit Linux (x64 or ARM64, `glibc 2.35+` / Ubuntu 22.04+).
- **CPU fallback:** Always works out of the box with zero GPU drivers required.
- **Windows DirectML:** Bundled in standard Windows desktop and CLI packages (`DirectML.dll`) for AMD, Intel, and NVIDIA GPUs.
- **Windows CUDA 13 + cuDNN 9 (optional fast path):** Use the `windows-x64` CUDA variant when you have an NVIDIA GPU with CUDA 12/13 and cuDNN 9 installed. The app automatically discovers CUDA and cuDNN folders from `PATH` and the Windows Registry. Run `nvsf doctor` to verify which provider is active.

## 3. Installation & updates

### Windows
- **MSI Installer:** Supports choosing any custom install directory (`WixUI_InstallDir`), registers `.nvsf` project files, adds the CLI directory to your user `PATH`, and installs a dedicated uninstaller (`uninstall.exe`) registered in Control Panel / Installed Apps.
- **Portable archive (`.zip`):** Extract anywhere and run `numera-video-sub-finder.exe` (GUI) or `Numera-Video-Sub-Finder-cli.exe` / `nvsf.cmd` (CLI).

### Linux
- **AppImage:** Download `Numera.Video.Sub.Finder_1.0.0_amd64.AppImage` (or `aarch64`), run `chmod +x`, and launch. Built-in update info and matching `.zsync` files work with **AppImageUpdate** for delta updates.
- **Packages & tarball:** `.deb`, `.rpm`, and `.tar.gz` archives are published alongside checksums in `SHA256SUMS.txt`.

### Terminal command (`nvsf`)
Every release ships the CLI executable named `Numera-Video-Sub-Finder-cli` plus a short `nvsf` wrapper (`nvsf.cmd` on Windows, `nvsf` on Linux). Run `nvsf --version` or `nvsf doctor` to confirm setup.

## 4. First launch & appearance

The window opens maximized by default with a custom frameless title bar (`File`, `Edit`, `View`, `Tools`, `Help`) and follows your OS light/dark preference on first launch.

Open **Edit → Preferences…** (`Ctrl+,`) to customize:
- **Surfaces:** `Obsidian`, `Midnight`, `Dark`, `Slate`, `Silver`, `Light`.
- **Palettes:** `Graphite`, `Nord`, `Tokyo Night`, `Catppuccin`, `Dracula`, `Rosé Pine`, `Warm`, `High Contrast`, or **Custom Hex** (the `#RRGGBB` color pickers appear only when **Custom Hex** is selected).
- **Accents & font size:** 8 WCAG AA accents and scalable UI font size (`12–18 px`) backed by static hinted typography (`Inter`, `JetBrains Mono`, `Vazirmatn`).
- **Discard changes:** Editing settings shows **Discard changes** beside **Save changes** so you can revert live previews in the current session without touching saved defaults. Closing the dialog or pressing `Esc` with unsaved edits reverts the preview automatically.
- **GPU preference:** Toggle **Prefer the high-performance discrete GPU (Windows)** under **GPU & Performance** (synced with `nvsf preferences set --prefer-high-performance-gpu true|false`). Note: because the desktop window uses WebView2 (`msedgewebview2.exe`), NVIDIA's automatic game overlay may not pop up even when OCR and video decoding run on the RTX GPU. Check **Help → About** to see the active `Graphics:` renderer.
- **Guides:** Toggle magnetic snapping (`Snap to Guides`, on by default) and choose custom guide colors. Guides save directly inside `.nvsf` projects.

## 5. Opening a video & protecting work

1. Click **Open video** (`Ctrl+O`), drag a video onto the window, or drop a folder/multiple videos to add them to **Queue**.
2. Use **File → Save project** (`Ctrl+S`) or **Save project as** (`Ctrl+Shift+S`) to write a `.nvsf` project file.
3. Closing a window with unsaved edits prompts you to save, discard, or return so raw-video work is never lost accidentally.

## 6. Studio canvas tools & navigation

The left tools rail can be resized (`48–168 px`) and supports keyboard arrow navigation:
- **Select Tool (`V`):** Move, resize, and select existing `R`/`E` boxes. Hold `Shift` to lock aspect ratio or `Alt` to resize from center.
- **Region Tool (`R`):** Drag directly on the video frame to draw a new subtitle box (or an exclusion box when Exclusion mode is enabled).
- **Hand Tool (`H`) & Rotate View Tool (`Shift+R`):** Pan across zoomed frames with Hand Tool. Double-click Hand Tool (or the canvas with Hand active) to Fit View. **Hold down** on the Hand button for `300 ms`, right-click it, or click the small corner triangle inside the button to open the flyout and switch to **Rotate View Tool** (rotate tilted/vertical subtitle videos cleanly; double-click to reset to `0°`). Tooltips pause for `600 ms` on hover, hand off immediately when moving across adjacent controls, and stay hidden while a flyout is open.
- **Zoom Tool (`Z`):** Click to zoom in (`1%` to `10000%`), drag horizontally for Scrubby Zoom, or hold `Alt` to zoom out without losing the cursor. Double-click the **Zoom** dropdown (or press `F2`) to type an exact percentage (`250`, `250%`, `12.5`, or `fit`).
- **Fit View Tool (`Ctrl+0`):** Reset zoom and pan to frame the entire video.

### Rulers & 4-edge magnetic guides
Press `Ctrl+R` to show rulers (click the corner unit button to cycle `px`, `mm`, `cm`, `in`, `pt`, `pc`, `%`). Drag guides in from the top, bottom, left, or right edge across the full viewport and pasteboard. Region edges snap to guides automatically unless you hold `Ctrl` or disable **Snap to Guides** in Preferences.

## 7. Automatic region suggestion

Click **Suggest subtitle regions** in the Extract inspector. The detector samples up to 16 downscaled frames across the video (`5%–95%`) within a wall-time budget so long 720p videos finish cleanly, filters static corner logos, tall broadcast channel bugs, and wide top-edge banners, clusters horizontal and vertical bands with per-moment coverage-histogram bounds, merges stacked lower-zone lines into one box, drops overlapping or off-center clutter, verifies top candidates with up to two subtitle-shaped OCR crops per band, and selects `R1` automatically so you can inspect or adjust its handles immediately.

## 8. Player transport & editable timecodes

- **Raised two-row transport deck:** Scrub row on top with hover time bubble and expanding track; controls row below with bordered editable timecode / duration, **Mark In (`[ In` / `I`)** and **Mark Out (`Out ]` / `O`)** with timestamps, centered circular **Play/Pause (`Space`)**, Stop (`S`), frame/1s/10s step buttons, Mute (`M`), 96 px Volume slider, and Speed selector.
- **Jump to any timecode:** Click either the player timecode or the timeline timecode, type `HH:MM:SS.mmm`, `MM:SS`, `12.5s`, or raw milliseconds, and press `Enter`. Playback state is preserved automatically when scrubbing or jumping.

## 9. Editing the timeline

- **Click anywhere** on the timeline ruler or open lane to move the CTI (`Blue` playhead).
- **Zoom anchored at CTI:** Use the zoom slider or `+`/`−` controls. Double-click the `{zoom}× · Fit` readout to type a zoom factor (`2`, `2x`, `250%`, or `fit`). Toggle **Follow CTI** to auto-scroll during playback.
- **Compact track headers:** Hover `V1`, `OCR1`, or `R1` to read each track's description without cluttering the header lane.
- **Split / Skip / Invert:** Switch to **Razor (`C`)** to show the slice blade cursor and hover cut line, then click any `OCR1` clip (or the default whole-range window) to split it at the snapped pointer time (always snapping within `8 px` of the CTI). Mark intros/credits as **Skip**, or toggle **Invert** for light-background scenes.
- **Timed region layers:** Click **+ Region Layer** or **+ Exclusion**, then drag the bar or its trim handles to restrict OCR to a specific window.

## 10. Languages, models & extraction

1. Open the searchable **Subtitle language** picker and **Language pack** picker (160 packs, sorted alphabetically with instant filtering).
2. Download or import offline model bundles from **Models** if needed.
3. Click **Start extraction** and monitor progress in the live log and status bar.

## 11. Reviewing cues & exporting

Switch to **Review** (`Ctrl+3`) to inspect cue text, timestamps, confidence, and source frame crops. Use QC filters (`All`, `Unreviewed`, `Uncertain`, `Edited`) and undo/redo (`Ctrl+Z` / `Ctrl+Y`).

Export from **File → Export subtitles** or via CLI:
- Formats: `srt`, `ass`, `vtt`, `txt`.
- Multi-region export modes: `combined` (single file), `per-region` (one file per region labeled with its timeline ID), or `both`.

```powershell
# Inspect GPU/CPU providers and discovered CUDA/cuDNN paths
nvsf doctor

# Extract subtitles from a video with explicit rotation
nvsf extract "input.mp4" -o "output.srt" --lang en --rotation-deg -90

# Export a saved project both combined and per-region
nvsf export "project.nvsf" "output.srt" --format srt --region-export both
```

## 12. Batch queue & troubleshooting

- **Queue (`Ctrl+2`):** Add multiple videos or entire folders in the GUI or with `nvsf queue add`, `nvsf queue list`, and `nvsf queue clear`.
- **Donate & links:** Open **Help → Donate** to copy any project wallet address or open the GitHub repository directly.
- **Logs & support:** Open `data/logs/` next to the portable executable (or your app data directory for MSI/Linux installs) to inspect timestamped `[DESKTOP]`, `[DECODE]`, and `[JOB]` logs. Run `nvsf doctor` before filing an issue on GitHub.


## What Changed in v1.0.0

- **Next.js + TypeScript + Tauri v2 Desktop Studio:** Replaced the older WASM UI with a fast static-exported Next.js frontend styled with Tailwind CSS v4, self-hosted `Inter` and `Vazirmatn` fonts, unslashed tabular lining numerals for all timecodes and ruler ticks, and zero-overhead pointer dragging and scrubbing.
- **Native `wgpu` Preview Surface (DX12 / Vulkan):** Decoded video frames render directly on the GPU inside the main executable (`Numera Video Sub Finder.exe`) beneath a transparent stage cutout. This removes PNG encode/decode bottlenecks during arrow-key stepping and enables native hardware overlay detection (including NVIDIA Overlay `Alt+Z`).
- **Decoded GOP Ring Buffer:** Holding Left or Right arrow keys steps smoothly through a bounded 180-frame / 256 MiB cache without flushing FFmpeg.
- **GPU Spatiotemporal Multi-Region Suggest:** `Suggest subtitle regions` uses one persistent hardware-accelerated decode session plus GPU ONNX detection and batched OCR verification, emitting timed `start_ms..end_ms` regions only during active subtitle intervals (merging brief pauses under 6 seconds and leaving subtitle-free scenes empty).
- **UI Fixes:** Redesigned transport icons without overlapping digits, custom dropdowns that suppress hover tooltips while open, double-click zoom edits pre-filled with the live numeric percentage (never `fit`), solid Photoshop-style bottom-right sub-tool triangle on Hand Tool, bottom-center stage toasts that never cover metadata, and reliable Light/Dark theme switching.
