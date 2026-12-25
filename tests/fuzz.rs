//! Random damage to real programs. Whatever the input: no crash, no hang, no
//! "internal error" at run time (that would be a hole in the type checker), and the
//! formatter never changes meaning. Fixed seeds, so a failure can be repeated.
//! More rounds: `FUZZ=200000 cargo test --release --test fuzz`
use softreed::check::Mode;
use softreed::diag::Sources;
use softreed::driver::{analyze, compile, execute, Root, Unit};
use softreed::fmt;
use softreed::natives::{Host, Perms, Program};

struct Rng(u64);
impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n.max(1)
    }
}

const SEEDS: &[&str] = &[
    include_str!("../examples/tour.reed"),
    include_str!("../lib/std/json.reed"),
    include_str!("../lib/std/web.reed"),
    include_str!("../examples/web/expenses.reed"),
    include_str!("reed/std/library_test.reed"),
    include_str!("reed/std/data_test.reed"),
    "enum L { End\n Node(Int, L) }\nfn f(mut x: List[Int], l: L) -> Int? {\n match l { L.End => none\n L.Node(n, L.End) => some(n)\n L.Node(_, r) => f(mut x, r) }\n}\nvar xs = [1, 2]\nprint(f(mut xs, L.Node(1, L.End)))\nfor i, x in xs { xs[i] += x\n if x == 2 { break } }\nlet g = fn(a: Int) -> Int { a + xs.len() }\nprint(g(1))\nwhile let some(q) = xs.pop() { print([q, if q > 1 { continue } else { 0 }]) }\nvar m = [\"a\": [1.5]]\nm[\"a\"].push(2.0)\nprint(m)\n",
    r##"trait Shape { fn area(self) -> Int
    fn name(self) -> Str { "s{self.area()}" } }
struct Sq { n: Int }
impl Shape for Sq { fn area(self) -> Int { self.n * self.n } }
impl Shape for Int { fn area(self) -> Int { self } }
impl[T: Shape] Shape for List[T] { fn area(self) -> Int { self.fold(0, fn(t, s) { t + s.area() }) } }
fn show[T: Shape + Eq](x: T, y: (fn(T) -> Int)?) -> Str { match y { some(f) if f(x) > 1 => x.name(), some(_) | none => "none" } }
print(show([Sq { n: 2 }], some(fn(l) { l.len() })))
print(show(3, none))
"##,
    r##"import std.task
import std.time
fn kind(n: Int) -> Str { match n { 0 | 1 => "a", x if x < 0 => "b{x}", _ => "c" } }
print(task.map([0, 5, -1], kind))
print(time.parse("2026-01-31")?.add_months(1).text())
print([3, 1, 3].unique().chunks(2).flat_map(fn(l) { l }).group_by(fn(x) { x > 1 }))
"##,
];

fn pieces(s: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for c in s.chars() {
        let word = |c: char| c.is_alphanumeric() || c == '_';
        match out.last_mut() {
            Some(l) if word(c) && l.chars().all(word) => l.push(c),
            _ => out.push(c.into()),
        }
    }
    out
}

fn check_one(text: &str) {
    if let Ok(once) = fmt::format(text) {
        assert_eq!(fmt::format(&once).ok().as_ref(), Some(&once), "formatting twice differs:\n{text}");
    }
    // What an editor asks for must survive the same texts.
    let mode = Mode { index: true, ..Mode::default() };
    analyze(&mut Sources::default(), &Unit { name: "fuzz", module: "fuzz", text, root: Root::None, mode });
    let mut src = Sources::default();
    let unit = Unit { name: "fuzz", module: "fuzz", text, root: Root::None, mode: Default::default() };
    match compile(&mut src, &unit) {
        Ok((code, _)) => {
            let mut host = Host::new(Perms::default(), vec![], false);
            host.fuel = 20_000;
            let (_, err) = execute(&Program::new(src, code), &mut host);
            assert!(!err.contains("internal error"), "{err}\n{text}");
        }
        Err(ds) => {
            assert!(ds.iter().any(|d| !d.warning), "rejected without an error:\n{text}");
            ds.iter().for_each(|d| _ = src.render(d));
        }
    }
}

#[test]
fn damaged_programs() {
    let rounds: usize = std::env::var("FUZZ").ok().and_then(|n| n.parse().ok()).unwrap_or(4000);
    let work = move || {
        let seed = std::env::var("SEED").ok().and_then(|n| n.parse().ok()).unwrap_or(0x5EED_CAFE);
        let mut rng = Rng(seed);
        let all: Vec<Vec<String>> = SEEDS.iter().map(|s| pieces(s)).collect();
        for round in 0..rounds {
            let mut p = all[rng.below(all.len())].clone();
            // One small edit keeps most programs valid enough to reach the later stages.
            for _ in 0..1 + rng.below(3) {
                if p.is_empty() {
                    break;
                }
                let at = rng.below(p.len());
                match rng.below(6) {
                    0 => _ = p.remove(at),
                    1 => p.insert(at, p[at].clone()),
                    2 => {
                        let b = rng.below(p.len());
                        p.swap(at, b)
                    }
                    3 => {
                        let other = &all[rng.below(all.len())];
                        p[at] = other[rng.below(other.len())].clone()
                    }
                    4 => p.truncate(at.max(1)),
                    _ => {
                        let n = (at + rng.below(12)).min(p.len());
                        let part = p[at..n].to_vec();
                        let to = rng.below(p.len());
                        p.splice(to..to, part);
                    }
                }
            }
            let text: String = p.concat();
            let copy = text.clone();
            let r = std::panic::catch_unwind(move || check_one(&copy));
            assert!(r.is_ok(), "round {round} failed on:\n{text}");
        }
    };
    std::thread::Builder::new().stack_size(256 << 20).spawn(work).unwrap().join().unwrap();
}

#[test]
fn random_bytes() {
    let mut rng = Rng(77);
    let alphabet: Vec<char> = "\"{}[]()\\.:?=-+/*%<>rn019_aZ \n\té#\u{0}😀,".chars().collect();
    std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(move || {
            for _ in 0..20_000 {
                let n = rng.below(40);
                let s: String = (0..n).map(|_| alphabet[rng.below(alphabet.len())]).collect();
                check_one(&s);
            }
        })
        .unwrap()
        .join()
        .unwrap();
}
