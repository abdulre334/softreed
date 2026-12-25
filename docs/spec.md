# SoftReed language specification

Version 1.0. This describes what the implementation does today. Every `reed` code block in this file is compiled and run by the test suite, so it cannot drift from the compiler. Things that do not exist yet are in the [roadmap](roadmap.md), not here.

## 1. Source text

- UTF-8, file extension `.reed`. A byte-order mark and a `#!` first line are ignored.
- `//` starts a comment. `///` is the convention for documentation.
- Names use `a-z A-Z 0-9 _`. **Types and enum variants start with a capital letter; everything else starts with a lowercase letter or `_`.** The compiler enforces this, which is also what keeps the grammar unambiguous.
- Reserved words (`trait` and `impl` are only special where a declaration can start): `and break const continue else enum err false fn for if import in let match mut native none not ok or pub return self some struct test true var where while`.

A statement ends at the end of the line. It continues on the next line when the line ends with an operator, `,`, `.` or an open `(` or `[`, or when the next line starts with `.name`. There is no `;`.

## 2. Grammar

`{x}` repeats, `[x]` is optional, `NL` is a line end. Lists allow a trailing comma.

```text
file      = { import | function | struct | enum | trait | impl | const | test | statement }
import    = "import" name { "." name } NL
function  = ["pub"] "fn" name [tparams] "(" [param {"," param}] ")" ["->" type] ["where" bound {"," bound}] block
tparams   = "[" bound {"," bound} "]"
bound     = Type [":" Trait {"+" Trait}]
trait     = ["pub"] "trait" Type "{" { function | function-without-block NL } "}"
impl      = "impl" [tparams] Trait "for" type "{" { function } "}"
Trait     = [name "."] Type
param     = ["mut"] ("self" | name ":" type)
struct    = ["pub"] "struct" Type [tparams] "{" { ["pub"] name ":" type (NL|",") | function } "}"
enum      = ["pub"] "enum" Type [tparams] "{" { Type ["(" type {"," type} ")"] (NL|",") | function } "}"
const     = ["pub"] "const" name [":" type] "=" expr NL
test      = "test" string block

type      = ( [name "."] Type ["[" type {"," type} "]"] | "()" | "(" type ")" ) ["?"]
          | "fn" "(" [type {"," type}] ")" ["->" type]

block     = "{" { statement } "}"
statement = ("let" | "var") name [":" type] "=" expr
          | "_" "=" expr
          | expr ("=" | "+=" | "-=" | "*=" | "/=" | "%=") expr
          | "while" condition block
          | "for" name ["," name] "in" expr [".." expr] block
          | expr
condition = expr | "let" patterns "=" expr
patterns  = pattern {"|" pattern}

expr      = or ["??" expr]
or        = and {"or" and}
and       = not {"and" not}
not       = "not" not | compare
compare   = sum [("==" | "!=" | "<" | "<=" | ">" | ">=") sum]
sum       = product {("+" | "-") product}
product   = unary {("*" | "/" | "%") unary}
unary     = "-" unary | postfix
postfix   = primary { "(" [arg {"," arg}] ")" | "[" expr "]" | "." name | "?" }
arg       = ["mut"] expr
primary   = number | string | "true" | "false" | "none" | name | "self" | Type
          | ("some" | "err") "(" expr ")" | "ok" "(" [expr] ")"
          | [name "."] Type "{" { name ":" expr (NL|",") } "}"
          | "[" [expr {"," expr}] "]" | "[" expr ":" expr {"," expr ":" expr} "]" | "[:]"
          | "(" expr ")" | "()" | block
          | "if" condition block ["else" (block | if)]
          | "match" expr "{" { patterns ["if" expr] "=>" (expr | assignment) (NL|",") } "}"
          | "fn" "(" [name [":" type] {"," ...}] ")" ["->" type] block
          | "return" [expr] | "break" | "continue"
pattern   = "_" | name | ["-"] number | string | "true" | "false"
          | "none" | ("some" | "ok" | "err") "(" patterns ")"
          | [name "."] Type "." Type ["(" patterns {"," patterns} ")"]
```

Limits, so that hostile input cannot exhaust the compiler: 200 open brackets, 250 levels of nested syntax, 1,000 operators or calls in one chain, 8 levels of strings inside strings.

## 3. Values and types

| Type | Meaning |
|---|---|
| `Int` | 64-bit signed whole number |
| `Float` | 64-bit IEEE 754 number |
| `Bool` | `true` or `false` |
| `Str` | UTF-8 text |
| `()` | nothing |
| `List[T]` | items in order |
| `Map[K, V]` | keys and values, always in key order |
| `Set[T]` | distinct items, always in order |
| `T?` | `some(value)` or `none`; short for `Option[T]` |
| `Result[T, E]` | `ok(value)` or `err(error)`; `Result[T]` means `Result[T, Error]` |
| `fn(A) -> B` | a function |

There is no null and no "any" type.

**No value is ever converted silently.** Numbers do not mix, text does not become a number, and only `Bool` is a condition.

