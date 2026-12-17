# docs

Общие правила и команды находятся в [руководстве](../.agents/guide.md).

- `docs/` — the mdBook; the tool reference is generated, see below. `install.sh`, `install.ps1`, `scripts/` — installers and the release script.

- A new or changed tool needs a test in the matching `tests/bridge_*.rs`; regenerate the reference with `REAPER_MCP_UPDATE_DOCS=1 cargo test`.

Для проверки используй команды из разделов Gate и Testing руководства.
