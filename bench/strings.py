lines = [f"user{i % 1000}, Item Number {i}, {i * 7}" for i in range(200000)]
text = "\n".join(lines)
total = seen = 0
for line in text.splitlines():
    cells = line.split(", ")
    total += int(cells[2])
    if "thing number 1" in cells[1].lower().replace("item", "thing"):
        seen += 1
print(total, seen)
