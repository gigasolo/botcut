# BotCut v2 Clean-Slate Architecture & Contract

## CLI Interface (`v2/engine/target/release/botcut-engine`)

1. `botcut-engine ingest <file1> [file2 ...] --out <project.edl.json> [--stt superwhisper|xai|local|auto] [--broll <file>] [--music <file>] [--prompt "..."]`
   - Probes all media files (`ffprobe`), decodes spoken audio once (48 kHz mono/stereo WAV in `<project_dir>/cache/`), computes waveform peaks, detects VA-API (`/dev/dri/renderD128`), auto-syncs second cameras via onset-envelope cross-correlation, slices B-roll by scene changes + sharpness score, transcribes via Superwhisper / xAI / local Whisper (with graceful VAD-segment fallback if offline/no STT), computes prosody + room tone, runs initial Director + Cinematographer pass, and writes `<project.edl.json>`.
2. `botcut-engine direct <project.edl.json> [--prompt "..."] [--pacing 0.0..1.0] [--energy 0.0..1.0] [--polish 0.0..1.0] [--look clean|cinema|social]`
   - Re-runs the Director + Cinematographer pass on the cached analysis (instant for dial tweaks; calls LLM if `--prompt` is given and `XAI_API_KEY` is set) and updates `project.edl.json` in place.
3. `botcut-engine export <project.edl.json> --out <movie.mp4> [--captions]`
   - Mixes 32-bit float audio in pure Rust (equal-power crossfades, room-tone seam fill, sidechain music ducking, B-roll bed leveling), applies EBU R128 `loudnorm` + voice polish, renders video via Intel Arc VA-API (`h264_vaapi` on `/dev/dri/renderD128`, with automatic `libx264` fallback), and optionally burns styled `.ass` captions.
4. `botcut-engine play <project.edl.json>`
   - Generates a live `mpv` EDL (`edl://`) playlist and launches hardware-accelerated real-time playback directly from source files (zero pre-render).

## `project.edl.json` Schema

```json
{
  "version": 2,
  "title": "Untitled Cut",
  "prompt": "Make a crisp, energetic update",
  "dials": {
    "pacing": 0.6,
    "visual_energy": 0.6,
    "audio_polish": 0.75,
    "look": "clean"
  },
  "stt_backend": "superwhisper",
  "music_path": "",
  "gpu": {
    "vaapi_device": "/dev/dri/renderD128",
    "encoder": "h264_vaapi"
  },
  "clips": [
    {
      "id": 0,
      "path": "/abs/path/cam_a.mp4",
      "name": "cam_a.mp4",
      "role": "main",
      "duration": 42.5,
      "width": 1920,
      "height": 1080,
      "fps": 30.0,
      "sync_of": -1,
      "sync_offset": 0.0,
      "rms_db": -18.2,
      "waveform": [0.12, 0.45, 0.88]
    }
  ],
  "broll_beats": [
    {
      "id": 0,
      "clip_id": 2,
      "start": 1.0,
      "end": 4.2,
      "sharpness": 142.5,
      "thumb": "/abs/path/cache/broll_0.jpg"
    }
  ],
  "lines": [
    {
      "id": 0,
      "beat": "Opening",
      "clip_id": 0,
      "start": 1.20,
      "end": 4.85,
      "text": "Here is the new version we shipped today.",
      "keep": true,
      "take_group": 1,
      "take_index": 2,
      "take_count": 2,
      "energy_db": -16.4,
      "wpm": 152.0,
      "delivery": "energetic",
      "camera_clip_id": 0,
      "broll_beat_id": -1,
      "words": [
        { "text": "Here", "start": 1.20, "end": 1.45, "cut": false }
      ]
    }
  ],
  "timeline": [
    {
      "id": 0,
      "line_id": 0,
      "source_clip_id": 0,
      "audio_clip_id": 0,
      "source_start": 1.12,
      "source_end": 4.95,
      "video_clip_id": 0,
      "video_start": 1.12,
      "video_end": 4.95,
      "kind": "main",
      "lcut": 0.35,
      "zoom": 1.0,
      "timeline_start": 0.0,
      "timeline_end": 3.83,
      "label": "Here is the new version we shipped today."
    }
  ],
  "notes": [
    {
      "id": 0,
      "kind": "retake",
      "line_id": 0,
      "text": "Picked Take 2 of 2 (higher vocal energy, cleaner delivery)."
    }
  ]
}
```
