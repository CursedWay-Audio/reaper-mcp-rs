"""Tests for scripts/mcp-registry.py: the .mcpb bundle and the MCP registry server.json."""
import hashlib
import importlib.util
import json
import subprocess
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path

SCRIPT = Path(__file__).parent / "mcp-registry.py"
spec = importlib.util.spec_from_file_location("mcp_registry", SCRIPT)
reg = importlib.util.module_from_spec(spec)
spec.loader.exec_module(reg)

LINUX = "x86_64-unknown-linux-gnu"
WINDOWS = "x86_64-pc-windows-msvc"


class Manifest(unittest.TestCase):
    def test_binary_server_runs_the_bundled_executable(self):
        m = reg.build_manifest("1.2.3", LINUX)
        self.assertEqual(m["manifest_version"], "0.3")
        self.assertEqual(m["version"], "1.2.3")
        self.assertEqual(m["server"]["type"], "binary")
        self.assertEqual(m["server"]["entry_point"], "server/reaper-mcp-rs")
        self.assertEqual(m["server"]["mcp_config"]["command"], "${__dirname}/server/reaper-mcp-rs")
        self.assertEqual(m["compatibility"]["platforms"], ["linux"])

    def test_windows_executable_has_an_exe_suffix(self):
        m = reg.build_manifest("1.2.3", WINDOWS)
        self.assertEqual(m["server"]["entry_point"], "server/reaper-mcp-rs.exe")
        self.assertEqual(m["compatibility"]["platforms"], ["win32"])

    def test_macos_targets_map_to_darwin(self):
        self.assertEqual(reg.build_manifest("1.0.0", "aarch64-apple-darwin")["compatibility"]["platforms"], ["darwin"])

    def test_unknown_target_is_an_error(self):
        with self.assertRaises(ValueError):
            reg.build_manifest("1.0.0", "riscv64-unknown-plan9")


class ServerJson(unittest.TestCase):
    BUNDLES = [("reaper-mcp-rs-b.mcpb", "bb"), ("reaper-mcp-rs-a.mcpb", "aa")]

    def test_registry_entry_names_the_owner_and_version(self):
        s = reg.build_server_json("CursedWay-Audio/reaper-mcp-rs", "1.2.3", "d", self.BUNDLES)
        self.assertEqual(s["name"], "io.github.cursedway-audio/reaper-mcp-rs")
        self.assertEqual(s["version"], "1.2.3")
        self.assertEqual(s["repository"], {"url": "https://github.com/CursedWay-Audio/reaper-mcp-rs", "source": "github"})

    def test_every_bundle_is_a_pinned_mcpb_package_in_stable_order(self):
        s = reg.build_server_json("o/r", "1.2.3", "d", self.BUNDLES)
        self.assertEqual([p["fileSha256"] for p in s["packages"]], ["aa", "bb"])
        p = s["packages"][0]
        self.assertEqual(p["registryType"], "mcpb")
        self.assertEqual(p["identifier"], "https://github.com/o/r/releases/download/v1.2.3/reaper-mcp-rs-a.mcpb")
        self.assertEqual(p["transport"], {"type": "stdio"})

    def test_no_bundles_is_an_error(self):
        with self.assertRaises(ValueError):
            reg.build_server_json("o/r", "1.0.0", "d", [])


class Cli(unittest.TestCase):
    def run_cli(self, *args):
        return subprocess.run([sys.executable, str(SCRIPT), *args], capture_output=True, text=True, check=True).stdout

    def test_bundle_holds_manifest_and_executable_with_the_exec_bit(self):
        with tempfile.TemporaryDirectory() as tmp:
            binary = Path(tmp) / "bin"
            binary.write_bytes(b"ELF")
            out = Path(tmp) / "x.mcpb"
            self.run_cli("bundle", "--version", "0.1.0", "--target", LINUX, "--binary", str(binary), "--out", str(out))
            with zipfile.ZipFile(out) as z:
                self.assertEqual(sorted(z.namelist()), ["manifest.json", "server/reaper-mcp-rs"])
                self.assertEqual(json.loads(z.read("manifest.json"))["version"], "0.1.0")
                self.assertEqual(z.read("server/reaper-mcp-rs"), b"ELF")
                self.assertEqual(z.getinfo("server/reaper-mcp-rs").external_attr >> 16 & 0o777, 0o755)

    def test_server_json_hashes_the_bundles_found_in_the_directory(self):
        with tempfile.TemporaryDirectory() as tmp:
            (Path(tmp) / "reaper-mcp-rs-t.mcpb").write_bytes(b"data")
            (Path(tmp) / "SHA256SUMS").write_text("")
            out = self.run_cli("server-json", "--repo", "o/r", "--version", "0.1.0", "--dir", tmp)
            packages = json.loads(out)["packages"]
            self.assertEqual(len(packages), 1)
            self.assertEqual(packages[0]["fileSha256"], hashlib.sha256(b"data").hexdigest())


if __name__ == "__main__":
    unittest.main()
