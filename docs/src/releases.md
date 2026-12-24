# Releases

Versions follow [SemVer](https://semver.org). While the version is 0.x, a minor version can change
tool arguments.

## How a release is made

`main` is protected, so a release goes through a pull request like any other change:

1. Once a day (03:00 UTC) and on demand (`gh workflow run release-pr.yml`), never on every merge,
   `.github/workflows/release-pr.yml` runs `scripts/release-pr.sh`. It
   picks the next version from the commits since the last tag (one per squash-merged pull request,
   titled as a Conventional Commit: `feat:` bumps the minor version, `fix:` and `perf:` the patch
   version, `!` or `BREAKING CHANGE` the major version), sets it in `Cargo.toml` and `Cargo.lock`,
   adds the new section to `CHANGELOG.md` with [git-cliff](https://git-cliff.org), and keeps the
   pull request `chore(release): vX.Y.Z` open with the release notes. Nothing is written by hand;
   the decision to publish is merging that pull request.

   Before the release pull request goes to the owner, all scenarios of `scripts/e2e-reaper.sh` must be
   green in a real REAPER on the exact release commit.

2. When the pull request is merged, `.github/workflows/release.yml` builds the archives for
   Linux (x86_64, aarch64), macOS (Apple silicon, Intel) and Windows (x86_64), writes
   `SHA256SUMS` and the ReaPack index `index.xml` (`scripts/reapack-index.py`), one `.mcpb` bundle per platform and the MCP registry entry `server.json` (`scripts/mcp-registry.py`), and publishes the GitHub release `vX.Y.Z` with the notes from the changelog.

A failed release can be retried with **Actions > Release > Run workflow**: it releases the version
in `Cargo.toml` if that tag does not exist yet.

## What a release contains

Each archive holds the server binary, the Lua bridge (`lua/`), the install scripts (`scripts/`),
`README.md`, `CHANGELOG.md` and `LICENSE`. The [one-line installers](installation.md) download
the archive for the platform and check it against `SHA256SUMS`.

## MCP registry and `.mcpb` bundles

The official MCP registry takes a prebuilt binary only as an [MCPB](https://github.com/anthropics/mcpb)
package, so each release also has `reaper-mcp-rs-<target>.mcpb` (the manifest and the binary) and a
`server.json` that lists them with their SHA-256. A client that supports MCPB can install a bundle by
opening it. A manifest can name the operating system but not the CPU, so there is one bundle per target
and `server.json` lists all of them; a client has to pick the one for its CPU.

Publishing the entry is not automated: the owner runs `mcp-publisher login github` and
`mcp-publisher publish` with the `server.json` of the release (the registry name is
`io.github.<owner>/reaper-mcp-rs`). Not yet tried against the live registry or a client.
