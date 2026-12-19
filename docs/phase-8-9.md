# BotCut 8 and 9 · Make the result visible

See the [editing guide](../v2/SCHEMA.md#direct-a-cut) and [verification notes](ux/phase89/README.md).

Keep the approved native GPUI studio, single player and persistent job status. Reuse the existing Rust project lock, revision, cancellation, preview preparation and atomic save. No new service or automatic cloud calls.

## 8 · Editorial direction

1. Extend on-device whole-recording analysis from change counts to localized interaction evidence and static periods. Score source speech against the brief, action, result and context. Filter restarts and redundant takes conservatively. Keep pins, manual removals, qualifications and complete thoughts. Preserve chronology within the selected story. Cleanup stays independent.
2. Offer balanced, demonstration-first and benefit-first strategies in the brief. Let people request up to three alternatives from one base. Save only distinct cuts in one transaction and report duplicates. Existing Qwen4 Huey/Duey selector gets bounded candidate IDs and evidence for the strategy. Validate output against eligible source lines. Never send frames. Keep hosted review strictly opt-in.
3. Audit the compiled timeline for missing proof, qualifiers, pins, target and weak openings. Show the rationale and actionable warnings in Review, including identical results. Reopen old projects safely. Test deliberate false starts, missing evidence, deadlines, manual edits, remote failures, branches and the existing 30-to-90 regression.

## 9 · Screen direction

1. Offer reversible automatic framing using localized motion and smoothed pointer estimates. Use actual pointer samples when supplied. Suppress ambiguous, global or static moves. Favor stable bounded crops at shot boundaries. Trim verified quiet waits without cutting speech, protected lines or silent demos. Use consistent matte and subtle transitions without changing audio timing.
2. Detect likely private text locally with sampled OCR. Offer opt-in opaque masks. Never persist recognized strings. Apply masks before scaling or encoding. Keep preview and MP4 consistent, invalidate caches by settings, flag incomplete scans. Review is required since detection can miss frames and transcripts. Avoid exposing private thumbnails.
3. Keep choices under More options. Show processing, what changed and how to revert. Verify synthetic motion and sensitive text through rendered pixels, preview, export and saved versions. Compare approved layouts and seek independent review. Benchmark local real footage separately from synthetic regressions, aiming for 8/10 acceptable first cuts with at most one substantive correction and zero changed claims or private leaks. Do not claim user acceptance from automated tests.

## Independent review decisions · December 18

- Grok 4.7 called for hard protection of context before scoring, conservative crops and one save after every candidate validates. Keep source order even if a pin leads. A strategy expresses a preference. Give each version its actual opening evidence.
- Gemini Neon High identified near-duplicate cuts, transient OCR misses, thumbnails, mixed time domains and stale caches. Compare source intervals, keep existing cue timing tied to the edited timeline, mask entire affected shots, suppress raw thumbnails for masked versions and require explicit review before export. Reject an unavailable scan. Never label the result safe.
- Both reviews separated deterministic regressions from the ten-recording human trial. Use the approved Phase 7 layout. Keep new controls in the brief and keep existing cuts unchanged on open.
- Qwen remains an explicit tailnet route with bounded speech candidates. The existing hosted director is a separate CLI opt-in. New optional Grok review receives numeric evidence only. No review or ranking runs during switching or export.
