# Phase 7 verification

The installed **BotCut v2** launcher opened a project whose path contained spaces. The separate name keeps the original Qt desktop entry available. The installer leaves video defaults alone.

## Studio

The owner approved the [compact and wide layouts](layout-reference.png). Grok 4.7 reviewed [synthetic studio views](studio.png) after the duplicate duration control was removed. The final spacing adjustments were checked with Pixelmatch. Only the paused ready state has approved baselines.

| Region | 960 × 640 | 1280 × 800 |
| --- | ---: | ---: |
| Header | 0% | 0% |
| Preview | 0% | 0% |
| Controls | 0.146% | 0.148% |
| Footer | 0.219% | 0.165% |
| Inspector | Closed | 0.228% |

Repeat the comparison from a directory with pixelmatch and pngjs installed. The limit is 0.5% per region.

```sh
cd ../promise-chat
node ../botcut/v2/tests/layout.mjs ../botcut/docs/ux/phase7/before ../botcut/docs/ux/phase7/after
```

## Workflow

- 19 engine tests, 8 default studio tests, 2 opt-in studio tests and 11 media tests passed. The opt-in tests exercised a 60-second silent worker and a temporary copy of a local GTM project. The 90-second request took V5 from 28.02 seconds to V6 at 84.64 seconds. Switching back verified the original brief, pins, transcript and timeline.
- The media suite checked equal-duration versions using picture and tone, interruption before publication, a competing SRT created during export, worker loss and a changed Superwhisper route. The MP4 remained readable after subtitle failure and the competing SRT survived.
- Virtual display input checks included typing playback shortcuts into a field, selection, paste, undo, redo and Tab. With BOTCUT_TIMINGS=1 and a six-second artificial worker delay during a recut, 26 cached seeks reached canvas paint in 64.3 ms at p95. One recut acknowledgement took 22.8 ms. A single sample cannot establish acknowledgement p95.
- Remaining release checks include the three first-time users, cold seeks and repeated acknowledgement timings, live IME and physical audio, full-disk recovery, frame-level caption timing, and a fresh end-to-end desktop drag and GigaStreamer handoff.

From the repository root, set BOTCUT_TEST_PROJECT to a short GTM project with enough footage to produce a longer cut.

```sh
v2/bin/build
cargo test --offline --manifest-path v2/engine/Cargo.toml
cargo test --offline --manifest-path v2/playback/Cargo.toml
BOTCUT_EXPECT_LONGER=1 cargo test --offline --manifest-path v2/playback/Cargo.toml -- --ignored --nocapture
python3 v2/tests/media.py -v
```
