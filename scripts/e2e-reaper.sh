#!/usr/bin/env bash
# Runs reaper-mcp-rs against a real REAPER on Linux. Builds the server, installs the bridge from
# this checkout into a portable REAPER, starts REAPER with an empty project on its own virtual X
# display, runs scripts/e2e/scenario.py over MCP, and stops REAPER again.
#
#   scripts/e2e-reaper.sh <REAPER directory>
#
# The directory is the one with the `reaper` binary, from the official Linux tarball, and must hold
# a reaper.ini (a portable install), so the run never touches ~/.config/REAPER. Use a copy kept for
# testing: the bridge is installed into it and starts with it. Needs cargo, python3 and Xvnc or Xvfb;
# evaluation mode is enough.
set -euo pipefail

reaper_dir="${1:?usage: scripts/e2e-reaper.sh <REAPER directory>}"
reaper_dir="$(cd "$reaper_dir" && pwd)"
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
[[ -x "$reaper_dir/reaper" ]] || { echo "no reaper binary in $reaper_dir" >&2; exit 1; }
[[ -f "$reaper_dir/reaper.ini" ]] || {
  echo "$reaper_dir has no reaper.ini; create an empty one to make it a portable install" >&2
  exit 1
}

# A fresh portable install first asks whether to scan system plugin paths; empty paths answer it.
if [[ ! -s "$reaper_dir/reaper.ini" ]]; then
  printf '[reaper]\nvstpath=\nclap_path_linux-x86_64=\nlv2path_linux=;\n' >"$reaper_dir/reaper.ini"
fi

cargo build --release --quiet --manifest-path "$repo_root/Cargo.toml"
"$repo_root/scripts/install-bridge.sh" --startup "$reaper_dir" >/dev/null

work="$(mktemp -d)"
x_pid=""
reaper_pid=""
cleanup() {
  if [[ -n "$reaper_pid" ]]; then kill "$reaper_pid" 2>/dev/null || true; fi
  if [[ -n "$x_pid" ]]; then kill "$x_pid" 2>/dev/null || true; fi
  rm -rf "$work"
}
trap cleanup EXIT

display=170
while [[ -e "/tmp/.X11-unix/X$display" ]]; do display=$((display + 1)); done
if command -v Xvnc >/dev/null; then
  Xvnc ":$display" -geometry 1600x900 -depth 24 -SecurityTypes None -localhost >"$work/x.log" 2>&1 &
elif command -v Xvfb >/dev/null; then
  Xvfb ":$display" -screen 0 1600x900x24 >"$work/x.log" 2>&1 &
else
  echo "Xvnc or Xvfb is required" >&2
  exit 1
fi
x_pid=$!
sleep 2

mkdir -p "$work/ipc" "$work/out"
(cd "$reaper_dir" && exec env -u WAYLAND_DISPLAY DISPLAY=":$display" REAPER_MCP_DIR="$work/ipc" \
  ./reaper -nosplash -new >"$work/reaper.log" 2>&1) &
reaper_pid=$!

for _ in $(seq 60); do
  [[ -f "$work/ipc/heartbeat" ]] && break
  sleep 1
done
[[ -f "$work/ipc/heartbeat" ]] || { echo "the bridge did not start in REAPER" >&2; exit 1; }

python3 -I "$repo_root/scripts/e2e/scenario.py" \
  "$repo_root/target/release/reaper-mcp-rs" "$work/ipc" "$work/out"
