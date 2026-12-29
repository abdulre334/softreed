import os
folder = "reed-bench-files"
os.mkdir(folder)
for i in range(2000):
    with open(f"{folder}/{i}.txt", "w", encoding="utf-8", newline="") as f:
        f.write(f"file {i}\n" * 100)
size = 0
for name in sorted(os.listdir(folder)):
    with open(f"{folder}/{name}", encoding="utf-8", newline="") as f:
        size += len(f.read().encode())
    os.remove(f"{folder}/{name}")
os.rmdir(folder)
print(size)
