# Web services

`std.server` answers HTTP requests, `std.sqlite` keeps data, `std.crypto` guards passwords. `reed new NAME --api` makes a project with all of it; `examples/notes` is a complete one with accounts and a page in the browser.

## A first service

```reed test
import std.server

fn hello(r: server.Request) -> server.Response {
    server.text("Hello, {r.params["name"]}!")
}

fn routes() -> List[server.Route] {
    [
        server.get("/", fn(_) { server.html("<h1>It works</h1>") }),
        server.get("/hello/:name", hello)
    ]
}

fn main() -> Result[()] { server.serve(8080, routes()) }

test "hello" {
    let r = server.dispatch(routes(), server.request("GET", "/hello/Sana", ""))
    assert_eq(r.body(), "Hello, Sana!")
    assert_eq(server.dispatch(routes(), server.request("GET", "/none", "")).status, 404)
}
```

```text
reed run --allow-serve app.reed
```

`server.dispatch` calls your routes without a network, so a service is tested like any other code.

- `/notes/:id` puts a part of the path into `r.params["id"]`; a last part `*` takes the rest.
- Answer with JSON: `server.reply(json.of(["id": 1]))`. `json.of` takes any value, also your own structs, **with all their fields**.
- `r.query`, `r.form()`, `r.headers`, `r.cookie("name")` and `r.bearer()` read what came in; `r.json()` reads JSON and refuses other content types. `json.to` makes your own type from it, or says what is wrong, for example "age: expected a whole number, found text":

```reed test
import std.json
import std.server

struct NewUser {
    name: Str
    age: Int
    city: Str?
}

fn add(r: server.Request) -> server.Response {
    let read = fn(r: server.Request) -> Result[NewUser] { json.to(r.json()?) }
    match read(r) {
        ok(user) => server.text("hello {user.name}")
        err(e) => server.problem(400, e.message)
    }
}

test "a wrong field is explained" {
    var r = server.request("POST", "/users", r#"{"name":"Sana","age":"30"}"#)
    r.headers = ["content-type": "application/json"]
    assert_eq(add(r).status, 400)
    assert(add(r).body().contains("age: expected a whole number, found text"))
}
```
- `server.text`, `html`, `reply` (JSON), `problem(status, message)`, `redirect`, `empty` and `file(folder, path)` make answers; `.with_status`, `.with_header` and `.with_cookie` change them.

## How it runs

Requests run in parallel on all cores. Each thread has its own copy of all values, so a request can never see a half-changed value of another. It also means that a variable is no place to keep things: **what requests share belongs in the database.**

A panic answers `500` without details, is written to the error output with its place, undoes an open transaction, and the server goes on. A request that computes for some ten seconds is stopped.

## A database

```reed test
import std.sqlite

struct Task {
    id: Int
    title: Str
}

fn prepare(db: sqlite.Db) -> Result[()] {
    db.script("CREATE TABLE IF NOT EXISTS tasks (id INTEGER PRIMARY KEY, title TEXT NOT NULL, done INTEGER NOT NULL DEFAULT 0)")
}

fn add(db: sqlite.Db, title: Str) -> Result[Int] {
    ok(db.execute("INSERT INTO tasks (title) VALUES (?)", [sqlite.text(title)])?.id)
}

fn open_tasks(db: sqlite.Db) -> Result[List[Task]] {
    let rows = db.query("SELECT id, title FROM tasks WHERE done = 0 ORDER BY id", [])?
    ok(rows.map(fn(r) { Task { id: r.int("id") ?? 0, title: r.text("title") ?? "" } }))
}

test "tasks" {
    let db = sqlite.open(":memory:")?
    prepare(db)?
    _ = add(db, "it's; DROP TABLE tasks")?
    assert_eq(open_tasks(db)?.map(fn(t) { t.title }), ["it's; DROP TABLE tasks"])
}
```

**Always write `?` for values**, as here. A value then stays a value, whatever is in it. Never build SQL with `"{name}"`.

A program needs `--allow-read` and `--allow-write` for the folder of the file. `db.transaction(fn() { ... })` keeps all changes or none. Pictures and other bytes are stored with `sqlite.blob(data)` and read with `row.blob("name")`; large files are better kept as files. There is no driver for PostgreSQL or MySQL.

## Files from a form

