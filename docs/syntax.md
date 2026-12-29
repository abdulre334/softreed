# Syntax at a glance

The whole language on one page. The [specification](spec.md) has the exact rules.

## Values and names

```reed
let name = "Sana"          // never changes
var count = 0              // may change
count += 1
const max_tries = 3        // known before the program runs

let age: Int? = none       // may be missing
let price = 9.50           // Float
let big = 1_000_000        // Int, 64-bit, never overflows silently
print("{name} has {count} of {max_tries}")
print(r"raw text: \n stays as it is, and so does {this}")
```

| Type | Examples |
|---|---|
| `Int`, `Float`, `Bool`, `Str` | `42`, `2.5`, `true`, `"text"` |
| `List[T]` | `[1, 2, 3]` |
| `Map[K, V]` | `["tea": 3]`, empty: `[:]` |
| `Set[T]` | `Set.from([1, 2])` |
| `T?` | `some(5)`, `none` |
| `Result[T]` | `ok(5)`, `fail("why")` |
| `fn(A) -> B` | `fn(x) { x * 2 }` |

## Operators

| Loosest first | |
|---|---|
| `??` | the value, or a fallback |
| `or`, `and`, `not` | logic |
| `==` `!=` `<` `<=` `>` `>=` | cannot be chained |
| `+` `-` | also puts two texts together |
| `*` `/` `%` | `/` of two `Int`s is an `Int` |
| `-x` | |
| `x.name` `f(x)` `list[i]` `x?` | |

Where people read a line in two ways, the compiler asks for parentheses: `(a ?? 0) >= 2`, `(-5).abs()`.

## Decisions and loops

```reed
let n = 7

let size = if n > 5 { "large" } else { "small" }
print(size)

for i in 0..3 { print(i) }                  // 0, 1, 2
for i, word in ["a", "b"] { print("{i} {word}") }
for key, value in ["x": 1] { print("{key} {value}") }

var left = 3
while left > 0 { left -= 1 }
while true {
    if left == 5 { break }
    left += 1
}

if let some(first) = ["tea"].first() { print(first) }
```

## Functions

```reed
fn area(width: Float, height: Float) -> Float { width * height }

fn greet(name: Str) {
    print("Hello, {name}!")
}

// `mut` shows on both sides that the value of the caller changes.
fn add_one(mut numbers: List[Int]) { numbers.push(1) }

var all = [5]
add_one(mut all)
greet("Omar")
print(area(2.0, 3.5))

let twice = fn(x: Int) { x * 2 }
print(all.map(twice).filter(fn(x) { x > 2 }))
```

Types of parameters and results are always written. The last expression is the result; `return` leaves early.

## Your own types

```reed
struct Point {
    x: Int
    y: Int

    fn moved(self, by: Int) -> Point { Point { x: self.x + by, y: self.y } }
    fn origin() -> Point { Point { x: 0, y: 0 } }
}

enum Shape {
    Dot
    Circle(Point, Int)
    Text(Str)
}

fn describe(s: Shape) -> Str {
    match s {
        Shape.Dot => "a dot"
        Shape.Circle(_, r) if r > 100 => "a large circle"
        Shape.Circle(at, r) => "a circle at {at.x}, {at.y} with {r}"
        Shape.Text(t) => "the text {t}"
    }
}

print(describe(Shape.Circle(Point.origin().moved(4), 9)))
```

`match` must cover every case. A new variant shows you every place that has to change.

## Traits and type parameters

```reed
trait Named {
    fn name(self) -> Str
    fn hello(self) -> Str { "I am {self.name()}" }
}

struct Cat { called: Str }
impl Named for Cat {
    fn name(self) -> Str { self.called }
}

fn longest[T: Named](items: List[T]) -> T? {
    var best: T? = none
    for item in items {
        let most = match best { some(b) => b.name().len(), none => -1 }
        if item.name().len() > most { best = some(item) }
    }
    best
}

if let some(cat) = longest([Cat { called: "Mia" }, Cat { called: "Leopold" }]) { print(cat.hello()) }
```

## Errors

```reed
fn read_age(text: Str) -> Result[Int] {
    // `?` gives the value, or leaves the function with the error.
    let age = text.to_int().or_fail("\"{text}\" is not a number")?
    if age < 0 { return fail("an age is not negative") }
    ok(age)
}

match read_age("12") {
    ok(age) => print(age)
    err(e) => print("problem: {e.message}")
}
print(read_age("x").to_option() ?? 18)
```

There are no exceptions and there is no null. An ignored `Result` does not compile; `_ = call()` ignores it on purpose.

## Modules, tests, comments

```reed test
import std.math

/// Three slashes: `reed doc` shows this.
pub fn total(prices: List[Int]) -> Int { math.sum(prices) }

test "a total" {
    assert_eq(total([3, 4]), 7)
    assert(total([]) == 0)
}
```

`import shop.cart` loads `shop/cart.reed`; `cart.total(...)` uses it. Only what is `pub` can be seen from outside.
