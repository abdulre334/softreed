local counts, seed = {}, 42
for _ = 1, 500000 do
  seed = (seed * 1103515245 + 12345) % 2147483648
  local word = "w" .. (seed % 5000)
  counts[word] = (counts[word] or 0) + 1
end
local keys, total = {}, 0
for k in pairs(counts) do keys[#keys + 1] = k end
table.sort(keys)
for _, k in ipairs(keys) do total = total + counts[k] end
print(#keys, total)
