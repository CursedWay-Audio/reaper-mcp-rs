"""Checks that every tool runs against a real REAPER in the end-to-end scenarios.

Lists the tools of docs/src/reference.md that no scenario in scripts/e2e/ calls. A tool may stay
out only when it is listed below with the reason. Exits 1 when a tool is neither called nor listed,
or when a listed tool is called after all (then remove it from the list).

    python3 scripts/check-e2e-coverage.py
"""
import glob
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

# Tools that cannot run in the Linux end-to-end run yet, with the reason.
NOT_COVERED = {
    "inspect_reaper_windows": "Windows only; the Windows end-to-end run is #48",
    "close_reaper_fx_windows": "Windows only; the Windows end-to-end run is #48",
    "restart_bridge": "Windows only; the Windows end-to-end run is #48",
}


def main():
    with open(os.path.join(ROOT, "docs", "src", "reference.md")) as f:
        tools = re.findall(r"^## `([a-z_]+)`", f.read(), re.M)
    scenarios = ""
    for path in sorted(glob.glob(os.path.join(ROOT, "scripts", "e2e", "*.py"))):
        with open(path) as f:
            scenarios += f.read()
    called = {tool for tool in tools if re.search(r"[\"']" + tool + r"[\"']", scenarios)}
    missing = [tool for tool in tools if tool not in called and tool not in NOT_COVERED]
    stale = [tool for tool in NOT_COVERED if tool in called or tool not in tools]
    print(f"{len(called)} of {len(tools)} tools run against a real REAPER; "
          f"{len(NOT_COVERED)} listed as not covered yet")
    for tool, reason in NOT_COVERED.items():
        print(f"  not covered: {tool} ({reason})")
    for tool in missing:
        print(f"missing: {tool} is not called by any scenario in scripts/e2e/ and not listed")
    for tool in stale:
        print(f"stale: {tool} is listed as not covered but is called (or no longer exists); remove it")
    return 1 if missing or stale else 0


if __name__ == "__main__":
    sys.exit(main())
