# BotCut 8 and 9 · Local verification

## Studio review

Grok 4.7 and Gemini Neon High independently reviewed both [plans](../../phase-8-9.md) before implementation. The owner-approved Phase 7 ready-state baselines passed Pixelmatch again. At 960×640 the largest region difference was 0.219%. At 1280×800 it was 0.228%. The limit was 0.5%.

Grok rated the first options view 7/10. The revision groups screen controls into two rows, identifies tailnet workers, marks the reference optional and keeps the primary action visible. Grok reviewed the [compact](options-960.png) and [wide](options-1280.png) revisions at 8/10 each. It flagged the dense toggle area and different selection colors for tabs and settings. Only the ready state has an approved pixel baseline.

The installed launcher ran against a synthetic email clip on a virtual display. Enabling the mask option created V2. Export required review. Frame tests compared the opaque region in the decoded preview and MP4, then switched back to the unmasked version. A moving control fixture exercised localized focus and fade timing. Recorded pointer positions can guide the crop through the CLI. Embedded cursors remain part of the source picture.

## Automated coverage

All 51 tests passed on the local build, including 24 engine tests, 10 studio tests and 17 media tests. Both Rust formatting checks and the desktop entry validation passed. Clippy reported nonblocking style warnings.

- Rust engine tests cover screen evidence, reuse across branches, extended unpunctuated speech, pins, manual exclusions, qualified claims and quiet waits.
- Studio tests include the 60-second silent worker and a temporary copy of the GTM project. The 90-second request produced 84.64 seconds from a 28.02-second cut and restored the prior timeline on return.
- Media tests include a canceled batch, three distinct siblings, duplicate suppression, stale masks, masked render cache separation, pointer track bounds, fallback workers and optional timing review. Qwen4 and the hosted timing API used local stand-ins. No recordings went to the CLI plan or layout reviewers.
- Run the [Phase 7 commands](../phase7/README.md) for the regression suite. For a local trial use `python3 v2/tests/trial.py --seconds 45 project.edl.json recording.mp4`. Add `--render` for a temporary MP4. Trial results contain no filenames, frames or transcript text.

## Real footage

The local trial reimported the first recording of each selected project with its segment timings when available. Other recordings used speech detection. Each run requested a 45-second demo and applied auto frame and fades in a second version. This checks processing, duration and edit structure. It cannot measure whether a customer understands the result.

The runs used temporary projects. Original media and transcripts stayed local. Multiple CPU jobs ran concurrently, so these are observations from development runs. The stopwatch covers import through the first saved edit with existing segment text or voice activity detection. It excludes fresh transcription, playback and export.

A 437-second 4K HEVC recording produced a 93-second cut. Its transcript contained long runs without punctuation. The selector now prefers complete passages within budget, limits inferred continuations and keeps explicit conditions. The same input produced a 37.6-second cut on rerun.

Ten separate recordings completed across the development runs, including retries for interrupted processes. Five used existing transcript segments and five used voice activity detection. The final observed durations were 34.41, 37.60, 31.20, 34.31, 35.78, 39.56, 44.68, 10.74, 41.34 and 5.17 seconds respectively. All met the 45-second target after the fix. Only one shot across the ten triggered the automatic crop. Static screens and broad movement usually remain full frame. These clips had no supplied pointer tracks.

The 437-second input took 206.5 seconds on the CPU after the duration fix. On the laptop, VA-API was confirmed with no fallback and produced the same duration in 37.9 seconds. A second 4K HEVC input at 60 fps took 49.1 seconds with hardware decoding. Concurrent workloads differed between runs. First analysis still takes time. Matching source fingerprints allow later cuts to reuse screen evidence across branches.

The human acceptance trial remains open. Have an independent viewer watch each demo muted, describe the result, then check the spoken claim against the source. Record substantive corrections and active editing time separately from processing. The target is eight usable cuts out of ten with at most one substantive correction each, zero changed claims and zero privacy leaks. Sampled OCR alone cannot establish privacy.
