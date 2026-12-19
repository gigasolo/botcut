# BotCut studio · GPUI migration plan

The v2 launcher now opens the GPUI editor. This document records the original UX targets and the six implementation phases. See the [editor guide](../v2/SCHEMA.md) for current behavior.

## Start with the moment that failed

A founder changed a 30-second limit to 90 seconds and clicked **Create new cut** twice. Three versions existed, all 28.02 seconds. The updated engine can now produce 84.64 seconds on that recording. The interface still needs to answer three questions every time. Did it start? Which version am I watching? What changed?

Use that recording as the first acceptance case. Keep V3 playable while V4 is built. When V4 is saved, show **V4 ready · 1:24.6 · 56.6s longer** and offer **Compare with V3**. On an identical result, say **V4 uses the same footage as V3** and offer **Review brief**. Explain a pin or lack of additional usable material only when the engine confirms the reason.

## One working screen

Proposed wide layout while a new cut is running. The times below illustrate the interaction.

```text
BotCut   GTM and our products   V3 ▾       Creating V4 · 0:08       Settings
─────────────────────────────────────────────────────────────────────────
                                                │ Brief             Edit
                                                │ Product demo · Up to 1:30
                                                │
              Video playing from V3             │ Moments     Transcript
                                                │
                                                │ 1  Customer segments
                                                │    0:00 – 0:28
                                                │    Pin   Replace   Remove
                                                │
────────────────────────────────────────────────┤
Play    0:12 ━━━━━━━●────────── 0:28    Focus   │
─────────────────────────────────────────────────────────────────────────
Choosing supporting footage · On this device           Details    Cancel
```

When ready, show **Export MP4** as the primary action next to playback. Keep **Edit brief** in the right panel. The brief editor owns **Create new cut**. The version menu lists versions with duration and brief. A change to the brief previews its scope before submission, including the current saved version, the duration ceiling and any pinned opening.

| GigaStreamer pattern | BotCut decision |
| --- | --- |
| Program preview on the left, scenes on the right | Move the current left script pane to a right panel. Start around 320 px for text. Show the active moment, its duration and a source thumbnail. Click to loop with context. Show editing actions for the selected moment. |
| Live state and recording clock | Show the current playable version separately from the job and elapsed time. The header should read **Playing V3 · Creating V4** when both are true. |
| Controls beneath the picture | Keep play, time, a scrubber with cut marks, captions and export. Use one menu for output options. Keep guides, warnings and editing marks out of the export. |
| Focus modes and keyboard guide | F cycles Studio, Focus and Clean. Esc returns. J toggles safe areas. ? opens shortcuts. Keep Space for playback and use Ctrl+K for commands. Ignore global shortcuts while typing. |
| Settings workspace and actionable notices | Pick transcription before import. Choose opening selection in the brief. Show the actual worker when used and explain when a pin bypasses selection. Keep errors open with recovery actions. |

At 960×640, collapse the panel into a Moments drawer when keeping it open would squeeze the picture. Preserve a visible button to reopen it. In Clean view use only a compact task indicator outside the video while work is running. On an empty window offer **Open recording** or drop. From GigaStreamer, **Cut in BotCut** enters the same import flow. Show the first decoded frame as soon as available.

## Processing is part of the editor

The former Qt shell treated process diagnostics as status. A slow transcription or a single long render can look stalled. Keep a dedicated footer row whose size stays stable as messages change. Put technical logs behind **Details**.

| User action or stage | Proposed visible status | Controls and outcome |
| --- | --- | --- |
| Drop footage | Reading 2 of 3 recordings | Cancel. Show the current filename in Details. |
| Transcribe | Transcribing on this device · 0:42 elapsed | Show real audio coverage if available. For Superwhisper show the configured processing route before sending audio. |
| Find visuals | Looking for screen changes · 1:12 of 3:58 | Show analyzed media time when measured. Skip cached steps. |
| Create a cut | Creating V4 · Reviewing the transcript | Show the target immediately. Reuse the transcript. Allow V3 playback and seeking. |
| Remote selection | Waiting for Qwen4 on Huey | Show connection, verification and selection separately. If automatic routing retries, say **Huey unavailable · Trying Duey**. A pinned host gets Retry or an explicit route change. |
| Compile and save | Preparing preview, then Saving V4 | Keep V3 active until the revision and preview are usable. Briefly disable cancel during atomic publication. |
| Export | Exporting V4 · 0:42 of 1:25 | Use completed rendered time. Show **Checking audio and video** until verification and publication finish. |
| Success | V4 exported · 1080p · 1:24.6 | Keep **Play** and **Show in folder** available. Report a failed subtitle save separately if the MP4 already exists. |
| Failure | Couldn’t reach Huey · V3 is safe | Persistent Retry, Change worker and Details. Preserve the attempted brief and previous cut. |
| Cancellation | Canceling export, then Export canceled · V3 unchanged | Confirm only after workers stop and temporary output is handled. Never count a late reply as success. |

