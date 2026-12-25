from multiprocessing import Pool

def count(r):
    n = 0
    for i in range(*r):
        x = i
        steps = 0
        while x > 1:
            x = x // 2 if x % 2 == 0 else 3 * x + 1
            steps += 1
        n += steps
    return n

if __name__ == "__main__":
    with Pool() as p:
        print(sum(p.map(count, [(1 + i * 12500, 1 + (i + 1) * 12500) for i in range(8)])))
