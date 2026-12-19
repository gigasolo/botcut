# BotCut Phase 7 · From recording to the right MP4

**Implemented locally** · [Verification and remaining checks](ux/phase7/README.md)

**Design decision** · Keep one studio. Use GigaStreamer’s preview, control placement, focus modes and persistent status. Keep BotCut’s brief, moments and versions in the inspector. A founder should always know which cut is playing, what is being processed and which cut will export.

## The task that decides whether this works

Give a first-time user a recording and this instruction.

> Open BotCut, make a longer demo with a 90-second target, check it against the short cut, then export the longer one without burned captions. Keep the short version.

Record each wrong turn and separate time spent operating the editor from time spent watching or waiting. Run it before changes and after the core workflow works. Log only timings and action names locally. Keep recordings, transcripts, paths and brief text out of telemetry.

The existing GTM fixture is the regression case. Its short cut is 28.02 seconds. With the same settings and local selector the 90-second request produced 84.64 seconds. Version numbers below are illustrative. The next ID follows the highest saved ID, including when branching from an earlier version.

| User action | What the editor should show or do |
| --- | --- |
| Edit brief | Show “Editing a draft from V3” and keep V3 playing. No job or disk write. |
| Choose 90 seconds | Show “Aim for up to 1:30” and the number of pinned lines. Explain if pinned material or a complete sentence can run longer. |
| Create new cut | Acknowledge immediately. Show “Playing V3” in the header and “Creating V4 · Selecting moments · 0:08” in the footer. |
| Finish | Show “V4 ready · 1:24.6 · 56.6s longer than V3” with a direct path back. If the footage is identical, say so and offer **Review brief**. Distinguish caption changes and equal-length picture changes. |
| Switch to V3 | Show “Viewing V3” and **Return to V4**. Edit and export now apply to V3. |
| Export V4 | Show the active version, duration, destination, resolution, burned caption choice and whether a separate SRT will be written. On success offer **Play export** and **Show in folder**. |

## Build order

### 1. Establish the baseline

Capture the current empty, ready, busy, error and export states in BotCut. Pair them with the relevant GigaStreamer studio (sibling repository, `src/gui/studio.rs`), control and focus patterns. Use product design tokens for chrome and keep the video surface neutral. Capture a fixed local demo frame, long project name, long error and silent recording at 960×640 and 1280×800. Check both sides of the current 1000 px breakpoint. Get the proposed visual references approved before implementing screen changes.

### 2. Protect the active cut and simplify the brief

The [Compare button](../v2/playback/src/view.rs) currently dispatches Switch. The [load path](../v2/playback/src/edit.rs) resets the draft and clears undo and redo. The [engine](../v2/engine/src/edl.rs) persists the switch. Resolve this before styling the inspector.

- Make direction, format and duration visible together. Use presets and a custom value with inline validation. Cleanup keeps the full take, so hide the duration target in that mode. Show reference and opening selection under **More options**. Always identify a selected remote route before submission.
- Keep the draft scoped to its project and source version. Preserve it across panel changes, cancellation and failure. Warn before discarding unsaved text on project change. Keep the draft separate from manual changes that update the active version. Label the latter “Editing V3”.
- Give the brief one primary action, **Create new cut**. While it is open, demote the duplicate transport call to action. Freeze the submitted settings while the job runs. Restore them if the job fails. Keep the last playable version until the engine confirms publication and the replacement preview is usable.

**Version decision.** Replace **Compare with V3** with **Switch to V3** and a reciprocal **Return to V4**. Use the existing single player. Before switching, explain that the selected cut becomes the edit and export target and that switching clears undo history. Warn only when there is a draft or undo history at risk. Preserve the draft per version in this session. Verify the previous cut’s ranges, pins, caption cues and brief survive a round trip. The project file itself changes when the active cut changes. Defer a separate read-only comparison player.

**Input decision.** Replace Zenity text prompts for direction, reference and duration with inline GPUI editing. Keep OS file pickers. While typing, Space, arrows, F, J, C, M, slash and Ctrl+Z belong to the field. Test selection, paste, undo, IME, tab order, Escape and restoration of focus after a job update. Keep text, caret and selection stable through a full minute of status updates.

### 3. Make processing and recovery legible

Use the [existing job events](../v2/playback/src/jobs.rs) and the [desktop state loop](../v2/playback/src/main.rs). Reserve stable space for task, stage, elapsed time and one recovery action. The header describes the displayed cut. The footer describes the operation. Keep both facts available during work in Focus and Clean. Show the next useful action even when the diagnostic text is long.

