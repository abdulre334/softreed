# SoftReed

A small, statically typed programming language for tools and automation you can trust. *(Working name, 0.1.0-dev, not yet released.)*

```reed
struct Task {
    title: Str
    minutes: Int
}

fn parse_task(line: Str) -> Result[Task] {
    let parts = line.split(":")
    if parts.len() != 2 { return fail("expected `title: minutes`, found \"{line}\"") }
    let minutes = parts[1].trim().to_int().or_fail("\"{parts[1].trim()}\" is not a number")?
    ok(Task { title: parts[0].trim(), minutes: minutes })
}

var total = 0
for line in ["write docs: 45", "review: 20", "lunch"] {
    match parse_task(line) {
        ok(task) => total += task.minutes
        err(e) => print("skipped: {e.message}")
    }
}
print("{total} minutes")
```

**You can tell what a line does by reading that line.**

- **Values never share changes.** Changing `b` never changes `a`. No borrow checker, no garbage-collection pauses.
- **Problems are visible.** `Int?` may be missing, `Result[Int]` may have failed, and ignoring either is a compile error. There is no null and there are no exceptions.
- **No silent surprises.** Numbers do not convert or overflow silently. `match` must cover every case.
- **Nothing without permission.** A program cannot read or write a file unless you allow it.
- **Real apps in Chrome** (experimental). `reed build` turns a program into one `.html` file: screens, buttons, forms, tables, charts, saved data. [How](docs/web-apps.md)
- **One small program**: runner, checker, tests, formatter, prompt and playground in 2.2 MB. No dependencies.

## Honest status

This is an early version of a new language. It works and is tested, but **do not build anything important on it yet**: the language can still change, it is slower than Python in most of our [benchmarks](docs/benchmarks.md), it has no network, no packages and no editor support beyond highlighting. See [known limitations](docs/known-limitations.md).

## Try it

```text
cargo build --release
target/release/reed run examples/tour.reed
```

The [getting-started guide](docs/getting-started.md) covers Windows step by step.

| Command | |
|---|---|
| `reed run [file]` | run a file or the project in this folder |
| `reed check` | find mistakes without running |
| `reed test` | run the `test` blocks |
| `reed fmt` | format code |
| `reed new <name>` | start a project |
| `reed repl` | try code line by line |
| `reed build [file]` | make a web page from a program |
| `reed playground` | make a page to write and run code in the browser |

## Documents

[Getting started](docs/getting-started.md) · [Specification](docs/spec.md) · [Browser apps](docs/web-apps.md) · [Library](docs/library.md) · [Design report](docs/design-report.md) · [Decisions](docs/adr) · [Architecture](docs/architecture.md) · [Audit](docs/audit.md) · [Security model](docs/security-model.md) · [Roadmap and estimates](docs/roadmap.md) · [Limitations](docs/known-limitations.md) · [Compatibility](docs/compatibility.md) · [Changelog](CHANGELOG.md) · [Contributing](CONTRIBUTING.md)

## Licence

Your choice of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE).
