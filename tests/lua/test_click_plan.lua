local plan_click = dofile(arg[1] .. "/lua/click_plan.lua")

local plan = plan_click({
  { quarter_notes = 0, bpm = 120, numerator = 4, denominator = 4 },
  { quarter_notes = 4, bpm = 60, numerator = 4, denominator = 4 },
}, 1, 2)
assert(#plan.notes == 8)
assert(plan.notes[1].quarter_note == 0 and plan.notes[1].accent)
assert(plan.notes[2].quarter_note == 1 and not plan.notes[2].accent)
assert(plan.notes[5].quarter_note == 4 and plan.notes[5].accent)
assert(plan.end_quarter_note == 8)

local compound = plan_click({
  { quarter_notes = 0, bpm = 90, numerator = 6, denominator = 8 },
}, 2, 1)
assert(#compound.notes == 6)
assert(compound.notes[1].quarter_note == 3)
assert(compound.notes[2].quarter_note == 3.5)
assert(compound.end_quarter_note == 6)

local ok = pcall(plan_click, {{ quarter_notes = 0, bpm = 120, numerator = 4, denominator = 4 }}, 0, 1)
assert(not ok)

local meter_change_ok = pcall(plan_click, {
  { quarter_notes = 0, bpm = 120, numerator = 4, denominator = 4 },
  { quarter_notes = 1, bpm = 120, numerator = 3, denominator = 4 },
}, 1, 1)
assert(not meter_change_ok)

local hidden_meter_change_ok = pcall(plan_click, {
  { quarter_notes = 0, bpm = 120, numerator = 4, denominator = 4 },
  { quarter_notes = 2, bpm = 100, numerator = 4, denominator = 4 },
  { quarter_notes = 3, bpm = 100, numerator = 3, denominator = 4 },
}, 1, 1)
assert(not hidden_meter_change_ok)

local add_initial_marker = dofile(arg[1] .. "/lua/tempo_markers.lua")
local markers = add_initial_marker({
  { quarter_notes = 2, bpm = 90, numerator = 3, denominator = 4 },
}, { bpm = 120, numerator = 4, denominator = 4 })
assert(#markers == 2)
assert(markers[1].quarter_notes == 0 and markers[1].bpm == 120 and markers[1].numerator == 4)
assert(markers[2].quarter_notes == 2 and markers[2].bpm == 90 and markers[2].numerator == 3)
