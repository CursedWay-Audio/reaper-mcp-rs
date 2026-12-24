"""A minimal stdio MCP client for the end-to-end scenarios: starts reaper-mcp-rs, calls tools and
collects PASS/FAIL checks. `Client` is one server process; the module-level functions use a default
one, for scenarios that need only a single client."""
import json
import os
import queue
import subprocess
import sys
import threading
import time

failures = []
_print_lock = threading.Lock()

# The server itself gives up after 300 s (an hour for a render); a reply later than this never comes.
REPLY_TIMEOUT = float(os.environ.get("REAPER_MCP_E2E_REPLY_TIMEOUT", "400"))


class Client:
    """One reaper-mcp-rs process, talking to the bridge behind one IPC directory."""

    def __init__(self, server, ipc, quiet=False, reply_timeout=REPLY_TIMEOUT):
        self._reply_timeout = reply_timeout
        self._proc = subprocess.Popen(
            [server], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True,
            encoding="utf-8",  # the server speaks UTF-8; the default is the ANSI code page on Windows
            env={**os.environ, "REAPER_MCP_DIR": ipc},
        )
        # A thread reads the replies, so waiting for one can have a time limit (pipes have none).
        self._lines = queue.Queue()
        threading.Thread(target=self._read, daemon=True).start()
        self._request_id = 0
        init = self.rpc("initialize", {
            "protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": {"name": "reaper-mcp-e2e", "version": "1"},
        })
        if not quiet:
            print("server:", init["result"]["serverInfo"])
        self.rpc("notifications/initialized")
        self.tools = self.rpc("tools/list")["result"]["tools"]

    def _read(self):
        for line in self._proc.stdout:
            self._lines.put(line)
        self._lines.put("")

    def rpc(self, method, params=None):
        message = {"jsonrpc": "2.0", "method": method, "params": params or {}}
        if not method.startswith("notifications/"):
            self._request_id += 1
            message["id"] = self._request_id
        self._proc.stdin.write(json.dumps(message) + "\n")
        self._proc.stdin.flush()
        if "id" not in message:
            return None
        deadline = time.monotonic() + self._reply_timeout
        while True:
            try:
                line = self._lines.get(timeout=max(0, deadline - time.monotonic()))
            except queue.Empty:
                return {"error": {"message": f"no reply to {method} in {self._reply_timeout:g} s"}}
            reply = json.loads(line)
            if reply.get("id") == self._request_id:
                return reply

    def call(self, name, args=None):
        """Calls a tool; returns (ok, parsed result or error text)."""
        reply = self.rpc("tools/call", {"name": name, "arguments": args or {}})
        result = reply.get("result", {})
        text = result.get("content", [{}])[0].get("text", "")
        if result.get("isError") or "error" in reply:
            return False, text or json.dumps(reply.get("error"))
        try:
            return True, json.loads(text)
        except ValueError:
            return True, text

    def ok(self, name, args=None):
        success, value = self.call(name, args)
        check(f"{name} succeeds", success, str(value)[:300])
        return value if success else None

    def tracks(self):
        """Every track of the project, read page by page."""
        tracks, offset = [], 0
        while offset is not None:
            page = self.ok("list_tracks", {"offset": offset}) or {}
            tracks += page.get("tracks", [])
            offset = page.get("next_offset")
        return tracks

    def close(self):
        self._proc.stdin.close()
        try:
            self._proc.wait(timeout=10)
        except subprocess.TimeoutExpired:  # still busy with a call nobody waits for
            self._proc.kill()
            self._proc.wait()
        self._proc.stdout.close()


def check(label, condition, detail=""):
    with _print_lock:
        print(f"{'PASS' if condition else 'FAIL'} {label}" + (f"  ({detail})" if detail and not condition else ""))
        if not condition:
            failures.append(label)


_default = None


def start(server, ipc):
    """Starts the default client and returns its tool list."""
    global _default
    _default = Client(server, ipc)
    return _default.tools


def rpc(method, params=None):
    return _default.rpc(method, params)


def call(name, args=None):
    return _default.call(name, args)


def ok(name, args=None):
    return _default.ok(name, args)


def tracks():
    return _default.tracks()


def item_list(args):
    """The items of one `list_items` call (a track here has fewer than a page of them)."""
    return (ok("list_items", args) or {}).get("items")


def finish():
    """Stops the default client, prints the summary and exits non-zero when a check failed."""
    if _default:
        _default.close()
    print(f"\n{'all checks passed' if not failures else f'{len(failures)} failed: ' + ', '.join(failures)}")
    sys.exit(1 if failures else 0)