| Condition | Expected behavior |
| --- | --- |
| Measured work | Show completed units and total with units named. For unknown duration show stage and elapsed time. No invented percentage. |
| 15 seconds without progress | Keep the last confirmed stage visible and show time since progress. A silent worker can still finish. |
| Cancel | Stop local workers before publication. Keep the old cut playable, preserve the draft and ignore late events. |
| Saving | Disable cancel at authorization. Confirm the saved revision before reporting success. |
| Worker unavailable | Keep the draft with **Retry** and **Change worker**. Make automatic host fallback visible. |
| Stale project or missing source | Explain what changed. Offer reopen, verified recovery to a copy, or reimport as appropriate. Avoid blind retry. |
| Disk full, crash or incomplete render | Verify what exists before offering retry. Never present a temporary file as complete. Keep the last verified cut. |
| MP4 saved, subtitle failed | Keep **Play export** and **Show in folder**. Report the missing SRT separately and preserve the MP4. |

### 4. Make launch and import obvious

Ship a per-user Linux desktop entry named BotCut with a recognizable icon, stable app ID and the existing botcut-v2 launcher. Verify app search, a path containing spaces, opening a project, drag and drop, and GigaStreamer’s **Cut in BotCut** handoff. Keep a single **Open recording** primary action and a secondary **Open project** action.

Show the transcription route before import. Keep local transcription as the default. If Superwhisper is selected, surface the configured cloud or device route when known. Require an explicit choice before sending audio when the route is uncertain. Keep the Qwen4 selection route separate from transcription. Reopening a saved project should trigger neither.

### 5. Confirm export, then polish review

Give the export panel one primary **Save V4 as MP4** action. Derive the label and suggested filename from the confirmed active revision. Recheck the revision when saving. Preview CC and burned captions are distinct settings. Always show which will be delivered.

Repeat the timed task before polishing the inspector. Address any blocker first. Keep keyboard focus visible throughout. Then refine active versus selected moments, stable thumbnail sizing and missing-image states, drag seeking with a final precise seek, and a visible way to end a loop. Keep the controls below the video. Use a compact drawer when the inspector would squeeze the preview or wrap the primary action.

## Acceptance checks

These are proposed release criteria. The two CLI reviews assessed the plan only.

- **Uncoached task.** Three first-time users each finish in three minutes or less of active interaction, with zero wrong-version exports. Ask each to identify the displayed version, the running job and the next recovery action without opening Details. Verify the exported picture and audio against the chosen version, including an equal-duration pair. Duration alone cannot identify the right cut.
- **Speed.** Record input-to-paint and seek-to-displayed-frame times on the same machine. Target p95 below 100 ms for acknowledgement and below 150 ms for at least 20 cached seeks during a recut. Report cold seeks separately. Count zero shortcut leaks while typing.
- **Media.** Verify duration within 0.1 s of the selected cut. Compare preview, burned caption and SRT timings within one output frame. Cover silent footage, identical results, caption-only changes, pins and the 30-to-90-second fixture.
- **Recovery.** Exercise duplicate clicks, a silent 60-second worker, lost worker and failed retry, cancellation either side of authorization, stale revision, missing source, interrupted export, disk full and subtitle failure. Reopen and verify the saved cut after each. No unauthorized writes, false success or duplicate version.
- **Visual and keyboard review.** Fix the frame, clock, font, scale and test data. Pixelmatch against approved references at both desktop sizes with at most 0.5% changed pixels per region. Test every primary action by keyboard with visible focus. Require an independent reviewer to check the anti-slop list and state transitions. No self-approval. Record gaps wherever a baseline is missing.

## Independent CLI review decisions

| Reviewer | Recommendation | Decision |
| --- | --- | --- |
| Grok 4.7 | Time the first run, resolve version identity first, defer secondary polish and test partial writes. | Adopt. Keep focus and caption delivery in the core path. Retry verified work after interruption. Resuming incomplete MP4s is outside this phase. |
| Gemini Neon High | Avoid implicit switches, isolate typing from playback shortcuts, test latency under load, drop compact mode and enforce 1200 px minimum. | Adopt the safety and timing checks. Retain the existing compact layout for tiled laptops. Use one responsive inspector instead of a second editor. |

Leave new AI ranking behavior, conversational editing, automated visual effects, multi-format campaigns, and preference learning for later phases.
