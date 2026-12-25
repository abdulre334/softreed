const counts = new Map<string, number>();
let seed = 42n;
// The product does not fit in the numbers of JavaScript, so this step needs BigInt.
for (let i = 0; i < 500000; i++) {
  seed = (seed * 1103515245n + 12345n) % 2147483648n;
  const word = `w${seed % 5000n}`;
  counts.set(word, (counts.get(word) ?? 0) + 1);
}
let total = 0;
for (const n of counts.values()) total += n;
console.log(counts.size, total);
