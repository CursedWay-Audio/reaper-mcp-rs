"""Tests for scripts/reapack-index.py: the ReaPack index of the bridge scripts."""
import importlib.util
import subprocess
import sys
import tempfile
import unittest
import xml.etree.ElementTree as ET
from pathlib import Path

SCRIPT = Path(__file__).parent / "reapack-index.py"
spec = importlib.util.spec_from_file_location("reapack_index", SCRIPT)
reapack = importlib.util.module_from_spec(spec)
spec.loader.exec_module(reapack)

FILES = ["reaper_mcp_bridge.lua", "handlers/items.lua", "reaper_mcp_handlers.lua", "vendor/json.lua"]


def build(**kw):
    args = dict(
        repo="owner/repo",
        version="1.2.3",
        files=FILES,
        time="2026-01-02T03:04:05Z",
        changelog="### Features\n- a <b> & c",
    )
    args.update(kw)
    return ET.fromstring(reapack.build_index(**args))


class BuildIndex(unittest.TestCase):
    def test_index_describes_one_script_package_at_the_version(self):
        root = build()
        self.assertEqual(root.tag, "index")
        self.assertEqual(root.get("version"), "1")
        pack = root.find("./category/reapack")
        self.assertEqual(pack.get("type"), "script")
        version = pack.find("version")
        self.assertEqual(version.get("name"), "1.2.3")
        self.assertEqual(version.get("time"), "2026-01-02T03:04:05Z")

    def test_loader_is_the_main_source_and_every_file_is_pinned_to_the_tag(self):
        sources = build().findall(".//source")
        self.assertEqual(len(sources), len(FILES))
        mains = [s for s in sources if s.get("main")]
        self.assertEqual(len(mains), 1)
        self.assertIn(mains[0].get("file"), (None, "reaper_mcp_bridge.lua"))
        urls = {s.get("file") or "reaper_mcp_bridge.lua": s.text for s in sources}
        self.assertEqual(
            urls["handlers/items.lua"],
            "https://raw.githubusercontent.com/owner/repo/v1.2.3/lua/handlers/items.lua",
        )
        self.assertEqual(sorted(urls), sorted(FILES))

    def test_the_log_window_is_an_action_too(self):
        sources = build(files=FILES + ["reaper_mcp_log_window.lua"]).findall(".//source")
        mains = sorted(s.get("file") for s in sources if s.get("main"))
        self.assertEqual(mains, ["reaper_mcp_bridge.lua", "reaper_mcp_log_window.lua"])

    def test_changelog_is_escaped_and_kept(self):
        self.assertEqual(build().findtext(".//changelog"), "### Features\n- a <b> & c")

    def test_output_does_not_depend_on_file_order(self):
        a = reapack.build_index("o/r", "1.0.0", FILES, "t", "")
        b = reapack.build_index("o/r", "1.0.0", list(reversed(FILES)), "t", "")
        self.assertEqual(a, b)

    def test_missing_loader_is_an_error(self):
        with self.assertRaises(ValueError):
            reapack.build_index("o/r", "1.0.0", ["handlers/items.lua"], "t", "")


class Cli(unittest.TestCase):
    def test_lists_the_lua_directory_and_skips_non_lua_files(self):
        with tempfile.TemporaryDirectory() as tmp:
            lua = Path(tmp) / "lua"
            (lua / "handlers").mkdir(parents=True)
            (lua / "reaper_mcp_bridge.lua").write_text("")
            (lua / "handlers" / "a.lua").write_text("")
            (lua / "AGENTS.md").write_text("")
            out = subprocess.run(
                [sys.executable, str(SCRIPT), "--repo", "o/r", "--version", "0.1.0",
                 "--lua-dir", str(lua), "--time", "2026-01-01T00:00:00Z"],
                capture_output=True, text=True, check=True,
            ).stdout
            files = sorted(s.get("file") or "reaper_mcp_bridge.lua" for s in ET.fromstring(out).iter("source"))
            self.assertEqual(files, ["handlers/a.lua", "reaper_mcp_bridge.lua"])


if __name__ == "__main__":
    unittest.main()
