# Changelog

User-facing changes in this fork. Dates are the days the work landed on `master`.

## 2026-12-21 · 1080p Lanczos preview, export-parity overlays, and Vellum & Ink UX polish

- **1080p Lanczos preview & HD seek proxies:** Removed the hardcoded `960px` preview decode cap and 2-tap bilinear scaler in favor of 1:1 passthrough up to `1920px` with Lanczos `videoscale`, upgraded seek proxies to `1080p` (`proxy-hd-*.mp4`, VA-API QP 18 / CPU Lanczos CRF 18) auto-built only for `>1920px` sources with in-flight deduplication, pre-warmed standby decoders across non-contiguous same-file cuts, cached dissolve stills across loops, replaced per-pixel 64-bit divisions in black fades with fast integer scaling, and tightened playback frame polling to `8 ms`.
- **Export-parity preview overlays:** Added the Demo Studio Frame `#0D0D0F` matte canvas + `1px` bezel to the live preview (auto-disabled when redacting so mask coordinates stay 1:1), switched `Words` karaoke preview to index-based highlighting (holding across inter-word gaps), centered headlines when brand name is empty, and matched aspect-aware caption bottom margins.
- **Professional Vellum & Ink GPUI UX polish:** Unified dark tokens and centered button tiers (`primary`, `secondary`, `danger`, `pill_active`), equal-height Home cards with stripped/truncated recent names, header dividers and active panel states, segmented workspace tabs (`Moments | Transcript | Edit brief`), 3-tab Brief sub-navigation (`Brief | Audio & captions | Options`) with segmented option tracks, sticky `Save V… as MP4…` Export footer, non-wrapping single-row Transport bar with `JetBrains Mono` timecode + `Guides` toggle + tight `<440px` tier, recessed Moment action tray, inline `Apply` button on the Ask bar, dimmed removed-line word pills, Settings section cards, card-wrapped confirmation/prompt modals, floating canvas `Mask mode` pill banner, `kbd` chip Shortcuts panel, and hover timecode clearing on mouse exit.

## 2026-12-21 · Default AI director wiring, Music & B-roll in studio, and automatic cache hygiene

- **Default AI director on import:** Wired Settings → **Default AI director** into new recording imports (`ingest --ranker …`) and allowed explicit Vision AI ingests to carry `XAI_API_KEY` while keeping campaign and local jobs isolated.
- **Music & B-roll directly in GPUI Studio:** Added `direct --music <file|''>` and `direct --broll <file>` in the engine plus **Add B-roll…**, **Add music…**, **Change music…**, and **Remove music** controls in Moments and Edit brief → Audio & captions so RMS sidechain music ducking and automatic interior B-roll placement are one click away.
- **Automatic LRU cache eviction:** Added `storage::prune_cache()` after preview builds and exports to prune unreferenced render spans, stale preview mixes, and old dissolve holds beyond 1.5 GB or 7 days while strictly protecting active cut assets, saved-cut previews, and source proxies.
- **Formalized `botcut` install:** Switched the Wayland/desktop `app_id` and `StartupWMClass` from `botcut-v2` to `botcut`, updated `bin/install` and `v2/bin/install-desktop` to install **BotCut** (`~/.local/bin/botcut`, `~/.local/bin/botcut-watch`, `botcut.desktop`, `botcut.svg`) while cleaning up legacy `botcut-v2` launchers, and added `bin/uninstall` / `v2/bin/uninstall-desktop`.
- **Updated docs and desktop install:** Refreshed `v2/SCHEMA.md` and `README.md`.

## 2026-12-20 · Sprint A & B · Animated studio framing, visual craft, and direct GPUI editing

