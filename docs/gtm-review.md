> Historical review of the retired v2 Qt interface. See the [current editor guide](../v2/SCHEMA.md).

# BotCut should make one convincing product demo

Review of `v2/clean-slate` at `212f6a9` · December 17, 2026

**Hold v2. Keep the Rust engine. Prove the edit before replacing Qt.** The current product asks a founder to audit a cleaned-up transcript. The job I would pay it to do is find the moment a buyer can see the benefit, make that moment legible, and cut the shortest honest story around it.

Start with founders who record their screen and talk through a feature for two to ten minutes. Give them one captioned clip they can send in a sales conversation or post with a launch. Keep **Clean up the whole recording** for people who already know their story. It has a different contract. In cleanup, deleting a unique idea is a defect. In a short demo, leaving out most of the recording is the point.

## What I would want back

I tried this on a 3m58s GigaStreamer walkthrough. The best opening was buried 83 seconds in. Here is my 11.5-second editorial reference, made manually in FFmpeg with the original speaking voice and lightly edited captions.

| Source | Edit | Why it earns the time |
| --- | --- | --- |
| 01:22.80–01:27.20 | Open on one camera, switch to the other, then show both. Keep the scene selector visible. | The viewer sees the result before hearing any setup. The headline names the benefit even when muted. |
| 01:38.23–01:45.33 | Stay on the two-camera view through the in-person interview use case. | The viewer learns when to use it. Stop before speculation about a future feature. |

I would send this with a sales reply about recording interviews. For a launch, I would ask for **one fresh recording of the same switch**. The footage shows GigaStreamer v0.3.2 with camera shortcuts 3–5. The reviewed source uses 4–6. A polished explanation of the old controls would create support work. This distinction is worth more than another style preset.

That is the product test. Given the goal “Show a solo host how to switch cameras during an interview,” can BotCut find those moments, preserve the selector, warn about the stale version when supplied the current reference, and tell me exactly what to record again? If I supply the new take, replace just that shot. Keep my approved narration and caption corrections.

**Can v2 execute this edit if we give it the answer?** I kept the real silence map, supplied those two ranges as the only two lines in a temporary project and ran `direct --rebuild-only`. The timeline expanded 11.5 seconds to **105.8 seconds**. The first span became 0.46–89.36s and the second became 89.40–106.30s. This was a timeline test, independent of model quality. The first acceptance test should feed in these ranges and prove that nothing outside the approved handles appears in the output.

## What breaks today

The first five findings include local reproductions. The final two come from following the code. These are independent of the GUI toolkit.

