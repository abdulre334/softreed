fn count(from: i64, to: i64) -> i64 {
    let mut n = 0;
    for i in from..to {
        let (mut x, mut steps) = (i, 0);
        while x > 1 {
            x = if x % 2 == 0 { x / 2 } else { 3 * x + 1 };
            steps += 1;
        }
        n += steps;
    }
    n
}
fn main() {
    let jobs: Vec<_> = (0..8).map(|i| std::thread::spawn(move || count(1 + i * 12500, 1 + (i + 1) * 12500))).collect();
    println!("{}", jobs.into_iter().map(|j| j.join().unwrap()).sum::<i64>());
}
