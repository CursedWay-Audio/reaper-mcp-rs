"""End-to-end check of offline FX and the record-input FX chain (#245).

Usage: python3 -I fx_chain_scenario.py <reaper-mcp-rs binary> <IPC directory> <work directory>

Works in a new project tab and closes it at the end.
"""
import os
import struct
import sys
import wave

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from mcp_client import call, check, finish, ok, start  # noqa: E402

if __name__ == "__main__":
    server, ipc, work = sys.argv[1:4]
    renders = os.path.join(work, "fx-chain-renders")
    os.makedirs(renders, exist_ok=True)
    clip = os.path.join(work, "fx-chain-tone.wav")
    with wave.open(clip, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(48000)
        w.writeframes(b"".join(struct.pack("<h", 8000 if i % 100 < 50 else -8000) for i in range(48000)))

    start(server, ipc)
    ok("new_project_tab")
    ok("save_project", {"path": os.path.join(work, "FxChain.rpp"), "switch": True})
    ok("create_track", {"name": "Tone"})
    ok("insert_media", {"track": 0, "path": clip, "position": 0})

    def params(extra=None):
        result = ok("list_fx_params", {"track": 0, "fx": 0, **(extra or {})}) or {}
        return [p.get("normalized") for p in result.get("params", [])]

    def chain(extra=None):
        return ok("list_fx", {"track": 0, **(extra or {})}) or []

    def offline_warnings(result):
        return [w for w in (result or {}).get("warnings", []) if "is offline" in w]

    ok("add_fx", {"track": 0, "name": "ReaComp"})
    ok("set_fx_params", {"track": 0, "fx": 0, "params": [
        {"param": "Threshold", "value": 0.3}, {"param": "Ratio", "value": 0.6}]})
    before = params()
    off = ok("set_fx_enabled", {"track": 0, "fx": 0, "offline": True}) or {}
    check("the FX is offline", off.get("offline") is True and chain()[0].get("offline") is True, (off, chain()))
    for tool, args in [("render_project", {"directory": renders, "name": "mix"}),
                       ("render_stems", {"directory": renders, "tracks": [0]})]:
        result = ok(tool, args) or {}
        check(f"{tool} warns about the offline FX", len(offline_warnings(result)) == 1, result.get("warnings"))
    # A matrix render can take any track, also one that does not reach the master (#265).
    ok("set_track", {"track": 0, "master_send": False})
    markers = ok("add_markers", {"markers": [{"name": "Matrix", "position_seconds": 0, "end_seconds": 1}]}) or {}
    region = next((m["number"] for m in markers.get("markers", []) if m.get("name") == "Matrix"), None)
    ok("set_region_render_matrix", {"region": region, "tracks": [0]})
    result = ok("render_regions", {"directory": renders, "use_matrix": True}) or {}
    check("a matrix render warns about the offline FX", len(offline_warnings(result)) == 1, result.get("warnings"))
    ok("set_track", {"track": 0, "master_send": True})
    on = ok("set_fx_enabled", {"track": 0, "fx": 0, "offline": False}) or {}
    check("the FX is online", on.get("offline") is False, on)
    check("online again it has the same parameter values", before and params() == before, (before, params()))
    result = ok("render_project", {"directory": renders, "name": "mix2"}) or {}
    check("no offline warning afterwards", offline_warnings(result) == [], result.get("warnings"))

    INPUT = {"input": True}
    first = ok("add_fx", {"track": 0, "input": True, "name": "ReaEQ"}) or {}
    check("input FX added at index 0", first.get("index") == 0 and "ReaEQ" in first.get("name", ""), first)
    ok("add_fx", {"track": 0, "input": True, "name": "ReaDelay"})
    names = [f.get("name", "") for f in chain(INPUT)]
    check("the input chain is read", len(names) == 2 and "ReaEQ" in names[0] and "ReaDelay" in names[1], names)
    check("the track chain is unchanged", len(chain()) == 1 and "ReaComp" in chain()[0].get("name", ""), chain())
    ok("set_fx_param", {"track": 0, "input": True, "fx": 0, "param": "Global Gain", "value": 0.4})
    listed = ok("list_fx_params", {"track": 0, "input": True, "fx": 0, "name": "Global Gain"}) or {}
    check("an input FX parameter is set and read",
          abs(listed.get("params", [{}])[0].get("normalized", -1) - 0.4) < 1e-6, listed)
    values = params(INPUT)
    ok("set_fx_enabled", {"track": 0, "input": True, "fx": 0, "offline": True})
    check("an input FX goes offline", chain(INPUT)[0].get("offline") is True, chain(INPUT))
    ok("set_fx_enabled", {"track": 0, "input": True, "fx": 0, "offline": False})
    check("and keeps its values", values and params(INPUT) == values, (values, params(INPUT)))
    bypassed = ok("set_fx_enabled", {"track": 0, "input": True, "fx": 1, "enabled": False}) or {}
    check("an input FX is bypassed", bypassed.get("enabled") is False, bypassed)
    moved = ok("move_fx", {"track": 0, "input": True, "fx": 1, "to_index": 0}) or {}
    check("input FX reordered", "ReaDelay" in (moved.get("fx") or [""])[0], moved)
    presets = ok("list_fx_presets", {"track": 0, "input": True, "fx": 1}) or {}
    check("input FX presets are listed", presets.get("count", -1) == len(presets.get("presets", [None])), presets)
    pins = ok("get_fx_pins", {"track": 0, "input": True, "fx": 1}) or {}
    check("input FX pins are read", pins.get("input_pin_count", 0) >= 2, pins)
    bands = ok("get_eq_bands", {"track": 0, "input": True, "fx": 1}) or {}
    check("input ReaEQ bands are read", len(bands.get("bands", [])) > 0, bands)
    removed = ok("remove_fx", {"track": 0, "input": True, "fx": 0}) or {}
    check("input FX removed", "ReaDelay" in removed.get("removed", "") and len(chain(INPUT)) == 1, (removed, chain(INPUT)))
    done, error = call("list_fx", {"track": -1, "input": True})
    check("the master track's monitoring chain is refused", not done and "monitoring" in str(error), error)

    tab = next(p["index"] for p in ok("list_projects") if p.get("active"))
    ok("save_project")
    ok("close_project_tab", {"index": tab})
    finish()
