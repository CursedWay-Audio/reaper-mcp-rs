-- Pure click-plan builder. Tempo markers use quarter-note positions; meter changes must start a bar.
return function(markers, start_bar, bars)
  if type(markers) ~= "table" or #markers == 0 then error("tempo markers must be a non-empty list", 0) end
  if type(start_bar) ~= "number" or start_bar % 1 ~= 0 or start_bar < 1 or start_bar > 100000 then
    error("start_bar must be a whole number from 1 to 100000", 0)
  end
  if type(bars) ~= "number" or bars % 1 ~= 0 or bars < 1 or bars > 512 then
    error("bars must be a whole number from 1 to 512", 0)
  end
  local previous = -1
  for i, marker in ipairs(markers) do
    if type(marker.quarter_notes) ~= "number" or marker.quarter_notes < 0 or marker.quarter_notes <= previous then
      error("tempo marker " .. i .. ": quarter_notes must increase from zero", 0)
    end
    if type(marker.bpm) ~= "number" or marker.bpm < 10 or marker.bpm > 960 then
      error("tempo marker " .. i .. ": bpm must be from 10 to 960", 0)
    end
    if type(marker.numerator) ~= "number" or marker.numerator % 1 ~= 0 or marker.numerator < 1
        or type(marker.denominator) ~= "number" or marker.denominator % 1 ~= 0 or marker.denominator < 1 then
      error("tempo marker " .. i .. ": time signature must use positive whole numbers", 0)
    end
    previous = marker.quarter_notes
  end
  if markers[1].quarter_notes ~= 0 then error("the first tempo marker must be at quarter note 0", 0) end

  local result, qn, bar = {}, 0, 1
  local marker_index = 1
  while bar < start_bar + bars do
    while markers[marker_index + 1] and markers[marker_index + 1].quarter_notes <= qn + 1e-9 do
      marker_index = marker_index + 1
    end
    local marker = markers[marker_index]
    local beat_qn = 4 / marker.denominator
    local bar_qn = marker.numerator * beat_qn
    for i = marker_index + 1, #markers do
      local later = markers[i]
      if later.quarter_notes >= qn + bar_qn - 1e-9 then break end
      if later.numerator ~= marker.numerator or later.denominator ~= marker.denominator then
        error("time-signature changes must start at a bar boundary", 0)
      end
    end
    if bar >= start_bar then
      for beat = 0, marker.numerator - 1 do
        result[#result + 1] = { quarter_note = qn + beat * beat_qn, accent = beat == 0 }
      end
    end
    qn, bar = qn + bar_qn, bar + 1
  end
  return { notes = result, end_quarter_note = qn }
end
