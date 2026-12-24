"""Tests for the MCP client of the end-to-end scenarios: a reply that never comes is a failed check
within the limit, never an endless wait."""
import os
import sys
import tempfile
import time
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent / "e2e"))
import mcp_client  # noqa: E402

# Answers the handshake and tools/list, then reads tool calls without ever answering them.
SILENT_SERVER = f"""#!{sys.executable}
import json, sys
for line in sys.stdin:
    message = json.loads(line)
    if message.get("method") in ("initialize", "tools/list"):
        result = {{"serverInfo": "silent", "tools": []}}
        print(json.dumps({{"id": message["id"], "result": result}}), flush=True)
"""


@unittest.skipIf(os.name == "nt", "the fake server is a shebang script")
class SilentServer(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        server = Path(directory.name) / "server.py"
        server.write_text(SILENT_SERVER)
        server.chmod(0o755)
        self.client = mcp_client.Client(str(server), directory.name, quiet=True, reply_timeout=1)
        self.addCleanup(self.client.close)
        self.addCleanup(mcp_client.failures.clear)

    def test_a_call_without_a_reply_fails_within_the_limit(self):
        started = time.monotonic()
        success, text = self.client.call("open_project")
        self.assertFalse(success)
        self.assertIn("no reply", text)
        self.assertLess(time.monotonic() - started, 10)

    def test_ok_records_it_as_a_failed_check(self):
        self.assertIsNone(self.client.ok("health"))
        self.assertEqual(mcp_client.failures, ["health succeeds"])


if __name__ == "__main__":
    unittest.main()
