"""scripts/e2e-reaper.sh takes the next display when another run got the one it picked (#255). cargo,
Xvnc and REAPER are stubs; the run stops where REAPER would have started the bridge."""
import os
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).parent / "e2e-reaper.sh"


def stub(path, body):
    path.write_text("#!/usr/bin/env bash\n" + body)
    path.chmod(0o755)


@unittest.skipIf(os.name == "nt", "the Linux runner")
class DisplayTaken(unittest.TestCase):
    def test_a_display_taken_by_another_run_is_skipped(self):
        with tempfile.TemporaryDirectory() as tmp:
            tools, reaper = Path(tmp) / "bin", Path(tmp) / "reaper"
            tools.mkdir()
            reaper.mkdir()
            displays = Path(tmp) / "displays"
            stub(tools / "cargo", "exit 0\n")
            stub(tools / "sleep", "exec /bin/sleep 0.05\n")
            # The first display is refused, as when another run started its server a moment earlier.
            stub(tools / "Xvnc", f'echo "$1" >>"{displays}"\n'
                 f'[[ $(wc -l <"{displays}") -gt 1 ]] || exit 1\nexec /bin/sleep 5\n')
            stub(reaper / "reaper", "exit 0\n")
            (reaper / "reaper.ini").write_text("")
            run = subprocess.run(
                ["bash", str(SCRIPT), str(reaper)], capture_output=True, text=True, timeout=60,
                env={**os.environ, "PATH": f"{tools}{os.pathsep}{os.environ['PATH']}"},
            )
            used = displays.read_text().split()
            self.assertIn("the bridge did not start", run.stderr)
            self.assertEqual(len(used), 2, run.stderr)
            self.assertNotEqual(used[0], used[1])


if __name__ == "__main__":
    unittest.main()
