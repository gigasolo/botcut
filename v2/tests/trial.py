"""Run the local demo workflow without changing recordings or existing projects.

Pass a list of recordings or saved BotCut projects. For a project, reimport
the first recording with its existing segment text and times. No cloud calls.
Only ordinal, counts, durations and timings go to the results stream.
"""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time

ENGINE = Path(__file__).resolve().parents[1] / "engine/target/release/botcut-engine"


def trial(source, folder, target, render):
    lines = []
    if source.suffix.lower() == ".json":
        data = json.loads(source.read_text())
        clip = data["clips"][0]
        lines = [dict(start=l["start"], end=l["end"], text=l["text"])
                 for l in data["lines"] if l["clip_id"] == clip["id"] and l["text"].strip()]
        source = Path(clip["path"])
    edit = folder / "trial.edl.json"
    args = ["ingest", source.resolve(), "--mode", "demo", "--seconds", str(target),
            "--stt", "vad", "--out", edit]
    if len(lines) > 1:
        words = folder / "words.json"
        words.write_text(json.dumps({"segments": lines}))
        args.extend(["--transcript", words])

    def timed(*command):
        env = {**os.environ, "BOTCUT_LOCAL_MODEL": "", "XAI_API_KEY": ""}
        env.pop("BOTCUT_JOB", None)
        start = time.monotonic()
        subprocess.run([ENGINE, *command], env=env, cwd=folder, capture_output=True, check=True)
        return round(time.monotonic() - start, 2)

    initial = timed(*args)
    screen = timed("direct", edit, "--picture-only", "--screen", "frame,fade")
    cut = json.loads(edit.read_text())
    shots = cut["timeline"]
    if cut["cut_id"] != 2 or not shots or not Path(cut["preview_audio"]).is_file():
        raise ValueError("Incomplete cut")
    stats = dict(segments=len(lines), first_seconds=initial, screen_seconds=screen,
                 duration=shots[-1]["timeline_end"], shots=len(shots),
                 zoomed=sum(s["zoom"] > 1 for s in shots),
                 warnings=len(cut["story"]["warnings"]))
    if render:
        stats["export_seconds"] = timed("export", edit, "--out", folder / "demo.mp4")
    return stats


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("sources", type=Path, nargs="+")
    parser.add_argument("--seconds", type=int, default=45)
    parser.add_argument("--render", action="store_true")
    options = parser.parse_args()
    failed = False
    for number, path in enumerate(options.sources, start=1):
        try:
            with tempfile.TemporaryDirectory() as tmp:
                result = trial(path, Path(tmp), options.seconds, options.render)
        except (OSError, ValueError, KeyError, IndexError, subprocess.CalledProcessError) as error:
            failed = True
            result = {"error": type(error).__name__}
        print(json.dumps(dict(recording=number, **result)), flush=True)
    raise SystemExit(int(failed))
