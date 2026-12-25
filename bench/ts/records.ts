type Item = { id: number; name: string; price: number; tags: string[] };
const items: Item[] = [];
for (let i = 0; i < 100000; i++) items.push({ id: i, name: `item "${i}"`, price: i / 4, tags: ["a", "b"] });
const back = JSON.parse(JSON.stringify(items)) as Item[];
let sum = 0;
for (const x of back) sum += x.id;
console.log(back.length, sum);
