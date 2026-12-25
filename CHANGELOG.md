# Changelog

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
