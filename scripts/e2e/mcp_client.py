"""A minimal stdio MCP client for the end-to-end scenarios: starts reaper-mcp-rs, calls tools and
collects PASS/FAIL checks."""
import json
import os
import subprocess
import sys

_proc = None
_request_id = 0
failures = []


def start(server, ipc):
    """Starts the server against the bridge's IPC directory and returns its tool list."""
    global _proc
    _proc = subprocess.Popen(
        [server], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True,
        env={**os.environ, "REAPER_MCP_DIR": ipc},
    )
    init = rpc("initialize", {
        "protocolVersion": "2025-06-18", "capabilities": {},
        "clientInfo": {"name": "reaper-mcp-e2e", "version": "1"},
    })
    print("server:", init["result"]["serverInfo"])
    rpc("notifications/initialized")
    return rpc("tools/list")["result"]["tools"]


def rpc(method, params=None):
    global _request_id
    message = {"jsonrpc": "2.0", "method": method, "params": params or {}}
    if not method.startswith("notifications/"):
        _request_id += 1
        message["id"] = _request_id
    _proc.stdin.write(json.dumps(message) + "\n")
    _proc.stdin.flush()
    if "id" not in message:
        return None
    while True:
        reply = json.loads(_proc.stdout.readline())
        if reply.get("id") == _request_id:
            return reply


def call(name, args=None):
    """Calls a tool; returns (ok, parsed result or error text)."""
    reply = rpc("tools/call", {"name": name, "arguments": args or {}})
    result = reply.get("result", {})
    text = result.get("content", [{}])[0].get("text", "")
    if result.get("isError") or "error" in reply:
        return False, text or json.dumps(reply.get("error"))
    try:
        return True, json.loads(text)
    except ValueError:
        return True, text


def check(label, condition, detail=""):
    print(f"{'PASS' if condition else 'FAIL'} {label}" + (f"  ({detail})" if detail and not condition else ""))
    if not condition:
        failures.append(label)


def ok(name, args=None):
    success, value = call(name, args)
    check(f"{name} succeeds", success, str(value)[:300])
    return value if success else None


def finish():
    """Stops the server, prints the summary and exits non-zero when a check failed."""
    _proc.stdin.close()
    _proc.wait(timeout=10)
    print(f"\n{'all checks passed' if not failures else f'{len(failures)} failed: ' + ', '.join(failures)}")
    sys.exit(1 if failures else 0)
