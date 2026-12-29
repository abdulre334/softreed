# Errors explained

A message has three parts: what is wrong, where, and usually a `help:` line with the way out.

```text
error: Str? has no method `upper`
 --> hello.reed:2:10
  |
2 |     name.upper()
  |          ^^^^^
  = help: this may be `none`; use `value ?? fallback`, `match`, or `if let some(x) = value`
```

`reed check` finds these before the program runs. A program that stops while it runs says `panic:` and lists the calls that led there.

## The ones that everybody meets

### This may be `none`

`Int?` and `Str?` may be empty. Say what happens then:

```reed
let ages = ["Ali": 31]
print(ages.get("Sana") ?? 0)
if let some(age) = ages.get("Ali") { print(age + 1) }
print(match ages.get("Omar") { some(a) => "{a}", none => "unknown" })
```

### This `Result` is not used

A call may have failed and nobody looked. Pass the error on with `?`, look at it with `match`, or write `_ = call()` if it really does not matter.

### Expected `Float`, found `Int`

Numbers never change their kind by themselves: `n.to_float()`, `x.to_int()`, or write `2.0` instead of `2`.

### Cannot change it: it does not change

`let` is for values that stay. Write `var`. For a parameter write `mut` in the function and at the call.

### This `match` does not cover

A case is missing; the message names it. `_ => ...` takes everything else, but then nobody tells you when a new variant comes.

### This program is not allowed to

It wants to read, write, connect, listen, or start something. The message names the option, for example `--allow-read=data`. Give the narrowest one that works.

### It is not clear what belongs to

`a ?? 1 >= 2` and `-5.abs()` can be read in two ways. Add parentheses for the one that you mean.

### This request needs more than it may use

`this request needs more memory than it may use`, or `the database worked longer`: a [limit of the server](backend.md#limits) was reached. First look whether the program really needs so much; then raise the limit.

## Coming from another language

The compiler knows more than a hundred habits and tells you how it is written here. The most common:

| You write | From | Here |
|---|---|---|
| `x = 5` | Python | `let x = 5`, or `var` if it changes |
| `def f(x):` / `function f(x)` | Python, JavaScript | `fn f(x: Int) -> Int { ... }` |
| `None`, `null`, `undefined` | all | `none`, and the type is `Int?` |
| `try` / `except` / `catch` | all | `Result`, `?`, `match` |
| `raise`, `throw` | all | `return fail("why")` |
| `f"{x}"`, `` `${x}` `` | Python, JavaScript | `"{x}"` |
| `len(x)`, `x.length` | Python, JavaScript | `x.len()` |
| `x in items` | Python | `items.contains(x)`, `map.has(key)` |
| `for i in range(5)` | Python | `for i in 0..5` |
| `for i in 0..=5` | Rust | `for i in 0..6` |
| `items[1:3]`, `items[1..3]` | Python, Rust | `items.slice(1, 3)` |
| `", ".join(items)` | Python | the same |
| `items.join(", ")` | JavaScript, Rust | `", ".join(items)` |
| `sum(items)` | Python | `math.sum(items)` |
| `x => x + 1`, `lambda x: x + 1`, `\|x\| x + 1` | JavaScript, Python, Rust | `fn(x) { x + 1 }` |
| `a ? b : c` | JavaScript, C | `if a { b } else { c }` |
| `&&`, `\|\|`, `!` | many | `and`, `or`, `not` |
| `i++` | many | `i += 1` |
| `class Point` | many | `struct Point { x: Int }` |
| `interface` | TypeScript, Go, Java | `trait` |
| `switch` | many | `match` |
| `async` / `await` | many | [tasks](concurrency.md) |
| `x.unwrap_or(0)` | Rust | `x ?? 0` |
| `(a, b)` | Python, Rust | a `struct` with names |
| `os`, `requests`, `re` | Python | `std.fs` and `std.env`, `std.http`, `std.regex` |

And three differences that no message can show you:

- **Assigning copies.** After `var b = a`, changing `b` never changes `a`. Nothing is shared behind your back.
- **A map is in the order of its keys**, not in the order in which you added them.
- **Text has no `[0]`.** Letters have different sizes: `text.slice(0, 1)`, or `text.chars()`.