### Feedback rules

- Acknowledge an action in the next paint, targeting under 100 ms. Prevent duplicate submissions immediately. Keep the previous picture visible. Disable only commands that would conflict with the active job.
- Use a measured bar for countable work, an activity indicator and elapsed clock otherwise. Never invent an overall percentage or ETA. For parallel renders sum each span’s completed media time once. Include reused spans and keep verification distinct from rendering.
- Refresh elapsed time once per second. Track worker liveness separately from actual progress. After 15 seconds without a measurable advance show the last confirmed step and elapsed wait. A live model without intermediate output may still be working. Offer retry when a timeout or failure is confirmed.
- Keep warnings and failures until resolved or dismissed. Use text with color, keyboard-accessible actions and screen-reader announcements for stage changes. Avoid announcing timer ticks. Keep the full message available at narrow widths.
- Compare output source ranges, picture replacements, timing and caption changes. Distinguish an identical cut from a captions-only revision. State the requested maximum alongside the actual duration. Offer one-click switching between the two versions.

## Delivery order and recorded results

1. Added JSON events, elapsed time, cancellation, a pending-job marker and a publication handshake. The GUI checks the project digest before authorizing a save. It disables cancellation at that point and checks the saved file against the engine receipt after a successful exit.
2. Implemented source playback against the mastered WAV clock and optional 960 px seek caches before building the studio. The synthetic test covered 21 spans. The largest sampled clock difference during a concurrent export was 4.4 ms at the decoder mailbox. This excludes compositor and physical audio device latency.
3. Added the GPUI preview, right-hand panel, compact drawer, transport, safe guides, focus modes and persistent job status.
4. Connected numbered cuts, comparison, transcript corrections, pins, picture replacement, undo, redo, Qwen4 routing, transcription choice and export. The GTM test moved from 28.02 seconds to 84.64 seconds when the target changed from 30 to 90. The original projects stayed untouched.
5. Checked ten files locally, including seven source recordings and three previous exports. Each had at least 20 cached seeks. Per-file p95 ranged from 8 to 72 ms. Verified a 3840×2160 export, a 1920×1080 GTM export, synthetic silent-video handoff and recovery on copies. Changed the default launcher.
6. Retired v2 QML, C++ and qmake. The historical root-level Qt editor is separate.

These are developer checks. The ten-file run measured playback, not editorial quality. The Qt offscreen launch comparison had restricted audio. User comprehension, visual baseline approval, accessibility and full end-to-end hardware sync remain separate checks.

## Release checks

- Test a 60-second worker with no intermediate output, a lost worker, a failed retry, cancellation during each phase, duplicate clicks, a late event from a prior job, cached work and restart. No false success, overwritten version or disappearing error.
- On the same hardware, target under 100 ms for input feedback, under 150 ms p95 for cached seeks and picture changes within one output frame across 20 joins. Record memory, dropped frames and drift during active export. Compare timestamps and visible frames against the rendered file.
- Verify the saved and exported revision always matches what the user selected. Ask a new user to identify the playing version, background operation and available recovery action without opening Details.
- Review compact, wide and focus layouts with real content and long errors. Obtain independent visual review and compare against approved baselines. This plan carries no visual sign-off.

## Code to borrow from

- GigaStreamer `src/gui/studio.rs`, `widgets.rs`, `palette.rs` and `sizing.rs` cover layout, keyboard hints, compact modes, controls and frame-relative guides. `src/gui/mod.rs` separates preview updates and 100 ms status polling. Keep live broadcast controls in GigaStreamer.
- GigaMinutes `src/queue.rs` and `src/local_ai.rs` show staged work, cancellation and verified worker routing. BotCut already has [Qwen4 routing](../v2/engine/src/qwen.rs).
- BotCut [main](../v2/engine/src/main.rs), [story](../v2/engine/src/story.rs), [transcription](../v2/engine/src/stt.rs) and [export](../v2/engine/src/export.rs) are the first event producers. Retain the [project contract](../v2/SCHEMA.md).
