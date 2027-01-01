<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="brand/logo-dark.svg">
    <img src="brand/logo.svg" alt="SoftReed" width="420">
  </picture>
</p>

<p align="center">One small language for programs, web apps and services.</p>

SoftReed is a statically typed, memory-safe programming language. One program, `reed`, runs, checks, tests, formats, documents and debugs your code, turns it into a page for the browser, and serves it as a web service with a database.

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

## Why

- **Values never share changes.** Changing `b` never changes `a`. No borrow checker, no garbage-collection pauses, no data races.
- **Problems are visible.** `Int?` may be missing, `Result[Int]` may have failed, and ignoring either is a compile error. There is no null and there are no exceptions.
- **No silent surprises.** Numbers do not convert or overflow silently. `match` must cover every case.
- **Nothing without permission.** Files, network, other programs and settings are closed until you open them.
- **The same language on both sides.** `reed build` makes one `.html` file; `std.server` answers it.

## Status: 0.1.0, the first public version

**[Download it](https://softreed.netlify.app/download)** for Windows and Linux, or [try it in the browser](https://softreed.netlify.app/playground). Released on 1 January 2027 ([how versions are counted](docs/versions.md)). Please read before you build on it:

- **Nobody outside the project has reviewed its security.** Do not trust it with data that could hurt people.
- It is an interpreter: about as fast as Python in some of our [benchmarks](docs/benchmarks.md), two to three times slower in others.
- All [known limitations](docs/known-limitations.md) are written down.

## Start

[Install it](docs/install.md), then:

```text
reed new hello
cd hello
reed run
```

| Command | |
|---|---|
| `reed run [file]` | run a file or the project in this folder; `--break=LINE` debugs it, F5 in VS Code too |
| `reed check` | find mistakes without running |
| `reed lint` | look for risks and leftovers |
| `reed test` | run the `test` blocks |
| `reed fmt` | format code |
| `reed new <name>` | start a project; `--web`, `--api`, `--cli`, `--lib`, `--full`, `--ai`, `--files` choose [what kind](docs/commands.md#kinds-of-projects) |
| `reed build [file]` | make a web page from a program; `--exe` makes a program that runs without `reed` |
| `reed add <address>` | use a package from Git or a folder; `reed fetch` gets all of them, `reed update` newer versions |
| `reed doc` | documentation from comments |
| `reed repl` | try code line by line |
| `reed playground` | make a page to write and run code in the browser |
| `reed doctor` | look for problems of the installation and the project |
| `reed upgrade` | another version of SoftReed, and back |
| `reed vscode` | the extension for VS Code |
| `reed lsp` | language server for editors; [extension for VS Code](docs/install.md#vs-code) |

## Examples

| | |
|---|---|
| [`examples/portfolio`](examples/portfolio) | a responsive site with its own design, pictures, fonts and addresses |
| [`examples/web/calculator.reed`](examples/web/calculator.reed) | the smallest useful app |
| [`examples/web/expenses.reed`](examples/web/expenses.reed) | a dashboard that keeps its data |
| [`examples/web/signup_form.reed`](examples/web/signup_form.reed) | a form that checks its input |
| [`examples/chat`](examples/chat) | a chat with an AI service whose answers appear while they are written; the key stays on the server |
| [`examples/weather`](examples/weather) | live data from a public service |
| [`examples/notes`](examples/notes) | a service with accounts, SQLite and its own page |
| [`examples/payments`](examples/payments) | a shop with Stripe Checkout in test mode, and the report of the attacks on it. Not for real money |
| [`examples/files/sales.reed`](examples/files/sales.reed) | reads many CSV files, writes a report |
| [`examples/tour.reed`](examples/tour.reed) | most of the language on one page |

## Documents

**Learn:** [Your first programming language](docs/beginners.md) · [Install](docs/install.md) · [Getting started](docs/getting-started.md) · [Three small projects](docs/tutorials.md) · [Browser applications](docs/web-apps.md) · [Backend applications](docs/backend.md) · [Built-in testing](docs/testing.md) · [Several things at once](docs/concurrency.md) · [All commands](docs/commands.md) · [Packages](docs/packages.md)

**Look up:** [Syntax](docs/syntax.md) · [Specification](docs/spec.md) · [Standard library](docs/library.md) · [What works today](docs/features.md) · [Limitations](docs/known-limitations.md) · [How it is tested](docs/quality.md) · [Security model](docs/security-model.md) · [Next to other languages](docs/comparison.md) · [Versions and compatibility](docs/versions.md) · [What is in 0.1.0](docs/release-notes.md)

**Take part:** [Contributing](CONTRIBUTING.md) · [How it works inside](docs/architecture.md) · [Decisions](docs/decisions.md) · [Roadmap](docs/roadmap.md) · [Brand](brand/README.md) · [Security](SECURITY.md)

**For the people who make releases:** [internal reports](docs/internal) about the builds before 0.1.0: tests, audits, checklists.

## Licence

Your choice of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE). The program contains other people's work: [THIRD-PARTY.txt](THIRD-PARTY.txt).
