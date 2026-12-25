# Tools

Everything is in the one program `reed`. `reed help` lists it.

## Projects

`reed new NAME` makes a project; `--web` one for the browser, `--api` a web service with a database. Inside a project `reed run`, `test`, `check`, `fmt`, `build` and `doc` need no file name.

```text
my-app/
  reed.toml        name, version, permissions, packages
  src/main.reed    the program
  src/*.reed       its modules
  src/style.css    browser apps: your style
  assets/          browser apps: pictures and fonts
  tests/           tests that do not belong to one module
```

## Tests

`test "name" { ... }` blocks can stand in any file. `reed test` runs each of them by itself; it fails if one panics or returns an error. What a test prints is only shown if it fails. A test has no permissions unless you give them: `reed test --allow-read=data`.

```reed
fn initials(name: Str) -> Str { "".join(name.words().map(fn(w) { w.slice(0, 1).upper() })) }

test "initials" {
    assert_eq(initials("ada lovelace"), "AL")
    assert_eq(initials(""), "")
}
print(initials("grace hopper"))
```

## Debugger

```text
reed run --break=12 app.reed           stop before line 12
reed run --break=util.reed:5 app.reed  in a module
reed run --debug app.reed              stop at the first statement
```

At a stop, type `v` for all values, a name for one value, `w` for the calls that led here, `s` for the next statement, `n` for the next statement without entering calls, `o` to leave the function, `c` to continue, `q` to quit. Enter repeats. Tasks and server requests on other threads do not stop. There is no button for this in VS Code yet.

## Documentation

`reed doc` prints Markdown made from the public declarations and the `///` comments above them; `//` lines at the top of a file introduce the module. `docs/library.md` is made this way.

```text
reed doc src/shapes.reed > shapes.md
```

## Editors

The extension for VS Code gives colors, errors while you type, completion, hover, go to definition, an outline, formatting and a run button. Other editors can use the same language server: start `reed lsp` for `.reed` files.

What it cannot do yet: rename, find all uses, and see unsaved changes in *other* files.

## Prompt

`reed repl` runs what you type at once. It can import `std` modules only. `:quit` ends it.
