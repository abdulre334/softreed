# SoftReed for AI assistants

For SoftReed 1.0.0-rc.9. Give this file to an assistant together with a task. Every `reed` block below is compiled and run by our tests. Full rules: [specification](spec.md); every function: [library](library.md), or `reed doc --std`.

SoftReed is a small, statically typed language. Command `reed`, files `.reed`. **It is not Rust, Go or Python, although parts look alike. If a function is not listed in the library, it does not exist.** Check your answer with `reed check` and `reed test`.

## The rules that assistants get wrong

| Do not write | Write |
|---|---|
| `x.unwrap()`, `x.unwrap_or(0)`, `x.and_then(...)` | `x ?? 0`, `match`, `if let some(v) = x`, or `?` |
| `list.join(",")` | `",".join(list)` |
| `s.trim_end()`, `s.substring(...)` | `s.trim()`, `s.slice(from, to)` |
| `list.drop(1)`, `list.enumerate()`, `list.sum()`, `list.zip(b)` | `list.skip(1)`, `for i, x in list`, `math.sum(list)`, a loop with an index |
| `map.items()`, `map.map(...)`, `map.filter(...)` | `for key, value in map` |
| `"abc"[0]`, `list[-1]` | `"abc".slice(0, 1)`, `list.last()` |
| `x in list`, `map.contains_key(k)` | `list.contains(x)`, `map.has(k)` |
| `for i in 0..=5`, `0..5 step 2` | `for i in 0..6`, a `while` loop |
| `const MAX = 3` | `const max = 3` (only types and variants start with a capital) |
| `(a, b)` tuples | a struct |
| default or named arguments | write every argument in order |
| `Point { x, y }`, `Point { ..p, x: 1 }` | `Point { x: x, y: y }`; or `var q = p` and `q.x = 1` |
| `Red` for a variant | `Color.Red`, also in patterns |
| `&&` `||` `!` `;` `++` `? :` `//` as division | `and` `or` `not`, no `;`, `+= 1`, `if a { b } else { c }`, `/` |
| `"text over\ntwo source lines"` | `r"..."` may span lines; it has no `{...}` in it |
| `|x| x + 1`, `x => x + 1` | `fn(x) { x + 1 }` |
| a closure that changes an outer variable | return the new value, or use `fold` or a loop |
| `try` / `catch`, exceptions, null, `async`, classes, inheritance, type aliases | `Result`, `none`, tasks, structs, enums, traits |
| `??` on a `Result` | `.to_option() ?? value`, or `match` |
| `-5.abs()`, `a ?? 0 >= 2` | `(-5).abs()`, `(a ?? 0) >= 2`: the compiler refuses the unclear form |
| `list[1..3]`, `text[0:2]` | `list.slice(1, 3)`, `text.slice(0, 2)` |

## Values, functions, errors

```reed
struct Order {
    id: Int
    items: List[Str]
    note: Str?

    fn size(self) -> Int { self.items.len() }
    fn add(mut self, item: Str) { self.items.push(item) }
}

enum State {
    Open
    Paid(Int)
}

fn label(s: State) -> Str {
    match s {
        State.Open => "open"
        State.Paid(cents) if cents == 0 => "free"
        State.Paid(cents) => "paid {cents}"
    }
}

// Types of parameters and results are always written. The last expression is the result.
fn read_age(text: Str) -> Result[Int] {
    let age = text.trim().to_int().or_fail("\"{text}\" is not a number")?
    if age < 0 or age > 150 { return fail("{age} is out of range") }
    ok(age)
}

// `let` never changes, `var` does. Assigning copies: `b` and `a` never share changes.
var order = Order { id: 1, items: ["tea"], note: none }
order.add("cup")
print("{order.size()} {label(State.Paid(250))} {order.note ?? "no note"}")
match read_age("200") {
    ok(age) => print(age)
    err(e) => print("error: {e.message}")
}
```

- `Int` overflow, division by zero, and an index out of range stop the program. `Int` and `Float` never mix: `n.to_float()`.
- Text: `"Hello {name}"`; a real brace is `\{`. `.len()` counts characters.
- A `Result` that is ignored does not compile: use it, or write `_ = call()`.
- `?` works only inside a function that returns `Result` or an optional value; also at the top level of a script.

## Collections

```reed
import std.math

var prices = ["tea": 3, "cup": 9]
prices["pot"] = 20
for name, price in prices { print("{name}: {price}") }
print(prices.get("milk") ?? 0)

let numbers = [4, 1, 3]
print(numbers.map(fn(n) { n * 2 }).filter(fn(n) { n > 2 }))
print("{math.sum(numbers)} {numbers.sorted()} {numbers.fold(0, fn(a, b) { a + b })}")
for i, n in numbers { print("{i} {n}") }
var words = ["pear", "fig"]
words.sort_by(fn(a, b) { a.len() < b.len() })
print(", ".join(words))
```