- **Animated zoom, Demo studio bezel, and live dissolves:** Replaced flat static crops with cubic ease-in/hold/ease-out animated zoom, added automatic HD/4K Demo studio matte framing with a subtle bezel and dedicated bottom caption band (zero toolbar collision), upgraded dissolves to blend live-motion outgoing tails instead of frozen JPEGs, and wired 250 ms L-cuts on safe multi-cam transitions.
- **Face tracking, multi-cam color match, continuity proofread, and smart campaigns:** Added batched per-clip YuNet face tracking with temporal smoothing for moving speakers, automatic face-ROI Cam A/B color matching, a second-pass continuity proofread flagging dangling openings/repeated claims/micro-flashes, sharpest-frame campaign thumbnail selection, and semantic beat chapters with structured LinkedIn/X/YouTube copy.
- **Direct GPUI studio manipulation:** Replaced all text `zenity --entry` dialogs (word spelling, product terms, preset naming) with inline GPUI modals, added audio waveform bars and hover time indicators to the micro-timeline, added `In`/`Out` ±0.2s micro-trim controls on moments, added interactive click-and-drag privacy mask drawing directly on the video canvas (`X` or **Draw mask**), moved default AI director selection into Settings, and added a Home screen listing recent projects and GigaStreamer background drafts (`~/Videos/BotCut/Drafts`).
- **Full-GPU VA-API export decode & auto proxies:** Enabled VA-API hardware decoding (`-hwaccel vaapi`) on export with automatic fallback and quiet background VA-API 960 px seek proxy generation for HD/4K recordings on load.

## 2026-12-19 · In-process studio, Vision AI director, and broadcast craft

- **Fast native performance:** `v2/bin/build` and `v2/bin/run` now build and launch the GPUI studio in release mode. Linked `botcut-engine` in-process so word cuts, corrections, line toggles, pins, undo/redo, and version switches complete without spawning a CLI subprocess or tearing down GStreamer when audio and video spans are unchanged.
- **Smaller projects and faster pipelines:** Deduplicated immutable source caches across `saved_cuts`, reused verified mastered preview audio during export instead of double-loudnorming, accelerated seek proxies with VA-API, parallelized OCR scans, thumbnails, and B-roll slicing, sped up multi-cam audio sync, eliminated per-frame `stat()` calls in the UI, and canceled stale standby GStreamer decoders on scrub.
- **Vision AI director and real Ask editing:** Added an opt-in Vision AI director (`--ranker vision`) that inspects keyframes alongside the full multi-clip transcript to choose openings, visual lead-in pre-roll, headlines, and focus crops within a hard duration ceiling. Upgraded `Ask` via Qwen4 or Grok 4.7 to read the full transcript for surgical line drops, restores, filler removal, and headline edits, expanded local commands, and fixed the inverted `Remove repeats` bug.
- **Editorial framing, captions, and audio polish:** Upgraded captions to `Inter` / `IBM Plex Sans` with active-word karaoke highlighting inside balanced phrases and format-aware safe zones (16% bottom margin for 9:16 vertical). Added opaque Swiss top brand/headline bars (`--brand`, `--headline`) and bottom matte caption bands, upgraded campaigns to 1080p with focal-anchored vertical/square reframing, added true overlapping equal-power audio crossfades, per-clip loudness leveling, RMS music ducking with bookend fades, automatic interior B-roll laying, and demo opening pre-roll for pre-speech UI/camera switches.
- **AI-first GPUI studio UX & watcher:** Added a 22px proportional clip micro-timeline, inline clickable word pills in Transcript with live playhead highlighting, a persistent Ask bar on Moments, painted non-jittering text caret with word navigation, live headline and karaoke caption preview, multi-aspect safe guides (`J` cycles 16:9 / 9:16 / 1:1), Clean-mode exit control, and pro transport shortcuts (`K`, `H`/`L`, `,`/`.`, `P`, `Del`, `V`). Upgraded `botcut-watch` with human-readable draft filenames, error logs, low-disk guards, configurable targets, and clean signal shutdown.

## 2026-12-19 · Phase 14 · Editorial intelligence

- Create New Cut in Demo and Update now favors openings that match the brief and connects them to a nearby demonstration or result. BotCut skips common production directions and downranks greetings and sign-offs.
- Brief matches take priority over unrelated screen activity in local ranking. Sign-offs no longer finish an incomplete sentence, and tentative footage stays available for review when BotCut removes production chatter.
- Longer cuts with no specific brief favor passages with enough usable speech to explain the action. Short pauses and qualifying statements stay with the claim, even when keeping a condition takes the cut over its target.
- BotCut favors a complete, clean retake over a later stumble and distinguishes changes in prices, decimals and percentages. Cleanup keeps its existing rules.
- Integrated the earlier Qt and CLI improvements from PR #14 into the shared history.

