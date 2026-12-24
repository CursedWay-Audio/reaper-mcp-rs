#!/usr/bin/env bash
# Runs reaper-mcp-rs against a real REAPER on Linux. Builds the server, installs the bridge from
# this checkout into a portable REAPER, starts REAPER with an empty project on its own virtual X
# display, runs scripts/e2e/scenario.py over MCP, and stops REAPER again.
#
#   scripts/e2e-reaper.sh [--samples] [--stems <folder of WAV stems>] <REAPER directory>
#
# --samples also runs the old sample projects Cockos publishes (downloaded once into
# ${XDG_CACHE_HOME:-~/.cache}/reaper-mcp-e2e/samples; they are not part of this repository).
#
# --stems builds a project from a multitrack (a folder of WAV stems, searched recursively) with
# scripts/e2e/stems_scenario.py and checks it; the files are used in place, nothing is copied.
#
# The directory is the one with the `reaper` binary, from the official Linux tarball, and must hold
# a reaper.ini (a portable install), so the run never touches ~/.config/REAPER. Use a copy kept for
# testing: the bridge is installed into it and starts with it. Needs cargo, python3 and Xvnc or Xvfb;
# evaluation mode is enough.
set -euo pipefail

samples=false
stems=""
while [[ "${1:-}" == --* ]]; do
  case "$1" in
    --samples) samples=true; shift ;;
    --stems) stems="$(cd "${2:?--stems needs a folder}" && pwd)"; shift 2 ;;
    *) echo "unknown option $1" >&2; exit 1 ;;
  esac
done
reaper_dir="${1:?usage: scripts/e2e-reaper.sh [--samples] [--stems <folder>] <REAPER directory>}"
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
# Another run can take the display between the check and the start of the server, so a server that
# does not start moves on to the next display.
for attempt in $(seq 5); do
  # A leftover lock file of a dead server also makes Xvnc refuse the display, so skip those too.
  while [[ -e "/tmp/.X11-unix/X$display" || -e "/tmp/.X$display-lock" ]]; do display=$((display + 1)); done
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
  kill -0 "$x_pid" 2>/dev/null && break
  x_pid=""
  if [[ "$attempt" == 5 ]]; then
    echo "the X server did not start on :$display:" >&2
    cat "$work/x.log" >&2
    exit 1
  fi
  display=$((display + 1))
done

mkdir -p "$work/ipc" "$work/out"
(cd "$reaper_dir" && exec env -u WAYLAND_DISPLAY DISPLAY=":$display" REAPER_MCP_DIR="$work/ipc" \
  ./reaper -nosplash -new >"$work/reaper.log" 2>&1) &
reaper_pid=$!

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
if [[ -n "$stems" ]]; then
  echo "== project built from stems"
  mkdir -p "$work/stems"
  python3 -I "$repo_root/scripts/e2e/stems_scenario.py" "$server" "$work/ipc" "$work/stems" "$stems" || status=1
fi
echo "== renders do not save the project scenario"
mkdir -p "$work/no-save"
python3 -I "$repo_root/scripts/e2e/render_save_scenario.py" "$server" "$work/ipc" "$work/no-save" || status=1
echo "== remaining tools scenario"
mkdir -p "$work/tools"
python3 -I "$repo_root/scripts/e2e/tools_scenario.py" "$server" "$work/ipc" "$work/tools" || status=1
echo "== paged lists scenario"
mkdir -p "$work/paging"
python3 -I "$repo_root/scripts/e2e/paging_scenario.py" "$server" "$work/ipc" "$work/paging" || status=1
echo "== render formats scenario"
mkdir -p "$work/formats"
python3 -I "$repo_root/scripts/e2e/render_format_scenario.py" "$server" "$work/ipc" "$work/formats" || status=1
echo "== offline media scenario"
mkdir -p "$work/offline"
python3 -I "$repo_root/scripts/e2e/offline_media_scenario.py" "$server" "$work/ipc" "$work/offline" || status=1
echo "== offline FX and input FX scenario"
mkdir -p "$work/fx-chains"
python3 -I "$repo_root/scripts/e2e/fx_chain_scenario.py" "$server" "$work/ipc" "$work/fx-chains" || status=1
echo "== call log and its window scenario"
# REAPER_MCP_E2E_SCREENSHOT=<file.png> keeps a picture of the window.
DISPLAY=":$display" python3 -I "$repo_root/scripts/e2e/call_log_scenario.py" "$server" "$work/ipc" \
  "${REAPER_MCP_E2E_SCREENSHOT:-$work/call-log.png}" || status=1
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
echo "== blocking dialogs scenario"
if command -v xdotool >/dev/null; then
  mkdir -p "$work/dialogs"
  DISPLAY=":$display" python3 -I "$repo_root/scripts/e2e/dialogs_scenario.py" "$server" "$work/ipc" "$work/dialogs" || status=1
else
  echo "FAIL xdotool is required to close the dialogs"
  status=1
fi
if [[ "$samples" == true ]]; then
  echo "== Cockos sample projects"
  mkdir -p "$work/samples"
  # Some of these projects open a blocking window on load; the server closes it with xdotool on
  # the display REAPER runs on.
  DISPLAY=":$display" REAPER_MCP_CLOSE_DIALOGS=1 python3 -I "$repo_root/scripts/e2e/samples_scenario.py" "$server" "$work/ipc" "$work/samples" \
    "${XDG_CACHE_HOME:-$HOME/.cache}/reaper-mcp-e2e/samples" || status=1
fi
exit "$status"
