# Three small projects

Each takes a quarter of an hour. Do the [getting-started guide](getting-started.md) first.

## 1. A word counter for the terminal

```text
reed new words
cd words
```

Put this into `src/main.reed`, and delete `src/greeting.reed`:

```reed test
import std.env
import std.fs

struct Count {
    word: Str
    times: Int
}

fn count(text: Str) -> List[Count] {
    let clean = text.lower().chars().map(fn(c) { if ".,;:!?()\"".contains(c) { " " } else { c } })
    var out: List[Count] = []
    for word, all in "".join(clean).words().group_by(fn(w) { w }) {
        out.push(Count { word: word, times: all.len() })
    }
    out.sort_by(fn(a, b) { a.times > b.times })
    out
}

fn main() -> Result[()] {
    let file = env.args().first().or_fail("usage: reed run FILE")?
    for c in count(fs.read_text(file)?).take(10) { print("{"{c.times}".pad_left(5, " ")}  {c.word}") }
    ok()
}

test "counting ignores case and punctuation" {
    assert_eq(count("The cat. The dog!"), [
        Count { word: "the", times: 2 }, Count { word: "cat", times: 1 }, Count { word: "dog", times: 1 }
    ])
}
```

```text
reed test
reed run --allow-read notes.txt
```

What to notice: without `--allow-read` the program stops and says what is missing. `?` hands an error to the caller; `main` prints it. Now try: count letters instead of words.

## 2. A shopping list in the browser

```text
reed new shopping --web
cd shopping
```

`src/main.reed`:

```reed web
import std.json
import std.web

struct Item {
    name: Str
    done: Bool
}

struct State {
    draft: Str
    items: List[Item]
}

enum Msg {
    Draft(Str)
    Add
    Done(Int, Bool)
    Clean
}

fn update(old: State, msg: Msg) -> State {
    var s = old
    match msg {
        Msg.Draft(text) => s.draft = text
        Msg.Add => {
            if s.draft.trim() != "" { s.items.push(Item { name: s.draft.trim(), done: false }) }
            s.draft = ""
        }
        Msg.Done(i, yes) => s.items[i].done = yes
        Msg.Clean => s.items = s.items.filter(fn(i) { not i.done })
    }
    web.save("items", write(s.items))
    s
}

fn write(items: List[Item]) -> Str {
    json.Json.Array(items.map(fn(i) { json.Json.Object(["name": json.Json.Text(i.name), "done": json.Json.Bool(i.done)]) })).encode()
}

fn read(text: Str) -> List[Item] {
    let list = match json.parse(text) { ok(j) => j.items() ?? [], err(_) => [] }
    list.map(fn(j) { Item { name: (j.get("name") ?? json.Json.Null).text() ?? "", done: j.get("done") == some(json.Json.Bool(true)) } })
}

fn view(s: State) -> web.Node[Msg] {
    var rows: List[web.Node[Msg]] = []
    for i, item in s.items { rows.push(web.checkbox(item.name, item.done, fn(yes) { Msg.Done(i, yes) })) }
    web.page("Shopping", [
        web.heading("Shopping"),
        web.form([web.field("What do we need?", s.draft, Msg.Draft)], "Add", Msg.Add),
        if rows.is_empty() { web.note("Nothing on the list.") } else { web.card(rows) },
        web.button_as(web.Look.Quiet, "Remove what is done", Msg.Clean)
    ])
}

fn main() { web.run(State { draft: "", items: read(web.load("items") ?? "[]") }, view, update) }
```

```text
reed build
```

Open `dist/index.html`. Reload it: the list is still there. What to notice: nothing in the program touches the page; `view` says what it should look like. Now try: show how many items are left, with `web.stat`.

## 3. The same list for the whole family

A list on one computer does not help the others. This service keeps it in a database:

```text
reed new family --api
cd family
reed run
```

Open http://127.0.0.1:8080/items. The template already stores and lists items. Add this route to `routes` in `src/api.reed`, and the function above it:

```reed test
import std.server
import std.sqlite

fn remove(db: sqlite.Db, r: server.Request) -> server.Response {
    let id = r.params["id"].to_int() ?? 0
    match db.execute("DELETE FROM items WHERE id = ?", [sqlite.int(id)]) {
        ok(c) => if c.rows == 0 { server.problem(404, "no such item") } else { server.empty(204) }
        err(_) => server.problem(500, "something went wrong")
    }
}

test "remove" {
    let db = sqlite.open(":memory:")?
    db.script("CREATE TABLE items (id INTEGER PRIMARY KEY, name TEXT); INSERT INTO items VALUES (7, 'Tea')")?
    let routes = [server.delete("/items/:id", fn(r) { remove(db, r) })]
    assert_eq(server.dispatch(routes, server.request("DELETE", "/items/7", "")).status, 204)
    assert_eq(server.dispatch(routes, server.request("DELETE", "/items/7", "")).status, 404)
}
```

Who may remove things? Right now, everybody who can reach the service. `examples/notes` adds accounts and a page; the [backend guide](backend.md) explains each step.
