"""Targeted unit tests for Phase 1, Phase 2, and Phase 3 CLI improvements."""

from __future__ import annotations

import json
import wave

import numpy as np
import pytest

from botcut import angles, broll, captions, cli, color, frame, llm, media, pick, proof, render, revise, short, stt


def test_zoom_names_matches_frame_zooms():
    assert media.ZOOM_NAMES == frame.ZOOMS


def test_cut_pieces_wires_multicam_lcut_on_interior_switch():
    clips = [
        {"path": "/tmp/a.mp4", "width": 1920, "height": 1080, "fps": 30.0, "duration": 60.0},
        {"path": "/tmp/b.mp4", "width": 1920, "height": 1080, "fps": 30.0, "duration": 60.0, "role": "angle", "of": 0, "offset": 0.0},
    ]
    lines = [
        {"id": 0, "clip": 0, "start": 10.0, "end": 15.0, "keep": True, "text": "one"},
        {"id": 1, "clip": 0, "start": 16.0, "end": 22.0, "keep": True, "text": "two"},
        {"id": 2, "clip": 0, "start": 23.0, "end": 30.0, "keep": True, "text": "three"},
    ]
    whole = [{"clip": 0, "start": 9.75, "end": 30.4, "reason": "x"}]
    runs = [{"clip": 1, "of": 0, "line": 1, "through": 1, "reason": angles.BEAT}]
    pieces = media.cut_pieces(whole, clips, polish=True, lines=lines, angles=runs)
    # Without lcut, camera 1 would start at 15.5 (midpoint of 15..16). With lcut=0.35, it shifts to 15.85.
    cam_b = [p for p in pieces if p["clip"] == 1]
    assert len(cam_b) == 1
    assert cam_b[0]["voice_start"] == pytest.approx(15.85, abs=0.01)


def test_cover_windows_supports_optional_jcut_and_lcut():
    lines = [
        {"id": 0, "clip": 0, "start": 0.0, "end": 2.0, "keep": True, "text": "a"},
        {"id": 1, "clip": 0, "start": 3.0, "end": 7.0, "keep": True, "text": "b"},
        {"id": 2, "clip": 0, "start": 8.0, "end": 10.0, "keep": True, "text": "c"},
    ]
    segs = [{"clip": 0, "start": 0.0, "end": 10.0}]
    covers = [{"clip": 1, "line": 1, "through": 1, "start": 1.0, "end": 6.0}]
    plain = broll.cover_windows(covers, lines, segs, [10.0, 20.0])
    assert plain[0]["start"] == pytest.approx(3.0)
    assert plain[0]["end"] == pytest.approx(7.0)
    jl = broll.cover_windows(covers, lines, segs, [10.0, 20.0], jcut=0.25, lcut=0.25)
    assert jl[0]["start"] == pytest.approx(2.75)
    assert jl[0]["end"] == pytest.approx(7.25)
    assert jl[0]["src"] == pytest.approx(0.75)


def test_write_wav_scales_headroom_without_hard_clipping(tmp_path):
    # Sine wave peaking at 2.0 (6 dB above full scale).
    t = np.linspace(0, 0.05, 2400, dtype=np.float32)
    wave_in = np.stack([2.0 * np.sin(2 * np.pi * 440 * t)] * 2, axis=1)
    dst = tmp_path / "hot.wav"
    render.write_wav(str(dst), wave_in)
    with wave.open(str(dst), "rb") as handle:
        assert handle.getnchannels() == 2
        assert handle.getsampwidth() == 2
        raw = np.frombuffer(handle.readframes(handle.getnframes()), dtype=np.int16).reshape(-1, 2)
    # Peak should be near int16 max without flat-topping (crest factor preserved for sine ~1.414).
    peak = float(np.max(np.abs(raw)))
    rms = float(np.sqrt(np.mean(raw.astype(np.float64) ** 2)))
    assert peak > 32000
    assert 1.35 < peak / rms < 1.48


