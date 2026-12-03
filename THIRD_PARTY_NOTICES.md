# Third-party notices and provenance

Application-owned code is GPL-3.0-or-later; see LICENSE. Native dependencies, models and fixture media retain their own licenses. No license is inferred solely from a repository name or a model filename.

| Dependency/artifact | Pinned source | Declared license / obligations |
|---|---|---|
| Rust / Rust standard library | rust-toolchain.toml 1.100.1 | MIT / Apache-2.0; preserve notices |
| Tauri 2 / Leptos 0.8 | Cargo.lock and crate manifests | MIT / Apache-2.0 families; preserve exact package licenses |
| FFmpeg 9.0.3 | Tag n9.0.3 commit 76c070aa057b590b75343e848f8b98b03c496572 via ci/ports/ffmpeg; Linux-only nvcodec/vaapi features in vcpkg.json | Applicable LGPL/GPL terms depend on exact features; nonfree disabled; preserve configuration and corresponding source |
| FFmpeg nv-codec headers 13.1.15.0 / libva 2.24.1 | Microsoft vcpkg baseline e456309491fd875487bf02b8a0dca76c1b1b00cc; upstream archive SHA512 in registry recipes; Linux-only | Preserve the exact installed header/libva copyright notices; this does not distribute or license NVIDIA/VAAPI device drivers |
| libdrm.so.2 Linux runtime | Target-architecture Ubuntu 24.04 libdrm2 package; minimum upstream 2.4.75; actual package version, architecture and source hash in native provenance | Preserve the exact Ubuntu package copyright, including upstream MIT-style notices; final relocated bytes are separately hashed |
| FFmpeg vcpkg overlay recipe and patches | Adapted from Microsoft vcpkg e456309491fd875487bf02b8a0dca76c1b1b00cc; source archive SHA512 pinned in portfile.cmake; upstreamed chroma-position hunk omitted while Windows ARM Vulkan guard remains | MIT; Microsoft license retained in ci/ports/ffmpeg/LICENSE.vcpkg.txt and native package notices |
| Tesseract 5.5.5 / Leptonica | Tesseract tag5.5.5 commit4292f6890aa86ef64eba32090358f40f69dd6d28 via ci/ports/tesseract; Leptonica at the unchanged vcpkg baseline | Apache-2.0 / BSD-style; preserve native notices |
| Tesseract vcpkg overlay recipe and baseline patches | Adapted from Microsoft vcpkg e456309491fd875487bf02b8a0dca76c1b1b00cc; source archive SHA512 pinned in portfile.cmake; redundant upstream-included MSVC patch omitted | MIT; Microsoft copyright/license retained in ci/ports/tesseract/LICENSE.vcpkg.txt and native package notices |
| Tesseract Windows ARM64 NEON compatibility | Platform guards adapted from open upstream PR4635/head9954fa01bed93c6edb059764340ca0da18941cd5, completed locally for 5.5.5 vector functions and native MSVC intrinsics; ci/ports/tesseract/fix-windows-arm64-neon.patch | Apache-2.0; original Tesseract license retained; unmerged upstream work is not prior build qualification |
| ONNX Runtime 1.31.0 | ci/targets.json and ci/gpu-lock.json official Microsoft NuGet package hashes | MIT; preserve notices, runtime licenses and exact build provenance |
| ort 2.0.0-rc.15 | Cargo.lock | MIT / Apache-2.0; exact prerelease explicitly approved |
| webpki-root-certs 1.0.9 trust-anchor data | Cargo.lock; rustls/webpki-roots tag v/1.0.9 | CDLA-Permissive-2.0; full agreement in licenses/data/CDLA-Permissive-2.0.md is included with distributed data |
| PaddleOCR v5 ONNX models | ci/models.json immutable official PaddlePaddle Hub revisions | Declared Apache-2.0; hashes identify bytes, not benchmark quality |
| Tesseract language packs | ci/tessdata.json immutable tessdata_best revision | Apache-2.0 |
| Japanese v3 ONNX specialist | ci/models.json immutable conversion/base revisions | Declared Apache-2.0; separate quality/native admission |
| PaddleOCR-VL1.6 GGUF/projector | ci/assistant-models.json immutable official Hub revision | Declared Apache-2.0; opt-in candidate, no benchmark claim |
| llama.cpp native helper | stable v0.6.0 peeled commit d81235049384534c167caea52b85a694f6103d14 plus exact15-line ARM BF16 backport from open PR30432/head1e2669d64def085bde50d8fa13db065281aa2eb1 | MIT and preserved vendor notices; stored patch/provenance included with native notices; unmerged backport and experimental CLI not release-qualified |
| tauri-plugin-webdriver 0.2.4 | Optional test-only upstream commit 9b1972c7fdbd9d27b15a8b7f1655693a9726824e for Tauri 2.13 and GTK 0.19 compatibility | MIT; absent from production application profiles |
| FilmCraft and EffectCraft | [storytold/filmcraft](https://github.com/storytold/filmcraft) and [storytold/effectcraft](https://github.com/storytold/effectcraft) informed the Studio timeline and interface design | Apache-2.0; design references only |
| Noto Sans / Arabic / Devanagari / KR fixture fonts | google/fonts commit 1d0e46c7933245c8180fe83e47917961c913bbdb; exact bytes in xtask/src/multilingual.rs | SIL Open Font License 1.1; unmodified font bytes and original per-font copyright/license retained in hosted fixture resources, not application packages |
| glimm shader sweep (Rust/WASM port) | crates/ui/src/glimm.rs ported from glimm 0.3.1/0.4.1 (Noman Ijaz, https://glimm.dev) | MIT; Copyright (c) 2026 Noman Ijaz, permission notice preserved |
| Official project logo | Supplied by project owner | Owner-authorized project branding; no unrelated proprietary logo copied |

The native build preserves vcpkg copyright files and ONNX release/source LICENSE/notices with the package. The Rust lockfile and native/model manifests identify inputs. A release must ship an actual dependency/license inventory and provide corresponding source/configuration required by the selected licenses; this document is not a substitute for collecting exact package notices.

Real fixture media, where acquired, must carry its separate source/author/license attribution, original hash, derivative changes and any ShareAlike requirements. A dataset annotation license does not grant rights to an underlying video. Synthetic generated fixtures are clearly labelled and never advertised as real hardsub quality evidence.

This project independently implements its Rust pipeline; no source from unrelated VideoSubFinder applications was copied. Framework/native dependency APIs and official documentation were researched, not treated as permission to copy incompatible licensed code.
