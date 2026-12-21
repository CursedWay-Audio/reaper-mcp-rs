#!/usr/bin/env python3
"""Build the .mcpb bundles and the MCP registry entry (server.json) of one release.

The release workflow packs the server binary of every target into a .mcpb bundle and
attaches them with server.json to the GitHub release. The official MCP registry takes a
prebuilt binary only as an mcpb package, so server.json lists one package per bundle.

Usage: mcp-registry.py bundle --version X.Y.Z --target TRIPLE --binary FILE --out FILE.mcpb
       mcp-registry.py server-json --repo OWNER/REPO --version X.Y.Z --dir DIR
"""

from __future__ import annotations

import argparse
import hashlib
import json
import sys
import zipfile
from pathlib import Path

EXE = "reaper-mcp-rs"
DESCRIPTION = "Control a real REAPER project from an AI agent through a local Lua bridge"
SCHEMA = "https://static.modelcontextprotocol.io/schemas/2025-12-11/server.schema.json"
PLATFORMS = {"linux": "linux", "apple-darwin": "darwin", "windows": "win32"}


def platform_of(target: str) -> str:
    for marker, platform in PLATFORMS.items():
        if marker in target:
            return platform
    raise ValueError(f"unknown target {target}")


def build_manifest(version: str, target: str) -> dict:
    platform = platform_of(target)
    entry = f"server/{EXE}.exe" if platform == "win32" else f"server/{EXE}"
    return {
        "manifest_version": "0.3",
        "name": EXE,
        "version": version,
        "description": DESCRIPTION,
        "author": {"name": "CursedWay-Audio"},
        "license": "MIT",
        "server": {
            "type": "binary",
            "entry_point": entry,
            "mcp_config": {"command": "${__dirname}/" + entry, "args": []},
        },
        "compatibility": {"platforms": [platform]},
    }


def build_server_json(repo: str, version: str, description: str, bundles: list[tuple[str, str]]) -> dict:
    if not bundles:
        raise ValueError("no .mcpb bundles")
    owner, name = repo.split("/")
    base = f"https://github.com/{repo}/releases/download/v{version}"
    return {
        "$schema": SCHEMA,
        "name": f"io.github.{owner.lower()}/{name}",
        "description": description,
        "repository": {"url": f"https://github.com/{repo}", "source": "github"},
        "version": version,
        "packages": [
            {
                "registryType": "mcpb",
                "identifier": f"{base}/{file}",
                "fileSha256": sha256,
                "transport": {"type": "stdio"},
            }
            for file, sha256 in sorted(bundles)
        ],
    }


def write_bundle(version: str, target: str, binary: Path, out: Path) -> None:
    manifest = build_manifest(version, target)
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("manifest.json", json.dumps(manifest, indent=2) + "\n")
        info = zipfile.ZipInfo(manifest["server"]["entry_point"], date_time=(1980, 1, 1, 0, 0, 0))
        info.external_attr = 0o755 << 16
        info.compress_type = zipfile.ZIP_DEFLATED
        z.writestr(info, binary.read_bytes())


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)
    bundle = sub.add_parser("bundle")
    bundle.add_argument("--version", required=True)
    bundle.add_argument("--target", required=True)
    bundle.add_argument("--binary", type=Path, required=True)
    bundle.add_argument("--out", type=Path, required=True)
    server = sub.add_parser("server-json")
    server.add_argument("--repo", required=True)
    server.add_argument("--version", required=True)
    server.add_argument("--dir", type=Path, required=True)
    args = parser.parse_args()
    if args.command == "bundle":
        write_bundle(args.version, args.target, args.binary, args.out)
    else:
        bundles = [(p.name, hashlib.sha256(p.read_bytes()).hexdigest()) for p in args.dir.glob("*.mcpb")]
        entry = build_server_json(args.repo, args.version, DESCRIPTION, bundles)
        sys.stdout.write(json.dumps(entry, indent=2) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