A map is always in the order of its keys.

## Modules, tests, projects

```text
my-app/reed.toml          name, version, allow = ["read=data"]
my-app/src/main.reed      fn main() -> Result[()] { ... ok() }
my-app/src/shop.reed      import shop, then shop.total(...); only `pub` is visible outside
```

```reed
fn double(n: Int) -> Int { n * 2 }
test "doubles" { assert_eq(double(4), 8) }
print(double(1))
```

## Files, JSON, permissions

A program may do nothing outside itself until it is allowed: `reed run --allow-read=data app.reed`, or `allow` in `reed.toml` (`read=F`, `write=F`, `env`, `net=HOST`, `serve`, `run=PROGRAM`).

```reed
import std.json

struct Note {
    title: Str
    stars: Int?
}

let text = r#"[{"title": "a", "stars": 5}, {"title": "b"}]"#
let notes: List[Note] = json.to(json.parse(text)?)?
print(notes.map(fn(n) { n.title }))
print(json.of(notes[0]).encode())
```

`json.to` needs the type written at the variable. The names in the JSON must be the names of the fields. Files: `fs.read_text(path)?`, `fs.write_text(path, text)?`, `fs.list_dir(path)?`, all from `std.fs`.

## A web service with a database

```reed
import std.json
import std.server
import std.sqlite

struct NewItem { name: Str }

const steps = ["CREATE TABLE item (id INTEGER PRIMARY KEY, name TEXT NOT NULL)"]

fn add(db: sqlite.Db, r: server.Request) -> Result[server.Response] {
    let item: NewItem = json.to(r.json()?)?
    let made = db.execute("INSERT INTO item (name) VALUES (?)", [sqlite.text(item.name)])?
    ok(server.reply(json.of(["id": made.id])).with_status(201))
}

fn routes(db: sqlite.Db) -> List[server.Route] {
    [
        server.get("/items/:id", fn(r) { server.text("item {r.params["id"]}") }),
        server.post("/items", fn(r) {
            match add(db, r) { ok(answer) => answer, err(e) => server.problem(400, e.message) }
        })
    ]
}

test "adding" {
    let db = sqlite.open(":memory:")?
    _ = db.migrate(steps)?
    var r = server.request("POST", "/items", r#"{"name": "tea"}"#)
    r.headers = ["content-type": "application/json"]
    assert_eq(server.dispatch(routes(db), r).status, 201)
}
print("start it with server.serve(8080, routes(db)) and --allow-serve")
```

Reading: `db.query("SELECT id, name FROM item WHERE id > ?", [sqlite.int(3)])?` is a `List[sqlite.Row]`; `row.text("name")` is a `Str?` and `row.int("id")` an `Int?`. `server.reply(json.of(list))` answers a list of texts or numbers.

Always `?` and a list of values in SQL, never `"{value}"`. Never put a key or password into the source: `env.load(".env")`.

## An app in the browser

State, a view, and messages. `update` returns the new state. Build with `reed build app.reed`; it makes one `.html` file. There is no HTML, no `document` and no JavaScript in the program; the look is CSS in `app.css` beside the file.

```reed web
import std.web

enum Msg {
    Add
    Name(Str)
}

struct State {
    count: Int
    name: Str
}

fn view(s: State) -> web.Node[Msg] {
    web.page("Counter", [
        web.heading("Hello {s.name}"),
        web.field("Name", s.name, Msg.Name),
        web.button("Clicked {s.count}", Msg.Add)
    ])
}

fn update(old: State, msg: Msg) -> State {
    var s = old
    match msg {
        Msg.Add => s.count += 1
        Msg.Name(text) => s.name = text
    }
    s
}

test "a click counts" { assert_eq(update(State { count: 1, name: "" }, Msg.Add).count, 2) }
fn main() { web.run(State { count: 0, name: "" }, view, update) }
```

Requests to servers, timers and addresses: `web.launch`, see `docs/web-apps.md`. `web.link("Prices", "prices.html")` leads to a page of the same site, `web.link("Reed", "https://example.org")` to another one in a new tab. `web.parameter("q", Msg.Ask)` is a job that reads `?q=...`; `.with_cursor()` on a field puts the cursor there.

## Before you answer

1. Is every function you call in the list of the library?
2. Does every `match` cover every case, with `Type.Variant`?
3. Is every `Result` used?
4. Did you say which `--allow-...` the program needs?
