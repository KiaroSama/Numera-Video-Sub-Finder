# Numera Video Sub Finder User Guide (0 to 100)

This guide walks through every part of Numera Video Sub Finder v0.9.6, from installing the app and setting up GPU acceleration to drawing subtitle regions, editing the timeline, reviewing OCR output, exporting files, and automating batch jobs from the terminal.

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
- **AppImage:** Download `Numera.Video.Sub.Finder_0.9.6_amd64.AppImage` (or `aarch64`), run `chmod +x`, and launch. Built-in update info and matching `.zsync` files work with **AppImageUpdate** for delta updates.
- **Packages & tarball:** `.deb`, `.rpm`, and `.tar.gz` archives are published alongside checksums in `SHA256SUMS.txt`.

### Terminal command (`nvsf`)
Every release ships the CLI executable named `Numera-Video-Sub-Finder-cli` plus a short `nvsf` wrapper (`nvsf.cmd` on Windows, `nvsf` on Linux). Run `nvsf --version` or `nvsf doctor` to confirm setup.

## 4. First launch & appearance

The window opens maximized by default with a custom frameless title bar (`File`, `Edit`, `View`, `Tools`, `Help`) and follows your OS light/dark preference on first launch.

Open **Edit → Preferences…** (`Ctrl+,`) to customize:
- **Surfaces:** `Obsidian`, `Midnight`, `Dark`, `Slate`, `Silver`, `Light`.
- **Palettes:** `Graphite`, `Nord`, `Tokyo Night`, `Catppuccin`, `Dracula`, `Rosé Pine`, `Warm`, `High Contrast`, or your own `#RRGGBB` custom palette.
- **Accents & font size:** 8 WCAG AA accents and scalable UI font size (`12–18 px`) backed by static hinted FilmCraft typography (`Inter`, `JetBrains Mono`, `Vazirmatn`).
- **Guides:** Toggle magnetic snapping (`Snap to Guides`, on by default) and choose custom guide colors. Guides save directly inside `.nvsf` projects.

## 5. Opening a video & protecting work

1. Click **Open video** (`Ctrl+O`), drag a video onto the window, or drop a folder/multiple videos to add them to **Queue**.
2. Use **File → Save project** (`Ctrl+S`) or **Save project as** (`Ctrl+Shift+S`) to write a `.nvsf` project file.
3. Closing a window with unsaved edits prompts you to save, discard, or return so raw-video work is never lost accidentally.

## 6. Studio canvas tools & navigation

The left tools rail can be resized (`48–168 px`) and supports keyboard arrow navigation:
- **Select Tool (`V`):** Move, resize, and select existing `R`/`E` boxes. Hold `Shift` to lock aspect ratio or `Alt` to resize from center.
- **Region Tool (`R`):** Drag directly on the video frame to draw a new subtitle box (or an exclusion box when Exclusion mode is enabled).
- **Hand Tool (`H`) & Rotate View Tool (`Shift+R`):** Pan across zoomed frames with Hand Tool. Double-click Hand Tool (or the canvas with Hand active) to Fit View. **Hold down** on the Hand button for `300 ms`, right-click it, or click the small corner triangle to switch to **Rotate View Tool**, rotate tilted/vertical subtitle videos cleanly, and double-click to reset to `0°`.
- **Zoom Tool (`Z`):** Click to zoom in (`1%` to `10000%`), drag horizontally for Scrubby Zoom, or hold `Alt` to zoom out without losing the cursor.
- **Fit View Tool (`Ctrl+0`):** Reset zoom and pan to frame the entire video.

### Rulers & 4-edge magnetic guides
Press `Ctrl+R` to show rulers (click the corner unit button to cycle `px`, `mm`, `cm`, `in`, `pt`, `pc`, `%`). Drag guides in from the top, bottom, left, or right edge across the full viewport and pasteboard. Region edges snap to guides automatically unless you hold `Ctrl` or disable **Snap to Guides** in Preferences.

## 7. Automatic region suggestion

Click **Suggest subtitle regions** in the Extract inspector. The detector samples 16 frames across the video (`5%–95%`), strips static corner logos and tall broadcast channel bugs, clusters text with trimmed percentile bounds (`p10..p90`), removes overlapping duplicate bands, and verifies the top candidates with OCR. Review the proposed boxes and tweak edges if your source has unusual layout changes.

## 8. Player transport & editable timecodes

- **Sleek 3-zone transport deck:** Left holds **Mark In (`[ In` / `I`)** and **Mark Out (`Out ]` / `O`)**; center holds `-10s`, `-1s`, Previous Frame, Play/Pause (`Space`), Stop (`S`), Next Frame, `+1s`, and `+10s`; right holds Mute (`M`), Volume slider, and Speed selector.
- **Jump to any timecode:** Click either the player timecode or the timeline timecode, type `HH:MM:SS.mmm`, `MM:SS`, `12.5s`, or raw milliseconds, and press `Enter`. Playback state is preserved automatically when scrubbing or jumping.

## 9. Editing the timeline

- **Click anywhere** on the timeline ruler or open lane to move the CTI (`Blue` playhead).
- **Zoom anchored at CTI:** Use the zoom slider or `+`/`−` controls. Toggle **Follow CTI** to auto-scroll during playback.
- **Split / Skip / Invert:** Switch to **Razor (`C`)** or select a clip on `OCR1` and click **Split**. Mark intros/credits as **Skip**, or toggle **Invert** for light-background scenes.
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
