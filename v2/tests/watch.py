"""Synthetic integration check for the opt-in recording watcher."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time
import unittest

WATCH = Path(__file__).resolve().parents[1] / "bin/watch-recordings"


class WatchTest(unittest.TestCase):
    def test_only_new_complete_recording(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            work = root / "drafts"
            source = root / "gigastreamer_1.mp4"
            subprocess.run(["ffmpeg", "-v", "error", "-f", "lavfi", "-i",
                            "color=red:s=640x360:d=3", "-c:v", "libx264", source], check=True)
            (root / "notify-send").symlink_to(shutil.which("true"))
            env = {**os.environ, "PATH": tmp + ":" + os.environ["PATH"]}
            args = [WATCH, "--folder", tmp, "--drafts", work]
            self.assertNotEqual(subprocess.run(args + ["--worker", "huey"], env=env).returncode, 0)
            with subprocess.Popen(args, env=env, stdout=subprocess.PIPE, text=True) as proc:
                try:
                    self.assertIn("Watching", proc.stdout.readline())
                    time.sleep(1)
                    self.assertFalse(list(work.glob("*.state")))
                    for name in ("gigastreamer_2.mp4", "gigastreamer_3.mp4", "gigastreamer_4-V2.mp4"):
                        shutil.copy(source, root / name)
                    (root / "gigastreamer_5.mp4").write_bytes(b"broken")
                    for _ in range(65):
                        states = sorted(f.read_text().strip() for f in work.glob("*.state"))
                        if states == ["failed", "ready"]:
                            break
                        time.sleep(1)
                    self.assertEqual(states, ["failed", "ready"])
                    self.assertEqual(len(list(work.glob("*.edl.json"))), 1)
                finally:
                    proc.terminate()
                    proc.wait(timeout=5)


if __name__ == "__main__":
    unittest.main()
