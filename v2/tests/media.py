"""Media-level regressions. Run after building v2. No network, model or camera."""
import array
import json
import threading
from http.server import BaseHTTPRequestHandler, HTTPServer
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

ENGINE = Path(__file__).resolve().parents[1] / "engine/target/release/botcut-engine"


class MediaTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory(prefix="botcut test's [draft] ")
        self.addCleanup(tmp.cleanup)
        self.dir = Path(tmp.name)

    def run_tool(self, *args, fail=False, env=None):
        proc = subprocess.run(args, cwd=self.dir, capture_output=True, stdin=subprocess.DEVNULL, timeout=60,
                              env={**os.environ, "XAI_API_KEY": "", "BOTCUT_LOCAL_MODEL": "", **(env or {})})
        self.assertEqual(proc.returncode != 0, fail, proc.stderr.decode())
        return proc.stdout

    def source(self, hz):
        name = f"{hz}.mp4"
        color = "blue" if hz==880 else "red"
        self.run_tool("ffmpeg", "-v", "error", "-f", "lavfi", "-i", f"color={color}:s=640x360:d=6:r=30",
                      "-f", "lavfi", "-i", f"sine=frequency={hz}:duration=6:sample_rate=48000",
                      "-af", "volume='if(between(t,1,5),1,0)':eval=frame", "-c:v", "libx264", name)
        return name

    def tone(self, path):
        pcm = self.run_tool("ffmpeg", "-v", "error", "-ss", "2", "-i", path, "-t", "1",
                            "-ar", "48000", "-ac", "1", "-f", "s16le", "-")
        samples = array.array("h", pcm)
        return sum(a < 0 <= b for a, b in zip(samples, samples[1:]))

    def test_project_isolation_and_source_guards(self):
        for hz in (440, 880):
            self.run_tool(ENGINE, "ingest", self.source(hz), "--stt", "vad", "--out", f"{hz}.edl.json")
        edl = "440.edl.json"
        self.run_tool(ENGINE, "export", edl, "--captions", "--out", "original.mp4")
        self.assertAlmostEqual(self.tone("original.mp4"), 440, delta=2)
        self.assertFalse((self.dir / "original.srt").exists())
        project = self.dir / edl
        before = project.read_bytes()
        self.run_tool(ENGINE, "direct", edl, "--revision", "old", "--rebuild-only", fail=True)
        self.assertEqual(before, project.read_bytes())
        self.run_tool(ENGINE, "direct", edl, "--prompt", "Shorter", "--cloud-director", fail=True)
        self.assertEqual(before, project.read_bytes())
        self.run_tool(ENGINE, "export", edl, "--out", "440.mp4", "--replace", fail=True)
        self.run_tool(ENGINE, "export", edl, "--out", "original.mp4", fail=True)
        (self.dir / "880.mp4").replace(self.dir / "440.mp4")
        self.run_tool(ENGINE, "export", edl, "--out", "changed.mp4", fail=True)
        self.assertFalse((self.dir / "changed.mp4").exists())

    def test_exact_range_excludes_surrounding_color_and_tone(self):
        self.run_tool("ffmpeg", "-v", "error", "-f", "lavfi", "-i",
                      "color=red:s=320x180:r=30:d=6,drawbox=color=blue:t=fill:enable='gte(t,1)*lt(t,5)'",
                      "-f", "lavfi", "-i", "aevalsrc='sin(2*PI*t*if(between(t,1,5),440,880))':s=48000:d=6",
                      "-c:v", "libx264", "flash.mp4")
        edl = "flash.edl.json"
        self.run_tool(ENGINE, "ingest", "flash.mp4", "--stt", "vad", "--out", edl)
        project = json.loads((self.dir / edl).read_text())
        project["lines"] = [dict(project["lines"][0], words=[], keep=True, start=1, end=5)]
        project["story"]["untimed"] = []
        (self.dir / "snap.json").write_text(json.dumps(project))
        self.run_tool(ENGINE, "direct", edl, "--edits", "snap.json", "--rebuild-only")
        self.run_tool(ENGINE, "export", edl, "--out", "selected.mp4")
        frames = self.run_tool("ffmpeg", "-v", "error", "-i", "selected.mp4",
                               "-vf", "scale=1:1", "-pix_fmt", "rgb24", "-f", "rawvideo", "-")
        self.assertEqual(len(frames), 120 * 3)
        self.assertGreater(min(frames[2::3]), 220)
        self.assertAlmostEqual(self.tone("selected.mp4"), 440, delta=3)

    def test_worker_loss_and_unconfirmed_publication(self):
        src = self.source(440)
        project = self.dir / "test.edl.json"
        (self.dir / "data.json").write_text(json.dumps({"segments": [
            {"start": 1, "end": 2.5, "text": "Click to export a PDF."},
            {"start": 3, "end": 4.5, "text": "Share it with a customer."}
        ]}))
        self.run_tool(ENGINE, "ingest", src, "--transcript", "data.json", "--out", project)
        saved = project.read_bytes()
        ssh = self.dir / "ssh"
        ssh.write_text("#!/bin/sh\nexit 1\n")
        ssh.chmod(0o700)
        args = (ENGINE, "direct", project, "--mode", "demo", "--new-cut")
        env = {"PATH": str(self.dir) + os.pathsep + os.environ["PATH"], "BOTCUT_JOB": "trial"}
        for _ in range(2):
            events = self.run_tool(*args, "--ranker", "auto", env=env, fail=True)
            self.assertIn(b"Trying Duey", events)
            self.assertEqual(project.read_bytes(), saved)
        result = subprocess.run([*args, "--ranker", "local"], cwd=self.dir, input=b"cancel\n",
                                capture_output=True, timeout=30, env={**os.environ, **env, "BOTCUT_LOCAL_MODEL": ""})
        self.assertNotEqual(result.returncode, 0)
        self.assertIn(b"publishing", result.stdout)
        self.assertEqual(project.read_bytes(), saved)

    def test_alternatives_are_distinct_atomic_siblings(self):
        project = self.dir / "choices.edl.json"
        (self.dir / "words.json").write_text(json.dumps({"segments": [
            {"start": 0.2, "end": 1.6, "text": "The report is available today."},
            {"start": 1.9, "end": 3.4, "text": "Click the blue button."},
            {"start": 3.6, "end": 5.6, "text": "This saves hours every week."},
        ]}))
        self.run_tool(ENGINE, "ingest", self.source(440), "--transcript", "words.json", "--out", project)
        original = project.read_bytes()
        args = [ENGINE, "direct", project, "--new-cut", "--mode", "update", "--seconds", "3",
                "--strategy", "all"]
        self.run_tool(*args, env={"BOTCUT_JOB": "cancel"}, fail=True)
        self.assertEqual(project.read_bytes(), original)
        self.run_tool(*args)
        active = json.loads(project.read_text())
        versions = [active] + [cut for cut in active["saved_cuts"] if cut["cut_id"] != 1]
        self.assertEqual([v["cut_id"] for v in versions], [2, 3, 4])
        self.assertEqual([v["timeline"][0]["line_id"] for v in versions], [0, 1, 2])
        self.assertTrue(all(v["story"]["rationale"] for v in versions))
        self.assertTrue(all(not v["saved_cuts"] for v in active["saved_cuts"]))
        self.run_tool(ENGINE, "direct", project, "--switch-cut", "4")
        self.assertEqual(json.loads(project.read_text())["story"]["strategy"], "benefit")
        self.run_tool(ENGINE, "direct", project, "--switch-cut", "1")
        self.assertEqual(json.loads(project.read_text())["timeline"], json.loads(original)["timeline"])

    def test_locked_removal_and_duplicate_alternatives(self):
        path = self.dir / "locks.edl.json"
        (self.dir / "words.json").write_text(json.dumps({"segments": [
            {"start": .3, "end": 2, "text": "Press the start button."},
            {"start": 3, "end": 5, "text": "Sales doubled."},
        ]}))
        self.run_tool(ENGINE, "ingest", self.source(440), "--transcript", "words.json", "--out", path)
        edit = json.loads(path.read_text())
        edit["story"]["pinned"] = [0, 1]
        edit["lines"][1].update(keep=False, cut_reason="removed")
        (self.dir / "edit.json").write_text(json.dumps(edit))
        self.run_tool(ENGINE, "direct", path, "--edits", "edit.json", "--rebuild-only")
        self.run_tool(ENGINE, "direct", path, "--new-cut", "--mode", "demo")
        before = path.read_bytes()
        self.assertEqual([l["keep"] for l in json.loads(before)["lines"]], [True, False])
        self.run_tool(ENGINE, "direct", path, "--new-cut", "--strategy", "all", fail=True)
        self.assertEqual(before, path.read_bytes())

    def test_masked_preview_export_and_revert(self):
        # Use identical source ranges to exercise cache separation between versions.
        path = self.dir / "private.edl.json"
        self.run_tool("ffmpeg", "-v", "error", "-f", "lavfi", "-i",
                      "color=white:s=960x540:r=30:d=4,drawtext=text='team@example.com':fontcolor=black:fontsize=48:x=180:y=180",
                      "-f", "lavfi", "-i", "sine=d=4", "-c:v", "libx264", "private.mp4")
        (self.dir / "words.json").write_text(json.dumps({"segments": [
            {"start": .05, "end": 1.1, "text": "Click the button."},
            {"start": 2.8, "end": 3.95, "text": "Now the report is complete."}]}))
        self.run_tool(ENGINE, "ingest", "private.mp4", "--out", path, "--transcript", "words.json")
        self.run_tool(ENGINE, "export", path, "--out", "original.mp4")
        self.run_tool(ENGINE, "direct", path, "--picture-only", "--screen", "redact,dissolve")
        masked = json.loads(path.read_text())
        self.assertNotIn("team@example.com", path.read_text())
        self.assertFalse(masked["story"]["thumbs"])
        self.assertFalse(masked["story"]["poster"])
        self.assertTrue(masked["story"]["screen"]["scans"]["0"]["boxes"])
        self.run_tool(ENGINE, "export", path, "--out", "masked.mp4", fail=True)
        self.run_tool(ENGINE, "export", path, "--reviewed-masks", "--out", "masked.mp4")
        def pixels(name):
            return self.run_tool("ffmpeg", "-v", "error", "-i", name, "-frames:v", "1",
                                 "-pix_fmt", "bgra", "-f", "rawvideo", "-")
        def strip(frame):
            start = (205 * 960 + 185) * 4
            return frame[start:start + 390 * 4:4]
        self.assertGreater(max(strip(pixels("original.mp4"))), 230)
        self.assertLess(max(strip(pixels("masked.mp4"))), 20)
        app = ENGINE.parents[3] / "playback/target/release/botcut-playback"
        if not app.is_file():
            app = ENGINE.parents[3] / "playback/target/debug/botcut-playback"
        self.run_tool(app, "--check", path, env={"BOTCUT_FRAME_DIR": str(self.dir)})
        self.assertEqual(max(strip((self.dir / "seek-0.bgra").read_bytes())), 0)
        hold = masked["story"]["screen"]["holds"]["1"]
        self.assertLess(max(strip(pixels(Path(masked["preview_audio"]).parent / hold))), 20)
        self.assertLess(max(strip((self.dir / "seek-1.bgra").read_bytes())), 20)
        masked["story"]["screen"]["scans"]["0"]["start"] += 1
        (self.dir / "stale.json").write_text(json.dumps(masked))
        self.run_tool(ENGINE, "export", "stale.json", "--reviewed-masks", "--out", "stale.mp4", fail=True)
        self.assertFalse((self.dir / "stale.mp4").exists())
        self.run_tool(ENGINE, "direct", path, "--switch-cut", "1")
        self.run_tool(ENGINE, "export", path, "--out", "restored.mp4")
        self.assertEqual(strip(pixels("restored.mp4")), strip(pixels("original.mp4")))

    def test_local_motion_centers_a_stable_crop_and_dissolves_after_cut(self):
        path = self.dir / "motion.edl.json"
        # A flashing control in the upper right and a long pause between two lines.
        self.run_tool("ffmpeg", "-v", "error", "-f", "lavfi", "-i",
                      "color=white:s=960x540:d=8:r=30,drawbox=x=700:y=100:w=76:h=40:c=black:t=fill:enable='lt(mod(t,1),0.5)'",
                      "-f", "lavfi", "-i", "sine=frequency=440:duration=8:sample_rate=48000",
                      "-c:v", "libx264", "motion.mp4")
        (self.dir / "words.json").write_text(json.dumps({"segments": [
            {"start": 0.1, "end": 2.8, "text": "Click the button."},
            {"start": 5, "end": 7.8, "text": "Now the report is complete."}]}))
        self.run_tool(ENGINE, "ingest", "motion.mp4", "--transcript", "words.json", "--out", path)
        self.run_tool(ENGINE, "direct", path, "--picture-only", "--screen", "frame,dissolve")
        cut = json.loads(path.read_text())
        self.assertEqual(len(cut["timeline"]), 2)
        for shot in cut["timeline"]:
            self.assertEqual(shot["zoom"], 1.18)
            self.assertAlmostEqual(shot["eye_x"], .77, delta=.03)
        app = ENGINE.parents[3] / "playback/target/release/botcut-playback"
        if not app.is_file():
            app = ENGINE.parents[3] / "playback/target/debug/botcut-playback"
        self.run_tool(app, "--check", path, env={"BOTCUT_FRAME_DIR": str(self.dir)})
        self.run_tool(ENGINE, "export", path, "--out", "motion-out.mp4")
        def level(time):
            return self.run_tool("ffmpeg", "-v", "error", "-ss", str(time), "-i", "motion-out.mp4",
                                 "-vf", "scale=1:1", "-frames:v", "1", "-pix_fmt", "gray", "-f", "rawvideo", "-")[0]
        join = round(cut["timeline"][1]["timeline_start"] * 30) / 30
        self.assertGreater(level(join), 220)
        self.assertGreater(level(join + .3), 220)
        self.assertGreater((self.dir / "seek-1.bgra").read_bytes()[0], 220)

    def test_transition_colors(self):
        path = self.dir / "colors.edl.json"
        self.run_tool("ffmpeg", "-v", "error", "-f", "lavfi", "-i",
                      "color=red:s=640x360:d=8:r=30,drawbox=color=blue:t=fill:enable='gte(t,4)'",
                      "-f", "lavfi", "-i", "sine=d=8", "-c:v", "libx264", "colors.mp4")
        (self.dir / "words.json").write_text(json.dumps({"segments": [
            {"start": .1, "end": 2.8, "text": "Click the button."},
            {"start": 5, "end": 7.8, "text": "Now the report is complete."}]}))
        self.run_tool(ENGINE, "ingest", "colors.mp4", "--transcript", "words.json", "--out", path)
        original = json.loads(path.read_text())
        for mode in ("dissolve", "black", "fade", "off"):
            self.run_tool(ENGINE, "direct", path, "--picture-only", "--screen", mode)
            cut = json.loads(path.read_text())
            self.assertEqual(cut["preview_audio"], original["preview_audio"])
            join = round(cut["timeline"][1]["timeline_start"] * 30)
            self.run_tool(ENGINE, "export", path, "--out", mode+".mp4")
            data = self.run_tool("ffmpeg", "-v", "error", "-i", mode+".mp4",
                                 "-vf", "scale=2:2", "-pix_fmt", "rgb24", "-f", "rawvideo", "-")
            def rgb(i):
                return list(data[i*12:i*12+3])
            self.assertGreater(rgb(join+6)[2], 190)
            if mode == "dissolve":
                self.assertGreater(rgb(join)[0], 170)
                self.assertGreater(min(rgb(join+2)[::2]), 40)
            elif mode == "off":
                self.assertGreater(rgb(join)[2], 190)
            else:
                self.assertLess(max(rgb(join)), 85)

    def test_screen_focus_uses_track_and_preserves_audio(self):
        path = self.dir / "screen.edl.json"
        self.run_tool(ENGINE, "ingest", self.source(440), "--stt", "vad", "--out", path)
        base = json.loads(path.read_text())
        track = self.dir / "pointer.json"
        track.write_text("[[1.5,0.74,0.25],[2.1,0.75,0.26],[3.1,0.76,0.25]]")
        self.run_tool(ENGINE, "direct", path, "--picture-only", "--screen", "frame,fade", "--pointer-track", track)
        cut = json.loads(path.read_text())
        self.assertEqual(cut["preview_audio"], base["preview_audio"])
        shot = cut["timeline"][0]
        self.assertEqual(shot["zoom"], 1.18)
        self.assertAlmostEqual(shot["eye_x"], .75, delta=.01)
        saved = path.read_bytes()
        track.write_text("[[3,1.2,0.25]]")
        self.run_tool(ENGINE, "direct", path, "--picture-only", "--pointer-track", track, fail=True)
        self.assertEqual(saved, path.read_bytes())
        self.run_tool(ENGINE, "export", path, "--out", "framed.mp4")
        self.assertAlmostEqual(self.tone("framed.mp4"), 440, delta=3)

    def test_qwen_support_is_ordered_and_grok_review_is_numeric(self):
        path = self.dir / "plan.edl.json"
        (self.dir / "words.json").write_text(json.dumps({"segments": [
            {"start": .2, "end": 1.5, "text": "Open the dashboard."},
            {"start": 2, "end": 3, "text": "Contact team@example.com."},
            {"start": 4, "end": 5.5, "text": "Sales doubled."},
        ]}))
        self.run_tool(ENGINE, "ingest", self.source(440), "--transcript", "words.json", "--out", path)
        # Local stand-ins enforce both data boundaries without a real worker or cloud key.
        ssh = self.dir / "ssh"
        ssh.write_text("""#!/usr/bin/env python3
import json, os
assert json.loads(input())["type"] == "get_state"
model = dict(id="qwen4-35b-a3b-gufo", provider="omarchy-local", baseUrl="http://127.0.0.1:11436/v1")
print(json.dumps(dict(type="response", command="get_state", success=True, data=dict(model=model))), flush=True)
request = json.loads(input())["message"]
assert "team@example.com" not in request
assert len(json.loads(request)["candidates"]) == 3
answer = dict(id=0, support=json.loads(os.environ["SUPPORT"]))
message = dict(role="assistant", stopReason="stop", content=[dict(type="text", text=json.dumps(answer))])
print(json.dumps(dict(type="message_end", message=message)), flush=True)
""")
        ssh.chmod(0o700)
        curl = self.dir / "curl"
        curl.write_text("""#!/usr/bin/env python3
import json, sys
assert "test-key" in input()
payload = json.loads(sys.argv[sys.argv.index("--data-binary")+1])
assert payload["model"] == "grok-4.7"
data = json.loads(payload["messages"][1]["content"])
assert set(data) == {"seconds_target", "shots"}
assert all(isinstance(n,(float,int)) for shot in data["shots"] for n in shot)
print(json.dumps(dict(choices=[dict(message=dict(content="too_fast"))])))
""")
        curl.chmod(0o700)
        args = [ENGINE, "direct", path, "--new-cut", "--mode", "demo", "--ranker", "huey", "--review-timing"]
        env = {"PATH": str(self.dir) + os.pathsep + os.environ["PATH"], "XAI_API_KEY": "test-key"}
        before = path.read_bytes()
        for bad in ("[9]", "[2,1]", "[1,1]"):
            self.run_tool(*args, env=dict(env, SUPPORT=bad), fail=True)
            self.assertEqual(before, path.read_bytes())
        self.run_tool(*args, env=dict(env, SUPPORT="[2]"))
        data = json.loads(path.read_text())
        self.assertEqual([line["keep"] for line in data["lines"]], [True, False, True])
        self.assertIn("Grok timing review", str(data["story"]["warnings"]))
        for version in ("1","2"):
            self.run_tool(ENGINE, "direct", path, "--switch-cut", version)
        restored = json.loads(path.read_text())
        self.assertEqual(restored["story"]["review_notes"], data["story"]["review_notes"])
        self.assertIn("Grok timing review", str(restored["story"]["warnings"]))

    def test_silent_video_survives(self):
        self.run_tool("ffmpeg", "-v", "error", "-f", "lavfi", "-i", "testsrc2=s=640x360:r=30:d=7",
                      "-c:v", "libx264", "silent.mp4")
        self.run_tool(ENGINE, "ingest", "silent.mp4", "--mode", "demo", "--out", "s.edl.json")
        self.run_tool(ENGINE, "export", "s.edl.json", "--out", "silent cut.mp4", "--captions")
        self.assertTrue(json.loads((self.dir / "s.edl.json").read_text())["timeline"])
        self.assertFalse((self.dir / "silent cut.srt").exists())

    def test_cut_history_survives_branches_reopen_and_failure(self):
        src = self.source(440)
        edl = self.dir / "cuts.edl.json"
        (self.dir / "words.json").write_text(json.dumps({"segments": [
            {"start": 1, "end": 2.5, "text": "Click export for a PDF."},
            {"start": 3, "end": 4.5, "text": "Choose another folder."},
        ]}))
        self.run_tool(ENGINE, "ingest", src, "--transcript", "words.json", "--out", edl)
        first = json.loads(edl.read_text())
        self.run_tool(ENGINE, "direct", edl, "--new-cut", "--mode", "demo", "--brief", "PDF")
        second = json.loads(edl.read_text())
        self.assertEqual(second["cut_id"], 2)
        self.assertEqual(second["saved_cuts"][0]["timeline"], first["timeline"])
        self.run_tool(ENGINE, "direct", edl, "--switch-cut", "1")
        self.assertEqual(json.loads(edl.read_text())["timeline"], first["timeline"])
        self.run_tool(ENGINE, "direct", edl, "--new-cut", "--mode", "update", "--brief", "Folder")
        self.assertEqual(json.loads(edl.read_text())["cut_id"], 3)
        self.run_tool(ENGINE, "direct", edl, "--switch-cut", "2")
        current = json.loads(edl.read_text())
        self.assertEqual(current["timeline"], second["timeline"])
        self.assertEqual(current["story"]["brief"], "PDF")
        self.assertEqual(sorted(c["cut_id"] for c in current["saved_cuts"]), [1, 3])
        self.assertFalse(any(c["saved_cuts"] for c in current["saved_cuts"]))
        before = edl.read_bytes()
        self.run_tool(ENGINE, "direct", edl, "--new-cut", "--seconds", "999", fail=True)
        self.run_tool(ENGINE, "direct", edl, "--switch-cut", "99", fail=True)
        self.assertEqual(before, edl.read_bytes())

    def test_route_change_stops_before_audio_submission(self):
        src = self.source(440)
        stub = self.dir / "superwhisper"
        stub.write_text("""#!/bin/sh
case "$1" in
    models) echo '{"processing":"cloud"}' ;;
    status) echo '{"phase":"idle"}' ;;
    transcribe) touch submitted ;;
esac
""")
        stub.chmod(0o700)
        env = {"PATH": str(self.dir) + os.pathsep + os.environ["PATH"],
               "BOTCUT_SW_ROUTE": "offline"}
        self.run_tool(ENGINE, "ingest", src, "--stt", "superwhisper", "--out", "blocked.edl.json",
                      env=env, fail=True)
        self.assertFalse((self.dir / "submitted").exists())
        self.assertFalse((self.dir / "blocked.edl.json").exists())

    def test_same_duration_version_exports_selected_picture_and_audio(self):
        # Use real compiled cuts with equal duration, different media and different tones.
        for hz in (440, 880):
            self.run_tool(ENGINE, "ingest", self.source(hz), "--stt", "vad", "--out", f"{hz}.edl.json")
        edl = self.dir / "440.edl.json"
        red = json.loads(edl.read_text())
        blue = json.loads((self.dir / "880.edl.json").read_text())
        self.assertAlmostEqual(red["timeline"][-1]["timeline_end"], blue["timeline"][-1]["timeline_end"], delta=.001)
        blue["cut_id"] = 2
        red["saved_cuts"] = [blue]
        edl.write_text(json.dumps(red))
        for version, hz, channel in [(2, 880, 2), (1, 440, 0)]:
            self.run_tool(ENGINE, "direct", edl, "--switch-cut", str(version))
            current = json.loads(edl.read_text())
            self.assertEqual(current["cut_id"], version)
            name = f"version-{version}.mp4"
            self.run_tool(ENGINE, "export", edl, "--out", name)
            self.assertAlmostEqual(self.tone(name), hz, delta=3)
            pixel = self.run_tool("ffmpeg", "-v", "error", "-i", name, "-frames:v", "1",
                                  "-vf", "scale=1:1", "-pix_fmt", "rgb24", "-f", "rawvideo", "-")
            self.assertGreater(pixel[channel], 220)
            seconds = self.run_tool("ffprobe", "-v", "error", "-show_entries", "format=duration",
                                    "-of", "csv=p=0", name)
            self.assertAlmostEqual(float(seconds), current["timeline"][-1]["timeline_end"], delta=.1)

    def test_superwhisper_matches_session(self):
        src = self.source(440)
        stub = self.dir / "superwhisper"
        stub.write_text("""#!/bin/sh
if [ "$1" = transcribe ]; then
    echo '{"ok":true,"session_id":7}'
else
    echo '{"phase":"idle","session_id":7,"last":{"session_id":7,"raw":"Export the report."}}'
fi
""")
        stub.chmod(0o700)
        env = {"PATH": str(self.dir) + os.pathsep + os.environ["PATH"]}
        self.run_tool(ENGINE, "ingest", src, "--stt", "superwhisper", "--out", "sw.edl.json", env=env)
        project = json.loads((self.dir / "sw.edl.json").read_text())
        self.assertEqual(project["stt_backend"], "superwhisper")
        self.assertEqual(project["lines"][0]["text"], "Export the report.")
        stub.write_text(stub.read_text().replace('"last":{"session_id":7', '"last":{"session_id":6'))
        self.run_tool(ENGINE, "ingest", src, "--stt", "superwhisper", "--out", "bad.edl.json", env=env, fail=True)
        self.assertFalse((self.dir / "bad.edl.json").exists())

    def test_local_ranker_cannot_invent_ranges(self):
        class Ranker(BaseHTTPRequestHandler):
            pick = 1

            def do_POST(self):
                request = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
                rows = json.loads(request["messages"][1]["content"])["candidates"]
                if sorted(item["id"] for item in rows) != [0, 1]:
                    self.send_error(400)
                    return
                self.send_response(200)
                self.end_headers()
                message = dict(content=json.dumps(dict(id=self.pick)))
                self.wfile.write(json.dumps(dict(choices=[dict(message=message)])).encode())

        (self.dir / "words.json").write_text(json.dumps({"segments": [
            {"start": 1, "end": 2.5, "text": "Select a source."},
            {"start": 3, "end": 4.5, "text": "The file is ready."},
            {"start": 4.6, "end": 5.5, "text": "We might add charts."},
        ]}))
        edl = "ai.edl.json"
        with HTTPServer(("127.0.0.1", 0), Ranker) as server:
            env = dict(BOTCUT_LOCAL_MODEL="test", BOTCUT_LOCAL_PORT=str(server.server_port))
            worker = threading.Thread(target=server.serve_forever, daemon=True)
            worker.start()
            try:
                self.run_tool(ENGINE, "ingest", self.source(440), "--transcript", "words.json",
                              "--mode", "demo", "--out", edl, env=env)
                before = (self.dir / edl).read_bytes()
                self.assertEqual(json.loads(before)["timeline"][0]["line_id"], 1)
                for invalid in (2, 999):
                    Ranker.pick = invalid
                    self.run_tool(ENGINE, "direct", edl, "--brief", "Charts", fail=True, env=env)
                    self.assertEqual(before, (self.dir / edl).read_bytes())
            finally:
                server.shutdown()
                worker.join()

    def test_export_interruption_and_subtitle_conflict(self):
        project = self.dir / "cut.edl.json"
        (self.dir / "words.json").write_text(json.dumps({"segments": [
            {"start": 1, "end": 4.5, "text": "Select a source."}
        ]}))
        self.run_tool(ENGINE, "ingest", self.source(440), "--transcript", "words.json", "--out", project)
        original = project.read_bytes()
        video = self.dir / "demo.mp4"
        subtitle = video.with_suffix(".srt")
        args = [ENGINE, "export", project, "--out", video]
        env = {**os.environ, "BOTCUT_JOB": "export-test"}
        interrupted = subprocess.run(args, cwd=self.dir, env=env, input=b"", capture_output=True, timeout=60)
        self.assertNotEqual(interrupted.returncode, 0)
        self.assertIn(b"publishing", interrupted.stdout)
        self.assertFalse(video.exists())
        self.assertFalse(subtitle.exists())
        self.assertEqual(project.read_bytes(), original)
        with subprocess.Popen(args, cwd=self.dir, env=env, stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE) as process:
            try:
                for line in process.stdout:
                    if json.loads(line)["phase"] == "publishing":
                        subtitle.write_text("Existing captions")
                        break
                _, error = process.communicate(b"authorize\n", timeout=30)
            finally:
                if process.poll() is None:
                    process.kill()
        self.assertNotEqual(process.returncode, 0)
        self.assertIn(b"MP4 saved. Subtitle save failed.", error)
        self.assertEqual(subtitle.read_text(), "Existing captions")
        self.run_tool("ffprobe", "-v", "error", video)
        self.assertEqual(project.read_bytes(), original)

    def test_brand_changes_only_derived_copy(self):
        path = self.dir / "brand.edl.json"
        (self.dir / "words.json").write_text(json.dumps({"segments": [
            {"start": 1, "end": 4, "text": "Open botcut and select a cut."}]}))
        self.run_tool(ENGINE, "ingest", self.source(440), "--transcript", "words.json", "--out", path)
        original = json.loads(path.read_text())
        self.run_tool(ENGINE, "direct", path, "--picture-only", "--terms", "BotCut", "--accent", "mint")
        styled = json.loads(path.read_text())
        self.assertEqual(styled["lines"], original["lines"])
        self.assertIn("BotCut", styled["story"]["cues"][0]["text"])
        self.assertEqual(styled["story"]["accent"], "mint")
        self.run_tool(ENGINE, "direct", path, "--switch-cut", "1")
        self.assertEqual(json.loads(path.read_text())["story"]["cues"], original["story"]["cues"])

    def test_campaign_package_isolated(self):
        path = self.dir / "campaign.edl.json"
        self.run_tool(ENGINE, "ingest", self.source(440), "--stt", "vad", "--out", path)
        original = path.read_bytes()
        out = self.dir / "Review package"
        self.run_tool(ENGINE, "campaign", path, "--out", out)
        for name, size in (("wide", "1920x1080"), ("square", "1080x1080"), ("vertical", "1080x1920")):
            folder = out / "current"
            actual = self.run_tool("ffprobe", "-v", "error", "-select_streams", "v:0",
                                   "-show_entries", "stream=width,height", "-of", "csv=s=x:p=0", folder / (name+".mp4"))
            self.assertEqual(actual.decode().strip(), size)
            for suffix in ("-thumbnail.jpg", "-title.png"):
                self.assertGreater((folder / (name+suffix)).stat().st_size, 100)
        self.assertIn("No timed speech", (folder / "drafts.txt").read_text())
        self.run_tool(ENGINE, "campaign", path, "--out", out, fail=True)
        self.assertEqual(original, path.read_bytes())

    def test_ask_is_atomic_and_follows_active_cut(self):
        path = self.dir / "ask.edl.json"
        (self.dir / "words.json").write_text(json.dumps({"segments": [
            {"start": 1, "end": 2, "text": "Welcome to the product."},
            {"start": 3, "end": 4.5, "text": "Click the button."}]}))
        self.run_tool(ENGINE, "ingest", self.source(440), "--transcript", "words.json", "--out", path)
        original = json.loads(path.read_text())
        def ask(command, fail=False, route="local"):
            before = path.read_bytes()
            self.run_tool(ENGINE, "direct", path, "--ask", route, command, fail=fail)
            if fail:
                self.assertEqual(path.read_bytes(), before)
            return json.loads(path.read_text())
        ask("remove the intro and add noise", True)
        ask("remove the intro", True, "grok")
        ask("remove the intro", True, "untrusted")
        self.assertTrue(ask("Use dissolves.")["story"]["screen"]["dissolve"])
        ask("Use dissolves", True)
        trimmed = ask("Remove the intro")
        self.assertEqual(trimmed["cut_id"], 3)
        self.assertIn("From V2", trimmed["story"]["summary"])
        self.assertFalse(trimmed["lines"][0]["keep"])
        ask("remove intro", True)
        self.run_tool(ENGINE, "direct", path, "--switch-cut", "1")
        self.assertEqual(json.loads(path.read_text())["timeline"], original["timeline"])
        locked = json.loads(path.read_text())
        locked["story"]["pinned"] = [0]
        path.write_text(json.dumps(locked))
        ask("remove intro", True)

    def test_speech_and_measured_word_captions(self):
        path = self.dir / "voice.edl.json"
        (self.dir / "words.json").write_text(json.dumps({"segments": [
            {"start": 1, "end": 2.5, "text": "Select source.", "words": [
                {"word": "Select", "start": 1, "end": 1.55},
                {"word": "source.", "start": 1.6, "end": 2.5}]},
            {"start": 3, "end": 4.5, "text": "Only if permissions allow."}]}))
        self.run_tool(ENGINE, "ingest", self.source(440), "--transcript", "words.json", "--out", path)
        old = json.loads(path.read_text())
        self.run_tool(ENGINE, "direct", path, "--picture-only", "--voice", "speech", "--caption-style", "words")
        new = json.loads(path.read_text())
        self.assertEqual(new["timeline"], old["timeline"])
        self.assertNotEqual(new["preview_audio"], old["preview_audio"])
        cues = new["story"]["word_cues"]
        self.assertEqual([c["text"] for c in cues], ["Select", "source.", "Only if permissions allow."])
        self.assertAlmostEqual(cues[1]["start"] - cues[0]["start"], .6, places=3)
        self.run_tool(ENGINE, "export", path, "--captions", "--out", "voice.mp4")
        self.assertIn("Select source.", (self.dir / "voice.srt").read_text())
        pixels = self.run_tool("ffmpeg", "-v", "error", "-ss", str(cues[0]["start"]+.2),
                               "-i", "voice.mp4", "-frames:v", "1", "-pix_fmt", "rgb24", "-f", "rawvideo", "-")
        self.assertGreater(max(pixels[1::3]), 165)
        self.assertAlmostEqual(self.tone("voice.mp4"), 440, delta=4)
        self.run_tool(ENGINE, "direct", path, "--switch-cut", "1")
        self.assertEqual(json.loads(path.read_text())["preview_audio"], old["preview_audio"])

    def test_captions_and_manual_revisions(self):
        src = self.source(440)
        (self.dir / "words.json").write_text(json.dumps({"segments": [
            {"start": 1, "end": 2.5, "text": "Select a source."},
            {"start": 3, "end": 4.5, "text": "Only if permissions allow."},
        ]}))
        edl = "cut.edl.json"
        self.run_tool(ENGINE, "ingest", src, "--transcript", "words.json", "--out", edl)
        project = json.loads((self.dir / edl).read_text())
        project["lines"][0]["words"][0]["text"] = "Choose"
        project["story"]["pinned"] = [0]
        (self.dir / "edit.json").write_text(json.dumps(project))
        self.run_tool(ENGINE, "direct", edl, "--edits", "edit.json", "--rebuild-only")
        self.run_tool(ENGINE, "direct", edl, "--mode", "demo")
        self.run_tool(ENGINE, "export", edl, "--out", "result.mp4", "--captions")
        self.assertIn("Choose a source.", (self.dir / "result.srt").read_text())
        self.assertIn("Only if permissions allow.", (self.dir / "result.srt").read_text())


        self.run_tool(ENGINE, "direct", edl, "--replace-shot", "0", self.source(880))
        self.run_tool(ENGINE, "direct", edl, "--mode", "demo", "--brief", "Show the permissions")
        self.run_tool(ENGINE, "export", edl, "--out", "pickup.mp4", "--captions")
        self.assertEqual((self.dir / "pickup.srt").read_text(), (self.dir / "result.srt").read_text())
        self.assertAlmostEqual(self.tone("pickup.mp4"), 440, delta=3)
        pixel = self.run_tool("ffmpeg", "-v", "error", "-i", "pickup.mp4", "-frames:v", "1",
                              "-vf", "scale=1:1", "-pix_fmt", "rgb24", "-f", "rawvideo", "-")
        self.assertGreater(pixel[2], 220)

    def test_direct_music_and_broll(self):
        src = self.source(440)
        broll = self.source(880)
        music = self.dir / "bed.wav"
        self.run_tool("ffmpeg", "-v", "error", "-f", "lavfi", "-i", "sine=frequency=220:duration=6",
                      "-ar", "48000", "-ac", "2", music)
        (self.dir / "words.json").write_text(json.dumps({"segments": [
            {"start": 0.5, "end": 2.2, "text": "Open the workspace and pick a camera."},
            {"start": 2.5, "end": 4.2, "text": "Switch layouts cleanly during the stream."},
            {"start": 4.4, "end": 5.6, "text": "Your viewers see the change immediately."},
        ]}))
        edl = self.dir / "media_tools.edl.json"
        self.run_tool(ENGINE, "ingest", src, "--mode", "cleanup", "--transcript", "words.json", "--out", edl)
        before = json.loads(edl.read_text())

        # Attach background music and verify preview audio regenerates with music_source
        self.run_tool(ENGINE, "direct", edl, "--music", music)
        with_music = json.loads(edl.read_text())
        self.assertTrue(with_music["music_path"].endswith("bed.wav"))
        self.assertTrue(with_music["story"]["music_source"])
        self.assertNotEqual(with_music["preview_audio"], before["preview_audio"])
        self.assertEqual(with_music["timeline"], before["timeline"])

        # Remove background music and verify preview audio returns cleanly
        self.run_tool(ENGINE, "direct", edl, "--music", "")
        no_music = json.loads(edl.read_text())
        self.assertEqual(no_music["music_path"], "")
        self.assertEqual(no_music["story"]["music_source"], "")
        self.assertEqual(no_music["preview_audio"], before["preview_audio"])

        # Attach B-roll clip and verify beats are sliced and auto-placed
        self.run_tool(ENGINE, "direct", edl, "--broll", broll)
        with_broll = json.loads(edl.read_text())
        self.assertTrue(any(c["role"] == "broll" for c in with_broll["clips"]))
        self.assertGreater(len(with_broll["broll_beats"]), 0)
        self.assertTrue(any(s["kind"] == "broll" for s in with_broll["timeline"]))


if __name__ == "__main__":
    unittest.main()