```reed
let count = 3
let price = 2.5
print(count.to_float() * price)
print("{count} items")
```

```reed reject
print(3 * 2.5)
```

```reed reject
let items = [1]
if items.len() { print("some") }
```

### Numbers

`Int` operations that leave the 64-bit range **stop the program** in every build; they never wrap. `/` drops the remainder toward zero and `%` takes the sign of the left side; `.modulo()` gives the never-negative kind. Dividing an Int by zero stops the program. `wrapping_add`, `wrapping_sub` and `wrapping_mul` wrap on purpose. `Float` follows IEEE 754, so `1.0 / 0.0` is `inf` and NaN is not equal to itself. When sorting, NaN goes last.

### Text

`"..."` replaces `{expression}` by its value. Escapes: `\n \t \r \0 \\ \" \{ \} \u{1F600}`. `r"..."` and `r#"..."#` take everything literally, over several lines too. `Str` cannot be indexed with `[ ]`, because characters differ in size; use `.slice(from, to)`, `.chars()` or a `for` loop. `.len()` counts Unicode scalar values, not what a reader may see as one symbol.

```reed
let name = "Sana"
print("Hello, {name}! {"nested {1 + 1}"}")
print(r"C:\new\folder")
for c in "añ" { print(c) }
```

### Equality and order

`==` compares contents, for every type except functions. `<` works on `Int`, `Float` and `Str` (by code point). Comparisons do not chain.

## 4. Variables

`let` names a value that does not change, `var` one that does. Every variable needs a starting value. A name cannot be declared twice in the same block, but an inner block may reuse it. Unused variables give a warning; start the name with `_` to silence it.

```reed
let limit = 3
var total = 0
for i in 0..limit { total += i }
print(total)
```

```reed reject
let x = 1
x = 2
```

`const` is a fixed value for the whole file, made of literals, operators and earlier constants. There are no global variables: a function sees its parameters and constants, never the variables of the script around it.

## 5. Memory model

**Everything is a value.** Assigning, passing, returning or capturing a value behaves like making a copy, so changing one variable can never change another.

```reed
let a = [1, 2]
var b = a
b.push(3)
print(a)
print(b)
```

Copies are cheap: the contents are shared until one side changes them (copy-on-write). Because no value can contain itself, reference counting frees everything as soon as it is no longer used; there is no garbage-collection pause and no cycle that could leak. What this costs is described in [ADR 3](adr/0003-value-semantics.md).

To let a function change the caller's variable, both sides say `mut`:

```reed
fn add_bonus(mut scores: List[Int], bonus: Int) {
    for i in 0..scores.len() { scores[i] += bonus }
}

var scores = [10, 20]
add_bonus(mut scores, 5)
print(scores)
```

A `mut` argument must be a `var`, or a field or item of one. The value moves into the function and back out when it returns. Plain arguments are computed first, from left to right; then the `mut` ones are lent. The same variable cannot be lent twice in one call.

## 6. Functions

Parameter and result types are always written. The last expression is the result; `return` leaves early.

```reed
fn largest[T: Ord](items: List[T]) -> T? {
    var best = items.first()?
    for item in items {
        if item > best { best = item }
    }
    some(best)
}

print(largest([3, 9, 4]))
```

