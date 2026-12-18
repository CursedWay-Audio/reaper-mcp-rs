# AGENTS.md — reaper-mcp-rs

> Canonical instructions for this repository, read by Claude Code, Codex and other
> agents. Keep it short: no file tree and no symbol index, they rot. Use `ls`, `grep`
> and the module docs instead.

reaper-mcp-rs is an MCP server that lets an AI agent work on a real REAPER project. Licence: MIT. This repository is public: nothing private
(credentials, host names, internal paths, other people's licensed material) goes in.

## Layout

- `src/` — the Rust MCP server (`server/` tool surface, `args/` argument types, `bridge.rs` IPC to REAPER, `audio.rs` analysis).
- `lua/` — the ReaScript bridge that runs inside REAPER (`reaper_mcp_bridge.lua` loop, `reaper_mcp_handlers.lua` loader, `handlers/` one file per area).
- `docs/` — the mdBook; the tool reference is generated, see below. `install.sh`, `install.ps1`, `scripts/` — installers and the release script.

## Rules worth knowing

- A new or changed tool needs a test in the matching `tests/bridge_*.rs`; regenerate the reference with `REAPER_MCP_UPDATE_DOCS=1 cargo test`.
- Set `REAPER_MCP_REQUIRE_LUA=1` so the bridge tests fail instead of skipping when Lua is missing.
- Nothing private to a person, studio or plugin collection belongs in the repository.

## Gate

Run this before opening a pull request. CI runs the same checks.

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets   # needs lua5.4
python3 scripts/check-file-size.py
python3 scripts/check-api-coverage.py   # the API coverage tables in docs and README
python3 scripts/check-e2e-coverage.py   # every tool runs in a real-REAPER scenario
```

## Testing

Every feature and fix starts with a failing test: write the test, run it and see it fail, then change the
code until it passes. CI (`scripts/require-tests.py`) fails a pull request that changes production code
without changing a test; for a change that cannot have one (a pure move, a comment), write
`[skip-tests: <reason>]` in the pull request description.

Rust tests live in `tests/`; Lua is tested through the real bridge in `tests/lua/`. Tool changes are not done until REAPER has been tried or the pull request says why not. Add or update tests with every behaviour change; say in the pull request why
something cannot be tested.

## Workflow

- Work in a git worktree on a branch, never on `main`. Fetch and base the branch on the latest `origin/main`.
- `main` is protected: every change is a pull request with green CI. Never push to `main`.
- A large pull request (more than 200 changed lines without lockfiles, or more than 10 files) links an issue:
  `Closes #N`. Open the issue yourself when there is none, and also for a problem you find during other
  work or a request made in chat. CI checks it (`scripts/require-issue.py`); Dependabot is exempt.
- Open the pull request first, without auto-merge: `gh pr create --title "fix: what changed" --body-file body.md`.
  Run `/code-review` on it and fix the confirmed findings and push. Then mark the review done with a
  comment that names the current head:
  `gh pr comment <url> --body "<!-- code-review: done --> head $(git rev-parse HEAD): findings fixed"` (run from the branch's checkout, after the push).
  The required check `code-review` is green only when that marker names the current head. Only then turn
  auto-merge on: `gh pr merge --auto --squash`. If a session ends before that, the scheduled
  `rearm` job (`dependabot-automerge.yml`, from the shared `ansromanov/ci-workflows`) arms a pull request whose owner's marker
  names its current head, or merges it at once when it is already mergeable; a new commit voids the marker.
  To hold a marked pull request, convert it to a draft (turning auto-merge off is not enough). The Kilo review bot may comment but does not gate merging; handle its threads (`gh-pr-threads wait|list|resolve`) and follow
  `gh pr checks --watch`. Never merge by hand or with `--admin`. Small tasks of one subsystem go into one pull
  request (`Closes #A`, `Closes #B`). Dependabot's pull requests get auto-merge from
  `dependabot-automerge.yml`; the same workflow arms a marked pull request as the owner (`RELEASE_TOKEN`).
- The one required check is `CI passed` (job `ok` in `ci.yml`): it fails unless every other job of `ci.yml` succeeded (shared `ansromanov/ci-workflows/check-needs`), including the secret scan; a new job must be added to its `needs`. `audit.yml` (RustSec, scheduled and on `Cargo.lock` changes) is not part of it. `code-review` is also required; Dependabot and release
  pull requests pass it at once.
- Commit messages and pull request titles are [Conventional Commits](https://www.conventionalcommits.org)
  (`feat:`, `fix:`, `docs:`, `refactor:`, `ci:`, `chore:`); the changelog and versions come from them.
- Files stay at or below 800 production lines (`scripts/check-file-size.py`). Split the module; never raise
  the limit or add to `scripts/file-size-baseline.txt` (it can only shrink).
- Update the documentation in the same pull request as the behaviour: `docs/src` (mdBook) and README.md.
- Releases are automatic except the decision to publish: `release-pr.yml` keeps the pull
  request `chore(release): vX.Y.Z` up to date once a day (03:00 UTC) and on demand (`gh workflow run
  release-pr.yml`), never on every merge (the version and the notes come from the Conventional Commits).
  Dispatch it only when a release is due (a security fix, a broken released version, a fix someone is
  waiting for, a deployment that needs the version) and say why in the run's summary or a comment.
  Only the owner merges it to publish. Never bump the version or write release notes by hand.
- Never commit secrets. CI scans for them; a finding is a blocker, not noise.
