# How the compiler works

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
| `natives.rs` | Functions the library declares as `native fn`; the only code that touches the outside world. `Host` holds what a program may use, so a browser can supply its own |
| `driver.rs` | Finds modules, runs the stages, reads `reed.toml` |
| `fmt.rs`, `repl.rs`, `main.rs` | Formatter, prompt, command |

| `web.rs` | Runs a program for a page: text in, JSON out. Tested without a browser |
| `page.rs` | Makes the `.html` files |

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

**The library declares its own types.** `lib/core.reed` contains the signatures of all built-in methods, many with ordinary bodies. The checker has no special table for `List.push`. To add a native function: declare it in `lib/`, add it to `TABLE` in `natives.rs`; a missing one is reported by the first run.

**Checking a function** creates unknowns for types that are not written, and solves them while walking the body once. Rules that need a finished type (can this be a map key?) wait in `pending` until the end of the function.

**A frame** is `[locals..., temporaries...]` on one stack. `mut` arguments are moved into the callee and handed back on return, so exactly one owner exists at any time and lists grow in place.

**Copy-on-write** is `Rc::make_mut`. The generator helps it: a loop lets go of its list at the end, a `match` lets go of its subject once the pattern matched. If changing a list gets slow, look for a second owner that lives too long.

**Freeing, comparing and printing never recurse** in the native stack; a list of a million linked nodes is safe.

**The prompt** keeps all input as one growing script, compiles it again and runs only the new statements. Saved values are renumbered, because functions and types can change position.

**The formatter** works on tokens, then checks that the tokens did not change. It cannot damage a program; the worst case is that it refuses.
