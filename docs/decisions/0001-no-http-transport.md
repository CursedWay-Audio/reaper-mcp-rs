# 1. No HTTP transport

Date: 2026-12-24. Status: accepted. Issue: [#169](https://github.com/CursedWay-Audio/reaper-mcp-rs/issues/169).

## Question

Should the server also speak streamable HTTP, on loopback only, off by default and with a bearer token, so
that remote clients can use it?

## Decision

No. The server stays stdio only.

## Why

- **It would not serve remote clients.** A loopback address is reachable from the same computer only, and a
  client there can start the server itself. Real remote use needs an open port, TLS and accounts, which is
  far more than a transport.
- **It opens a door that is shut today.** Any web page or program on the computer can send requests to a
  local port. Origin checks and a token must then be right in every release, for a server that can run any
  REAPER action and write files.
- **Several clients already work.** Each client starts its own server process and they take turns on one
  REAPER ([configuration](../src/configuration.md#several-agents-and-several-reaper-instances)).
- **SSH covers the remote case.** A client that starts a command can start `ssh studio-pc reaper-mcp-rs`:
  stdio travels through SSH, which brings encryption and accounts. This was not tried yet, so the user guide
  does not promise it. Expected limits: paths are those of the REAPER computer, and on Windows the tools that
  look at windows or start REAPER may not reach the desktop session.

## When to look again

A client that we use cannot start a local command, and SSH does not solve it. A new decision then starts with
the threat model, not with the transport.
