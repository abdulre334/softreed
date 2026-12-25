# Getting started

## Install

**Windows, from the ready-made program.** Put `reed.exe` in a folder of your choice, for example `C:\Tools\reed`. Open *Edit environment variables for your account*, choose `Path`, then *New*, and enter that folder. Open a new terminal and type:

```text
reed version
```

Windows may warn about an unknown program, because the file is not signed. If you prefer not to trust it, build it yourself.

**Build it yourself (Windows, Linux, macOS).** Install Rust 1.80 or newer from https://rustup.rs. On Windows the installer also asks for the free Visual Studio Build Tools (C++ part, several GB). To avoid them, choose *customize* and the host `x86_64-pc-windows-gnu`. Then, in the project folder:

```text
cargo build --release
```

The program is `target\release\reed.exe` (or `target/release/reed`). Nothing is downloaded: there are no dependencies. Run the tests with `cargo test --release`.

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
reed playground
```

This makes `playground.html`. Open it with a double click, choose *App: calculator* and press **Run**. To make your own app see [apps for the browser](web-apps.md); `reed build app.reed` turns a program into a page.

## Next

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