def test_llm_ask_appends_error_feedback_on_malformed_retry(monkeypatch):
    monkeypatch.setenv("XAI_API_KEY", "secret")
    seen_messages = []

    class Reply:
        status_code = 200
        text = ""

        def __init__(self, content):
            self._content = content

        def json(self):
            return {"choices": [{"message": {"content": self._content}}]}

    replies = iter([Reply('{"bad": 1}'), Reply('{"ok": 42}')])

    def fake_post(url, headers=None, json=None, timeout=None):
        seen_messages.append(list(json["messages"]))
        return next(replies)

    monkeypatch.setattr("botcut.net.requests.post", fake_post)

    def parse(payload):
        if "ok" not in payload:
            raise ValueError("missing ok field")
        return payload["ok"]

    result = llm.ask(
        [{"role": "user", "content": "give ok"}],
        {"type": "json_schema"},
        what="ok",
        parse=parse,
        tries=2,
    )
    assert result == 42
    assert len(seen_messages) == 2
    assert len(seen_messages[1]) == 2
    assert "missing ok field" in seen_messages[1][1]["content"]


def test_trim_cuts_skips_uncuttable_first_occurrence():
    words = [
        {"text": "like", "start": 0.0, "end": 0.05},  # too short (< CUT_MIN)
        {"text": "we", "start": 0.06, "end": 0.3},
        {"text": "built", "start": 0.35, "end": 0.7},
        {"text": "like", "start": 0.8, "end": 1.25},  # valid cut
        {"text": "a", "start": 1.3, "end": 1.4},
        {"text": "tool", "start": 1.45, "end": 1.9},
    ]
    utt = {"id": 0, "clip": 0, "start": 0.0, "end": 1.9, "text": "like we built like a tool", "words": words}
    cuts = pick.trim_cuts(utt, ["like"])
    assert len(cuts) == 1
    assert cuts[0]["from"] == 3 and cuts[0]["through"] == 3


def test_delivery_metrics_and_prompt_tags():
    utts = [
        {
            "id": 0,
            "clip": 0,
            "start": 0.0,
            "end": 1.0,
            "text": "one two three four five",
            "words": [
                {"text": "one", "start": 0.0, "end": 0.15},
                {"text": "two", "start": 0.2, "end": 0.35},
                {"text": "three", "start": 0.4, "end": 0.55},
                {"text": "four", "start": 0.6, "end": 0.75},
                {"text": "five", "start": 0.8, "end": 1.0},
            ],
        },
        {
            "id": 1,
            "clip": 0,
            "start": 2.0,
            "end": 6.0,
            "text": "slowly speaking four words",
            "words": [
                {"text": "slowly", "start": 2.0, "end": 2.5},
                {"text": "speaking", "start": 3.5, "end": 4.0},
                {"text": "four", "start": 4.5, "end": 5.0},
                {"text": "words", "start": 5.5, "end": 6.0},
            ],
        },
    ]
    media.attach_delivery_metrics(utts)
    assert "fast" in utts[0]["delivery"]["tags"]
    assert "slow" in utts[1]["delivery"]["tags"]
    assert utts[1]["delivery"]["max_gap"] == pytest.approx(1.0)
    msg = pick._user_message(utts)
    assert "[fast]" in msg
    assert "[slow]" in msg
    lines = pick.decision_lines(utts, [{"id": 0, "reason": "ok"}, {"id": 1, "reason": "ok"}])
    pmsg = proof.proof_message(lines, [{"clip": 0, "start": 0.0, "end": 6.0}])
    assert "[fast]" in pmsg and "[slow]" in pmsg


def test_silences_from_levels_bridges_brief_breath_spike():
    # 50ms frames: 10 quiet (-50dB), 3 breath (-31dB, < -35+6), 10 quiet (-50dB) -> bridged into one pause!
    levels = np.array([-50.0] * 10 + [-31.0] * 3 + [-50.0] * 10, dtype=np.float32)
    assert media.silences_from_levels(levels, -35.0, 1.15) == [(0.0, 1.15)]
    # A louder word (-20dB) is NOT bridged.
    loud = np.array([-50.0] * 10 + [-20.0] * 3 + [-50.0] * 10, dtype=np.float32)
    assert media.silences_from_levels(loud, -35.0, 1.15) == [(0.0, 0.5), (0.65, 1.15)]


def test_clean_filter_has_compressor_and_limiter():
    assert "acompressor=" in media.CLEAN_FILTER
    assert "alimiter=" in media.CLEAN_FILTER


