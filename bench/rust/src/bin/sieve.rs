fn sieve(n: usize) -> usize {
    let mut prime = vec![true; n + 1];
    let mut count = 0;
    for i in 2..=n {
        if prime[i] {
            count += 1;
            let mut j = i * i;
            while j <= n {
                prime[j] = false;
                j += i;
            }
        }
    }
    count
}
fn main() {
    println!("{}", sieve(3_000_000));
}
