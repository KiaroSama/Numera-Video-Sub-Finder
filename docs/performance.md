# Performance and benchmarks

## Policy

Accurate mode inspects each decoded presentation frame. Balanced and fast modes combine a bounded appearance signature with periodic OCR (200 ms / 500 ms respectively); missed short events are a declared sampling risk. Source PTS, not average FPS, controls timestamps. Regions are bounded to 8 concurrent (64 total timed), exclusions to 32, cues to 100,000, and threads to 1–16 (hosted CI uses 2).

FFmpeg owns decoder contexts on one thread; queued frames are owned RGB images inside a bounded 180-frame / 256 MiB `FrameHistory` ring buffer. On desktop builds with a discrete GPU, an in-process `wgpu` DX12 (Windows) or Vulkan (Linux) swapchain renders video frames beneath a transparent WebView cutout, keeping scrubbing responsive and enabling native hardware overlays (such as the NVIDIA Overlay). A worker process isolates native lifetime with 24-hour wall / 300-second idle ceilings.

## Measured v1.0.0 vs v0.9.8 benchmarks

Host: Windows 11 x64, NVIDIA GeForce RTX 4070 Ti (driver `32.0.16.2147`), CUDA `13.5.1` / `12.9`, cuDNN `9.29`, DirectML `1.24.4`. Source SHA: `9372581f1935478c4e5f40f229600a5cfb29c656`.

| Metric | v0.9.8 (before) | v1.0.0 (after) | Notes |
| --- | ---: | ---: | --- |
| `paths-ready` init | `6 ms` | `3 ms` | **2.0× faster** |
| Desktop launch to HWND | `269 ms` | `341 ms` | Includes live `wgpu` DX12 adapter + swapchain init (`NVIDIA GeForce RTX 4070 Ti`) |
| Main exe RSS | `32.73 MB` | `189.06 MB` | In-process DX12 driver/swapchain inside main exe (2-process tree: `316.54 MB`) |
| Frontend static bundle (`frontend/out`) | — | `3.60 MiB` | 33 files, Next.js 16 static export + self-hosted fonts |
| Black Clover `regions suggest` (`720p`, `fa`) | `35,306 ms` | `4,430 ms` | **8.0× faster**; 9 timed regions, 0 false boxes on silent timestamps |
| Cold CLI `preview frame` (Black Clover) | `1,422–3,801 ms` | `1,470–2,826 ms` | Single-shot CLI process spawn + FFmpeg decode + PNG encode |

## 8-clip `regions suggest` suite (v1.0.0, all `exit=0` in 33 s total)

| Clip | Lang | Elapsed | Regions | Timed |
| --- | --- | ---: | ---: | ---: |
| `997f97cdce5e9c2774aae4df32b4b08250450246-480p.mp4` | `en` | `5,875 ms` | 1 | 0 |
| `@AnimesterTv_Black_Clover_II_Episode_13_720p_HardSub_Farsi.mp4` | `fa` | `4,430 ms` | 9 | 9 |
| `@hanime_worldsss_kaede_to_suzu_2_720p_v1x.mp4` | `fa` | `4,332 ms` | 5 | 5 |
| `New Dotch Cooking Show - E55 - tendon vs kaisendon.mp4` | `ja` | `3,466 ms` | 17 | 17 |
| `TPB-AFK-The-Pirate-Bay-Away-From-Keyboard-480P-English-Subs.mp4` | `en` | `3,406 ms` | 13 | 13 |
| `main.mp4` | `en` | `4,476 ms` | 10 | 10 |
| `milne-documentary-with-subtitles.mp4` | `en` | `3,221 ms` | 1 | 0 |
| `Horror-Hotel-1960-360p.mp4` | `fa` | `2,971 ms` | 8 | 8 |
