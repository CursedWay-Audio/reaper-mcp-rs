# 2. No audio-to-MIDI model runtime

Date: 2026-12-24. Status: accepted. Issue: [#168](https://github.com/CursedWay-Audio/reaper-mcp-rs/issues/168).

## Question

Should the server call an optional local helper with a trained model that turns an audio item into MIDI?

## Decision

No model, no second runtime and no helper protocol in this project. The part that needs no model, the attacks
of a single drum, becomes a normal tool: [#241](https://github.com/CursedWay-Audio/reaper-mcp-rs/issues/241).

## Why

- **It is a different product.** Models bring a Python or ONNX runtime, large downloads, licences of weights and
  training data, and results that differ between computers. This server is one small binary, and every tool is
  checked against a real REAPER with exact values.
- **The pieces for a client exist.** `list_items` gives the file, the offset and the position of an item. Any
  transcription program can work on that file, and `import_midi` brings its result into the project. The agent
  joins them; the server need not know the program. One rule for the agent: `import_midi` places notes by
  quarter notes in the tempo of the project, so the MIDI file must be written in that tempo. A file at another
  tempo lands at the wrong times.
- **Close-miked drums need no model.** One microphone holds one instrument, `split_at_transients` already finds
  the attacks, and the peak gives the velocity.

## When to look again

Not for a better model alone. Look again when joining the pieces from a client fails for a reason that only the
server can fix, for example an item whose play rate, stretch markers or take FX change what is heard. The fix is
then a tool that writes the audio of an item as heard, still without a model.
