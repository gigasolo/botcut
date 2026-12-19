# BotCut v2 · Product demos

Drop a screen recording with narration. BotCut makes one short cut locally. Click a moment to loop its exact range. **Pin** protects the selected lines. **Replace** takes the picture from the beginning of another recording and retains the narration. The replacement must cover the moment. **Original picture** restores the picture.

**Edit brief** opens a draft for the displayed version. Choose Demo or Update, enter a direction and pick 15, 30, 60 or 90 seconds. **Custom** accepts 3–300 seconds. Cleanup keeps the full take and hides the target. **More options** contains the opening preferences, selection worker, timing review and screen controls. Each version keeps its own unsaved draft during the session.

**Create new cut** saves the next numbered version in the same project. Starting from V1 when V2 exists creates V3. The target is approximate. BotCut can stop at a topic change, removal or long pause. Pins and complete statements can run long. The footer tracks the job while the previous preview stays available. When the new preview is ready, check the duration change or the message explaining an identical result.

**Switch to** and **Return to** change the saved active version, including the target for edits and export. Switching clears manual undo history. **Transcript** includes omitted lines. Cut, restore or correct words on the active version. Pins, removals and corrected words carry into a new cut.

**Export** shows the version, duration, resolution and caption options. **CC** changes preview only. Choose **Save V… as MP4** to confirm a destination with a version-specific filename. Timed words produce a separate SRT even when burned captions are off. If subtitle saving fails after the MP4 is saved, the video remains available.

## Run from the repository root

Requires Linux, a recent Rust toolchain, GPUI CE build dependencies for Wayland or X11, GStreamer development libraries with MP4, H.264, AAC, WAV and video conversion plugins, Zenity for file and text dialogs, FFmpeg with libx264 and libass, and ffprobe. Tesseract enables opening-frame version checks and private text masking. Masking also uses GNU timeout. On Linux with a VA-API device BotCut attempts hardware decoding for screen analysis at widths of 1920 px or greater and falls back to CPU on failure. A new branch can reuse measurements from another saved cut with the same source identity.

```sh
v2/bin/build
v2/bin/run
v2/bin/run "$HOME/Videos/GigaStream Quick Overview.mp4"
```

The desktop creates projects beside the first input. Reopen the resulting `.edl.json` with the same command. Keep the original recordings in place. To use the companion GigaStreamer change, run `v2/bin/install-desktop` after building (adds **BotCut v2** and `~/.local/bin/botcut-v2`) and build GigaStreamer with its GUI feature. Press X on a finished recording or choose **Cut in BotCut**. Omacut remains the fallback when BotCut is unavailable.

## Speech and selection

The desktop and CLI auto mode use a locally cached faster-whisper model. No model download happens during editing. To prepare a fresh installation with uv, the last command below downloads the base model once.

```sh
uv venv --python 3.12 v2/.venv
uv pip install --python v2/.venv/bin/python faster-whisper==1.2.1
v2/.venv/bin/python -c 'from faster_whisper import WhisperModel; WhisperModel("base", device="cpu", compute_type="int8")'
```

Set `BOTCUT_PYTHON` or `BOTCUT_WHISPER_MODEL` to choose another interpreter or local model directory. Without transcription, speech detection supplies cuts without captions. Silent footage remains editable. A single source can use `--transcript words.json` with Whisper segments containing start, end and text, preferably with timed words. Word boundaries are estimated when only segment times are supplied.

The default selector combines global and localized brightness changes sampled twice a second, spoken action and use-case phrases, brief overlap and duration. It favors recorded results over roadmap language. The opening-frame check looks for a three-part version in the upper left when a reference is supplied. It can miss or misread other layouts. Review claims, private information, cuts and captions before publishing.

Optionally set `BOTCUT_LOCAL_MODEL` to the name of a model on a trusted local OpenAI-compatible server. BotCut uses curl to send the brief and up to 24 candidate transcript lines with durations and screen-change counts to `http://127.0.0.1:11436/v1/chat/completions`. Set `BOTCUT_LOCAL_PORT` to change the port. Only a listed ID may be selected. An invalid response fails that revision. Unset the variable to restore the default selector. The optional Grok timing review uses an explicitly configured XAI_API_KEY.

CLI options include `--stt xai` for hosted transcription of audio, `--stt superwhisper` for the configured external transcriber, and `--cloud-director --prompt TEXT` for sending transcript and instruction text to xAI. A key in the environment alone does not enable either xAI pass.

