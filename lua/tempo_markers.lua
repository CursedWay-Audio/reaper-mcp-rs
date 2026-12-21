-- Add the project state at QN 0 when the first explicit marker is later in the timeline.
return function(markers, initial)
  if #markers > 0 and markers[1].quarter_notes == 0 then return markers end
  local result = {{
    quarter_notes = 0,
    bpm = initial.bpm,
    numerator = initial.numerator,
    denominator = initial.denominator,
  }}
  for _, marker in ipairs(markers) do result[#result + 1] = marker end
  return result
end
