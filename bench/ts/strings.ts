export {};
const lines: string[] = [];
for (let i = 0; i < 200000; i++) lines.push(`user${i % 1000}, Item Number ${i}, ${i * 7}`);
const text = lines.join("\n");
let total = 0, seen = 0;
for (const line of text.split("\n")) {
    const cells = line.split(", ");
    total += parseInt(cells[2]);
    if (cells[1].toLowerCase().replaceAll("item", "thing").includes("thing number 1")) seen++;
}
console.log(total, seen);