## Qwen4 and Superwhisper

**Edit brief → More options** offers on-device selection or Qwen4 on Huey, Duey, or either. Auto tries Huey first and retries Duey if the first worker is unavailable. An explicit host stays pinned. The desktop uses the chosen route only when creating a new cut. Opening a saved version never calls the model.

For Qwen4, configure SSH access to the chosen tailnet hosts with known host keys. BotCut uses the GigaMinutes Pi RPC route. It may start the Qwen4 worker via Omarchy and checks the model, provider and loopback URL before sending the brief and candidate transcript lines, IDs, durations and screen-change counts. Audio and video stay on the editing machine for ranking. Only eligible IDs can win. A pinned demonstration, a single eligible line, silent footage and cleanup mode can bypass ranking. The review pane identifies the worker when used. No automatic Grok fallback.

Choose **Superwhisper** before opening a recording, or use Settings for the next import. This selection stays in effect until you change it or restart. Existing cuts reuse their transcript. Superwhisper follows its own processing settings, including sending audio to its provider in Cloud mode. The desktop requests confirmation for cloud or unknown processing and rechecks the route before submitting audio. The Linux integration matches the returned session ID and uses raw speech text. Word timing is approximate. For precise cuts, prefer local Whisper. No global Superwhisper settings are changed.

## Direct a cut

In **Edit brief → More options**, choose **Balanced**, **Action** or **Benefit**. These are preferences. Pins, source order and adjacent conditions can take precedence. **Try all → Create alternatives** starts from the same edit three times. It skips versions with at least 94% matching source coverage relative to the longer cut when the picture choices agree. BotCut opens the first distinct result. Find the others under **Viewing V…**. Canceling before save or losing a worker leaves the original project unchanged.

Qwen4 may propose an opening and up to two later lines from the same recording. BotCut supplies at most 24 candidates, including source IDs, times, motion counts and speech. It checks membership, order and distance before considering the suggestions. Basic text filtering can miss sensitive information. Use the local selector for confidential material. **Grok timing review** is optional and requires `XAI_API_KEY`. It sends the target, shot IDs, durations and screen change counts for up to 80 shots to xAI. It cannot verify spoken claims or judge legibility. Switching and export never trigger a review.

### Screen editing

These controls start off. Changing only screen settings creates a version from the current selection without calling a ranking model. Switch back to undo the whole change.

- **Auto frame** holds a 1.18× crop around consistent localized motion or a supplied pointer track. It skips pins, cover shots and uncertain targets. It smooths the focus position across samples. The recorded cursor itself stays untouched.
- **Trim waits** shortens long, quiet gaps between words in the same line when the recording also stays still. It keeps speech and picture together. Pins, untimed lines, Superwhisper estimates and silent footage are excluded. Existing pause editing still applies between lines.
- Clean cuts are the default. `screen.dissolve` blends a retained, masked and framed outgoing still from `screen.holds` into the incoming shot for 150 ms when both shots are at least that long. `screen.black` fades both ends of shots of at least 500 ms. Legacy **Fade in** uses a 120 ms fade from black at joins into shots lasting at least a second. Masking and framing precede the fade. Caption timing and audio stay fixed.
- **Mask private text** runs local Tesseract on roughly one frame every two seconds, up to 30 per shot. It covers likely email addresses, long numbers and some secret labels with opaque boxes for the whole shot. It uses full frames and hides the cut’s thumbnails. Check every shot before confirming review in Export. Sampling can miss moving or brief text. Audio, captions, SRT, previous cuts, original recordings and local source caches can all contain private information. Share only reviewed deliverables.

## Commands

```sh
engine=v2/engine/target/release/botcut-engine
"$engine" ingest recording.mp4 --mode demo --seconds 20 \
    --brief "Show interview hosts how to switch cameras" \
    --reference "GigaStreamer v0.8.0" --out demo.edl.json
"$engine" direct demo.edl.json --replace-shot 0 pickup.mp4
"$engine" direct demo.edl.json --new-cut --mode demo --seconds 15 --ranker auto
"$engine" direct demo.edl.json --switch-cut 1
"$engine" export demo.edl.json --captions --out demo.mp4
```

For alternatives, use `direct demo.edl.json --new-cut --strategy all` on a demo or update project. The other strategies are `balanced`, `action` and `benefit`. Add `--review-timing` for the hosted check. To keep the selected lines, use `direct demo.edl.json --picture-only --screen frame,waits,dissolve`. This creates a new version. Supply `--pointer-track samples.json` for the first main source as an array of increasing `[seconds, x, y]` triples with normalized coordinates. Use `--screen redact` for text masking or `--screen off` to clear effects. Masked exports require `--reviewed-masks` after manual review. Use the studio for masked playback.

