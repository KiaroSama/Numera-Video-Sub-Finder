# Reviewed native dependency overlays

These overlays retain the native feature set and dependency registry baseline
`e456309491fd875487bf02b8a0dca76c1b1b00cc`. Only FFmpeg and Tesseract advance for
upstream security maintenance. Recipes and patches derive from the corresponding
[Microsoft vcpkg ports at that baseline](https://github.com/microsoft/vcpkg/tree/e456309491fd875487bf02b8a0dca76c1b1b00cc/ports).
Each overlay preserves the MIT recipe license in `LICENSE.vcpkg.txt` and adds it
to the installed copyright notice alongside the native source licenses.

## Exact upstream sources

| Library | Tag | Source commit | Downloaded archive bytes |
|---|---|---|---:|
| FFmpeg | `n9.0.3` | `76c070aa057b590b75343e848f8b98b03c496572` | `17,376,918` |
| Tesseract | `5.5.5` | `4292f6890aa86ef64eba32090358f40f69dd6d28` | `2,092,678` |

The source archives were downloaded from the upstream GitHub archive endpoints
on November 29, 2026 and hashed locally. The recipes pin these SHA-512 digests:

- [FFmpeg archive](https://github.com/FFmpeg/FFmpeg/archive/n9.0.3.tar.gz):
  `a7d1ec2467b9bea8a4a76448748be0fdc268fa2ee5423e9d491d9d07b7b6fb9ac8f984f4f24437593adcd053dea61a9fb3c86e508a62b76681006e197ca46398`.
- [Tesseract archive](https://github.com/tesseract-ocr/tesseract/archive/5.5.5.tar.gz):
  `550ec98393e213b49e530e5f3c5f0153c85eeb2bc885d1453320e13aecd37eec2b9260bb411bc78b76592c9ca8c39c35f765bebe04336bc5d1e3eb4b3fc258bb`.

GitHub's annotated-tag metadata reports both tag signatures as verified and
resolves them to the commits above. This records GitHub's verification result;
it does not claim a separate local GPG verification or a detached archive signature.
The recorded archive hashes bind the bytes actually reviewed.

## Patch and ABI review

All three existing Tesseract recipe patches apply to the downloaded `5.5.5`
source. Its public `include/tesseract/capi.h` is byte-identical to the downloaded
`5.5.4` header: SHA-256
`2137802f4932f5a570e14d2b0c8b617d33ea186465fcca300b9286f29518f364`.
The old archive independently reproduces the former recipe's SHA-512.

FFmpeg retains thirteen unchanged baseline patches. Patch `0052` retains the
Vulkan guard needed when Windows ARM64 disables the unstable scaler backend;
its former `format.c` hunk is removed because `9.0.3` already defines
`ff_sws_chroma_pos` outside `CONFIG_UNSTABLE`. The remaining patch applies to
the new source. Cargo's FFmpeg wrapper and selected vcpkg features are unchanged.
The overlay retains the baseline Windows ARM64 host-tool workaround and writes
FFmpeg's `VERSION` from the pinned release, preventing its version script from
reporting an enclosing checkout's unrelated Git description.

These checks establish source/patch compatibility, not successful compilation
or execution. Hosted Windows/Linux x64/ARM64 builds, loaded-version/ABI checks,
decoder/scaler fixtures, multilingual OCR and GUI acceptance must pass on the
candidate source. Native inventories bind both versions, source commits and
every recipe/patch input hash; the changed inputs invalidate the cache key.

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
[upstream comparison](https://github.com/FFmpeg/FFmpeg/compare/n9.0.2...n9.0.3)
and [security record](https://ffmpeg.org/security.html) provide further context.
