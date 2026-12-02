#!/usr/bin/env bash
# Runs reaper-mcp-rs against a real REAPER on Linux. Builds the server, installs the bridge from
# this checkout into a portable REAPER, starts REAPER with an empty project on its own virtual X
# display, runs scripts/e2e/scenario.py over MCP, and stops REAPER again.
#
#   scripts/e2e-reaper.sh [--samples] <REAPER directory>
#
# --samples also runs the old sample projects Cockos publishes (downloaded once into
# ${XDG_CACHE_HOME:-~/.cache}/reaper-mcp-e2e/samples; they are not part of this repository).
#
# The directory is the one with the `reaper` binary, from the official Linux tarball, and must hold
# a reaper.ini (a portable install), so the run never touches ~/.config/REAPER. Use a copy kept for
# testing: the bridge is installed into it and starts with it. Needs cargo, python3 and Xvnc or Xvfb;
# evaluation mode is enough.
set -euo pipefail

samples=false
if [[ "${1:-}" == "--samples" ]]; then
  samples=true
  shift
fi
reaper_dir="${1:?usage: scripts/e2e-reaper.sh [--samples] <REAPER directory>}"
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
second_pid=""
# shellcheck disable=SC2329 # called by the EXIT trap below
cleanup() {
  if [[ -n "$second_pid" ]]; then kill "$second_pid" 2>/dev/null || true; fi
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

# Some projects make REAPER open a modal window on load that blocks it (the server then reports a
# stopped heartbeat): "Project Load Warning" for unknown project tokens, and "Project Settings"
# when a project shows its notes on load. Click OK or Cancel so the scenarios can go on.
close_dialog() {
  local title="$1" dx="$2" dy="$3" window WIDTH HEIGHT
  for window in $(DISPLAY=":$display" xdotool search --name "^$title\$" 2>/dev/null); do
    eval "$(DISPLAY=":$display" xdotool getwindowgeometry --shell "$window")"
    DISPLAY=":$display" xdotool mousemove --window "$window" $((WIDTH - dx)) $((HEIGHT - dy)) click 1
    echo "closed a $title window" >&2
  done
}
if command -v xdotool >/dev/null; then
  (
    while kill -0 "$reaper_pid" 2>/dev/null; do
      close_dialog "Project Load Warning" 52 23
      close_dialog "Project Settings" 292 20
      sleep 2
    done
  ) &
fi

for _ in $(seq 60); do
  [[ -f "$work/ipc/heartbeat" ]] && break
  sleep 1
done
[[ -f "$work/ipc/heartbeat" ]] || { echo "the bridge did not start in REAPER" >&2; exit 1; }

server="$repo_root/target/release/reaper-mcp-rs"
status=0
echo "== basic scenario"
python3 -I "$repo_root/scripts/e2e/scenario.py" "$server" "$work/ipc" "$work/out" || status=1
echo "== realistic project scenario"
mkdir -p "$work/project"
python3 -I "$repo_root/scripts/e2e/project_scenario.py" "$server" "$work/ipc" "$work/project" || status=1
echo "== remaining tools scenario"
mkdir -p "$work/tools"
python3 -I "$repo_root/scripts/e2e/tools_scenario.py" "$server" "$work/ipc" "$work/tools" || status=1
echo "== several instances and clients scenario"
mkdir -p "$work/ipc-b"
(cd "$reaper_dir" && exec env -u WAYLAND_DISPLAY DISPLAY=":$display" REAPER_MCP_DIR="$work/ipc-b" \
  ./reaper -newinst -nosplash -new >"$work/reaper-b.log" 2>&1) &
second_pid=$!
for _ in $(seq 60); do
  [[ -f "$work/ipc-b/heartbeat" ]] && break
  sleep 1
done
if [[ -f "$work/ipc-b/heartbeat" ]]; then
  python3 -I "$repo_root/scripts/e2e/multi_scenario.py" "$server" "$work/ipc" "$work/ipc-b" || status=1
else
  echo "FAIL the second REAPER instance did not start its bridge"
  status=1
fi
kill "$second_pid" 2>/dev/null || true
second_pid=""
if [[ "$samples" == true ]]; then
  echo "== Cockos sample projects"
  mkdir -p "$work/samples"
  python3 -I "$repo_root/scripts/e2e/samples_scenario.py" "$server" "$work/ipc" "$work/samples" \
    "${XDG_CACHE_HOME:-$HOME/.cache}/reaper-mcp-e2e/samples" || status=1
fi
exit "$status"
