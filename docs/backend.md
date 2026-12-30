# Build backend applications

A backend answers the requests of pages, apps and other programs, and keeps the data. In SoftReed it is one program without a framework: `std.server` answers HTTP requests, `std.sqlite` keeps data, `std.crypto` guards passwords. `reed new NAME --api` makes a project with all of it; `examples/notes` is a complete one with accounts and a page in the browser.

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

**Ctrl+C** ends it in peace: no new requests, and running ones have ten seconds to finish. Code after `serve` still runs, for example to say goodbye. A second Ctrl+C ends at once. A service manager does the same with `SIGTERM`.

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

Requests run in parallel, one worker for each core. If all are waiting, for example for another service, more are added, up to 64. Each thread has its own copy of all values, so a request can never see a half-changed value of another. It also means that a variable is no place to keep things: **what requests share belongs in the database.**

A panic answers `500` without details, is written to the error output with its place, undoes an open transaction, and the server goes on. A request that computes for some ten seconds is stopped; so is one that needs too much memory or keeps the database busy for too long ([limits](#limits)).

## A database

```reed test
import std.sqlite

struct Task {
    id: Int
    title: Str
}

// Each step runs once in the life of a database. Add new ones at the end.
const steps: List[Str] = [
    "CREATE TABLE tasks (id INTEGER PRIMARY KEY, title TEXT NOT NULL)",
    "ALTER TABLE tasks ADD COLUMN done INTEGER NOT NULL DEFAULT 0"
]

fn add(db: sqlite.Db, title: Str) -> Result[Int] {
    ok(db.execute("INSERT INTO tasks (title) VALUES (?)", [sqlite.text(title)])?.id)
}

fn open_tasks(db: sqlite.Db) -> Result[List[Task]] {
    let rows = db.query("SELECT id, title FROM tasks WHERE done = 0 ORDER BY id", [])?
    ok(rows.map(fn(r) { Task { id: r.int("id") ?? 0, title: r.text("title") ?? "" } }))
}

test "tasks" {
    let db = sqlite.open(":memory:")?
    _ = db.migrate(steps)?
    _ = add(db, "it's; DROP TABLE tasks")?
    assert_eq(open_tasks(db)?.map(fn(t) { t.title }), ["it's; DROP TABLE tasks"])
}
```

**What is committed stays.** When `execute` or `transaction` has returned `ok`, the change is on the disk, also if the power fails a moment later. That costs about a tenth of a millisecond for each commit on a fast disk, and several on a slow one: put many changes that belong together into one `transaction`. If the end of a transaction fails, for example at a deferred foreign key, everything in it is undone and the error is returned. A transaction that a request began by hand and forgot ends with the request.

**Who can read the file?** On Linux and macOS a new database can only be read by the user who runs the program. A file that exists keeps its rights; for an older one: `chmod 600 data/app.db*`.

**Changing tables.** Call `db.migrate(steps)` when the program starts. It runs the steps that this database has not seen, all or none. Never change or remove a step that somebody has used; the database would not notice.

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

## Answers that come piece by piece

`server.stream` sends an answer while it is made. This one passes on what an AI service writes:

```reed
import std.http
import std.json
import std.server

struct Ai {
    url: Str
    key: Str
}

fn answer(ai: Ai, question: json.Json) -> server.Response {
    server.stream("text/plain", fn(send) {
        match ask(ai, question, send) { ok(_) => (), err(e) => { _ = send("Sorry: {e.message}") } }
    })
}

fn ask(ai: Ai, question: json.Json, send: fn(Str) -> Bool) -> Result[()] {
    var request = http.request("POST", ai.url)
    request.headers = ["authorization": "Bearer {ai.key}", "content-type": "application/json"]
    request.body = question.encode()
    let from = request.open()?
    if not from.is_ok() { return fail("the service answered with {from.status()}") }
    while let some(event) = from.next_event()? {
        // Nobody listens any more: stop asking.
        if not send(event) { break }
    }
    ok()
}
```

- `open()` returns when the answer begins. `next()` gives the next piece as it came, `next_line()` a line, `next_event()` the data of one server-sent event, `rest()` everything that is left.
- `send` says `false` when the visitor has gone or the server stops.
- The page reads it with [`web.stream`](web-apps.md#answers-piece-by-piece-files). `examples/chat` is the whole thing, with a Stop button.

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

**On a Linux server**, let the system start it and start it again after a crash, for example with `/etc/systemd/system/shop.service`:

```text
[Service]
ExecStart=/opt/shop/shop
WorkingDirectory=/opt/shop
User=shop
Restart=on-failure
TimeoutStopSec=15

[Install]
WantedBy=multi-user.target
```

`/opt/shop/shop` is what `reed build --exe` made; its permissions are inside. Then `systemctl enable --now shop`. Copy the database with `sqlite3 shop.db ".backup copy.db"`, not by copying the file while the service runs. **These steps follow the manuals of systemd and Caddy; we have not run a public service this way.**

Then set `secure: true` for cookies. Behind a proxy `r.address` is the proxy's address, so limit tries by name, or read the header your proxy sets, and only if every request comes through it.

## Limits

`server.serve` and `server.serve_with` protect the server against one visitor who asks for too much. You need to do nothing. If your service is different, change what you need:

```reed test
import std.server

fn answer(r: server.Request) -> server.Response { server.text("you asked for {r.path}") }

fn main() -> Result[()] {
    var limits = server.limits()
    limits.request_memory = 1000000000
    limits.database_ms = 60000
    server.serve_limited(server.Options { address: "127.0.0.1", port: 8000, max_body: 100000000 }, limits, answer)
}

test "the usual limits" { assert_eq(server.limits().database_ms, 10000) }
```

| Setting | Usual | When it is reached |
|---|---|---|
| `request_memory` | 256 MB | the request ends, `503` |
| `all_memory` | 1 GB | requests that use more than 1/64 of it end, `503` |
| `database_ms` | 10,000 | the database stops working for this request, `503`; an open transaction is undone |
| `connections` | 512 | whoever has the most gives one up; if nobody has more than you: `503` |
| `per_client` | 64 half requests of one address | `429` |
| `busy_per_client` | 48 requests of one address at work | the others wait for their turn |

The reason and the setting are in the error output, never in the answer. A program cannot catch these stops.

**Behind a proxy all visitors have one address.** Then set `per_client` to the number of `connections` and `busy_per_client` to 64, if only the proxy can reach your service, and limit single visitors in the proxy.

**Waiting for another service** takes a worker each time, and there are 64. If that service is slow, soon nobody gets an answer. Let only some requests wait at the same time (count them with `task.shared`) and give the rest to [work beside the server](concurrency.md#a-server-with-other-work-beside-it).

Other limits: one request for each connection (the proxy keeps the others open), 512 connections, 16 KB of headers, 1 MB of body unless you set more, 20 seconds to send a request, no WebSockets, no compression, at most 64 requests at work at the same time.