| Priority | Evidence | Required change |
| --- | --- | --- |
| Blocker | **An export can contain another project’s audio.** I exported project A with a 440 Hz tone, ingested B with 880 Hz into the same directory, and exported A again. A now contained 880 Hz. The app puts sibling projects together. [Ingest](../v2/engine/src/main.rs#L105) and the [mixer](../v2/engine/src/dsp.rs#L726) share `cache/clip_0.wav` by ordinal. | Isolate each project and revision. Verify source identity and audio stream before reuse. Treat old shared caches as untrusted and rebuild from originals. Stage exports, verify, then publish atomically. Never overwrite a source. |
| Blocker | **Removed material can play.** I selected only three detected speech regions in the walkthrough, starting at 83.16s. The plan started at 0.46s and ran for 104.56s. [snap_cut_in](../v2/engine/src/director.rs#L174) accepts the first qualifying silence. | Snap only in a bounded neighborhood of each edge, within the same clip. Explicit exclusions are hard bounds. Test the rendered audio and frames, including after undo and reopen. |
| Blocker | **Revising can undo the person.** I restored a line and cut a word. Both survived a local rebuild. Sending a new Director note with no model key reset both and returned success. [Retake initialization](../v2/engine/src/director.rs#L327) clears the edits and [the caller](../v2/engine/src/director.rs#L1230) discards the model outcome. | Keep human decisions separate. A failed note leaves the previous revision intact and offers Retry. Compare a successful proposal before applying it. |
| High | **The editor mistakes parallel phrasing for retakes.** On a saved 177-line transcript, the offline pass grouped three distinct examples about owning a first computer, phone and internet connection. It dropped the latter two and kept the dangling phrase “at my house.” [One shared four-word sequence can qualify](../v2/engine/src/director.rs#L370). | Use overlap to find candidates. Require the same proposition and a restart or replacement cue before automatic deletion. Protect changes of object, number, negation and condition. Read the resulting passage across the join. |
| High | **The dimensions and duration can be wrong.** Three 3840×2160 DJI clips exported at 1280×720. [Probe](../v2/engine/src/media.rs#L72) lets the attached JPEG overwrite the movie dimensions. The project reported 5.184s of source for 19.392s of sequential takes. Its 18.784s plan produced 18.375s of video. | Select and map the actual video stream. Track silence and bounds per source. [The clip transition](../v2/engine/src/director.rs#L880) uses the incoming duration to close the outgoing shot. Verify each stream against the compiled plan. |
| High | **The preview is a different edit.** Qt displays the whole line and switches picture at the segment boundary. [Export](../v2/engine/src/export.rs#L138) batches five words, [shifts camera boundaries](../v2/engine/src/export.rs#L208) and masters audio separately. | Compile caption cues, actual picture transitions, framing and mix decisions once. Use that plan for review and export. Label any reduced-quality proxy. |
| High | **AI behavior is hard to predict.** A drop starts ingest, the app can retrieve a key, and [Auto can send audio](../v2/engine/src/stt.rs#L407). Even local transcription can be followed by a remote [text pass](../v2/engine/src/director.rs#L500). Any nonempty note relaxes protection for unique lines. | Make local-only cover the entire job. Show the selected processor and what leaves the machine before first remote use. Report audio-only cleanup, transcript availability and failed instructions distinctly. A request about pace has no authority to remove a claim. |

**The bigger product gap is visual understanding.** A silent eight-second screen recording ingested successfully with zero timeline entries. As explicit B-roll it yielded three candidate beats. The [Rust timeline builder](../v2/engine/src/director.rs#L986) selects main or angle and never places those beats. With speech recognition unavailable I also exported the literal caption “Speech segment 1.” Silent footage should remain usable. Synthetic speech labels must never be publishable captions.

## The experience

1. **Drop a recording or choose Cut in BotCut in GigaStreamer.** Start local indexing immediately. Suggest one editable brief, such as “Show interview hosts how to switch cameras in under 20 seconds.” Infer it from the recording and any supplied launch note. Only ask when two plausible goals produce materially different cuts. Keep duration a ceiling.
2. **Play the cut.** Open on a real frame. Give the movie most of the window. Beside it, show the two or three selected moments with a thumbnail, spoken excerpt and duration. Selecting one loops the join with context. Put the complete transcript, omitted footage and trim handles one action away. Preserve Space, Undo and direct word editing.
3. **Resolve exceptions.** A single review item might read “This recording shows the old camera shortcuts.” Jump to the exact frame and offer Replace shot or Keep. When the take lacks proof, suggest a concrete pickup. When no review is needed, stay out of the way. Never ask someone to validate every removed filler.
4. **Change one thing.** Select a moment and choose Use another take, Hold longer or Keep this. A freeform instruction works on that selection. “Make it shorter” previews the removed seconds and the one idea that would go. Pinning a shot or correcting a name survives every revision.
5. **Export MP4.** Default to one readable landscape file with phrase captions and a sidecar. Allow a clean copy. Use an approved URL or spoken next step only when supplied. Sales replies can end on the proof. Offer vertical only when the action and result can both fit at phone size.

Remove the permanent Edit, Motion and Captions switches from the main decision area. Keep them in output settings. Replace the count of cuts with the running time and any unresolved question. The current 420-pixel script pane makes every deletion look equally important.

## How the AI earns its place

**Start with the visible change.** Use scene events from capture when present. Otherwise sample around screen changes, match visible text and controls to the transcript, and inspect before/action/after frames. Rank candidates by relevance to the brief, visible result, legibility and delivery. Penalize setup time, sensitive material and stale UI. Keep long enough for a viewer to read the result. A silent progress bar completing may be the most valuable second in a demo.

**Build one story from source ranges.** Let the model nominate ordered spoken and visual IDs with a reason, the claim each supports and any missing evidence. Prefer the shortest coherent set that demonstrates one outcome. Preserve dependencies such as “only on the paid plan.” Keep an action and its consequence together. Allow an independent opening to move, then remove its duplicate. Never invent a quote, shortcut, customer result or feature. Treat roadmap talk as tentative.

**Run a second check on the assembled cut.** Compare the claims to their original context, then watch the selected frames at delivery size. Check for a hidden click, clipped response, occluded field, private notification or a caption over the result. A second model can flag ambiguity. Deterministic checks own source identity, exclusions, timing and media validity. Reuse [the older proof pass](../cli/botcut/proof.py), [cover selection](../cli/botcut/broll.py) and [highlight selection](../cli/botcut/short.py) as behavior tests and a baseline.

**Learn only from explicit decisions.** Remember approved product spellings, destination, framing and caption choices per product. If I repeatedly remove introductions, offer that as a default. Keep claims and prices tied to the supplied reference for this edit. A previous export is poor evidence for today's offer.

## GPUI decision

Both sibling apps already target GPUI CE 0.3 and GStreamer 0.24. Use that common stack for a small playback trial. Keep Qt as the comparison until the trial works.

| Borrow | Specific starting point | Boundary |
| --- | --- | --- |
| GigaStreamer at `6f3f58c` | `src/gui/clips.rs` already opens Omacut. Add a BotCut target for a finalized recording. Later, pass a small sidecar of scene changes, source timebase, markers and product version. `src/export.rs` has safe staging and publication. | A mixed master cannot recover individual cameras. Accept ordinary files without a sidecar. Avoid requiring a capture migration. |
| GigaStreamer preview | `src/gui/mod.rs` updates only `PreviewCanvas` through a frame mailbox and releases replaced images. Reuse the paint path, keyboard commands and safe-area guides. | A live preview may discard stale frames. An editor must seek to the requested frame, preroll across cuts and follow the audio clock. Test that separately. |
| GigaMinutes at `3573985` | `src/queue.rs` journals work and checks source identity. `src/review.rs` rechecks evidence and guards revision writes. `src/desk/smoke.rs` exercises real GPUI flows with isolated helpers. | Adopt the source jump, review, retry and recovery patterns. Leave the meeting library, inbox and assistant workspace behind. |

Make Rust the sole owner of source assets, analysis, proposed selections, human changes and the compiled render plan. The UI sends commands against a revision. Analysis is reusable by source fingerprint. Exports are immutable snapshots. Start with the existing CLI boundary. Avoid maintaining the second C++ timeline builder. Cache decoded audio once. [Prosody](../v2/engine/src/dsp.rs#L608) currently converts the entire clip per utterance and [mixing](../v2/engine/src/dsp.rs#L777) copies it per span. Recompute only affected joins and cues during editing.

## What to build in order

1. **Trustworthy edits.** Reproduce the blockers as automated media tests. Fix source isolation, bounded cuts, revision protection and preview parity. Verify absolute offsets with flash frames and distinct audio tones. Gate release on zero unauthorized restores, foreign audio, placeholder captions or lost manual edits.
2. **One excellent demo.** Make the GigaStreamer example work from ordinary footage with one brief, one draft, one targeted replacement and one export. Use the current window or a headless test first. Defer a general timeline, multicam configuration, music, content calendars, stock imagery and a gallery of AI variants.
3. **A timed GPUI comparison.** Play that same plan in a single GPUI window. Measure cold open, cached seek, dropped frames, memory and drift across twenty joins. Target under 100 ms for controls, under 150 ms for a cached seek and within one output frame for picture changes. Switch shells only if it meets the editing requirements and reduces duplicated code.
4. **Prove the time saved.** Compare both paths on ten real recordings spanning feature launches, interview answers, sales objections, silent demos and failed takes. Include one missing result and one outdated build. Have someone unfamiliar with the product watch muted and describe what changed. Then check the spoken claim against the source.

I would set the following targets for that trial. Aim for at least eight of ten usable with at most one substantive correction, under a minute of active work per accepted clip, and zero changed claims or exposed private details. Record wall time to first playable cut and export separately. Count a precise request for missing footage as correct handling, never as a finished video. If users still have to reread the transcript to trust the result, the experiment failed.

### Review scope

Built the Rust engine locally and ran all 12 unit tests successfully. Inspected the Qt review screen in an offscreen build. Used synthetic media, three local DJI files, a copy of a previously transcribed project and a local walkthrough. Used CPU encoding. No hosted model calls, hardware encoder validation, live desktop playback assessment, or synchronized two-camera shoot. I created the reference video outside BotCut to illustrate the target edit.