```reed test
import std.bytes
import std.server

fn save(r: server.Request) -> server.Response {
    let parts = match r.parts() { ok(p) => p, err(e) => return server.problem(400, e.message) }
    let file = parts.find(fn(p) { p.name == "photo" and p.filename.is_some() })
    match file {
        // Look at the data, not at what the visitor says it is.
        some(f) if f.data.starts_with(bytes.from_list([137, 80, 78, 71])) => server.text("a PNG of {f.data.len()} bytes")
        _ => server.problem(422, "send a PNG picture")
    }
}

test "only pictures" {
    let r = server.request("POST", "/", "x")
    assert_eq(save(r).status, 400)
}
```

The page needs `<form method="post" enctype="multipart/form-data">`. Bodies over 1 MB are refused; `server.serve_with` sets `max_body`, at most 64 MB. **Never use `filename` as a path.** Make your own name, for example `crypto.random_token()`, and save with `fs.write_bytes`.

## Something that all requests share

Requests run on several threads with their own copies. For a counter or a cache use [`task.shared`](concurrency.md#shared-values), for everything that must stay the database.

## Messages from other services (webhooks)

```reed test
import std.bytes
import std.crypto

fn is_real(body: bytes.Bytes, signature: Str, key: Str) -> Bool {
    crypto.same(crypto.hmac_sha256(bytes.from_text(key), body).hex(), signature)
}

test "a changed body is noticed" {
    let body = bytes.from_text("paid: 10")
    let good = crypto.hmac_sha256(bytes.from_text("key"), body).hex()
    assert(is_real(body, good, "key"))
    assert(not is_real(bytes.from_text("paid: 99"), good, "key"))
}
```

Give it `r.bytes()`, the body as it came. How the other service writes its signature is in its documentation.

## Accounts

```reed test
import std.crypto

test "a stored password cannot be read" {
    let stored = crypto.hash_password("correct horse battery")?
    assert(stored.starts_with("$argon2id$"))
    assert(crypto.verify_password("correct horse battery", stored))
    assert(not crypto.verify_password("wrong", stored))
}
```

The rules that `examples/notes/src/api.reed` follows, and why:

1. Store only `crypto.hash_password(...)`. It is slow on purpose (Argon2id, 19 MB of memory, 2 passes), so a stolen database is hard to use.
2. A session is `crypto.random_token()` in a cookie made by `.with_cookie`: scripts cannot read it, other sites cannot send it along. The database holds only its `sha256`.
3. The same answer, in the same time, for a wrong name and a wrong password.
4. Count failed tries and refuse after ten.
5. Every query names the user: `WHERE id = ? AND user = ?`.
6. Check every input on the server. Checks in the page are only a convenience.

There is no ready-made module for accounts, because the right rules differ. Start from the example. **Nobody has reviewed this code from outside.** For anything that could hurt people if it leaks, let an expert look first.

## Settings

```reed
import std.env

// Not a constant: `env.get` needs --allow-env, so ask for it in `main`.
fn port(text: Str?) -> Result[Int] {
    match text {
        some(t) => t.to_int().or_fail("PORT must be a number, found \"{t}\"")
        none => ok(8080)
    }
}
print(port(some("9000")))
print(port(none))
print(env.args().len())
```

`env.get("PORT")` reads one setting, `env.load(".env")` a file of them. Keep secrets out of the source and out of Git. `std.log` writes lines with time and level to the error output; it never writes passwords unless you do.

## Asking other servers

`std.http` needs `--allow-net` or, better, `--allow-net=api.example.com`:

```text
let r = http.get("https://api.example.com/items")?
if r.is_ok() { print(r.json()?) }
```

Certificates are always checked. An error means that no answer came; `404` is an answer.

## Going public

SoftReed speaks plain HTTP and listens on `127.0.0.1`, which only your own computer can reach. For real use put a server that speaks HTTPS in front, for example Caddy with two lines:

```text
example.com
reverse_proxy 127.0.0.1:8080
```

Then set `secure: true` for cookies. Behind a proxy `r.address` is the proxy's address, so limit tries by name, or read the header your proxy sets, and only if every request comes through it.

Limits: one request for each connection (the proxy keeps the others open), 512 connections, 16 KB of headers, 1 MB of body unless you set more, 20 seconds to send a request, no WebSockets, no compression.