## 2026-12-18 · Phase 13 · Preferences and background drafts

- Rate cut styles locally and reuse named presets. Apply product capitalization and high-contrast colors to a new cut.
- Install the optional botcut-watch command for new GigaStreamer recordings. It stays off until started. Background Qwen4 selection requires separate consent to share timing and action labels.

## 2026-12-18 · Phase 12 · Campaign exports

- Create three formats of the displayed cut or a 15-video campaign. Include thumbnails, standalone title cards, subtitle files and transcript-based social drafts. No automatic posting.
- Permit the configured xAI key for explicit Grok desktop requests and keep it out of campaign jobs.

## 2026-12-18 · Phase 10 · Ask for an edit

- Type or dictate a request in Edit brief. Create a new cut from the displayed version and see what changed.
- Choose on-device commands, Qwen4 on Huey or Duey, or Grok 4.7. Transcript matching stays local.

## 2026-12-18 · Phase 11 · Voice and captions

- Added optional speech noise reduction before music ducking and a loudness and peak check on the encoded MP4.
- Added Classic, Bold and Words captions. Keep readable phrase subtitles and use measured timing for individual words. Skip automatic in-line filler cuts on estimated or pinned lines.

## 2026-12-18 · Phase 9.5 · Clean joins

- New cuts default to Clean. Choose Dissolve for a 150 ms blend from the last retained frame, or Via black for deliberate fades. Existing legacy fades stay available in saved versions.
- Preserve masks across dissolves and ignore isolated movement when framing a stable control.

## 2026-12-18 · Native BotCut v2

- Added the GPUI editor alongside the original Qt application. Edit a brief, create numbered cuts, compare versions and export the displayed cut with optional captions.
- Added local transcription, optional Superwhisper and Qwen4 routes, progress and recovery, alternative openings, reversible screen effects and sampled text masks.

## 2026-11-24

- **Live title overlay:** **Add a title card…** now defaults to **Live overlay**, fading clean white Swiss typography over the opening 3 seconds of live video (with no silent freeze or bolted-on intro). When a live title is set, auto-hook lifting is suppressed so the movie opens smoothly on the actual opening footage, and the overlay fade stays mathematically continuous across cuts in the first 3.2 seconds. **Solid** (offline typographic card) and **AI art** cards remain available for standalone 3-second shots.
- **Prosody-aware pause editing:** Recalibrated the four pace profiles (**Open** `1.40s`, **Measured** `0.85s`, **Tight** `0.55s`, **Frenzied** `0.35s`) with asymmetric breath padding, a minimum-savings gate (no jump cuts to save 150ms), and cut cooldowns. Pause budgets now adapt to transcript context—giving topic/beat transitions extra breathing room while tightening mid-sentence hesitations—coalesce filler word trims with adjacent silences into a single cut, scale LLM crutch-word trimming by pace, and use a gentler 25ms equal-power crossfade on pause joins.
- **Subtle, Medium, and Bold eye-locked zoom:** **Settings → Zoom** now offers **Off**, **Subtle** (6% punch-in / 8s hold / 3% drift), **Medium** (10% / 6s hold / 5% drift; legacy `auto` maps here), and **Bold** (15% / 4.5s hold / 7% drift). Punch-ins anchor proportionally on the speaker's face so the eye-line stays locked across cuts, and tiny micro-trims (`< 0.45s`) no longer trigger zoom hopping.
- **Video presets, formats, PiP, and finishing:** Added **Video type** presets (**Internal**, **Marketing**, **Monologue**) in Settings, landscape/portrait aspect ratios (`16:9`, `9:16`, `Auto`) and resolution controls (`2160p`, `1440p`, `1080p`, `720p`), Picture-in-Picture and portrait split-screen for slides/screen recordings with studio framing, multi-clip color matching, auto-ducked background music, an enhanced **Export** dialog, brand kit configuration (`cli/botcut/brand.py`), editorial photo thumbnails (`cli/botcut/thumb.py`), and `botcut-cli ship` Ship Pack generation (chapters, social/Slack drafts, thumbnail, captions, and dual-format renders).

