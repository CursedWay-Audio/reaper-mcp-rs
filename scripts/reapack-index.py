#!/usr/bin/env python3
"""Print the ReaPack index (index.xml) of the bridge scripts for one release.

The release workflow attaches it to the GitHub release, so ReaPack imports
https://github.com/<owner>/<repo>/releases/latest/download/index.xml. Every file is
pinned to the release tag.

Usage: reapack-index.py --repo OWNER/REPO --version X.Y.Z [--lua-dir lua]
                        [--changelog FILE] [--time UTC_TIMESTAMP]
"""

from __future__ import annotations

import argparse
import datetime
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

LOADER = "reaper_mcp_bridge.lua"
ACTIONS = (LOADER, "reaper_mcp_log_window.lua")  # listed in REAPER's action list
DESCRIPTION = "Bridge between REAPER and the reaper-mcp-rs MCP server"


def build_index(repo: str, version: str, files: list[str], time: str, changelog: str) -> str:
    if LOADER not in files:
        raise ValueError(f"{LOADER} is missing from the files")
    index = ET.Element("index", version="1", name="reaper-mcp-rs")
    category = ET.SubElement(index, "category", name="Bridge")
    pack = ET.SubElement(category, "reapack", name=LOADER, type="script", desc=DESCRIPTION)
    entry = ET.SubElement(pack, "version", name=version, time=time)
    ET.SubElement(entry, "changelog").text = changelog
    for path in sorted(files):
        url = f"https://raw.githubusercontent.com/{repo}/v{version}/lua/{path}"
        attrs = {"main": "main"} if path in ACTIONS else {}
        source = ET.SubElement(entry, "source", file=path, **attrs)
        source.text = url
    ET.indent(index)
    return ET.tostring(index, encoding="unicode", xml_declaration=True) + "\n"


def lua_files(lua_dir: Path) -> list[str]:
    return [p.relative_to(lua_dir).as_posix() for p in lua_dir.rglob("*.lua")]


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", required=True)
    parser.add_argument("--version", required=True)
    parser.add_argument("--lua-dir", type=Path, default=Path("lua"))
    parser.add_argument("--changelog", type=Path)
    parser.add_argument("--time", default=datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"))
    args = parser.parse_args()
    changelog = args.changelog.read_text() if args.changelog else ""
    sys.stdout.write(build_index(args.repo, args.version, lua_files(args.lua_dir), args.time, changelog))
    return 0


if __name__ == "__main__":
    sys.exit(main())
