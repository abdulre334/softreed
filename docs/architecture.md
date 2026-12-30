# How SoftReed works inside

SoftReed is written in **Rust**. The compiler, the machine that runs programs, the server, the debugger and the tools are one Rust program, `reed`. The same Rust code, compiled to WebAssembly, runs apps and the playground in the browser. Most of the standard library is written in SoftReed.

Rust was chosen because it gives a fast program without a runtime to install, and because the compiler of Rust rules out whole classes of mistakes with memory. SoftReed itself does not look or feel like Rust: there is no borrow checker, and values are simply copied when needed.

## From text to a running program

```text
text --lexer--> tokens --parser--> syntax tree --check--> typed tree (HIR) --codegen--> bytecode --> VM
```

| File | Job |
|---|---|
| `diag.rs` | Source files, positions, error messages |
| `lexer.rs` | Text to tokens. Decides which line ends matter |
| `ast.rs`, `parser.rs` | Hand-written recursive descent. Enforces the nesting limits that protect all later stages |
| `types.rs` | Types and unification |
| `check.rs` | Names, types and rules. The only stage that rejects a program for its meaning |
| `exhaustive.rs` | Does a `match` cover everything? |
| `hir.rs` | The typed tree: **the interface for every back end** |
| `codegen.rs` | Typed tree to bytecode |
| `value.rs`, `vm.rs` | Values and the machine |
| `natives.rs` | Functions the library declares as `native fn`. With `system.rs` the only code that touches the outside world. `Host` holds what a program may use, so a browser can supply its own |
| `driver.rs` | Finds modules, runs the stages, reads `reed.toml` |
| `fmt.rs`, `repl.rs`, `main.rs` | Formatter, prompt, command |
| `system.rs` | Native functions that need an operating system: HTTP client, SQLite, processes, cryptography. In the browser build each of them stops with a message |
| `server.rs` | The HTTP server: one thread reads and writes each connection, a few workers with their own VM run the program |
| `task.rs` | Threads, channels, shared values, stopping, and noticing that everybody waits. Copies values into a `Parcel` and back, because `Rc` cannot cross threads |
| `dap.rs` | `reed dap`: the debugger for editors. Talks to the editor in one direction and to the running program in the other |
| `setup.rs` | `reed doctor`, `reed upgrade`, `reed vscode`. The installers call it |
| `debug.rs` | The debugger. With `--debug` the checker puts a `Pause` before each statement; without it nothing changes |
| `doc.rs`, `lsp.rs` | `reed doc` and the language server |
| `web.rs` | Runs a program for a page: text in, JSON out. Tested without a browser |
| `page.rs` | Makes the `.html` files |
| `json.rs` | Reading, writing and making JSON |
| `lint.rs` | `reed lint`, works on the syntax tree |
| `package.rs` | Packages from Git: versions, downloading, hashes, the cache, `reed.lock` |

## The browser build

```text
page: runtime.js  <--messages-->  worker: reed.wasm (= web/ crate around src/web.rs)
      draws, reports clicks               compiles, runs, keeps the state
```

`web/reed.wasm` is made from `web/` and has to be rebuilt after every change in `src/`, `lib/` or `web/src/`; the test `the_browser_build_matches_the_sources` reminds you:

```text
rustup target add wasm32-unknown-unknown
cargo build -p softreed-web --profile wasm --target wasm32-unknown-unknown
copy target\wasm32-unknown-unknown\wasm\softreed_web.wasm web\reed.wasm
cargo test --release
python tests/browser/chrome.py target/release/reed
```

The last line needs `pip install playwright` and Chrome. Settings for the stack and memory of the module are in `.cargo/config.toml`.

## Things worth knowing

**Traits** are resolved in two ways. If the type is known, the checker picks the function. Inside `fn f[T: Shape](x: T)` it emits `CallTrait`, and the VM looks up the type of the value in a small table. No trait call can fail at run time: the checker has proved that an impl exists.

**Editors** get an `Index` from the checker: where names are used and defined, and the type of every expression. It is only collected when `Mode::index` is set.

**Packages** are modules with a longer name: `shapes:round` is `round.reed` of the package `shapes`. `driver.rs` explains the names.

**The library declares its own types.** `lib/core.reed` contains the signatures of all built-in methods, many with ordinary bodies. The checker has no special table for `List.push`. To add a native function: declare it in `lib/`, add it to `TABLE` in `natives.rs`; a missing one is reported by the first run.

**Checking a function** creates unknowns for types that are not written, and solves them while walking the body once. Rules that need a finished type (can this be a map key?) wait in `pending` until the end of the function.

**A frame** is `[locals..., temporaries...]` on one stack. `mut` arguments are moved into the callee and handed back on return, so exactly one owner exists at any time and lists grow in place.

**Copy-on-write** is `Rc::make_mut`. The generator helps it: a loop lets go of its list at the end, a `match` lets go of its subject once the pattern matched. If changing a list gets slow, look for a second owner that lives too long.

**Freeing, comparing and printing never recurse** in the native stack; a list of a million linked nodes is safe.

**The prompt** keeps all input as one growing script, compiles it again and runs only the new statements. Saved values are renumbered, because functions and types can change position.

**The formatter** works on tokens, then checks that the tokens did not change. It cannot damage a program; the worst case is that it refuses.