## 2026-11-22

- Two cameras on one take are cut between. Drop both files and press **Cut**: the second is found by its sound, lined up with the first to the frame, and never transcribed or heard. The picture goes to it at a jump cut, which hides the jump, at the start of a new beat, on a line that carries the point, or when one view has been on a long time. A view is held at least 4 seconds and never changes inside a line.
- A file the cut finds to be a second camera reads **Second camera** in the shot list. **Second camera** on a selected shot marks one by hand, for a file the sound did not match strongly enough, and **Shot** puts it back. The first file is nobody's second camera.
- A line that goes to the second camera shows a still from it and why, such as **Second camera · hides a cut**. **Stay on main** on any line of that stretch keeps it on the first camera. In the chat, "cut between the cameras less", "stay on the wide", or "one camera only" comes back as a change to apply.
- **Zoom** in Settings is **Off** or **Auto**. Auto goes a fifth closer at a cut between lines, so a jump reads as a change of shot, and on the few lines that carry the point, and moves in slowly on a wide stretch of eight seconds or more. A zoom chosen before is Auto now.
- The zoom follows a speaker who moves. The face is found in the still of every line, on this machine, where before it was found once per shot.
- A flash of nobody speaking is left out. The quarter second kept in front of a line whose first "um" was cut used to play as its own piece.
- The model can take words out of a line that were not on offer before: "you know", "I mean", the abandoned start of a thought said again in other words. It copies the words and never returns a time. They show struck through like any other cut, and a click puts them back.
- A shot with traffic or wind behind the voice gets its own level for what counts as a pause, so its long pauses are found.
- A join inside a shot is a crossfade of a fortieth of a second, where it used to be a fade down and a fade up with a hole between them.
- **Update movie** only makes what changed. Each piece of picture is encoded once and kept, and the sound is put together again in one pass. On a seven minute movie, dropping one line took 22 seconds where the whole render had taken 2 minutes 22.
- A shoot of 150 lines or fewer is read and cut in one request, where it was outlined first and cut second. A longer one is outlined while its stills are read.
- The chat lists the few spots worth a look under the editor's sentence: two lines that say the same thing, a line that leans on a dropped one, a line dropped though it is said nowhere else, a piece on screen for a blink. A click goes to that line. With no zoom and one camera, it says how many jump cuts show.
- `bench run` counts the joins that show as a jump, in the model's cut and in yours.

## 2026-11-21

- The zoom on jump cuts is off unless you choose it. **Settings** has **Zoom**: **Off**, **On cuts**, **Slow push**, or **Key lines**. Before, every cut inside a shot flipped the framing, including the half-second pieces left by a cut "um".
- **On cuts** is the old zoom, calmer: the framing changes only at a cut between lines, never at a cut inside a line, and is held at least 4 seconds.
- **Slow push** moves in on the speaker by half a percent a second, up to 8 percent, and starts wide again at the next cut between lines.
- **Key lines** shows the few lines that carry the point 15 percent closer. The editor names them when it reads the cut back, so a movie cut before this has none until it is cut again.
- `bench run` also counts what a viewer would notice in the model's cut, and in yours for scale: a point kept twice, a line that opens on and, but, so, or because with the line before it dropped, and a piece shorter than 0.6 seconds. The counts are plain checks on the cut. No model is asked.

## 2026-11-19

- Before choosing lines, the model reads the whole shoot once and outlines it: the beats, the lines that say the same thing however far apart, and the length the movie sentence asks for. A retake on the far side of a long shoot is now compared with its twin, and "a ninety second update" is cut to about ninety seconds.
- After choosing, the model reads the cut back as a viewer gets it and fixes what trips: a point made twice, a line that leans on a dropped one, a dropped line the story needs. It returns changes, not a new list, and a line it does not name stays as it was. What it made of the cut opens the chat. The progress bar shows **Checking the cut**.
- The editor may move one line to the front to open the movie. Nothing else changes order. The row reads **Opens the movie**, and **Put it back** returns it to its place. B-roll never runs across it.
- The two requests that read the whole movie ask for high reasoning effort. `BOTCUT_LLM_EFFORT` sets one effort for every request.
- Names in `~/.config/botcut/names.txt`, one a line, are sent with every transcription as words to listen for, along with any names in the movie sentence. A shot is transcribed again when the names change.
- A cut says where its time went, and keeps the seconds for each stage in `work/seconds.json`.
- `bench run` scores the cut after all three passes.

