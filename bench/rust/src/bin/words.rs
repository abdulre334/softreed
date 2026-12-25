use std::collections::HashMap;
fn main() {
    let mut counts: HashMap<String, i64> = HashMap::new();
    let mut seed: i64 = 42;
    for _ in 0..500_000 {
        seed = (seed * 1103515245 + 12345) % 2147483648;
        *counts.entry(format!("w{}", seed % 5000)).or_insert(0) += 1;
    }
    println!("{} {}", counts.len(), counts.values().sum::<i64>());
}
