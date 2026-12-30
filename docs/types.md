# Static types, and what they prove

SoftReed is a statically typed language: every value has a type, and every type is known before the program starts. You write the types of parameters, results and fields. The rest is worked out.

```reed
fn longest(words: List[Str]) -> Str {
    var best = ""
    for w in words {
        if w.len() > best.len() { best = w }
    }
    best
}

let found = longest(["fig", "banana", "pear"])
print("{found} has {found.len()} letters")
```

`best`, `w` and `found` are `Str` without anybody saying so.

## The types

| Type | Examples | Good to know |
|---|---|---|
| `Int` | `42`, `1_000_000` | 64 bits. Too large stops the program; it never wraps around |
| `Float` | `2.5`, `1.0e9` | 64 bits, as everywhere |
| `Bool` | `true`, `false` | Only this can stand in an `if` |
| `Str` | `"tea"`, `"{n} cups"` | Unicode; `len()` counts characters |
| `List[T]` | `[1, 2, 3]` | All of one type |
| `Map[K, V]` | `["tea": 3]` | In the order of the keys |
| `Set[T]` | `Set.from([1, 2])` | |
| `T?` | `some(3)`, `none` | May be missing |
| `Result[T]` | `ok(3)`, `fail("why")` | May have failed |
| `fn(A) -> B` | `fn(n) { n * 2 }` | Functions are values |

Numbers never change their kind by themselves: `1 + 2.5` does not compile, `1.to_float() + 2.5` does.

## Your own types

A **struct** has all of its fields. An **enum** is one of its variants, and each may carry something else.

```reed
struct Item {
    name: Str
    cents: Int
}

enum Payment {
    Cash
    Card(Str)
    Later(Int)
}

fn line(p: Payment) -> Str {
    match p {
        Payment.Cash => "paid"
        Payment.Card(last4) => "card ending in {last4}"
        Payment.Later(days) if days > 30 => "remind them"
        Payment.Later(days) => "in {days} days"
    }
}

let tea = Item { name: "tea", cents: 250 }
print("{tea.name}: {line(Payment.Later(14))}")
```

A `match` has to cover every case. When you add a variant later, the compiler lists every place that does not know it yet.

## The same for many types

`T` below stands for any type that has the methods of the trait. The compiler checks the function once and each call against it.

```reed
trait Priced { fn cents(self) -> Int }

struct Book { price: Int }
struct Ticket { seats: Int }
impl Priced for Book { fn cents(self) -> Int { self.price } }
impl Priced for Ticket { fn cents(self) -> Int { self.seats * 1200 } }

fn dearest[T: Priced](all: List[T]) -> Int { all.map(fn(x) { x.cents() }).max() ?? 0 }

print(dearest([Book { price: 900 }, Book { price: 1500 }]))
print(dearest([Ticket { seats: 2 }]))
```

A list still holds one type: `Book` and `Ticket` in the same list need an enum.

## What the compiler proves

If a program starts, these cannot happen:

- a value of the wrong type, or a function or field that does not exist
- using something that may be missing as if it were there
- an error that nobody looked at
- a `match` without an answer
- changing something that was declared with `let`, or a value that somebody else holds
- a trait method that is not there

## What it does not prove

These stop the program with a message and the place, when they happen:

- an index outside a list, dividing by zero, a number that does not fit into 64 bits
- a `panic`, an `expect` on something missing, a key that is not in a map with `m[key]`
- calls that go deeper than 100,000
- doing something that was not allowed

And no compiler finds a wrong idea. For that there are [tests](tools.md#tests).

## Data from outside

JSON, forms and databases know nothing of your types. The check happens once, where the data arrives:

```reed
import std.json

struct Order {
    item: Str
    cups: Int
    note: Str?
}

fn read_order(text: Str) -> Result[Order] { json.to(json.parse(text)?) }

for text in [r#"{"item": "tea", "cups": 2}"#, r#"{"item": "tea", "cups": "2"}"#, r#"{"item": "tea"}"#] {
    match read_order(text) {
        ok(o) => print("{o.cups} x {o.item}")
        err(e) => print("refused: {e.message}")
    }
}
```

A field that is missing is an error, unless its type ends with `?`. Nothing becomes zero in silence.

The exact rules are in the [specification](spec.md).