## 2026-11-15

- `botcut-cli bench` scores the prompts against cuts you finished by hand. `bench save MOVIE NAME` keeps a finished movie's project as a case, with what was heard and the lines as you left them. `bench run` asks the model to choose again and prints, per case, how much of what it kept you kept too, how much of what you kept it kept, the lines that differ, the cuts inside lines that agree, the tokens, and the seconds. Each run is added to a history, and the next run says what changed. `bench run --replay` uses the answers recorded last time and needs no network or key.
- After a cut, the chat says once what it asked of the model: "Used 12,340 tokens in 3 requests." Dollars are added when `BOTCUT_PRICE_IN` and `BOTCUT_PRICE_OUT` give the price per million tokens. No price is written into the program.
- Every request to the model goes through one place, `cli/botcut/llm.py`.
- A cut inside one shot is shown as a change of framing. Every other piece of the same shot is punched in by 12 percent around the speaker's face, so a jump cut reads as wide, tight, wide. A cut to another shot starts wide. B-roll and title cards are never punched in, and neither is a shot under 1080 lines tall, where the enlargement would look soft.
- The vertical short is cropped around the speaker, not around the middle of the frame.
- The model is shown one still of each spoken shot and returns where the face is, as fractions of the picture. It is asked once per shot and remembered in the project. With no answer, the frame holds on the middle, a little above center.
- BotCut cuts inside a line now, not only whole lines. An "um" or "uh", and words said twice in a row as a stumbled restart, are found from the word timings and offered to the model by number. It says which come out and leaves a repeat that was meant, like "no, no". It never returns a time.
- A kept line shows its cuts in place: struck through when taken out, underlined when left in. Click one to flip it, then **Update movie**. In the chat, "leave the ums in" or "take out every um" changes them all at once, as a proposal to apply.
- Captions follow the cuts, so a word that was cut is not in the subtitles.
- Every movie comes out with clean, level sound, and there is nothing to set. Each shot's voice is matched to the others before the join, so a quiet take does not sit quiet beside a loud one. Low rumble is removed and steady hiss is brought down a little. The whole movie is then set to -16 LUFS with one steady gain, measured in a quick listening pass before the encode. Three camera clips at -32, -17, and -19 LUFS come out at -17, -16, and -16.
- One press makes the movie. **Cut** transcribes, chooses the lines, lays the B-roll, renders, and puts the movie in `~/Videos/BotCut`, named after the first shot. It opens on Movie, playing. There is no stop at Lines, no Render press, and no save dialog on the way.
- Lines and the chat are where you change it afterwards. After a line, the pace, the fade, or a handle changes, the filled button reads **Update movie** on Lines and on Movie, and it renders over the same file. When the movie already has the lines, Lines has no filled button.
- A cut is kept as a project under `~/.local/share/botcut/projects`, not in `/tmp`. A movie opened from Recents after a restart comes back with its lines, its shots, and its chat history file, and can be changed again. A project whose movie has been deleted is cleaned up after a day.
- **Save a copy…** replaces **Export another size…**. It copies the movie as it stands, or re-encodes it smaller, and leaves the movie on screen alone.
- A render that fails after the lines were chosen keeps the lines. Only the render is left to try again.
- The progress bar runs once across the whole cut, through transcribing, choosing, B-roll, and rendering. It used to stay empty until the render.
- Shots are transcribed four at a time on xAI. Stills are grabbed four at a time and reused on a second run.
- A shoot of more than 150 lines is sent to the model in overlapping parts, each with its own stills, and the answers are merged. A reply that is not the expected shape is asked for once more before the cut stops.
- A re-exported shot with the same name, or another Whisper model, no longer gets the old transcript. A sound file or B-roll file ffmpeg cannot read stops the cut and says so, where it used to pass as "no pauses" or "no cuts".
- A job that fails now says why and keeps saying it. The reason stays in the action bar, in the accent color, until you try again or move on. Before, a bad key, no network, or a failed cut fell back to the usual sentence with no word of what happened.
- Stop sits beside the progress button and ends the running job, along with any ffmpeg it started. It is not a failure and says nothing.
- Saving an xAI key asks xAI whether it accepts it. A refused key is forgotten and Settings says so. With no network the key is kept. Save key does nothing with an empty field, Forget key is its own button, and Done keeps a key you typed but did not save.
- Captions and the vertical short land beside the movie you saved, as `movie.srt` and `movie_short.mp4`. They were written to the temporary cut folder and reported as failed.
- Keeping a dropped line saves the list at once, as dropping one does.
- `botcut some.botcut.json` opens that list.
- BotCut is one product now. The separate one-file trimmer is gone: no **Trim one file instead…**, no Ctrl+O, no keep-list files, and no split or join on the filmstrip. Trimming stays where it is useful, on the finished movie.
- One way per thing. X is the key that drops or keeps a line, and K and D are gone. Fade is the switch under the picture, and its copy in Settings is gone.
- `botcut-cli review` is removed. The app never ran it.
- The window finds `botcut-cli` through `BOTCUT_CLI`, then `PATH`, then `uv` with the `cli` folder of the checkout it was built from. The path `~/code/botcut/cli` is no longer written into the app.

