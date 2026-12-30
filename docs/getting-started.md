# Getting started

In a quarter of an hour you write a program, make a project with tests, and build an app with a button. If you have never programmed before, begin with [your first programming language](beginners.md).

## Install

See [install](install.md). Then `reed doctor` tells you whether everything is in place.

## First program

Write this into `hello.reed`:

```reed
let name = "world"
print("Hello, {name}!")
```

```text
reed run hello.reed
```

## A small tour

```reed
// A variable that changes is a `var`.
var scores = ["Ali": 7, "Sana": 9]
scores["Omar"] = 5

fn average(numbers: List[Int]) -> Float? {
    if numbers.is_empty() { return none }
    let sum = numbers.fold(0, fn(a, b) { a + b })
    some(sum.to_float() / numbers.len().to_float())
}

for name, score in scores { print("{name}: {score}") }

match average(scores.values()) {
    some(x) => print("average {x.fixed(1)}")
    none => print("no scores yet")
}
```

Three things to notice: a function says that it may have no result (`Float?`); `match` makes you handle that; and nothing was converted from Int to Float behind your back.

## A project

```text
reed new my-app
cd my-app
reed run
reed test
reed fmt
reed check
```

`src/main.reed` is the program and `src/greeting.reed` a module it imports. `reed.toml` holds the name, the version and what the program may do.

## Files need permission

```text
reed run --allow-read=data report.reed
```

Without the option the program stops and tells you which option it needs.

## An app in Chrome

```text
reed new shop --web
cd shop
reed build
```

Then open `dist/index.html`. Or try code in the browser first:

```text
reed playground
```

This makes `playground.html`. Open it with a double click, choose *App: calculator* and press **Run**. To make your own app see [apps for the browser](web-apps.md); `reed build app.reed` turns a program into a page.

## A web service

```text
reed new service --api
cd service
reed run
```

Then open http://127.0.0.1:8080/items. See the [backend guide](backend.md).

## Next

- [Three small projects](tutorials.md), step by step.
- [Editor, debugger and other tools](tools.md), and [all commands](commands.md).
- `examples/tour.reed` shows most of the language on one page.
- The [specification](spec.md) has every rule, the [library reference](library.md) every function.
- Coming from another language?

| You write | In SoftReed |
|---|---|
| `null`, `None`, `nil` | `none`, and the type is `T?` |
| `try` / `catch` | `match`, or `?` to pass the error on |
| `class` | `struct` with functions inside |
| `x.toString()` | `"{x}"` |
| `arr.append(x)` | `arr.push(x)` on a `var` |
| `a && !b` | `a and not b` |
| `for (i = 0; i < n; i++)` | `for i in 0..n` |
| `dict.get(k, 0)` | `map.get(k) ?? 0` |