Use `--stt superwhisper` on ingest and `--ranker local|auto|huey|duey` on ingest or a new cut. CLI direct without `--new-cut` or `--picture-only` edits the current version. `--switch-cut` takes a one-based version number.

CLI ingest defaults to `cleanup` for compatibility. Modes are `demo`, `update` and `cleanup`. Shot indices start at zero. Ingest requires a new project path. Export refuses existing files by default. CLI `--replace` explicitly allows replacing a previous output. Keep originals, project files and exports separate.

## Project contract

- `cut_id` identifies the active version, with V1 assumed for older files. `saved_cuts` stores inactive snapshots without nesting history or copying source media. The top-level `version` remains the file format version.
- `clips` supplies local sources. `lines` contains stable IDs, source times in seconds, keep decisions and word edits. `story` holds the brief, mode, time target, reference, source identities, pins, per-source silences and screen changes, warnings, thumbnails, poster and caption cues. A configured local model's chosen line is recorded in `story.nominated`.
- Rust compiles `timeline` entries with source audio and picture ranges plus output times. Preview and export share the cut plan, caption text and timing. GPUI displays GStreamer frames from the referenced video tracks against the mastered WAV clock. Settings → Optimize preview creates 960 px video proxies for fast seeks. Export still uses original files. Check the rendered file for precise framing, transitions and subtitle styling.
- Each project owns a sibling `.edl.json.cache/` with a writer lock. Source identity combines path, filesystem identity, size and high-resolution modification and change times. A changed fingerprint blocks editing until recovery or reimport. Audio and video render keys depend on the relevant sources and edit decisions. Cached media can be large.
- The desktop submits the digest of the project it read. An intervening edit invalidates a stale request. A failed revision leaves the previous project on disk. Choose **Recover copy** for a missing preview or changed file metadata. The CLI equivalent is `recover OLD.edl.json NEW.edl.json`. Changed known sources must match dimensions, duration and cached audio. Video content is not hashed. Review the picture before using a recovery, particularly for legacy projects without fingerprints.
- A landscape demo at least 1920 pixels wide exports at 1920×1080 with the full picture fitted into the frame. Other cuts follow the primary video dimensions, rounded to even pixels. Frame rate is capped at 60 fps. The engine verifies stream lengths and geometry before publishing the staged MP4. SRT is a separate file.

## Playback and jobs

Space plays or pauses. The arrows seek two seconds. M mutes. F cycles Studio, Focus and Clean. J toggles the safe-area guide. Esc exits looping and returns to Studio. Ctrl+O opens a file, Ctrl+E opens export and Ctrl+K shows shortcuts. Use Moments to reopen the drawer in narrow windows.

The header identifies the active cut. The footer reports the current operation, elapsed time, stage, progress when measurable and errors. Details shows the full message. Cancel stops the engine and its local child group before publication. The previous cut stays available while a job runs. Retry reruns the failed request in this session. After a crash, opening the saved project reports an abandoned job. Check the saved version and reissue the action. An interrupted first import needs the original recording.

## Verification

~~~sh
v2/bin/build
cargo test --locked --manifest-path v2/engine/Cargo.toml
cargo test --locked --manifest-path v2/playback/Cargo.toml
python3 v2/tests/media.py -v
v2/bin/run demo.edl.json --check
BOTCUT_CHECK_RUN=yes v2/bin/run demo.edl.json --check
v2/bin/run demo.edl.json --smoke
cargo test --manifest-path v2/playback/Cargo.toml long_wait -- --ignored
BOTCUT_TEST_PROJECT="$PWD/demo.edl.json" cargo test --manifest-path v2/playback/Cargo.toml recut_and_restore -- --ignored --nocapture
~~~

Media tests use generated clips and a loopback server. The ignored workflow test works on a temporary copy. Use a demo with timed speech. The seek test measures at least 20 seeks with a silent sink. BOTCUT_CHECK_RUN measures the full timeline against the audio clock. The five-second smoke test opens a window and prints frame receipt.

### Audio and captions

Edit brief → Audio & captions → Speech applies gentle noise reduction to dialogue before ducking music. The default Standard mix retains the original audio processing. Both target −16 LUFS and −1.5 dBTP. The final MP4 is measured again and the status shows peak and loudness or a warning. Intentionally silent exports remain valid.