## 2026-11-09

- B-roll is laid like an editor would: in runs of three to twelve seconds over one or more lines, to hide a cut, to show what the words describe, or to rest the viewer. The first and last lines stay on the speaker, runs are spaced out, and the footage moves forward. Covering nothing is allowed. The movie line steers it.
- The chat opens after a cut with the model's own sentence about what it laid and why, and "B-roll over 3 stretches, 31 s." Nothing waits on Apply. "Less B-roll" or "none over the opening" in the chat comes back as a proposal.
- The first line of a run shows a still from the footage, the file, the run's length, and the reason. The lines under it read "B-roll goes on". Remove B-roll on any of them takes the run.
- A run plays as one piece in the movie and in the preview, across the cuts inside it, with no fade on those joins.

## 2026-11-08

- B-roll covers about half of the spoken lines, spread from the first line to the last, with the beats in order so the footage moves forward. The model sees each line's length, and a line under a second and a half is never covered. The first real cut had laid two beats over fifty lines.
- Play on a line, or the kept lines in a row, shows the B-roll picture over a covered line while the voice goes on. Before, only the rendered movie showed a cover.
- The action sentence on Lines counts the covered lines: "50 of 56 lines kept, 2:40, 15 with B-roll."

## 2026-11-06

- A full-range B-roll clip, such as a HoverAir file, renders beside the DJI shots. Each branch brings a full-range source to limited range before the join, where VA-API frames could not be converted. A failed render now names ffmpeg's actual complaint instead of its last line.

## 2026-11-05

- The window is the picture, the list, and one next action. The filled button sits beside its sentence in an action bar at the bottom. The steps are a breadcrumb in the top bar with no counts. The left column and the chat under the lines drag to resize, and the sizes are remembered.
- The chat is a transcript. BotCut replies in words with the change it would make, and nothing changes until you press Apply or answer yes. Leave it drops the proposal. Undo sits on the turn that changed the cut. `botcut-cli revise` takes `--propose`, `--history`, and `--apply`, and the model returns a `reply`.
- A line row has one word, Drop or Keep. Clicking a row is the one way to jump to a line. The block row under the picture is a plain timeline that shows where playback is and seeks on a click. Search, filters, the Review button, the count tiles, the key hints, Previous and Next, and the third column are gone.
- The movie sentence, the pace, and the fade are one row under the picture. Cover shots has no row: B-roll is marked on the shot, and the sound choice is in Settings.
- A shot can be marked B-roll on the shot list, and marked back as a shot. The row then reads "B-roll" where the size was. The saved list keeps the mark.
- A B-roll shot is not transcribed. It is sliced into beats of one to four seconds at its scene changes, and the model lays beats over spoken lines, choosing by the words and a still from each beat. One file can cover many lines. The voice always keeps playing.
- The "Cover lines with other shots" switch is gone. Marking a shot is the switch. The Decisions column counts the B-roll shots instead.
- "Keep a B-roll shot's sound under the voice" stays. Off now plays the voice alone instead of the clip's own sound. A B-roll file with no sound track is accepted.
- `botcut-cli run` takes `--b-roll-file PATH` and `--b-roll-sound mix|voice`. A `.txt` shot list marks a file with a `b-roll ` prefix. `--b-roll` and `--b-roll-sound clip` are gone.

