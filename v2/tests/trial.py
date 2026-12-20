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


def trial(source, folder, target, render, baseline=None):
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

    def timed(*command, engine=ENGINE):
        env = {**os.environ, "BOTCUT_LOCAL_MODEL": "", "XAI_API_KEY": ""}
        env.pop("BOTCUT_JOB", None)
        start = time.monotonic()
        subprocess.run([engine, *command], env=env, cwd=folder, capture_output=True, check=True)
        return round(time.monotonic() - start, 2)

    initial = timed(*args, engine=baseline or ENGINE)
    comparison = {}
    if baseline:
        prior = json.loads(edit.read_text())
        elapsed = timed("direct", edit, "--new-cut", "--mode", "demo", "--seconds", str(target))
        current = json.loads(edit.read_text())
        if current["saved_cuts"][0]["timeline"] != prior["timeline"]:
            raise ValueError("Baseline timeline changed")
        if [l["text"] for l in current["lines"]] != [l["text"] for l in prior["lines"]]:
            raise ValueError("Transcript changed")
        comparison = dict(baseline_duration=prior["timeline"][-1]["timeline_end"],
                          recut_seconds=elapsed, recut_duration=current["timeline"][-1]["timeline_end"])
    screen = timed("direct", edit, "--picture-only", "--screen", "frame")
    cut = json.loads(edit.read_text())
    shots = cut["timeline"]
    if cut["cut_id"] != (3 if baseline else 2) or not shots or not Path(cut["preview_audio"]).is_file():
        raise ValueError("Incomplete cut")
    stats = dict(segments=len(lines), first_seconds=initial, screen_seconds=screen,
                 duration=shots[-1]["timeline_end"], shots=len(shots),
                 zoomed=sum(s["zoom"] > 1 for s in shots),
                 warnings=len(cut["story"]["warnings"]))
    stats.update(comparison)
    if render:
        stats["export_seconds"] = timed("export", edit, "--out", folder / "demo.mp4")
    return stats


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("sources", type=Path, nargs="+")
    parser.add_argument("--seconds", type=int, default=45)
    parser.add_argument("--render", action="store_true")
    parser.add_argument("--baseline-engine", type=Path,
                        help="Ingest with this executable, then recut using the current build")
    options = parser.parse_args()
    baseline = options.baseline_engine.resolve() if options.baseline_engine else None
    failed = False
    for number, path in enumerate(options.sources, start=1):
        try:
            with tempfile.TemporaryDirectory() as tmp:
                result = trial(path, Path(tmp), options.seconds, options.render, baseline)
        except (OSError, ValueError, KeyError, IndexError, subprocess.CalledProcessError) as error:
            failed = True
            result = {"error": type(error).__name__}
        print(json.dumps(dict(recording=number, **result)), flush=True)
    raise SystemExit(int(failed))