def test_broll_accept_runs_allows_topical_out_of_order_but_forbids_duplicate_beat():
    beats = {
        0: {"id": 0, "clip": 1, "start": 0.0, "end": 4.0},
        1: {"id": 1, "clip": 1, "start": 4.0, "end": 8.0},
    }
    lines = [
        {"id": i, "clip": 0, "start": i * 4.0, "end": i * 4.0 + 3.5, "keep": True, "text": f"l{i}"}
        for i in range(6)
    ]
    segs = [{"clip": 0, "start": 0.0, "end": 30.0}]
    claims = [
        {"beat": 1, "line": 1, "through": 2, "reason": "topic b first"},
        {"beat": 0, "line": 3, "through": 4, "reason": "topic a second"},
        {"beat": 1, "line": 4, "through": 4, "reason": "duplicate"},
    ]
    accepted = broll.accept_runs(claims, beats=beats, lines=lines, segments=segs, durations=[30.0, 20.0])
    assert [(r["line"], r["start"]) for r in accepted] == [(1, 4.0), (3, 0.0)]


def test_frame_focus_temporal_smoothing_and_deadzone():
    clip = {
        "face": {"x": 0.4, "y": 0.2, "w": 0.2, "h": 0.3},  # anchor (0.5, 0.35)
        "faces": [
            [10.0, 0.51, 0.36],  # tiny jitter within deadzone -> snaps to anchor
            [30.0, 0.25, 0.40],
            [32.0, 0.35, 0.40],
        ],
    }
    assert frame.focus(clip, at=10.0) == (0.5, 0.35)
    smoothed = frame.focus(clip, at=31.0)
    assert 0.28 <= smoothed[0] <= 0.32


def test_color_compute_match_prioritizes_face_roi():
    # Global luma matches (0.5 vs 0.5), but face ROI is darker on cam (0.40 vs 0.55) -> positive brightness boost.
    ref = [{"luma_mean": 0.5, "luma_std": 0.15, "sat_mean": 0.3, "r_mean": 0.5, "g_mean": 0.5, "b_mean": 0.5,
            "face_luma_mean": 0.55, "face_r_mean": 0.6, "face_g_mean": 0.5, "face_b_mean": 0.4}]
    cam = [{"luma_mean": 0.5, "luma_std": 0.15, "sat_mean": 0.3, "r_mean": 0.5, "g_mean": 0.5, "b_mean": 0.5,
            "face_luma_mean": 0.40, "face_r_mean": 0.5, "face_g_mean": 0.5, "face_b_mean": 0.5}]
    match = color.compute_match(ref, cam)
    assert match is not None
    assert match["brightness"] > 0.05


def test_music_loop_crossfade_and_asymmetric_ducking():
    # Constant +1.0 track looped with crossfade stays smooth with no zero dip or spike.
    track = np.ones((render.RATE, 2), dtype=np.float32) * 0.5
    looped = render._loop_with_crossfade(track, int(2.5 * render.RATE), int(0.2 * render.RATE))
    assert len(looped) == int(2.5 * render.RATE)
    # Equal-power crossfade of constant 0.5 gives peak <= 0.5 * sqrt(2) and no zero dropouts.
    assert float(np.min(looped)) > 0.45
    assert float(np.max(looped)) < 0.75

    # Ducking: 1s speech followed by 2s silence. Fast attack ducks quickly, slow release recovers gradually.
    total = 3 * render.RATE
    voice = np.zeros((total, 2), dtype=np.float32)
    voice[: render.RATE] = 0.2
    music = np.ones((total, 2), dtype=np.float32)
    ducked = render._duck_music(voice, music)
    # Mid-speech (0.6s) is ducked close to MUSIC_DUCK; shortly after speech ends (1.1s) is still mostly ducked;
    # later in silence (2.2s) has swelled back toward MUSIC_OPEN.
    mid_speech = float(np.mean(np.abs(ducked[int(0.6 * render.RATE) : int(0.7 * render.RATE)])))
    just_after = float(np.mean(np.abs(ducked[int(1.05 * render.RATE) : int(1.15 * render.RATE)])))
    well_after = float(np.mean(np.abs(ducked[int(2.0 * render.RATE) : int(2.1 * render.RATE)])))
    assert mid_speech < just_after < well_after