## 2026-10-29

- Window colors come from the theme: background, surface, raised, and foreground. Opening a shot says "Opening…". A change to the line list says "Changing…".
- The window is one plan pane, and Settings, Help, and title cards are dialogs.
- Choosing 1080p or 720p when saving an unedited rough cut re-encodes to that size. Original still copies the file.
- The footer names the next action. A missing xAI key offers to add one. Quitting during a job asks first.

## 2026-10-12

- Cut in B-roll, off until Settings turns it on, covers a spoken line with a clip's picture. Mix the clip's sound under the voice is the default. Turning that off plays the clip's own sound.
- Change this cut revises the lines, the sentence, the pace, and Dip to black. It does not encode. Revert puts the previous cut back.
- Open card and Close card add a shot at the front or the end of the tray. The footer reads "Making the card…". One job runs at a time.
- Watch on a plan cut trims each source range. An untouched plan still Saves by copying. After a handle moves, Export re-encodes, and Captions and Short wait for that export.
- Watch names the line under the playhead on a plan cut.
- At the minimum window the sentence, the pace, the cards, the lines, Render, and the footer stay on screen. The sentence shrinks before a line row does. The pace stays locked while a job runs.
- The README and `docs/github-release.md` describe the local Arch package and how a GitHub release would be attached later. No release was published. The package still does not install `botcut-cli`.

## 2026-10-11

- Play on a line shows that segment, then pauses at the end. The picture sits beside the lines.
- The shot screen holds the movie sentence, a pace from Open to Frenzied, and Dip to black. Captions and Short stay available after Save.

## 2026-10-10

- The sidebar lists recent shot lists and finished cuts. A list reopens, a cut plays, and List on a cut reopens its shot list.

## 2026-10-09

- The README, the CLI notes, and `docs/` match the sidebar window, Spoken cuts, and the keyring.
- Spoken cuts send one still from the middle of each line with the transcript. The line row shows that still. A missed frame does not stop the cut.
- Each shot row shows a picture from one second into the file. While a cut is running, Open list, Add videos, reorder, remove, Trim one file, and the cut settings stay locked. Save list stays available.
- Shot pictures are kept until the clip's size or time changes. An empty picture pulses while it is being made. A brief network failure is tried again.

## 2026-10-08

- The window gathers several shots, cuts them, and then opens the trimmer on the rough cut.
- Spoken cuts uses one movie line, lists every kept and dropped line, and encodes only when you press Render. Turning it off keeps every file, in order, and needs no key.
- The xAI key is stored in the keyring. The window never shows the stored key.
- Save copies an unedited rough cut. A hand trim is exported as a new encode. Captions and a vertical Short are on the watch bar while that rough cut is still open.
- The window is a sidebar for Shots, Watch, Help, and Settings. Dip to black between files is a setting.

## 2026-10-06

- `botcut-cli captions` writes an SRT for the rough cut. `botcut-cli short` writes one 1080×1920 highlight.
- `botcut file.keep.json` opens that video with the keep ranges already laid out. Ctrl+Z once restores the full source.
- `botcut-cli review` builds a master and can open that keep-list. The app does not run review after a cut.
- Rough cuts snap to silences. `--stt local` transcribes with faster-whisper.
- The app is BotCut and installs beside stock Omacut. The Arch package name is `botcut`.

## 2026-10-05

- `botcut-cli run` rough-cuts an ordered list of shots.
