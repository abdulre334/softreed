fn main() {
    let lines: Vec<String> = (0..200000).map(|i| format!("user{}, Item Number {}, {}", i % 1000, i, i * 7)).collect();
    let text = lines.join("\n");
    let (mut total, mut seen) = (0i64, 0);
    for line in text.lines() {
        let cells: Vec<&str> = line.split(", ").collect();
        total += cells[2].parse::<i64>().unwrap();
        if cells[1].to_lowercase().replace("item", "thing").contains("thing number 1") {
            seen += 1;
        }
    }
    println!("{total} {seen}");
}
