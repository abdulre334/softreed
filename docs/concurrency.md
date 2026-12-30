# Several things at the same time

`std.task` runs functions on several processor cores. Three rules make it safe:

1. A task gets **copies** of the values it uses, and gives back a copy of its result. Two tasks can never change the same value.
2. A task **cannot outlive** the call that started it. When `task.all` returns, all its tasks are done.
3. A mistake is **never lost**. If a task panics, the others are stopped and the caller panics.

There is no `async` and no `await`: every function can be used in a task, and every function can wait. Why: [decision 20](adr/0020-channels-and-limits.md).

## Which function?

| You want | Write |
|---|---|
| the same work for every item | `task.map(items, fn(x) { ... })` |
| several different jobs | `task.all([fn() { ... }, fn() { ... }])` |
| jobs that can fail; stop at the first error | `task.try_all([...])` |
| the first answer of several | `task.race([...])` |
| not longer than some time | `task.within(500, fn() { ... })` |
| tasks that talk while they run | `task.channel(10)` |
| one value for all | `task.shared(0)` |

```reed test
import std.task
import std.time

fn price(shop: Str) -> Result[Int] {
    time.sleep(10)
    if shop == "" { fail("no name") } else { ok(shop.len() * 100) }
}

test "ask all shops at once" {
    let shops = ["Tea House", "Corner"]
    assert_eq(task.try_all(shops.map(fn(s) { fn() { price(s) } }))?, [900, 600])
    // One second at most; `none` if nothing came.
    assert_eq(task.within(1000, fn() { price("Corner") }).is_some(), true)
}
```

A stopped task ends at its next step: in a calculation, in `time.sleep`, or while it waits for a channel. A network request ends at the time limit of `within`; another program that `process.run` started runs to its end first.

## A server with other work beside it

A service often has work that no visitor asks for: sending what waits in a table, asking another service again. Run it beside the server:

```reed test
import std.server
import std.task
import std.time

fn answer(_: server.Request) -> server.Response { server.text("hello") }

fn work() -> Result[()] {
    while true {
        // What waits stands in the database, so that nothing is lost at a restart.
        time.sleep(1000)
    }
}

fn main() -> Result[()] {
    let serve = fn() { server.serve(8000, [server.get("/", answer)]) }
    task.race([serve, work]).expect("one of them ends")
}

test "the page" { assert_eq(answer(server.request("GET", "/", "")).body(), "hello") }
```

`race` stops the others as soon as one ends: at Ctrl+C the server finishes its requests and ends, and the loop with it; if the loop fails or panics, the server ends too. Several servers in one program work the same way. A server cannot start inside a request.

In such a loop write with `std.log` or `eprint`: what a task prints with `print` is only shown when it ends.

## Channels

A channel is a queue. Each value reaches one receiver.

```reed test
import std.task

test "one reads, three work" {
    let lines: task.Channel[Str] = task.channel(100)
    let words = task.shared(0)
    let worker = fn() {
        lines.each(fn(line) { _ = words.update(fn(n) { n + line.words().len() }) })
    }
    _ = task.all([worker, worker, worker, fn() {
        for i in 0..50 { _ = lines.send("line number {i}") }
        lines.close()
    }])
    assert_eq(words.get(), 150)
}
```

- `send` waits while the channel is full, and gives `false` if it is closed.
- `receive` waits for a value, and gives `none` when the channel is closed and empty. `each` does that in a loop.
- **Close the channel** when nothing more comes. If you forget, all tasks wait for each other; SoftReed notices that and stops with a message instead of hanging. Inside a server it cannot notice, because new requests may always come.

## Shared values

`task.shared(value)` holds one value for several tasks, or for all requests of a server. `get` gives a copy, `set` replaces it, `update(fn(old) { new })` changes it without losing what others do at the same time. The function may be called more than once, so it should only compute.

It is in memory: after a restart it is gone. What must stay belongs into a database.

## Limits

- At most 64 tasks run at once (more on computers with more cores); the rest wait for their turn. Tasks that all wait for a channel can therefore block others that have not started.
- Tasks inside tasks: three levels run at the same time, deeper ones one after the other. `within` refuses there, because it could not keep its promise.
- Copies cost time. Give a task what it needs, not everything.
- In a browser app jobs run one after the other, and there is no `within`.
