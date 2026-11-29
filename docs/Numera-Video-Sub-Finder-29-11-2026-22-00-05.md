# Numera-Video-Sub-Finder — Review 05: complete PR review and integration instructions

**First, read and fully obey the owner's actual Rules, AGENTS instructions, hooks, and configured SpecKit chain. Run that chain in its prescribed order, including research, specification, planning, implementation, analysis, testing, review and completion gates. Do not invent substitute commands, bypass a hook, or claim that an unavailable private step ran.**

Prepared 29/11/2026 at 22:00 Asia/Tehran (UTC+03:30). Review 05. Application evidence is pinned to the source SHA below; the Markdown delivery commit is separate.

## 1. Assignment, authority and completion standard

Review and finish the implemented changes in [PR #29](https://github.com/KiaroSama/Numera-Video-Sub-Finder/pull/29). It contains actual code, regression tests, native dependency overlays and documentation. Read the complete diff and its evidence before changing anything; do not create a second competing timeline or repeat already resolved findings without a distinct counterexample. Also review and integrate the documentation-only PR containing this Markdown file. It records the final code-candidate evidence without adding another commit to the already tested implementation branch. Its own document commit is not the native-tested application candidate.

The requested interface follows Premiere's timeline interaction model. The delivered workbench selects original source-video intervals for OCR and has an explicit Invert colors control per interval. It preserves original source timestamps. Inversion here means RGB negation for OCR; temporal reverse playback and rendering a modified video are not implemented.

The audit author opened the implementation PR and the documentation-only delivery PR, and did not merge or close any PR, issue or branch. **You, the receiving agent, must give every open PR and every secondary branch a final disposition under the owner's Rules.** Merge an acceptable PR directly. When direct integration is impossible, resolve conflicts or implement the required correction manually, verify the integrated behavior, and close the superseded PR with an explanation and integrating commit. Closing without incorporating or explicitly disposing of the work under the Rules is not completion. Inventory all PRs and branches again at a recorded final cutoff, including items opened after this report. Account for every item observed then; do not exclude a category as unrelated or wait indefinitely for hypothetical future items.

Continue on the appropriate existing branch. Create another branch only when isolation or repository rules make it necessary. The current implementation review branch exists because the user explicitly required a PR. The separate documentation branch was necessary to deliver the requested Markdown after local execution became unavailable while preserving the tested application head. Integrate and retire any additional branch under the Rules before finishing. Do not bypass protected main checks.

Use **Kiaro.Sama.Dev@gmail.com for both author and committer on every human commit**, including merges, amendments and rewritten commits. Audit all reachable previous and newly published commits. Genuine Dependabot/service/bot commits are exempt. If another human email is found, immediately perform the history correction required by the Rules: preserve trees and genuine bot identities, coordinate affected refs/signatures, use a verified lease when rewriting, and reverify resulting final SHAs. A mailmap alone does not rewrite metadata. The 195 baseline commits, the preserved concurrent main commit and all nine published implementation commits were checked without a human-email mismatch (205 reachable application commits). The documentation commit's actual author and committer must also match before its branch is published. Do not rewrite compliant history merely to satisfy a checklist.

Keep code comments and diagnostics in English. New scripts require timestamped INFO, WARNING, ERROR and DEBUG logging, meaningful messages and no credentials. Prefer PowerShell 7 for the owner's Windows environment. Preserve explicit GPU selection and truthful provider diagnostics; do not silently replace a requested GPU with CPU. Hardware-specific claims require hardware evidence.

Research the repository and current primary documentation, especially upstream GitHub changes. Record sources and decisions where the Rules prescribe. Private orchestration files are excluded from the public repository; do not commit private Rules, AGENTS files, SpecKit state or credentials. The public checkout did not expose those private files, so this audit does not claim that their configured chain ran. Fix a concrete defect discovered along the way in the same session. Do not defer a known acceptance failure, remove its test, lower a coverage floor or convert a required failure into a skip.

## 2. Source identities and practical evidence

- Repository: [KiaroSama/Numera-Video-Sub-Finder](https://github.com/KiaroSama/Numera-Video-Sub-Finder).
- Audited baseline: 75225446936ce0d0764dc9563cb316fa01a2b7f4.
- Preserved concurrent main update: 4f96ee7fc53c391c9209a7c23d8842a5478598df, including marketplace names and installation commands.
- Implementation: [PR #29](https://github.com/KiaroSama/Numera-Video-Sub-Finder/pull/29), fix/timeline-ocr-audit-20261129 → main.
- Final reviewed candidate: 760c4f7ddb263e057e035444401615311cbd7fe3.
- Candidate execution: [Final verification run147, attempt 1](https://github.com/KiaroSama/Numera-Video-Sub-Finder/actions/runs/46284818699): **SUCCESS** on all four native targets, inventory and `unsigned-review / required`; completed 2026-11-29 18:29:08 UTC (21:59:08 Asia/Tehran)..
- Final PR/branch inventory: At 2026-11-29 18:29:32 UTC (21:59:32 Asia/Tehran), PR #29 was the only open PR; `main` remained at `4f96ee7fc53c391c9209a7c23d8842a5478598df`, and `fix/timeline-ocr-audit-20261129` at the candidate above was the only secondary branch. Earlier PRs were already merged/closed. Publication of this file adds its documentation-only PR and `docs/review-05-handoff-20261129` branch; include both in the receiving agent's final disposition. Re-inventory all PRs/branches at the final integration cutoff. Existing tags v0.2.0–v0.8.0 were preserved; no tag or release was moved..

Review 05 follows the repository's dated audits of November 23, 24, 26 and 28. Earlier merged changes, including PR #28's transactional saves, catalog and responsive header, are not newly reported bugs without a distinct counterexample.

[Final verification #139](https://github.com/KiaroSama/Numera-Video-Sub-Finder/actions/runs/46232421158) and [Release qualification #7](https://github.com/KiaroSama/Numera-Video-Sub-Finder/actions/runs/46242506299) succeeded on the baseline only. Four baseline review archives matched GitHub sizes/SHA-256 digests, and all 190 manifest payloads matched their individual sizes/hashes. They reported 550 Rust cases per Linux target, 544 per Windows target and 28 GUI groups per target, with no failed/skipped cases. Baseline Linux x64 coverage was 14,151/17,397 lines (81.3416106%), with 90.6224066% critical coverage. Do not relabel baseline evidence as candidate evidence.

The current Linux x64 archive was independently downloaded before the local execution environment became unavailable. Its byte size, GitHub-advertised SHA-256, source/run/target identities, raw receipts and actual timeline PNG were checked. For the other three final targets, the evidence below is GitHub-hosted job and aggregate receipt admission plus API artifact metadata; those final archives were not independently downloaded, rehashed or visually inspected after the interruption. Previous-head Windows archive inspections are historical evidence only.

| Target | Final execution | Artifact ID | Bytes | Inspection basis |
|---|---|---|---:|---|
| Linux x64 | Success; job `141415013988` | `15321856582` | 842335 | Hosted admission plus independent size/hash/receipt/PNG inspection |
| Windows x64 | Success; job `141415014035` | `15322456426` | 588759 | Hosted admission; API metadata only for final archive |
| Windows ARM64 | Success; job `141415013957` | `15323477129` | 588080 | Hosted admission; API metadata only for final archive |
| Linux ARM64 | Success; job `141415013944` | `15324161062` | 791924 | Hosted admission; API metadata only for final archive |

GitHub-recorded SHA-256 digests:

- **Linux x64:** `8202636c3c4d326e64897dc798cf8b90a61370d29803d3cd55fc1c826acfb598`.
- **Windows x64:** `c1b12c5cf7298177703dd121c8f1d00fb243eab011bd42ffa48b48e793abf7af`.
- **Windows ARM64:** `64ad5257fef7cb10df1d052c2acc407d2f1e6805274a4c5abac3b2244205fec6`.
- **Linux ARM64:** `0d517d3eef146f167a095955a59791da32a2f51b63c824959647b2a7b5beb854`.

The independently inspected Linux x64 result contains **605 Rust cases, 28 GUI groups, seven language cases, one specialist-model and one visual-model numerical case**, worker-fault (5), maintenance (10), standalone relocation (3), production-window (5) and OCR-pipeline (2) cases. Required case summaries report zero failures/skips. Overall coverage is **15,117/18,446 = 81.952727%**; critical coverage is **2,468/2,701 = 91.373565%**. All sixteen approved exclusions remain (75 excluded lines).

The final Linux dialog receipt captured About, Shortcuts and native Close→Cancel exits across immediate/mutation/microtask/animation-frame boundaries. Root/body stayed 1440×900 with page offsets (0,0), dialogs remained fixed and contained even while fading after losing modal state, and the native dirty/probe/workspace state was preserved. The language witness passed all eight expected advances with unchanged outer geometry; Snap naturally settled to opacity 1 and neutral enabled colors. Actual VFR/timeline/cancellation/resume and source-reset predicates passed.

Six protected-main route jobs are intentionally skipped for this non-main dispatch. None substitutes for a required native test. Separate source checks reported successful Gitleaks, Socket and Semgrep results; CodeRabbit was skipped and is not review approval. This unsigned run does not qualify signing, installers, physical GPU execution, physical OS input gestures, broad real-language accuracy or public runtime-pack download/restart. Complete the separate final-main and any approved release/hardware gates below.

Local execution became unavailable after the application branch was fully pushed and the final Linux x64 archive was inspected. The last observed application checkout was clean at candidate 760c4f7ddb263e057e035444401615311cbd7fe3. A final local filesystem cleanup could not be verified after the interruption; do not infer that task-owned scratch caches were deleted. No such temporary files were added to the published application tree. The Markdown delivery uses a separate documentation-only PR, and the temporary cloud drafting copy is removed after the real file is safely published. This limitation does not change the completed hosted tests or authorize a false cleanup claim.

Artifacts have seven-day retention. Verify recorded digests when downloading. If an artifact expires before integration, use a retained matching archive or rerun exact-source acceptance; never substitute evidence from a different source.

Application/native builds and runtime tests ran in GitHub Actions, as repository policy requires. Local work covered source inspection, direct formatting, source-policy boundaries, YAML/Bash/JavaScript and receipt predicates, downloaded source hashes, patch applicability, and equality of staged/published Git trees. No local Cargo, Trunk or Tauri application build/test was substituted.

## 3. Confirmed defects, implemented corrections and acceptance

### N29-01 — Persistent preview selects a future frame

The persistent decoder's playback path selected the first frame at or after a requested timestamp. With source PTS [0, 40, 80], requests at 1 or 39 ms could display the 40 ms frame and show subtitle content early. An earlier stateless-preview fix did not cover this separate path.

The [persistent decoder](https://github.com/KiaroSama/Numera-Video-Sub-Finder/blob/760c4f7ddb263e057e035444401615311cbd7fe3/crates/media-native/src/decoder.rs) now retains the current covering frame and one lookahead frame. Forward requests stay on the covering frame until the next actual PTS. Strict forward/backward frame stepping retains adjacency semantics, and storage/EOF handling remain bounded. The UI clock continues advancing when consecutive requests correctly return the same covering frame.

Review [decoder regressions](https://github.com/KiaroSama/Numera-Video-Sub-Finder/blob/760c4f7ddb263e057e035444401615311cbd7fe3/crates/media-native/src/decoder_tests.rs), [actual native ABI/pixel witnesses](https://github.com/KiaroSama/Numera-Video-Sub-Finder/blob/760c4f7ddb263e057e035444401615311cbd7fe3/crates/media-native/src/abi_tests.rs), and [transport cases](https://github.com/KiaroSama/Numera-Video-Sub-Finder/blob/760c4f7ddb263e057e035444401615311cbd7fe3/crates/ui/src/transport_tests.rs). Require boundaries, repeated requests, backward seeks, strict steps, EOF, VFR gaps and unchanged source pixels. A mock timestamp list alone is insufficient; the Y4M witness decodes actual pixels. Do not restore a future-frame tolerance.

### N29-02 — Play ignores a short seek or frame step

The previous player synchronized the HTML video only when its time differed by more than 150 ms. A valid small seek or frame step could therefore disappear when playback restarted.

[Playback integration](https://github.com/KiaroSama/Numera-Video-Sub-Finder/blob/760c4f7ddb263e057e035444401615311cbd7fe3/crates/ui/src/player_media.rs) now uses shared media_time_ms to select the containing millisecond. native_seek_required aligns every millisecond mismatch and handles ended/invalid media state before playback.

Require equality to avoid needless seeks, while 1 ms and 40 ms differences synchronize. Fractional seconds must not round into a later source interval. NaN, infinity, negative and ended state must take the safe path. Run transport regressions and actual GUI playback acceptance; helper tests do not qualify browser/codec performance.

### N29-03 — Scrub thumbnails overlap work and can stay blank

Debounce reduced request frequency without serializing active native work. A last-request marker could also suppress the same position after a busy/error response. Stale-result rejection alone did not bound work or enable deliberate retry.

The [thumbnail queue and regressions](https://github.com/KiaroSama/Numera-Video-Sub-Finder/blob/760c4f7ddb263e057e035444401615311cbd7fe3/crates/ui/src/thumbnail_queue.rs) own one active request and only the latest pending request. ScrubPreview shares native busy ownership across mounted previews, source epochs and request serials, with bounded debounce, route checks and object-URL cleanup. Leaving hover invalidates publication while retaining ownership until the worker finishes. A later hover may retry an error; there is no autonomous error loop.

Cover slow completion, rapid replacement, repeated positions, returning to the active position, cached results, errors, duplicate completion, source replacement, route changes and component disposal. A stale image must never publish over a new source, a second native thumbnail request must not start while the first remains owned, and abandoned URLs/busy ownership must be released.

### N29-04 — Cue recognition loses masks or cue identity

Re-recognition ignored extraction exclusion masks. Optional visual retry admitted a nonzero cue ID and source time without consistently binding the selected cue interval. Timeline inversion also needed propagation through actual OCR, and unsaved split/retimed cues needed support without accepting forged settings.

[Shared preprocessing](https://github.com/KiaroSama/Numera-Video-Sub-Finder/blob/760c4f7ddb263e057e035444401615311cbd7fe3/crates/app/src/preprocessing.rs) now crops, optionally negates RGB, then applies exclusions so masked pixels remain black. regions::inversion_at validates global bounds and the enabled half-open interval. Defaulted native request fields preserve legacy JSON callers. Desktop cue_region binds cue ID, configured track/region, cue interval and original source duration where available. prepare_review_request builds a detached validated snapshot of visible Review edits without publishing them. Source grants and fingerprints remain required. CLI extraction and cue recognition share this validated policy.

[Visual retry](https://github.com/KiaroSama/Numera-Video-Sub-Finder/blob/760c4f7ddb263e057e035444401615311cbd7fe3/crates/desktop/src/visual_retry.rs) passes masks through assistant::propose_with_exclusions and Operation::Visual while preserving original RGB. It intentionally does not apply OCR inversion or enabled/skip timeline admission to the visual model. It remains bound to the selected cue, original colors and masks, with explicit opt-in, pixel/time limits, cancellation, immutable source identity and success-only proposal application.

Require [recognition regressions](https://github.com/KiaroSama/Numera-Video-Sub-Finder/blob/760c4f7ddb263e057e035444401615311cbd7fe3/crates/desktop/src/recognition_tests.rs), app/native-request/CLI cases and actual specialist/visual model lanes. Reject stale/forged cue IDs, out-of-cue/source times, disabled/gap OCR intervals, changed immutable configuration/fingerprints and absent grants. Admit valid unsaved split cues. Rejection must preserve host/source/cache state. Verify black masked pixels after inversion, original-color visual crops and backward-compatible missing fields. Schema validation alone is not model inference.

### N29-05 — Final-frame cancellation still publishes success

Cancellation raised by the last progress callback could occur after the final loop check. With no subsequent frame, finalization could publish SRT/completion despite cancellation.

[Extraction lifecycle](https://github.com/KiaroSama/Numera-Video-Sub-Finder/blob/760c4f7ddb263e057e035444401615311cbd7fe3/crates/app/src/extraction.rs) now rejects pre-cancelled work before initialization and checks again before successful publication. Only fully committed frame state survives. An endpoint checkpoint resumes straight to finalization without asking for an invalid empty decode interval. Partial multi-region work rolls back to the last committed frame.

The [real native timeline/VFR/cancellation witness](https://github.com/KiaroSama/Numera-Video-Sub-Finder/blob/760c4f7ddb263e057e035444401615311cbd7fe3/xtask/src/extraction_timeline_witness.rs) cancels after early progress and at final source PTS 200 ms for a 25–250 ms job. Require cancellation, no SRT, processed_ms equal to 250, and the exact active final interval. Resume must decode/report no extra frame and produce expected SRT bytes. A changed timeline policy must reject resume without modifying its checkpoint/output. Do not delete resumable work or publish partial success.


### N29-06 — Complete PR verification was coupled to protected-main signing

The existing native path admitted only main and protected signing inputs. That release boundary was appropriate, but candidate code lacked a complete usable unsigned review path.

Manual verify.yml dispatch now routes non-main refs to [unsigned-review.yml](https://github.com/KiaroSama/Numera-Video-Sub-Finder/blob/760c4f7ddb263e057e035444401615311cbd7fe3/.github/workflows/unsigned-review.yml) at the same commit. It uses read permissions, no inherited signing secrets, no deployment environment, no persisted checkout credentials and token-enforced read-only caches. Four native targets run with at most three simultaneous jobs and two build/test threads per target. Timeouts stay bounded. Windows ARM64 is listed first in the inventory to reduce scheduling delay; runner scheduling itself is not guaranteed.

The route builds native dependencies, media adapter, CLI, WASM and desktop. It runs all five Rust suites, real OCR/CLI fixtures, representative multilingual extraction and cue recognition, a Japanese specialist numeric case, an isolated optional visual numeric model and instrumented GUI acceptance. Aggregate admission binds review.json to source, target, run and attempt. Suite/model/GUI summaries must match source/target, have nonzero cases and report success without failures/skips. The extraction-lifecycle receipt must match source and report passed/timeline.passed with actual intervals; its schema has no independent target/count field. GUI details are tied to the source-bound summary. Native provenance and actual extraction evidence are mandatory.

Linux x64 additionally requires unchanged 80% overall and 90% critical coverage before integration. Both the extracted extraction_timeline.rs commit/rollback helper and shared preprocessing.rs crop/mask logic remain in the [critical denominator](https://github.com/KiaroSama/Numera-Video-Sub-Finder/blob/760c4f7ddb263e057e035444401615311cbd7fe3/xtask/src/coverage_scope.rs). The reporter's negative cases must fail when either helper is uncovered even if overall coverage exceeds 80%. Moving code to another module must not relax its gate. Earlier retained evidence already covered all 74 preprocessing lines; this correction prevents classification drift rather than claiming a demonstrated current coverage gap.

Require all four targets and aggregate, including source-bound language-scroll.json, ocr-timeline-observation.json and modal-geometry.json. Snap observations must also be embedded identically in the timeline receipt. Worker faults, missing-native maintenance, local package relocation, OCR-stage and separate production-window witnesses supply positive runtime evidence. All 16 approved exclusions remain unchanged. Package bytes stay in CI scratch; no release assets are published. Six deliberately skipped protected-main routing jobs do not represent skipped candidate native tests. Main's 14 principal statuses remain separately mandatory after integration; non-main verification must never satisfy signed release qualification.

### N29-07 — Native libraries lag security fixes; the update exposes ARM64 incompatibility

Upstream Tesseract 5.5.5 and FFmpeg 9.0.3 correct published security/memory defects. This is verified upstream maintenance, not a claim that a set of exploitable Numera attacks was reproduced. Existing hash-verified models, RGB bounds, LSTM-only processing and restricted segmentation remove several Tesseract advisory preconditions.

The coordinated [overlays and provenance](https://github.com/KiaroSama/Numera-Video-Sub-Finder/blob/760c4f7ddb263e057e035444401615311cbd7fe3/ci/ports/README.md) and [native lock](https://github.com/KiaroSama/Numera-Video-Sub-Finder/blob/760c4f7ddb263e057e035444401615311cbd7fe3/ci/native-lock.json) advance Tesseract 5.5.4 → 5.5.5 and FFmpeg 9.0.2 → 9.0.3, including SHA-512 pins, provisioner/inventory admission, notices and strict Tesseract production-version checks. FFmpeg has pinned source provenance and actual-loaded version/ABI witnesses; the PR does not add a new exact FFmpeg patch-string production-health check.

Tesseract source is 4292f6890aa86ef64eba32090358f40f69dd6d28; FFmpeg source is 76c070aa057b590b75343e848f8b98b03c496572. The original three Tesseract patches and fourteen FFmpeg patches apply to downloaded sources. Thirteen FFmpeg patches remain byte-identical to the fixed vcpkg baseline; patch 0052 drops only an upstreamed swscale hunk and retains its Vulkan guard. The Tesseract C header is unchanged. Retain archive sizes/hashes and verification limits in the overlay notes. GitHub verified annotated-tag metadata is not local GPG/archive-signature verification.

Hosted Windows ARM64 builds exposed eight unresolved NEON symbols. Tesseract CMake omitted uppercase ARM64, excluding three implementation files; simply copying upstream's open [PR #4635](https://github.com/tesseract-ocr/tesseract/pull/4635) would not cover all new activation operations. The scoped [compatibility patch](https://github.com/KiaroSama/Numera-Video-Sub-Finder/blob/760c4f7ddb263e057e035444401615311cbd7fe3/ci/ports/tesseract/fix-windows-arm64-neon.patch) admits those sources, aligns _M_ARM64 guards, uses native MSVC arm64_neon.h, vdup_n_s8 lane initialization and compatible vector arithmetic/masks. GNU/Clang interpolation is retained; MSVC uses equivalent ordered intrinsics under precise floating-point behavior. NEON dispatch and optional SDOT fallback remain enabled; the update is not rolled back.

Require the [actual installed-DLL numerical probe](https://github.com/KiaroSama/Numera-Video-Sub-Finder/blob/760c4f7ddb263e057e035444401615311cbd7fe3/ci/ports/tesseract/neon-check.cpp) and [receipt admission](https://github.com/KiaroSama/Numera-Video-Sub-Finder/blob/760c4f7ddb263e057e035444401615311cbd7fe3/xtask/src/ci_native_simd.rs). tesseract-simd.json must bind source/target and equal the native-inventory.json object. Require real NEON selection, exact scalar/vector activation and float-to-int8 parity across vector/tail and rounding boundaries, in-place activation, output guards and integer matrices checked against independent scalar sums. Accept exactly 12 vector plus 42 matrix cases (54 total), or 84 matrix cases (96 total) when optional SDOT actually ran; sdot_exercised must agree. Require zero failures/skips and ordinary OCR/model/GUI acceptance too. A successful link or processor-feature string is not numerical equivalence. Preserve all native patch/probe inputs in the cache/provenance fingerprint.

### N29-08 — Opening another raw video retains the previous timeline

Raw-video replacement reset preview/history but retained the old durable timeline/global bounds and accepted them as the new clean baseline. A saved 60-second source with a 50–60-second segment could therefore complete empty extraction after replacement with a 10-second source. Project-to-project loading was a different path.

[Ui::admit_source](https://github.com/KiaroSama/Numera-Video-Sub-Finder/blob/760c4f7ddb263e057e035444401615311cbd7fe3/crates/ui/src/source_admission.rs) now checks the bound fingerprint first, consulting a loaded project's fingerprint only when no source is bound. A different raw video clears timeline and resets global bounds to zero/unbounded before baseline capture, while preserving reusable OCR settings, regions, exclusions and provider requirements. Same-source regrants preserve authored times. Project binding and queue admission retain separate configuration semantics.

Require [identity regressions](https://github.com/KiaroSama/Numera-Video-Sub-Finder/blob/760c4f7ddb263e057e035444401615311cbd7fe3/crates/ui/src/source_admission_tests.rs) for shorter/longer replacements, same-source regrant, unbound matching-project regrant and both current-source/stale-project directions. The [actual GUI witness](https://github.com/KiaroSama/Numera-Video-Sub-Finder/blob/760c4f7ddb263e057e035444401615311cbd7fe3/xtask/src/gui_source_switch.rs) authors an inverted 2000–5000 ms interval on the six-second fixture, admits a one-second contrast source through production admission, then requires no clips, global zero/unbounded, a clean baseline and retained reusable settings. Preserve source-timeline-reset.json and queued-source pixel/identity checks. Do not indiscriminately clear low-level replace_source and destroy a legitimately loaded project's configuration.

### N29-09 — Preview overlaps wrapped playback controls

Actual run142 screenshots showed the preview image extending into the following playback area. Its flex stage could shrink to zero while the image required 160 px and visible handles another 8 px each.

The [Extract stage CSS](https://github.com/KiaroSama/Numera-Video-Sub-Finder/blob/760c4f7ddb263e057e035444401615311cbd7fe3/crates/ui/style.css) reserves image height, handles and top padding; compact/Focus modes account for hidden handles/padding. Existing panel scrolling handles insufficient space. The [geometry/interaction witness](https://github.com/KiaroSama/Numera-Video-Sub-Finder/blob/760c4f7ddb263e057e035444401615311cbd7fe3/xtask/src/gui_timeline.rs) checks five layout states, narrow/wide inspector settings, restored layout, positive preview height, containment, non-overlap and no document overflow. Inspect screenshots as well as flags.

Snap's off/enabled/idle screenshot must use naturally settled colors/opacity 1 within three seconds. Retain immediate/final observations and bounded animation diagnostics. An older red screenshot alone did not establish a persistent Snap-state bug. The witness does not disable transitions or restyle the product to pass. Preserve Focus and manual resize behavior.

### N29-10 — Closing Shortcuts can move the whole workspace offscreen

In [run146](https://github.com/KiaroSama/Numera-Video-Sub-Finder/actions/runs/46273421486), source b58c7ed, both Linux targets passed 605 Rust cases and native OCR/model/multilingual stages, then failed language setup before any ArrowDown. Their verified archives retained a 900 px viewport/body, 1772 px root scroll height, 380 px page offset and an offscreen search field. The stricter keyboard gate exposed a distinct product layout failure.

The shared dialog stylesheet relied on browser :modal positioning while retaining the closed box during a 150 ms discrete display transition. Final Shortcuts close precedes the failure; ordinary dialog positioning can place the retained sibling after the shell. The measured extent matches 900 + 876 − 4 px. Source, dimensions and the linked WebKit report strongly support this mechanism, but the old receipt did not capture the dialog's computed rectangle.

Explicit position: fixed, zero inset and automatic margins now keep all three studio dialogs viewport-bound while preserving centered resting layout and existing transitions. The [close-boundary witness](https://github.com/KiaroSama/Numera-Video-Sub-Finder/blob/760c4f7ddb263e057e035444401615311cbd7fe3/xtask/src/gui_dialog_geometry.rs) observes actual About, Shortcuts and unsaved-close Cancel handlers immediately, at attribute changes, in a microtask and on every animation frame. It requires fixed/contained boxes, unchanged root geometry/scroll and workspace identity, at least 200 ms observation, three hidden/unlocked frames and completion within three seconds. A capped observation list retains the first failure. Native close is requested only after a nonbusy dirty/draft probe; Cancel preserves the exact probe/workspace and never discards edits or exits the app.

Require source/target-bound modal-geometry.json and the unchanged independent language gate. The latter retains raw setup, rejects document overflow before normalization, settles a focused visible input at root zero over three stable frames within three seconds, then permits no outer scroll/focus correction during eight expected ArrowDown advances. Final focus, visibility, selection and highlight are independently checked. Do not replace the fix with a sleep, page reset or post-animation-only assertion.

### Additional execution corrections already included

Run141's new VFR fixture combined output -r 10 with -fps_mode vfr. Replacing the conflicting rate request with -enc_time_base:v 1:10 preserves selected frames and required PTS/duration/output assertions; this was a fixture error, not evidence of an FFmpeg regression.

Failure logs were initially staged beneath a hidden directory and omitted from upload. Staging now uses visible approved relative paths, rejects hidden/out-of-root/reparse paths and retains newest approved tails with deterministic ties. Hidden-file uploads remain disabled, with unchanged 1 MiB/file, 16 MiB total and 64-file limits.

Run142's theme observation read transitioning panel colors with changed root tokens. Transition timing was inferred from ratios/source, not retained old raw colors. The final theme witness waits up to three seconds for browser-resolved colors, retaining failure observations and preserving all contrast/accent/pixel/logo checks. Old run143 language geometry lacked enough boundary data to establish its exact cause; the strengthened observation later exposed N29-10. Earlier partial successes do not qualify the final candidate.

## 4. Premiere-style timeline contract

The [editor](https://github.com/KiaroSama/Numera-Video-Sub-Finder/blob/760c4f7ddb263e057e035444401615311cbd7fe3/crates/ui/src/timeline_editor.rs) belongs to the existing Leptos Extract view. It provides a ruler, draggable playhead, V1 source context and OCR1 clips. Selection (V) moves clips; handles trim edges; Razor (C) splits at the pointer, while Split uses the playhead. Controls include snapping to the playhead, horizontal scroll, zoom 1–32, Fit, keyboard ruler navigation, numeric start/end, independent In/Out marks, enable/skip, inversion, removal and reset. V/C/zoom shortcuts apply inside timeline controls, excluding text entry.

Whole range clears clips/draft marks while retaining explicit global extraction bounds. Move/trim uses a detached draft and commits one changed Undo entry on release; Razor commits on activation, while playhead navigation is not a configuration edit. Escape, blur, source/route replacement, busy state or incompatible configuration changes cancel stale drafts.

[TimelineSegment](https://github.com/KiaroSama/Numera-Video-Sub-Finder/blob/760c4f7ddb263e057e035444401615311cbd7fe3/crates/core/src/timeline.rs) is a validated sorted non-overlapping half-open interval with start_ms, end_ms, enabled and invert; at most 256 segments are admitted. Empty serialization is omitted to preserve legacy project/checkpoint identity. Populated timelines process only enabled covered intervals; gaps/disabled clips skip OCR. All timestamps remain source-relative. Reject zero/negative-length, overlap, malformed modes, out-of-source UI edits and excess counts before resource access.

timeline_slices divides each source-frame interval at policy boundaries. extraction_timeline.rs flushes trackers and resets OCR/signature caches on segment transitions even for equal adjacent text. All regions commit atomically per source frame. Evidence retains original-color masked crops even when OCR receives inverted pixels.

Nonempty timelines admit preroll and one boundary lookahead beyond selected end to bracket intervals beginning inside a frame or ending in a long VFR gap. Lookahead is not recognized or emitted outside the selected end; resume discards committed preroll. The real VFR fixture observes PTS [0, 200, 300], confirms the first estimated duration is shorter than 150 ms, and requires selection 150–175 ms to emit exactly that cue/SRT interval.

In/Out marks are transient drafting state, not global bounds. Adding a later clip must not exclude an earlier one; disjoint 500–1500 and 3000–4000 ms ranges are mandatory regression cases. Invalid numeric edits restore the accepted value with an error. Split selects the new right interval; moving preserves duration; trimming respects neighbors/positive duration. Zoom stays within its viewport.

Save/reopen, durable dirty comparison, Undo/Redo, re-OCR, cancellation, resume and [CLI regressions](https://github.com/KiaroSama/Numera-Video-Sub-Finder/blob/760c4f7ddb263e057e035444401615311cbd7fe3/crates/cli/src/timeline_tests.rs) share this contract. Extract/benchmark, bulk and queue-add accept repeated --segment START_MS:END_MS:ocr|invert|skip. Example: --segment 1000:4000:ocr --segment 4000:6000:invert --segment 6000:7000:skip. Do not reorder source time, collapse clips into one global bound, or implement inversion only as CSS.


## 5. Dependency refresh and optional improvement decisions

Recheck current releases before integration. Update compatible newer dependencies/lockfiles under the Rules and verify the resulting final SHA. Coordinate coupled families together. If a candidate cannot safely be admitted, record the concrete compatibility reason; do not blindly accept a release candidate or leave a half-updated toolchain.

- SHA-2 0.11.1 → 0.11.2: update the exact workspace pin/lockfile and recheck hashing/identity contracts.
- Clap 4.6.9 → 4.6.10: update parser pin/lockfile and CLI regressions.
- Tauri runtime/build/CLI 2.12.5 / 2.7.6 / 2.12.4 → 2.13.0 / 2.8.0 / 2.13.0: coordinate desktop runtime/build/tools and packaging on every target.
- WASM family 0.2.129 / 0.4.79 / 0.3.106 → 0.2.130 / 0.4.80 / 0.3.107: update wasm-bindgen, futures and JS/Web bindings together with Windows ARM helper pins, hashes and version checks.
- Trunk 0.22.1 → 0.22.2: coordinate both verification paths and frontend tooling.
- cargo-audit / cargo-deny 0.22.2 / 0.20.2 → 0.23.0 / 0.22.2: validate policy/config compatibility and execute supply-chain checks.
- CodeQL action 4.39.4 → 4.39.5: pin immutable commit 915412ff23e8b7659517e607487dbeae018f2934.
- FFmpeg 9.0.3 is applied. Evaluate the newer 9.1 feature line separately for ABI, enabled features and packaging.
- Tesseract 5.5.5 is applied. Retain all native/runtime/model and ARM64 numerical acceptance.

Rust 1.100.1, Leptos 0.8.23 and inspected checkout/cache/artifact versions had no required stable replacement at research time. ORT is explicitly pinned to release candidate 2.0.0-rc.15; this review proposed no replacement. Do not remove the existing glib patch without a demonstrated compatible upstream solution.

Existing weekly Dependabot covers the root Cargo workspace, independent fuzz/Loom workspaces and Actions. Preserve this coverage. Add/correct entries for a real gap instead of duplicating jobs. Native overlays require their own source/ABI review; a green Dependabot update does not validate native compatibility.

Optional product improvements include richer source thumbnail strips, timecode entry formats and keyboard trim increments, configurable snapping to neighboring boundaries, selection persistence where useful, and measured GPU/provider performance on the owner's hardware. Evaluate freely with the owner. Record each proposal as accepted, deferred or rejected with a reason; an optional idea must not become an endless unresolved defect. Do not describe unsupported audio editing, arbitrary multi-video sequencing or reverse-video rendering as delivered.

**Release/repair boundary:** this PR is unreleased source. The inspected v0.8.0 prerelease has twelve installer/archive assets and SHA256SUMS.txt, but no signed runtime-pack manifest/signature or latest.json. Public repair therefore encounters missing release metadata; [installation documentation](https://github.com/KiaroSama/Numera-Video-Sub-Finder/blob/760c4f7ddb263e057e035444401615311cbd7fe3/docs/installation.md) already records this availability limit. Protected repair acceptance uses locally acquired signed same-source packs and excludes public HTTP download/restart qualification. Exact application version, target and compiled source SHA are authenticated before activation; obsolete managed selections fall back to available bundled runtimes. Preserve these checks.

Before a new distributable release, choose an unused version greater than 0.8.0, coordinate application/plugin/version metadata and verify that final source. If public repair/update availability is promised, publish the actual required signed assets and complete download/activation/restart acceptance. A version bump alone does not provide missing assets. Preserve existing release tags/assets.

## 6. Finite verification, integration and cleanup

The fourteen principal main contexts are defined by the actual verification workflow:

| Context family | Required contexts |
|---|---|
| Native inventory and aggregate | `native / inventory`; `native / required` |
| Native platforms | All four `native / native (...)` entries: Linux x64, Linux ARM64, Windows x64 and Windows ARM64, with the workflow's full runner/target labels |
| Portable analysis | `portable / loom`; `portable / miri`; `portable / mutation`; `portable / fuzz` |
| Dependency policy | `dependencies / dependencies` |
| Source analysis | `source-analysis / analyze (rust)`; `source-analysis / analyze (actions)` |
| Final aggregate | `required` |

The informational `announce` job is additional. Read the workflow at the actual final source if names change; do not satisfy this ledger with matching names attached to another commit. “Protected” here describes the owner-controlled main/signing workflow and deployment environment, not a claim that GitHub branch protection or a ruleset is enabled.

1. Read Rules/hooks and complete the configured SpecKit chain. Fetch actual main/PR heads, all PR states, refs and human commit identities. Preserve concurrent changes. Maintain one acceptance ledger mapping each issue above to code, regression and final evidence.

2. Review PR #29 and the documentation-only delivery PR in full. Use its precise counterexamples and regressions. Fix a failed requirement at its cause and related call paths together. Complete accepted dependency, documentation and tracked-cleanup changes together, then commit/push with the required email before final candidate verification. For repeatedly failing items, strengthen the specific boundary/negative case and source-bound evidence. Do not retry unchanged commands indefinitely, merely enlarge timeouts, or weaken admission.

3. Reuse the successful candidate run in Section 2 only if it still matches the actual candidate head and all required checks/artifacts. Otherwise run the owner-controlled verify.yml workflow on that exact branch, for example: gh workflow run verify.yml --repo KiaroSama/Numera-Video-Sub-Finder --ref <candidate-branch>. Follow all four targets to completion, inspect failures and verify downloaded evidence identities. Metadata-only PR-body edits do not change a tested source. This handoff is delivered in a separate documentation-only PR; do not relabel the application's run as qualification of that document commit. Batch its integration with all accepted work before final verification. Any new source, dependency, repository-documentation or tracked-cleanup commit requires verification of the resulting final candidate/main SHA.

4. Inspect timeline screenshots/JSON, native extraction lifecycle/VFR/cancellation, suite counts and model receipts. Preserve current limits and all sixteen approved coverage exclusions; do not exclude a new function to pass. Distinguish CPU runner execution from physical GPU qualification, programmatic DOM activation from physical OS gestures, and numeric/synthetic-model admission from independent real-language accuracy.

5. Under the owner's Rules, merge each acceptable PR; otherwise manually correct/integrate its work and close the superseded PR with evidence. Resolve every secondary branch and audit resulting human author/committer identities. Commit and push all accepted integration changes with Kiaro.Sama.Dev@gmail.com. Do not leave corrections only in a working directory.

6. Finish tracked cleanup and tag/badge metadata corrections before the last main verification. The tag badge must derive its version dynamically from GitHub tags and link to the repository's tags; never embed a copied version literal. The stable-release badge is explicitly labeled and may legitimately differ from the latest prerelease/tag. If a release is approved, advance version/plugin/release metadata together. Do not move an existing tag to make badges match. Publication has a separate protected qualification gate.

7. **Run protected Final verification on the actual final main commit after every integration, history-correction and tracked-cleanup commit. All fourteen principal main CI statuses must be attached to and displayed on that newest commit.** Require native, portable mutation/Loom/fuzz/Miri, dependencies, CodeQL and aggregate gates with existing floors. A green parent, latest-run badge, unsigned PR result or skipped required job is insufficient. A further commit invalidates the final-head claim and requires corresponding verification again. Batch accepted changes before this run to avoid needless cycles.

8. After retaining required final evidence, remove task-owned untracked temporary files, caches, abandoned generated builds and unused old test outputs. Remove obsolete tracked duplicate implementations before Step 7. Leave the active project clean and unambiguous. Preserve useful source tests, licenses, videos/projects, model resources and reproducibility evidence. Cleanup does not authorize deleting unrelated files or rewriting compliant Git history. Verify no runtime input was removed and require clean Git status.

9. Finish with every PR merged or closed according to Rules, all branches accounted for, accepted work pushed and no known acceptance failure deferred to another session. Report integrating SHAs, final-main check links, test scope/counts, dependency decisions, PR/branch dispositions and cleanup. If a real external gate cannot be met, record its exact blocker/evidence rather than manufacturing success.

## 7. Primary references and repository evidence

- [PR #29](https://github.com/KiaroSama/Numera-Video-Sub-Finder/pull/29) and [source-linked audit](https://github.com/KiaroSama/Numera-Video-Sub-Finder/blob/760c4f7ddb263e057e035444401615311cbd7fe3/docs/audit-2026-11-29.md).
- [Testing contract](https://github.com/KiaroSama/Numera-Video-Sub-Finder/blob/760c4f7ddb263e057e035444401615311cbd7fe3/docs/testing.md), [CI matrix](https://github.com/KiaroSama/Numera-Video-Sub-Finder/blob/760c4f7ddb263e057e035444401615311cbd7fe3/docs/ci-matrix.md), [acceptance scope](https://github.com/KiaroSama/Numera-Video-Sub-Finder/blob/760c4f7ddb263e057e035444401615311cbd7fe3/docs/acceptance.md), [overlay provenance](https://github.com/KiaroSama/Numera-Video-Sub-Finder/blob/760c4f7ddb263e057e035444401615311cbd7fe3/ci/ports/README.md) and [v0.8.0 assets](https://github.com/KiaroSama/Numera-Video-Sub-Finder/releases/tag/v0.8.0).
- [Adobe timeline navigation](https://helpx.adobe.com/uk/premiere/desktop/edit-projects/change-clip-sequence/navigation-controls-in-the-timeline.html) and [tools panel](https://helpx.adobe.com/uk/premiere/desktop/get-started/tour-the-workspace/tools-panel-and-options-panel.html).
- [CSS flexbox sizing](https://www.w3.org/TR/css-flexbox-1/), [transition computed values](https://www.w3.org/TR/css-transitions-1/), [CSSOM scrolling](https://www.w3.org/TR/cssom-view/) and [HTML focus options](https://html.spec.whatwg.org/multipage/interaction.html#dom-focus).
- [HTML dialog positioning](https://html.spec.whatwg.org/multipage/rendering.html#flow-content-3), [WebKit modal-exit positioning](https://bugs.webkit.org/show_bug.cgi?id=296925) and [overlay/top-layer exit support](https://bugs.webkit.org/show_bug.cgi?id=276727).
- [Leptos dynamic iteration](https://book.leptos.dev/view/04_iteration.html), [FFmpeg filters](https://www.ffmpeg.org/ffmpeg-filters.html), [video options](https://ffmpeg.org/ffmpeg.html#Video-Options) and [encoder timebase options](https://ffmpeg.org/ffmpeg.html#Advanced-options).
- [Tesseract 5.5.5](https://github.com/tesseract-ocr/tesseract/releases/tag/5.5.5), [FFmpeg downloads](https://ffmpeg.org/download.html), [AVI odd-dimension fix](https://github.com/FFmpeg/FFmpeg/commit/dbe1757da0c8bbd0dca7c5c65665348115bda510) and [narrow-source scaling fix](https://github.com/FFmpeg/FFmpeg/commit/72e77086a7efa210f29aab296944c61cf310e541).
- [Tesseract ARM64 PR #4635](https://github.com/tesseract-ocr/tesseract/pull/4635), [pinned CMake source](https://github.com/tesseract-ocr/tesseract/blob/4292f6890aa86ef64eba32090358f40f69dd6d28/CMakeLists.txt), [MSVC ARM64 intrinsics](https://learn.microsoft.com/cpp/intrinsics/arm64-intrinsics) and [MSVC floating-point contraction](https://learn.microsoft.com/en-us/cpp/build/reference/fp-specify-floating-point-behavior?view=msvc-170).
- [Tauri releases](https://github.com/tauri-apps/tauri/releases), [WASM bindings 0.2.130](https://github.com/wasm-bindgen/wasm-bindgen/releases/tag/0.2.130), [Clap 4.6.10](https://github.com/clap-rs/clap/releases/tag/v4.6.10), [SHA-2 changelog](https://github.com/RustCrypto/hashes/blob/sha2-v0.11.2/sha2/CHANGELOG.md), [Trunk releases](https://github.com/trunk-rs/trunk/releases), [RustSec releases](https://github.com/RustSec/rustsec/releases), [cargo-deny releases](https://github.com/EmbarkStudios/cargo-deny/releases) and [CodeQL 4.39.5](https://github.com/github/codeql-action/releases/tag/v4.39.5).
- [GitHub manual dispatch](https://docs.github.com/en/actions/how-tos/manage-workflow-runs/manually-run-a-workflow), [reusable workflows](https://docs.github.com/en/actions/how-tos/reuse-automations/reuse-workflows), [cache access modes](https://docs.github.com/en/actions/reference/workflows-and-actions/dependency-caching), [status badges](https://docs.github.com/en/actions/how-tos/monitor-workflows/add-a-status-badge), [Shields release parameters](https://shields.io/badges/git-hub-release) and [repository tags](https://github.com/KiaroSama/Numera-Video-Sub-Finder/tags).
- [Official SpecKit guidance](https://github.com/github/spec-kit/blob/main/docs/installation.md); the owner's configured Rules determine the actual chain/commands.

**Do not finish at “changes suggested” or “PR reviewed.” Complete authorized integration, every PR/branch disposition, final-commit CI, required email audit and cleanup in this same session.**