def test_captions_lower_third_shifts_past_card_offset():
    words = [{"text": "hello", "start": 3.5, "end": 4.0}]
    ass = captions.to_ass(words, lower_third=("Alice", "Founder"), card_offset=3.0)
    # card_offset=3.0 -> lt_start = max(2.0, 4.5) = 4.5s -> 0:00:04.50
    assert "Dialogue: 2,0:00:04.50,0:00:09.00,LTName" in ass


def test_short_args_uses_ass_filter_for_ass_captions():
    args = short.short_args(1.0, 10.0, 1920, 1080, srt_name="short.ass")
    vf = args[args.index("-vf") + 1]
    assert "ass=short.ass" in vf
    assert "subtitles=" not in vf


def test_revise_optional_hook_and_close(tmp_path):
    lines = [
        {"id": 1, "clip": 0, "start": 0.0, "end": 2.0, "keep": True, "reason": "ok", "text": "one"},
        {"id": 2, "clip": 0, "start": 2.0, "end": 4.0, "keep": True, "reason": "ok", "text": "two"},
        {"id": 3, "clip": 0, "start": 4.0, "end": 6.0, "keep": True, "reason": "ok", "text": "three"},
    ]
    doc = {
        "clips": [{"index": 0, "path": "/tmp/a.mp4", "duration": 10.0}],
        "lines": lines,
        "segments": [],
        "tighten": {"max_pause": 0.8, "snap": True},
    }
    cuts_path = tmp_path / "cuts.json"
    parsed = revise.parse_revise({
        "reply": "Moved hook and highlighted line 2.",
        "intent": "Punchier.",
        "pace": "tight",
        "dip": False,
        "keep": [{"id": 1, "reason": "ok"}, {"id": 2, "reason": "key"}, {"id": 3, "reason": "ok"}],
        "deliver": "none",
        "hook": 3,
        "close": [2],
    })
    revise._land(str(cuts_path), doc, lines, parsed)
    saved = json.loads(cuts_path.read_text())
    assert saved["hook"] == 3
    assert saved["close"] == [2]
    assert saved["revise"]["pace"] == "tight"
    assert saved["tighten"]["max_pause"] == pytest.approx(0.8)


def test_find_faces_uses_local_yunet_before_cloud_llm(monkeypatch, tmp_path):
    monkeypatch.delenv("BOTCUT_FAKE", raising=False)
    monkeypatch.setenv("XAI_API_KEY", "secret")
    monkeypatch.setattr("botcut.media.grab_still", lambda _v, _t, dest: (open(dest, "wb").write(b"jpg"), True)[1])
    monkeypatch.setattr("botcut.frame.find_face", lambda _still: {"x": 0.3, "y": 0.2, "w": 0.2, "h": 0.3})

    def boom(*_a, **_k):
        raise AssertionError("cloud LLM should not be called when local YuNet succeeds")

    monkeypatch.setattr("botcut.frame._ask_face", boom)
    clips = [{"path": str(tmp_path / "talk.mp4"), "duration": 10.0}]
    frame.find_faces(str(tmp_path / "work"), clips, lambda _c: True)
    assert clips[0]["face"] == {"x": 0.3, "y": 0.2, "w": 0.2, "h": 0.3}


def test_ffmpeg_has_filter_is_cached():
    assert hasattr(captions.ffmpeg_has_filter, "cache_info")


def test_render_saved_respects_revise_dip_when_not_overridden(monkeypatch, tmp_path):
    seen = {}
    cuts = tmp_path / "cuts.json"
    cuts.write_text(json.dumps({
        "clips": [{"index": 0, "path": "/tmp/a.mp4", "duration": 5.0}],
        "segments": [{"clip": 0, "start": 0.0, "end": 5.0, "reason": "ok"}],
        "revise": {"pace": "tight", "dip": False, "deliver": "none"},
    }))
    monkeypatch.setattr(cli, "probe", lambda p, need_audio=True: {"path": p, "duration": 5.0, "width": 1920, "height": 1080, "fps": 30.0})

    def fake_write_cut(out, doc, segs, clips, scene_transition="dip", *args, **kwargs):
        seen["transition"] = scene_transition

    monkeypatch.setattr(cli, "_write_cut", fake_write_cut)
    cli.render_saved(str(cuts))
    assert seen["transition"] == "off"
    cli.render_saved(str(cuts), scene_transition="dip")
    assert seen["transition"] == "dip"