Type parameters can have bounds: `Eq` (`==`), `Ord` (`<`), `Key` (usable as a map key or set item; not `Float`, not functions), and your own [traits](#8-traits). `[T: Ord + Shape]` asks for two. Without a bound a function can only pass such values around.

Function values are written `fn(x) { x * 2 }`. Their types are usually inferred. They keep their own copy of the outer variables they use and cannot change them.

```reed
let factor = 10
print([1, 2, 3].map(fn(n) { n * factor }))
```

## 7. Structs and enums

```reed
struct Account {
    owner: Str
    balance: Int

    fn open(owner: Str) -> Account { Account { owner: owner, balance: 0 } }
    fn deposit(mut self, amount: Int) { self.balance += amount }
}

enum Payment {
    Cash(Int)
    Card(Str, Int)
    Free
}

var account = Account.open("Sana")
let payment = Payment.Card("1234", 50)
match payment {
    Payment.Cash(amount) => account.deposit(amount)
    Payment.Card(_, amount) => account.deposit(amount)
    Payment.Free => print("nothing to pay")
}
print(account)
```

A variant with contents can also be used as a function: `[1, 2].map(Payment.Cash)`.

A method that changes its value declares `mut self`. Fields are computed in the order written. There is no inheritance.

`match` must cover every case, including nested ones. The compiler names a missing case, and warns about one that can never be reached.

```reed reject
fn name(value: Int?) -> Str {
    match value { some(0) => "zero", none => "nothing" }
}
```

A pattern may list alternatives with `|`; such a pattern cannot give names to values. A condition after `if` limits a case. A case with a condition does not count when the compiler checks that every value is covered, because the condition may be false.

```reed
fn size(n: Int) -> Str {
    match n {
        0 => "nothing"
        1 | 2 | 3 => "a few"
        x if x < 0 => "less than nothing"
        _ => "many"
    }
}
print([0, 2, -5, 100].map(size))
```

## 8. Traits

A trait names functions that several types have. `impl Trait for Type` supplies them. A function with a body in the trait is used by every type that does not write its own.

```reed
trait Shape {
    fn area(self) -> Float
    fn describe(self) -> Str { "area {self.area().fixed(1)}" }
}

struct Square { side: Float }
struct Circle { radius: Float }

impl Shape for Square { fn area(self) -> Float { self.side * self.side } }
impl Shape for Circle { fn area(self) -> Float { 3.14159 * self.radius * self.radius } }

// A list of shapes has an area too.
impl[T: Shape] Shape for List[T] {
    fn area(self) -> Float { self.fold(0.0, fn(sum, s) { sum + s.area() }) }
}

fn report[T: Shape](title: Str, shape: T) { print("{title}: {shape.describe()}") }

report("one", Square { side: 2.0 })
report("many", [Circle { radius: 1.0 }, Circle { radius: 2.0 }])
```

Rules:

- Every function starts with `self` or `mut self`. `Self` stands for the type itself.
- An impl must look exactly like the trait, and must cover a whole type: `for List[T]`, not `for List[Int]`.
- It belongs in the module of the trait or of the type. So two libraries can never disagree about what `Shape for Square` means.
- Built-in types can have traits too: `impl Shape for Int { ... }`.
- A type that has a trait can be used wherever its bound asks for it. There is no type "any Shape": a list holds one type. For a mixed list use an enum.

```reed reject
trait Shape { fn area(self) -> Float }
fn total[T: Shape](items: List[T]) -> Float { items.fold(0.0, fn(t, s) { t + s.area() }) }
print(total(["not a shape"]))
```

## 9. Control flow

`if`, `match` and blocks are expressions. `for` loops over a range (`a..b`, without `b`), a `List`, `Set` or `Str`; with two names over a `List` (index, item) or a `Map` (key, value). It works on the value as it was when the loop began. `if let` and `while let` run while a pattern matches.

```reed
let ages = ["Ali": 31, "Sana": 28]
for name, age in ages {
    let group = if age > 30 { "over 30" } else { "30 or under" }
    print("{name}: {group}")
}
if let some(age) = ages.get("Ali") { print(age) }
```

## 10. Errors

There are two kinds, and they never mix.

**Expected problems** (a missing file, bad input) are values of type `Result`, or `none`. `?` takes the value out, or returns the problem to the caller. `??` supplies a fallback for `none`. Ignoring a `Result` is a compile error; `_ = ...` ignores it visibly.

```reed
fn parse_port(text: Str) -> Result[Int] {
    let port = text.to_int().or_fail("\"{text}\" is not a number")?
    if port < 1 or port > 65535 { return fail("port {port} is out of range") }
    ok(port)
}

print(parse_port("8080"))
match parse_port("99999") {
    ok(port) => print(port)
    err(e) => print(e.message)
}
print("x".to_int() ?? 80)
```

```reed reject
fn save() -> Result[()] { ok() }
save()
```

**Bugs** (an index out of range, overflow, `panic`, a failed `assert`) stop the program with a message and the list of calls. They cannot be caught.

If `main` returns `err`, or `?` fails at the top level of a script, the message goes to the error output.

| Exit code | Meaning |
|---|---|
| 0 | success |
| 1 | the program returned an error, or did not compile |
| 2 | wrong use of the command line |
| 101 | the program stopped because of a bug |

## 11. Modules

Each file is a module. `import util.text` loads `util/text.reed`, starting from the project's `src` folder, or from the folder of the file you run; it is then used as `text.name`. Only `pub` items are visible outside. A struct with a private field can only be created by its own module. Modules may import each other. Importing never runs code: only the file being run may have statements outside functions. Spelling must match the file name exactly, on Windows as well.

`std.*` modules are built in; see the [library reference](library.md). Code of other projects comes in as a [package](packages.md).

## 12. Programs and tests

Browser apps are described in [web-apps.md](web-apps.md).

The file being run has either `fn main()` (returning nothing or `Result[()]`) or top-level statements. `test "name" { ... }` blocks run only with `reed test`, each on its own.

```reed
fn double(n: Int) -> Int { n * 2 }

test "doubles" { assert_eq(double(4), 8) }
print(double(2))
```

## 13. Tasks

`task.map` and `task.all` from `std.task` call functions on several processor cores. A task gets copies of the values it uses and gives back a copy of its result, so two tasks can never change the same value: there are no locks and no data races. A panic in a task stops the others and the caller.

```reed
import std.task
print(task.map([1, 2, 3], fn(n) { n * n }))
```

There is no `async`. Channels, shared values, time limits and stopping are in the [guide](concurrency.md); a server handles its requests in parallel by itself.

## 14. Permissions

A program may not read or write files, read environment variables, use the network or start programs unless whoever runs it allows it. See the [security model](security-model.md).
