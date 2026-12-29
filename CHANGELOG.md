# Changelog

## 1.0.0-rc.9 (not released)

Corrects what a second round of attacks on rc.8 found, and what the website needed. [What to change](docs/migrating.md): for ordinary programs nothing.

**Security and reliability** ([all of it](docs/security-assessment.md#what-rc9-corrected))
- **Databases are closed.** Only 32 files stay open; a database in memory ends with its request. New: `db.close()`.
- **Invisible signs that turn text around are refused** in source files.
- A block, type or script with more than 10,000 parts is refused at once instead of keeping the compiler busy.
- A route that can never fit stops the program at the start.
- Whoever a server refuses gets the answer, not a broken connection.

**Language and tools**
- A struct that holds itself is refused, with the way out.
- `ok(...)` for a value that may be missing, and `some(...)` for one that may fail, give one message that names the right words.
- `check`, `test`, `lint` and `doc` find imports in the same folder as `run`.

**Browser apps**
- `web.link` leads to pages of the same site, in the same tab. `web.parameter` reads `?q=...`. `.with_cursor()` puts the cursor into a field.

**Website and documents**
- **A new website** ([decision 37](docs/adr/0037-website.md)): new look, a search field on every page, long lines of code go on below instead of a bar to scroll, tables become lists on a phone.
- New: [what it is, and why](docs/about.md), [types](docs/types.md), [when something fails](docs/failures.md), [memory and limits](docs/memory.md).

**Before that, after rc.8**

- **The website is a SoftReed program now** ([decision 37](docs/adr/0037-website.md)), with search, examples to open, and a menu of all documents on every page. No script on any document.
- New guides: [syntax on one page](docs/syntax.md), [programs for the terminal](docs/cli.md), [apps with an AI service](docs/ai-apps.md), [errors explained](docs/errors.md), [VS Code](docs/vscode.md), and [one file for AI assistants](docs/ai-context.md). Their code runs in the tests.

- **A second look for the website**: the reeds of the start page are the modules of the library, one panel for all documents, four programs to choose from, a page of [what works today](docs/features.md), better search. Files offered for download are compared with their sums first.
- **One check for a real Windows** with one report (`packaging/windows/verify`). It replaces `check.html`; the copy inside the rc.8 portable zip shows two places where sums are missing, and is not needed.
- **For GitHub**, still not run there: finished files are verified, the installer is also tried over rc.7, the website's search is tested. How to push: `.github/SETUP.md`.
- **A kit for testing AI assistants** that grades by itself (`tools/ai-test`). No assistant has been tested yet.

## 1.0.0-rc.8 (not released)

Corrects what the assessment of rc.7 found. No new area; two expressions are refused that rc.7 accepted ([what to do](docs/migrating.md)).

**Security of servers** ([decision 35](docs/adr/0035-limits-for-requests.md), [settings](docs/backend.md#limits))
- **A database query without an end is stopped**, really, not only given up. Before, no limit reached it, not even `task.within`.
- **One request cannot use up the memory.** Before, the system ended the whole program.
- **One address cannot take all connections or all workers.** Before, 600 half requests kept others out for about 20 seconds.
- Visitors who never take their answer are ended; answers that wait count as memory.
- New: `server.limits()` and `server.serve_limited`. `serve` and `serve_with` use the limits by themselves.
- The security documents said that the first two were limited. That was wrong, and is true now.

**Language**
- `-5.abs()` and `a ?? b >= c` are refused with both ways to write them ([decision 36](docs/adr/0036-unclear-numbers.md)).
- **Help for habits from other languages:** of 118 that we tried, 77 got an error without help; now one, a name that nobody could guess. 104 of them are tests.
- `a + b` is limited to 1 GB of text, like every other step.

**Faster**
- `reed check`, `test` and `lint` look at shared modules once: 0.3 instead of 34 seconds for 201 modules, with the same findings. Warnings of shared modules are shown once.

**Corrected in documents**
- "10 to 40 times slower than Go or Rust" was too rough: our own numbers say 2 to 29.

## 1.0.0-rc.7 (not released)

Getting SoftReed onto a computer, keeping it healthy, and taking it back. The language did not change; programs for rc.6 run unchanged.

**New**
- **An installer for Windows**, for your account only: Path, documents, list of programs, VS Code. And a portable `.zip` that changes nothing.
- **Packages for Linux:** `.deb` and `.rpm`, also for ARM. **The programs start on systems since 2018** (glibc 2.28); before, they needed one from 2024.
- **`reed doctor`** says what is wrong with an installation or a project, and how to correct it. Its report can be shared.
- **`reed upgrade`:** the new version must first work on your computer; the old one stays in reserve, `--back` returns to it ([decision 33](docs/adr/0033-upgrade.md)).
- **`reed vscode`** installs the extension that belongs to this version, without the internet.
- **Five more kinds of projects:** `reed new x --cli`, `--lib`, `--full`, `--ai`, `--files` ([list](docs/commands.md#kinds-of-projects)).
- The compiler helps when you call a method on a value that may be missing or an error.
- VS Code finds `reed` right after installing, and says when extension and program do not fit.
- Documents: [all commands](docs/commands.md), [security of releases](docs/security-assessment.md), [making a release](docs/releasing.md), and a much longer [installation guide](docs/install.md).

**Changed**
- `install.cmd` and `install.sh` try the new version out before they replace the old one.
- The self-check asks ten questions instead of nine, runs on Linux too, and leaves the name of your account out of its report.


## 1.0.0-rc.6 (not released)

Tools for daily work, answers that come piece by piece, and packages that fit together. Programs for rc.5 run unchanged; projects with packages from Git: see [moving to a new version](docs/migrating.md).

**New**
- **Debugger in VS Code:** breakpoints, steps, all values, the calls, also in tasks and requests; and a panel for tests ([guide](docs/tools.md#in-vs-code), [decision 27](docs/adr/0027-debugger.md)).
- **Versions of packages:** one copy that fits everybody, `reed update`, work without the internet, `reed clean` ([guide](docs/packages.md#versions), [decision 28](docs/adr/0028-package-versions.md)).
- **Answers piece by piece:** `request.open()`, `server.stream`, `web.stream` ([guide](docs/backend.md#answers-that-come-piece-by-piece), [decision 29](docs/adr/0029-streams.md)). `examples/chat` uses all three.
- **A server ends in peace** with Ctrl+C or `SIGTERM`, and `serve` returns.
- **Library:** `std.csv`, `db.migrate`, `fs.modified`; in the browser `web.file_field` and `web.save_file`.
- `reed test --only=NAME`.

**Faster**
- `list[i] = x` and `a += b` have their own instructions: the sieve needs 24% less time than in rc.5; the others are unchanged.
- The 5% that the sieve seemed to lose in rc.5 was not our code: rc.4 and rc.5 carry out the same number of processor instructions (447.2 million each). Only the place of the machine code in memory had changed.

**Fixed**
- **Many slow requests blocked the server:** with 2 cores, a few requests that waited for another service held up all others. It now adds workers, up to 64.
- **The packages of rc.3, rc.4 and rc.5 contained an old VS Code extension**, without rename and references. It is now built with every release.
- **`softreed-source.zip` of rc.5 had no Git history**, although its text said so.
- A package could make `reed fetch` work for a very long time by naming the same packages again and again. A package from Git could point to a folder on your computer.


## 1.0.0-rc.5 (not released)

What building real apps showed to be missing. Programs for rc.4 run unchanged.

**New**
- **`json.to`** makes your own types from JSON: `let notes: List[Note] = json.to(j)?`. Errors name the place: `[2].age: expected a whole number, found text`. A missing field is an error, never a silent zero ([decision 25](docs/adr/0025-typed-json.md)).
- **Browser:** keys (`.on_key`), places on a canvas (`.on_point`) and the clipboard (`web.copy`) ([decision 26](docs/adr/0026-keys-places-clipboard.md)).
- **`process.run_within`** stops a program that takes too long. `task.within` now stops programs started inside it; before, it waited for them.
- `update(...).state`: apps made with `web.launch` can be tested.

**Fixed**
- **Security, Windows:** a permission for one folder let a program write hidden streams like `notes.txt:x` in it (seen under Wine). Now refused, and so are all device names like `CON`.
- The README still said release candidate 3.

**Speed:** three of four measured programs are as fast as in rc.4; the sieve is about 5% slower. No code on its path changed, so the likely reason is where the compiler puts the machine code; this is not proven.

## 1.0.0-rc.4 (not released)

**New**
- **`web.canvas`** draws rectangles, lines and circles on real pixels, for maps, plots and games ([decision 24](docs/adr/0024-canvas.md)). Programs for rc.3 run unchanged.

## 1.0.0-rc.3 (not released)

The parts that real projects missed. The language itself did not change; programs for rc.2 run unchanged, with one exception below.

**New**
- **Packages from Git:** `reed add`, `reed remove`, `reed fetch`. Exact commits, `reed.lock` with SHA-256, nothing runs while installing ([guide](docs/packages.md)).
- **Tasks can talk and be stopped:** `task.channel`, `shared`, `try_all`, `race`, `within`. If all tasks wait for each other, the program says so instead of hanging ([guide](docs/concurrency.md)).
- **`std.bytes`**, `std.regex`, `fs.read_bytes`, `http.get_bytes`, pictures in SQLite, files from forms (`r.parts()`), `crypto.hmac_sha256`.
- **`reed lint`** finds SQL and HTML put together from values, secrets in the source, and leftovers.
- **`reed build --exe`** makes one program file that runs without `reed`.
- **Editor:** rename and find all references through the whole project; files that are open but not saved count.
- **A package for Linux** with an installer.

**Easier**
- `json.of(value)` makes JSON from any value, and `j.at("user").item(0).at("name").text()` reads it without steps in between. Reading and writing JSON is now done in Rust.
- Fourteen habits from other languages get a hint: `x++`, `a ? b : c`, `x => ...`, `.length`, `int`, `console.log` and others.
- `reed build --out=new/folder/page.html` makes the folder.
- New projects do not give `.env` and `.reed` to Git.

**Changed**
- `sqlite.Cell` has a new variant `Bytes`. A `match` over all variants of `Cell` without `_` needs one more line. Without it a table with pictures could not be read at all.
- Bodies of requests that are not text no longer get the answer 400. `r.body` is empty then; `r.bytes()` has the data.
- Tasks inside tasks now also run at the same time, three levels deep. If one task panics, the others are stopped instead of running to their end.
- The browser build has one dependency, `regex-lite`.

**Fixed**
- Before release, a slowdown of 40% was found and removed; the reason is written down in [decision 22](docs/adr/0022-bytes-regex-json.md).

## 1.0.0-rc.2 (not released)

A quality pass over release candidate 1. No new language features; programs for rc.1 run unchanged.

**Look**
- One type system everywhere: IBM Plex Sans for text, IBM Plex Mono for code, inside every page. [Why](brand/README.md#type).
- The playground has the colors and the mark of the project, a light and a dark theme, and one row less on phones.
- Messages of the compiler in pages show what matters first: the kind in red, the sentence in bold, the frame around the code in gray.
- The name in the logo is set in IBM Plex Sans; the mark is unchanged and a little larger in the app icon.
- Apps: dark form controls in the dark theme, figures of equal width in tables, values below line charts, quieter *Remove* buttons, no box inside a box.
- The documents come as pages in the Windows package, because Windows opens `.md` files in Notepad.

**Fixed** (each has a test, unless the line says otherwise)
- `std.sqlite` turned stored bytes into damaged text without a word. It is an error now.
- `reed build` and `reed playground` replaced an `.html` file that somebody had written by hand. They refuse now.
- `reed fmt --check` refused every file with Windows line ends, and `reed fmt` changed them. They stay as they are now.
- `server.file` passed on names that Windows opens as devices, such as `con` or `aux.txt`, or shortens, such as `a.txt.`.
- `examples/notes`: behind a proxy, ten wrong passwords of one visitor locked out everybody. Old sessions are deleted now, and two people who choose the same name at the same moment get a clear answer.
- An address with a single `%` opened the start page of an app.
- A wrong command printed the whole help and hid its own message.
- The playground did not color `trait` and `impl`.
- `install.cmd` reported success if the `Path` could not be changed. It also says now why a copy failed, and tries the program. *No test for the `Path`: there is no PowerShell on the test computer.*

**Marked as experimental:** `std.web`, `std.server`, `std.sqlite`, built pages, the debugger and packages ([what that means](docs/compatibility.md)).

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
