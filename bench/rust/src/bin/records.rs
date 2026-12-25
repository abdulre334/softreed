use serde_json::{json, Value};
fn main() {
    let items: Vec<Value> =
        (0..100_000).map(|i| json!({"id": i, "name": format!("item \"{i}\""), "price": i as f64 / 4.0, "tags": ["a", "b"]})).collect();
    let text = serde_json::to_string(&items).unwrap();
    let back: Vec<Value> = serde_json::from_str(&text).unwrap();
    println!("{} {}", back.len(), back.iter().map(|x| x["id"].as_i64().unwrap()).sum::<i64>());
}
