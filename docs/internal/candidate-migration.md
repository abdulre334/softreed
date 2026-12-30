# Moving to a new version

First: `reed version`, then `reed check` and `reed test` in your project. The examples of every older version are checked again before each release ([test report](test-report.md)).

## From 1.0.0-rc.8 to rc.9

All 119 example files of every version since 0.2 are accepted as they are. These are refused now, each with a message that says what to do:

- **Invisible signs that turn text around** (U+202A to U+202E, U+2066 to U+2069) anywhere in a source file. In a string write `\u{202e}`. Ordinary Arabic, Hebrew and Urdu text needs none of them.
- **A struct that holds itself** without `?` or a list. Nobody could ever make a value of it.
- **A block, type or script with more than 10,000 parts.** Put large data into a list or a file.
- **A route that can never fit**, such as `/files/*name` or `prices`. It stops when the server starts; before, it answered 404 to everybody.
- **A database in memory that is closed or belongs to another task.** Before, you silently got a new, empty one.

`reed check`, `test`, `lint` and `doc` look for the imports of a file beside `src` and `tests` in its own folder, as `run`, `build` and the editor always did.

## From 1.0.0-rc.7 to rc.8

**Two expressions are refused now**, because people read them differently ([decision 36](../adr/0036-unclear-numbers.md)). `reed check` shows every place. Add the parentheses that keep the old meaning, or those that you meant:

| Refused | The old meaning | Often meant |
|---|---|---|
| `-5.abs()` | `-(5.abs())` | `(-5).abs()` |
| `a ?? b >= c` | `a ?? (b >= c)` | `(a ?? b) >= c` |

**A server has limits for each request** ([list](../backend.md#limits)). Look at them if one request of yours holds more than 256 MB, keeps the database busy for more than 10 seconds, or takes more than 64 connections from one address. `server.serve_limited` changes them.

Nothing else changes.

## From 1.0.0-rc.6 to rc.7

Nothing to change in your programs. Run the new installer over the old version, then `reed vscode` and `reed doctor`. If something is wrong: `reed upgrade --back`.

If you installed an older version with `install.cmd`, the new `setup.exe` takes over the same folder.

## From 1.0.0-rc.5 to rc.6

Programs without packages from Git: nothing to do. Otherwise:

| What | Before | Now |
|---|---|---|
| Two packages use a third | two copies, two different types | one copy for each line of versions; the higher version wins |
| A package from Git with `near = "../near"` | was looked for on your computer | refused: name an address |
| A package in `reed.toml` without `version` | | still works; the commit decides |

Write the versions down once with `reed update`.

A server now ends in peace: after Ctrl+C the lines after `server.serve(...)` run. Before, the program was simply gone. If you have lines there that were never reached, look at them.

To debug, press F5 in VS Code. This needs the new extension: `code --install-extension softreed.vsix --force`.

## From rc.2 or earlier

A `match` over all variants of `sqlite.Cell` needs one more line, for `Bytes`.

Ways around something missing that you no longer need:

| Then | Now |
|---|---|
| JSON written and read by hand | `json.of(value)`, `json.to(value)` |
| your own code for CSV | `std.csv` |
| `CREATE TABLE IF NOT EXISTS`, and changing tables by hand | `db.migrate` |
| a page that waits for the whole answer of an AI | `web.stream` |
| a text field to read keys | `.on_key` |
| copying by hand | `web.copy`, `web.save_file` |

A database that exists already has no step written down. So keep the first step of `db.migrate` harmless for tables that are there: `CREATE TABLE IF NOT EXISTS ...`.

## From 0.1 or 0.2

The language only grew. `reed fmt` may set a few lines differently.
