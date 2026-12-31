<div align="center">

<img src="assets/logo.svg" alt="Official Numera Video Sub Finder logo" width="240">

# Numera Video Sub Finder

[![CI status on main](https://img.shields.io/github/actions/workflow/status/KiaroSama/Numera-Video-Sub-Finder/verify.yml?branch=main&label=CI&style=flat-square)](https://github.com/KiaroSama/Numera-Video-Sub-Finder/actions/workflows/verify.yml)
[![Code coverage](https://img.shields.io/endpoint?url=https%3A%2F%2Fkiarosama.github.io%2FNumera-Video-Sub-Finder%2Fbadges%2Fcoverage.json&style=flat-square)](docs/validation.md)
[![Gitleaks secret scan](https://img.shields.io/github/actions/workflow/status/KiaroSama/Numera-Video-Sub-Finder/gitleaks.yml?branch=main&label=Gitleaks&style=flat-square)](https://github.com/KiaroSama/Numera-Video-Sub-Finder/actions/workflows/gitleaks.yml)
[![License GPL-3.0-or-later](https://img.shields.io/github/license/KiaroSama/Numera-Video-Sub-Finder?style=flat-square&color=2563eb)](LICENSE)
[![Latest Git tag](https://img.shields.io/github/v/tag/KiaroSama/Numera-Video-Sub-Finder?style=flat-square&color=059669&label=tag)](https://github.com/KiaroSama/Numera-Video-Sub-Finder/tags)
[![Rust 1.101.0 toolchain](https://img.shields.io/badge/rust-1.101.0-8b5cf6?style=flat-square)](rust-toolchain.toml)
[![Runs on Windows and Linux, x64 and ARM64](https://img.shields.io/badge/platform-Windows%20%7C%20Linux%20%28x64%2C%20ARM64%29-0891b2?style=flat-square)](ci/targets.json)
[![Install via MSI, portable archive, or CLI](https://img.shields.io/badge/install-MSI%20%7C%20Portable%20%7C%20CLI-0284c7?style=flat-square)](docs/installation.md)
[![Project guides](https://img.shields.io/badge/docs-project%20guides-1d4ed8?style=flat-square)](docs/architecture.md)
[![GitHub repository size](https://img.shields.io/github/repo-size/KiaroSama/Numera-Video-Sub-Finder?style=flat-square&color=ca8a04)](docs/installation.md)
[![Rust edition 2024](https://img.shields.io/badge/edition-2024-ea580c?style=flat-square)](Cargo.toml)
[![Tauri 2 desktop shell](https://img.shields.io/badge/Tauri-2-0d9488?style=flat-square)](crates/desktop/Cargo.toml)
[![Next.js TypeScript and Tauri UI](https://img.shields.io/badge/UI-Next.js%20%7C%20TypeScript-dc2626?style=flat-square)](frontend/package.json)
[![Native FFmpeg media decoding](https://img.shields.io/badge/media-FFmpeg-16a34a?style=flat-square)](vcpkg.json)
[![ONNX Runtime and Tesseract OCR](https://img.shields.io/badge/OCR-ONNX%20%7C%20Tesseract-4b5563?style=flat-square)](ci/native-lock.json)
[![Support donations](https://img.shields.io/badge/Support-donations-d04a9a?style=flat-square)](#donate)

</div>

Extract burned-in subtitles from video locally, inspect each subtitle against its source frame, and export timed SRT, WebVTT, ASS, or JSON files. Written in Rust with a Next.js/TypeScript desktop UI, Tauri 2, FFmpeg, ONNX Runtime, and Tesseract.

<p align="center">
  <img src="assets/screenshot-desktop.png" alt="Numera Video Sub Finder desktop workspace running on Windows 11" width="900">
</p>

## Features

- **Studio workspace:** Custom frameless title bar (`decorations: false`, Win32 `WS_CAPTION` stripped) with dynamically anchored app menus, drag/double-click maximize, and dirty-state-aware window controls; static hinted typography (`Inter`, `JetBrains Mono`, `Vazirmatn`), OS light/dark default via `prefers-color-scheme`, 6-surface × 8-palette × 8-accent themes plus a collapsible `#RRGGBB` custom palette builder and Preferences **Discard changes**, scalable font size (12–18 px), a resizable external tools dock (`Select Tool`, `Region Tool`, `Hand Tool` with double-click Fit, in-box sub-tool triangle, and press-and-hold/right-click nested `Rotate View Tool` on `Shift+R`, `Zoom Tool` with stable `Alt` cursor, `Fit View Tool`), a raised two-row NLE transport deck with hover scrub bubble, editable timecodes, double-click numeric preview/timeline zoom, delayed warm tooltips, full-viewport 4-edge guides with default magnetic snapping, customizable guide colors, and `.nvsf` persistence, zoom (1% to 10000%), and drag-and-drop video or folder queueing.
- **GPU preview & faster OCR:** Native in-process `wgpu` DX12 (Windows) / Vulkan (Linux) preview surface with bounded 180-frame GOP ring buffer for instant arrow-key scrubbing and native hardware-overlay detection, edge-gradient + high-contrast text-mask frame gating, smart frame stride, flicker/near-duplicate stabilization, DirectML built into Windows releases (`Microsoft.ML.OnnxRuntime.DirectML 1.24.4` with `HighPerformance` GPU selection), high-performance discrete-GPU hints (`NvOptimusEnablement`, `AmdPowerXpressRequestHighPerformance`, WebView2 `--force-high-performance-gpu`, and Windows `UserGpuPreferences`), WebGL renderer readout in **Help → About**, and an opt-in Windows x64 CUDA 13 CLI variant (`1.31.1`) that detects CUDA 13 and cuDNN 9 automatically from `PATH`, `CUDA_PATH`, `CUDNN_PATH`, the live Registry, and standard NVIDIA install folders. Because the desktop UI renders through WebView2 (`msedgewebview2.exe`) rather than a native D3D swapchain, NVIDIA's automatic game overlay may not appear on Windows; GPU acceleration for decoding and OCR still runs on the discrete GPU.
- **Smart region suggestions & rotation:** Multi-frame downscaled text-band clustering with static top-banner and corner-logo rejection, wall-time deadline guards, and OCR verification works on horizontal and rotated frames (`--rotation-deg`).
- **160 verified language & script packs:** Unified searchable dropdowns for both subtitle language and model packs across 123 languages plus 37 official `tessdata_best/script/` packs.
- **Multi-region export & Review QC:** Export as a combined file, one file per region (`<name>_R1_00-02-00_00-02-10.ext` or `_R1_full.ext`), or both; inspect CPS/overlap/duplicate/duration warnings, run one-click **Fix overlaps & merge duplicates**, batch **Find & Replace**, **Shift timings (`±ms`)**, and auto-loaded crop evidence.
- **Offline OCR:** PaddleOCR v5 via ONNX Runtime plus Tesseract packs with alphabetical, ISO-coded search, CPU, `auto`, CUDA, and DirectML device modes.
- **Video transport & OCR timeline:** NLE-style playback bar with volume slider, speed controls, and play-state-preserving CTI scrubbing. Click anywhere in the expanded timeline tracks to jump the playhead. Crisp tabular numerals, high-contrast Blue CTI (axis-locked horizontal scrub vs. vertical zoom), **Follow CTI** auto-scroll, center-on-zoom, `HH:MM:SS.mmm` timecodes, **Select Tool (`V`)**, **Razor Tool (`C`)**, **Snap**, gaps, and per-clip **Invert colors** without modifying the source video.
- **Frame-level review:** Edit cue text and timestamps, split or merge cues, undo/redo, inspect source crops, save `.nvsf` projects (including regions, timeline clips, rotation, and guides), and export SRT, WebVTT, ASS, TXT, or JSON.
- **Scriptable CLI & Windows uninstaller:** The CLI binary ships as `Numera-Video-Sub-Finder-cli` with an `nvsf` wrapper (`nvsf.cmd` on Windows with MSI user `PATH` setup, `nvsf` on Linux), sharing the same native engine for extraction, probing, batch queues, preferences, language listing, and project edits across 14 agent plugin harnesses. Windows installs include `uninstall.exe` inside the install folder with Control Panel registration and the embedded app logo.
- **Local-first privacy:** Video frames, crops, projects, and logs never leave your machine.

## Install

Download the 64-bit package for Windows or Linux (x64 or ARM64) from [GitHub Releases](https://github.com/KiaroSama/Numera-Video-Sub-Finder/releases) and verify its hash against `SHA256SUMS.txt`. Linux AppImages include embedded `.zsync` update info for AppImageUpdate. Start with the [0-to-100 user guide](docs/user-guide.md) or see the [installation guide](docs/installation.md) for MSI, AppImage, deb, rpm, portable archives, and offline model setup.

Windows builds use the owner's self-signed Authenticode certificate, so SmartScreen may prompt on first launch.

## Usage

### Desktop

1. Open a video (`Ctrl+O`) or drop a video or folder onto the window.
2. Draw or resize subtitle and exclusion boxes from the left tools dock.
3. Choose the subtitle language, quality, device, and optional **OCR timeline** clips.
4. Click **Extract subtitles** (`Ctrl+Enter`), review the cues in **Review**, and save (`.nvsf`) or export (SRT/WebVTT/ASS/JSON). Press `F1` for shortcuts.

### CLI

```bash
nvsf models install
nvsf extract --input "video.mp4" --output "subtitles.srt" --language fa --quality accurate --device cpu
nvsf extract --input "video.mp4" --output "subtitles.srt" --language en --segment "1000:5000:ocr" --segment "8000:12000:invert" --segment "15000:17000:skip"
nvsf export "subtitles.nvsf.json" "subtitles.srt" --format srt --region-export per-region --overwrite
nvsf probe "video.mp4"
nvsf bulk --input-dir "./videos" --output-dir "./subtitles" --language en --concurrency 2
nvsf preferences get
nvsf preferences set --surface medium-gray --palette nord --accent blue --font-size 15 --snap-to-guides true --timeline-follow-cti true --start-maximized true
nvsf languages list
nvsf doctor
```

Install the Claude Code plugin with:

```text
/plugin install numera-video-sub-finder --marketplace KiaroSama/Numera-Video-Sub-Finder
```

See [agent plugins](docs/installation.md#agent-plugins) for the other 13 harnesses and the [CLI reference](skills/numera-video-sub-finder/references/cli-reference.md) for flags and JSON output.

## Data, logs, and limits

- **Data root:** Uses the OS local app-data folder (`Numera Video Sub Finder`), overridden by `--data-root`, `NVSF_DATA_ROOT`, or a sibling `portable.flag` (portable `data/` folder).
- **Logs:** Written per run to `<data-root>/logs/<script-name>_YYYY-MM-DD_HH-mm-ss_UTC.log` with automatic retention (30 days / 100 files). No OCR text or credentials are logged.
- **Updates and network:** Inference runs offline. Update checks look up signed official metadata (disable in Settings); downloads and installs always require confirmation.
- **Platforms:** Windows and Linux 64-bit only (x64 and ARM64). No 32-bit or mobile builds.

## Docs

[User guide (0–100)](docs/user-guide.md) · [Tools & workflow guide](docs/tools-guide.md) · [Installation](docs/installation.md) · [Architecture](docs/architecture.md) · [Validation](docs/validation.md) · [OCR models](docs/ocr-models.md) · [Testing](docs/testing.md) · [Troubleshooting](docs/troubleshooting.md) · [CI matrix](docs/ci-matrix.md) · [References](docs/references.md)

## Author

[KiaroSama](https://github.com/KiaroSama) ([Kiaro.Sama.Dev@gmail.com](mailto:Kiaro.Sama.Dev@gmail.com))

## License

KiaroSama owns the copyright to the application code and licenses it under [GPL-3.0-or-later](LICENSE).

## Donate

If this project helps you, donations are appreciated.

| Currency | Network | Address |
| --- | --- | --- |
| Bitcoin (BTC) | Bitcoin | `bc1qmth5m03pu5hujw5xw5jmywam3jj3sqwqupesdt` |
| USDT, BNB, USDC, etc. | BEP20 | `0x0Bd0BA443a8B9cf15922bf7f0Bb0a4b495fD06Ef` |
| USDT, TRX, USDC, etc. | TRC20 | `TWBA3xFTqgZAeAYMxqo85xWnzvty3DcAhw` |
| Ethereum (ETH) | ERC20 | `0x0Bd0BA443a8B9cf15922bf7f0Bb0a4b495fD06Ef` |
| TON | TON | `UQCN8Umo_OfOWqImZetQsrNStPcmLkMAKajFyiCOhso23NDb` |
| Litecoin (LTC) | LTC | `ltc1qntqnnrunadurnw4cshv3qgspywrueyyeyngwuy` |
| Solana (SOL) | Solana | `7B2wkczUjmkDhETwQuknBL8sUsbuV7nErxc317TmQuwR` |
| Polygon (POL) | Polygon | `0x0Bd0BA443a8B9cf15922bf7f0Bb0a4b495fD06Ef` |
