# Changelog

## 1.0.0-rc.1 (not released)

The first version meant to stay. Programs written for 0.2 keep working, except as listed under *Changed*.

**Language:** traits with default functions, for your own and built-in types; pattern alternatives (`1 | 2`) and conditions (`x if x > 9`); types in parentheses, as in `(fn(Int) -> Int)?`; `trait` and `impl`.

**Library:**
- `std.server`: HTTP server with routes, cookies, forms, JSON, files. `std.http`: HTTP and HTTPS client.
- `std.sqlite`: databases with transactions. `std.crypto`: Argon2id password hashes, random tokens, SHA-256.
- `std.task`: functions on several cores. `std.process`: other programs. `std.log`, `std.random`, `std.path`.
- `std.time`: dates in UTC. `std.fs`: `copy`, `rename`, `size`, `is_dir`, `remove_dir`, `walk`. `std.env`: `load` for settings files.
- Lists: `flat_map`, `count`, `take`, `skip`, `chunks`, `unique`, `group_by`.

**Browser:** addresses with history, requests to named servers, timers, your own CSS, pictures and fonts, line charts, dates, messages below fields, whole-screen layouts.

**Tools:** `reed doc`; `reed lsp` and a VS Code extension with errors, completion, hover, definitions, outline, formatting; a debugger (`--break`, `--debug`); packages from folders; `reed new --web` and `--api`; `reed build --out=FILE`; up to 20 mistakes at once instead of only the first syntax error.

**Permissions:** new `--allow-net[=HOST]`, `--allow-serve`, `--allow-run[=PROGRAM]`.

**Changed:**
- `trait Name` and `impl Trait for Type` begin declarations. Variables called `trait` or `impl` still work.
- `[section]` in `reed.toml`: `[dependencies]` is now allowed, others are still refused.
- The program needs crates now and grew from 2.2 to 9 MB. [Why](docs/adr/0015-dependencies.md).

**Fixed, each with a test:**
- A function without `self` in a trait crashed the compiler when it was called. Found by random testing before any release.
- On Windows, a package could not be used from a file outside `src`, because `C:` was taken for the name of a package. Found under Wine before any release.
- The hint for an unmatched bracket now names the line instead of a byte.

**Tested:** 73 Rust tests and 34 tests written in SoftReed, on Linux and as Windows programs under Wine; 61 checks in Google Chrome 159 on Linux; 300,000 damaged programs with two new seeds; 16,000 requests to `examples/notes` without an error or growing memory. **Not tested:** real Windows, see [limitations](docs/known-limitations.md#not-verified).

## 0.2.0-dev (not released)

**New: apps in the browser (experimental).** `std.web` with screens, forms, tables, bar charts and saved data; `reed build` makes one `.html` file; `reed playground` makes a page to write and run code. Decisions 12 to 14, [audit](docs/audit.md).

**Language:** a variant with contents can be used as a function: `names.map(Msg.Name)`.

**Fixed:**
- `reed fmt` refused files without a final line break.
- When a program has errors, warnings are no longer mixed in.

**Tested:** 55 Rust tests, 18 tests written in SoftReed, 38 checks in Google Chrome 159, 450,000 programs, no crash, no hole found.

## 0.1.0-dev (not released)

First working version.

**Language:** `Int`, `Float`, `Bool`, `Str`, `List`, `Map`, `Set`, `T?`, `Result`; structs, enums, methods, generics with `Eq`/`Ord`/`Key`; exhaustive `match`; closures; modules; constants; `mut` parameters; checked integers; value semantics.

**Tools:** `reed run`, `check`, `test`, `fmt`, `new`, `repl`; permissions; VS Code highlighting.

**Library:** core types, `std.env`, `std.fs`, `std.json`, `std.math`, `std.time`.

**Tested:** 45 Rust tests (30 for the language, 12 for the command, 2 with random damage, 1 that runs the code in the documents) and 15 tests written in SoftReed. In extra runs, 450,000 randomly damaged programs caused no crash and no hole in the type checker. All of it passes on Linux, and as Windows programs under Wine.

**Found by the tests while building this version, and fixed:**
- NaN sorted first on some processors and last on others, because its sign bit differs. It now always sorts last.
- A function value such as `fn(x) { x }` with an unknown type was silently treated as returning nothing. It is now an error.
- `Pair[T, T]` of a `Pair` of a `Pair`... could make types double in size with every line and exhaust memory. Such types are now refused.
