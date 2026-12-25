def main():
    counts = {}
    seed = 42
    for _ in range(500000):
        seed = (seed * 1103515245 + 12345) % 2147483648
        word = f"w{seed % 5000}"
        counts[word] = counts.get(word, 0) + 1
    print(len(counts), sum(counts[k] for k in sorted(counts)))
main()