Use `direct demo.edl.json --picture-only --voice speech --caption-style words` for a new version without reselection. Voice accepts `original` or `speech`. Caption styles are `classic`, `bold` and `words`. With Words, preview and burned captions use `story.word_cues`. Lines without measured word timing use phrases, including legacy projects. SRT always uses phrase cues. Use `--captions` when exporting to burn them in.

### Ask for an edit

Edit brief → Ask for an edit opens a separate instruction field. Type or use your Superwhisper shortcut to paste a dictation. Check the text before pressing Create requested cut. Dictation follows the Superwhisper processing mode. Local commands include “Remove the intro” (first line), “Remove repeats” (exact repeated lines of at least three words), “Make it shorter”, “Make it 30 seconds”, “Full cleanup”, “Lead with the benefit”, “Focus on …”, “Zoom in”, “Zoom out”, “Use dissolves”, “Clean cuts” and “Reduce noise”. Ask for one change at a time.

Use `direct demo.edl.json --ask local "Make it shorter"`. Substitute `huey`, `duey` or `grok` for free-form classification. Only the current instruction, version and duration go to the selected model. Grok uses XAI_API_KEY. There is no fallback to another host. The saved instruction and summary live on the new cut. A follow-up works from the active version. Return to an earlier version to branch.

### Campaign export

Export → This cut renders three sizes of the displayed cut. Campaign uses independent 15, 30, 60 and 90 second targets plus full cleanup. On short recordings targets can select identical material. Each folder contains wide (1280 × 720), square (1080 × 1080) and vertical (720 × 1280) MP4s, thumbnails and standalone PNG title cards. Auto frame uses stable activity to anchor square and vertical crops. Uncertain framing, masks and dissolves retain the fitted picture. Check the crops, title and transcript-derived draft copy before sharing. No content is posted.

Use `campaign demo.edl.json --out NEW_FOLDER [--pack] [--captions]`. The studio chooses a new subfolder inside the selected directory. Only confirmed masked cuts can be packaged, without automatic reselection. Audio, captions and drafts may still contain private information. The final folder appears after all checks. See campaign.txt for actual durations.

### Preferences and background drafts

Open Settings on a loaded cut. Accept or reject its style. Use suggested brief applies the combination with the highest positive score to a draft. One vote per source set and cut number can be changed. Reset votes leaves saved presets intact. Save current cut as preset stores editing choices, caption settings, manually entered product spellings and the burn-in preference. Apply by name, check the draft, then create a new cut. The burn-in switch is an export setting. No preset grants network permission. Local settings live in `$XDG_CONFIG_HOME/botcut/preferences.json` or `~/.config/botcut/preferences.json`.

Edit brief → Audio & captions includes Mint, Sky and Gold accents. Product spellings accepts space-separated terms such as BotCut and GigaStreamer. They correct capitalization in derived cues and campaign copy. Masked cuts skip spelling changes. Source words are preserved. The equivalent direct flags are `--picture-only --terms "BotCut GigaStreamer" --accent mint`.

The installed `botcut-watch` command is optional. It runs until stopped with Ctrl+C. A background session can be started with `systemd-run --user --unit=botcut-drafts --collect "$HOME/.local/bin/botcut-watch"`. Check with `systemctl --user status botcut-drafts` and stop with `systemctl --user stop botcut-drafts`. There is no startup service. Begin watching before starting a recording. Existing files are skipped on each start.

The watcher accepts new GigaStreamer recordings named gigastreamer_TIMESTAMP.mp4 or .mkv, including numeric collision suffixes. It excludes clips and exports. A file must be closed, unchanged for 12 seconds and pass a container probe. One job runs at a time. A SHA-256 ledger avoids duplicate completed drafts. Watcher output and desktop notifications show progress or failures. Look in ~/Videos/BotCut/Drafts for the project and its .state file. Open the project in BotCut to edit. Failed or interrupted items can be imported manually.

Defaults are ~/Videos/GigaStreamer, a 30-second demo target, local Whisper with speech detection fallback and local selection. Override paths with `--folder` and `--drafts`. Only `--worker huey --share-timing` or `--worker duey --share-timing` enables Qwen4 for background selection. The selected worker receives timing, source and candidate IDs, edit parameters, activity counts and categorical action labels. Audio, video, transcript words and filenames stay on the laptop. No automatic posting or campaign export.
