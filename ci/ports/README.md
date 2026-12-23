# Reviewed native dependency overlays

These overlays retain dependency registry baseline
`e456309491fd875487bf02b8a0dca76c1b1b00cc`. FFmpeg and Tesseract advance for
upstream security maintenance; the Linux preview decode features added in
Review 06 are described below. Recipes and patches derive from the corresponding
[Microsoft vcpkg ports at that baseline](https://github.com/microsoft/vcpkg/tree/e456309491fd875487bf02b8a0dca76c1b1b00cc/ports).
Each overlay preserves the MIT recipe license in `LICENSE.vcpkg.txt` and adds it
to the installed copyright notice alongside the native source licenses.

## Exact upstream sources

| Library | Tag | Source commit | Downloaded archive bytes |
|---|---|---|---:|
| FFmpeg | `n9.1` | `74e4393595cf2b5857f0da925c4e0dd74ea306e5` | `18,019,103` |
| Tesseract | `5.5.5` | `4292f6890aa86ef64eba32090358f40f69dd6d28` | `2,092,678` |

The source archives were downloaded from the upstream GitHub archive endpoints
on November 29, 2026 and hashed locally. The recipes pin these SHA-512 digests:

- [FFmpeg archive](https://github.com/FFmpeg/FFmpeg/archive/n9.1.tar.gz):
  `07f011a15b40b3620dddd438be595952858c10868c799a50fda2adc14dbf605a47fe2819db387d9bf6fbf960b7182b6f1648bd933b5bf62f6f6db7153a0fe822`.
- [Tesseract archive](https://github.com/tesseract-ocr/tesseract/archive/5.5.5.tar.gz):
  `550ec98393e213b49e530e5f3c5f0153c85eeb2bc885d1453320e13aecd37eec2b9260bb411bc78b76592c9ca8c39c35f765bebe04336bc5d1e3eb4b3fc258bb`.

GitHub's annotated-tag metadata reports both tag signatures as verified and
resolves them to the commits above. This records GitHub's verification result;
it does not claim a separate local GPG verification or a detached archive signature.
The recorded archive hashes bind the bytes actually reviewed.

## Patch and ABI review

The three baseline Tesseract recipe patches and the Windows ARM64 NEON
compatibility patch apply in order to the downloaded `5.5.5` source.
Its public `include/tesseract/capi.h` is byte-identical to the downloaded
`5.5.4` header: SHA-256
`2137802f4932f5a570e14d2b0c8b617d33ea186465fcca300b9286f29518f364`.
The old archive independently reproduces the former recipe's SHA-512.

FFmpeg `9.1` (`n9.1`, recipe synced from
[microsoft/vcpkg commit `277978ad2edd`](https://github.com/microsoft/vcpkg/commit/277978ad2edd))
retains twelve patches: `0004`, `0007`, `0045`, `FindFFMPEG.cmake.in`, and
`build.sh.in` come from `277978ad2edd`, while `0047` and `0052` are removed
because FFmpeg `9.1` fixes them upstream. The obsolete `opengl` feature is
removed as well, and `build.sh.in` carries the Windows ARM64 MSVC
`MAKE_DEPFLAGS` override for FFmpeg `9.1`'s `mscl` host helper. The baseline
host tool `ffmpeg-bin2c` stays unchanged because `ffbuild/bin2c.c` is
byte-identical (`91f2d81e5bedb8c599dae12afe94a6c632b1d855`) between `n9.0.2` and
`n9.1`. Review 06's Linux decoder features (`nvcodec`, `vaapi`) remain selected.
The overlay retains the baseline Windows ARM64 host-tool workaround and writes
FFmpeg's `VERSION` from the pinned release, preventing its version script from
reporting an enclosing checkout's unrelated Git description.

These checks establish source/patch compatibility, not successful compilation
or execution. Hosted Windows/Linux x64/ARM64 builds, loaded-version/ABI checks,
decoder/scaler fixtures, multilingual OCR and GUI acceptance must pass on the
candidate source. Native inventories bind both versions, source commits and
every recipe/patch input hash; the changed inputs invalidate the cache key.

## Linux hardware decode build contract

The v0.9.0 decoder tries CUDA followed by VAAPI on Linux, but its original
manifest selected neither FFmpeg feature. With autodetection disabled, the
overlay explicitly disabled both backends, so a capable device could only
reach CPU fallback. Review 06 selects `nvcodec` and `vaapi` using
[Linux-only feature objects](https://learn.microsoft.com/en-us/vcpkg/reference/vcpkg-json#dependencies).
The same feature set applies to Linux x64 and ARM64. Windows retains D3D11VA;
the unsupported Windows ARM64 nvcodec feature is not selected.

The unchanged registry baseline supplies
[ffnvcodec 13.1.15.0](https://github.com/microsoft/vcpkg/tree/e456309491fd875487bf02b8a0dca76c1b1b00cc/ports/ffnvcodec)
and [libva 2.24.1](https://github.com/microsoft/vcpkg/tree/e456309491fd875487bf02b8a0dca76c1b1b00cc/ports/libva).
Their reviewed registry recipes retain upstream archive SHA-512 verification.
The [pinned nv-codec headers' README](https://github.com/FFmpeg/nv-codec-headers/blob/n13.1.15.0/README)
requires NVIDIA driver 610.0 or newer on Linux; an older or absent driver must
leave the existing CPU fallback available.
`ci/native-lock.json` records required backend names and dependency versions;
`ci_native_video.rs` enforces the manifest selection, installed target-specific
vcpkg versions, recipe hashes and retained package copyrights. The top-level
manifest and native lock are native-inventory inputs as well as cache inputs.

The pinned libva port requires system libdrm 2.4.75 or newer, so both hosted
Linux prerequisite lists explicitly install `libdrm-dev`. Staging admits only
the target-architecture Ubuntu `libdrm2` package's `libdrm.so.2`: its canonical
system directory, package ownership/version/architecture, ELF machine, exact
SONAME, regular-file size and copyright are checked before copying. The
inventory records the source version/hash and retains the exact Ubuntu package
copyright; the finalized runtime inventory separately hashes relocated bytes.
The existing ELF dependency-closure allowlist is unchanged. No GPU vendor
driver, arbitrary system library or toolkit is copied into the package.

The native adapter regression enumerates the actual linked H.264 decoder's
`avcodec_get_hw_config` entries and requires device-context-capable CUDA/VAAPI
configs on Linux and D3D11VA on Windows. This proves compiled capability, not
successful driver initialization or accelerated frame execution. The ordinary
hosted extraction, preview fallback, relocation and package checks remain
required on the candidate SHA; physical GPU/device qualification remains open.

### Tesseract native Windows ARM64 compatibility

[Candidate run 142](https://github.com/KiaroSama/Numera-Video-Sub-Finder/actions/runs/46255135520)
demonstrated an eight-symbol NEON link failure with native MSVC ARM64.
The [pinned vcpkg Windows toolchain](https://github.com/microsoft/vcpkg/blob/e456309491fd875487bf02b8a0dca76c1b1b00cc/scripts/toolchains/windows.cmake)
sets `CMAKE_SYSTEM_PROCESSOR` to uppercase `ARM64`, which the released
[Tesseract CMake condition](https://github.com/tesseract-ocr/tesseract/blob/4292f6890aa86ef64eba32090358f40f69dd6d28/CMakeLists.txt)
omits. Consequently all three NEON translation units were absent from the link,
while the dispatcher referenced their definitions. No application test ran on
that failed Windows ARM64 target.

`fix-windows-arm64-neon.patch` recognizes that processor spelling and aligns
`_M_ARM64` declarations, definitions and dispatch. Its platform-guard changes
are adapted from [upstream PR 4635](https://github.com/tesseract-ocr/tesseract/pull/4635)
at `9954fa01bed93c6edb059764340ca0da18941cd5`, which remains unmerged; the upstream
PR is provenance, not a claim that this build was already validated. The local
completion also handles the newly added vector functions, native MSVC's
`arm64_neon.h`, portable bias-lane initialization and direct comparison masks.
Native MSVC uses equivalent subtraction/multiplication/addition intrinsics
for interpolation. GCC/Clang retain the original expression and contraction
behavior; optional SDOT feature detection and fallback remain intact. NEON is
not disabled and the security release is not downgraded. The recipe explicitly
retains the former default `FAST_FLOAT=ON`, matching the witness's float ABI.

`neon-check.cpp` is a hosted regression against the installed DLL's exported
dispatch globals and matrix objects, not a separately compiled copy of its
kernels. It requires distinct scalar and NEON activation/quantization dispatch,
then checks twelve finite input/vector-tail cases with output guards and
in-place calls. Forty-two matrix shapes compare the actual NEON kernel with
independent scalar sums, including signed biases, padded inputs and output
tails. SDOT adds the same forty-two cases only when runtime detection permits
it; `sdot_exercised` records that distinction. NaN is excluded because the
scalar contract does not define its result. Standalone numerical coverage of
the unexported float dot/row/cross kernels is not claimed; their linkage and
actual OCR/model integration remain covered by the existing hosted build and
inference gates.

`xtask/src/ci_native_simd.rs` compiles and runs this small executable only on
the native Windows ARM64 hosted target, under existing process ownership with
120-second build and 30-second execution limits. It validates the numerical
receipt, adds exact source/target identity, writes `tesseract-simd.json` and
embeds the identical object as `tesseract_simd` in the native inventory. The
patch and probe are explicit inventory inputs and cache keys include their
bytes. A source-contract regression discovers every overlay file independently
and rejects missing or duplicate fingerprint declarations. Successful native
compilation on Windows x64 and Linux does not substitute for a successful
corrected Windows ARM64 run.

See Microsoft's [ARM64 intrinsics](https://learn.microsoft.com/cpp/intrinsics/arm64-intrinsics)
and [floating-point behavior](https://learn.microsoft.com/en-us/cpp/build/reference/fp-specify-floating-point-behavior?view=msvc-170)
for the native header and default uncontracted `/fp:precise` behavior.

## Security rationale and exposure boundaries

[Tesseract 5.5.5](https://github.com/tesseract-ocr/tesseract/releases/tag/5.5.5)
resolves nine [published advisories](https://github.com/tesseract-ocr/tesseract/security/advisories).
The existing Numera adapter restricts each image side to `16,384`, passes decoded
RGB through `SetImage`, selects LSTM-only mode and page segmentation `5`/`7`, and
admits immutable catalog model hashes. It supplies no input filename/UZN zone,
UNLV renderer, OSD or legacy engine. Those controls mitigate the specific very
large-image, legacy-engine, file-processing and crafted-model preconditions;
the upstream findings are not nine demonstrated Numera exploits. The monitor
deadline is not a process sandbox or a universal guarantee against native aborts.
Updating the reviewed library preserves these defenses and avoids retaining
known upstream defects.

FFmpeg's maintenance release includes a software raw-decoder
[odd-dimension I420 AVI heap-overread fix](https://github.com/FFmpeg/FFmpeg/commit/dbe1757da0c8bbd0dca7c5c65665348115bda510)
and a [narrow-source scaling heap-overread fix](https://github.com/FFmpeg/FFmpeg/commit/72e77086a7efa210f29aab296944c61cf310e541).
Numera accepts local media through those decoder/scaler families; application
RGB bounds are not a substitute for fixing the native parser that runs before
RGB admission. No exploit was executed locally. The
[upstream comparison](https://github.com/FFmpeg/FFmpeg/compare/n9.0.3...n9.1)
and [security record](https://ffmpeg.org/security.html) provide further context.
