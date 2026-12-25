import json
items = [{"id": i, "name": f'item "{i}"', "price": i / 4.0, "tags": ["a", "b"]} for i in range(100000)]
text = json.dumps(items, separators=(",", ":"), sort_keys=True)
back = json.loads(text)
total = 0
for x in back:
    total += x["id"]
print(len(back), total)
