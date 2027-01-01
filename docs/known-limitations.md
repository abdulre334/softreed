# Known limitations and open risks

**The three that matter most:** nobody outside the project has reviewed its security; only one person has used it, on one Windows computer; it is an interpreter and slow for heavy computing.

## Language
- No tuples, default arguments, operators for your own types, or bit operators (methods exist).
- No type "anything with this trait": a list holds one type. Use an enum for mixed lists.
- Trait functions need `self`, and an impl covers a whole type (`List[T]`, not `List[Int]`). Traits have no constants and no types of their own.
- A pattern with `|` cannot give names to values.
- No `async`. Tasks copy what they use and what they return, which costs time for very large values. At most 64 run at once ([more](concurrency.md#limits)).
- No shared mutable objects. Graphs need a list and indexes.
- Function values cannot change outer variables, and functions with `mut` parameters cannot be used as values.
- `?` needs the same error type on both sides; use `.map_err`.
- `a ?? b + 1` means `a ?? (b + 1)`, and `-x.abs()` means `-(x.abs())`. Before a comparison, and with a number instead of `x`, the compiler asks for parentheses.
- Text length and slices count code points, so an emoji made of several counts as several.

## Library
- Text is always UTF-8. For everything else there is `std.bytes`, whole and in memory: no reading or writing piece by piece.
- Regular expressions: `\d`, `\w`, `\s` and `(?i)` know ASCII only; no look-around, no references to groups inside a pattern.
- `json.of` cannot leave out a field of a struct. `json.to` uses the names of the fields as they are: for other names in the JSON (`user_name` for `name`) read it field by field. It stops at the first thing that does not fit.
- Dates are in UTC. No time zones, no local time.
- HTTP server: no HTTPS (use a proxy), one request for each connection, no WebSockets, no compression, at most 64 requests at work at the same time. One visitor cannot stop it, many together can ([limits](backend.md#limits)).
- HTTP client: whole answers up to 64 MB, larger ones piece by piece with `open()`; what you send is always whole. No cookies between requests.
- SQLite only, no PostgreSQL or MySQL; each thread has its own connection; `db.migrate` does not notice when an old step was changed; a `:memory:` database belongs to one thread.
- `process.run` waits for the end and keeps all output in memory. `process.run_within` and `task.within` stop the program, but not other programs that it started. Output that is not UTF-8 arrives with `�` in the damaged places.

## Compiler and tools
- `match` coverage checking gives up on extremely complicated patterns and then asks for a `_` case.
- The formatter keeps your line breaks and does not split long lines.
- The prompt compiles everything again for each line and only imports `std` modules.
- The language server checks the whole file again after every change. Functions of traits cannot be renamed.
- `reed lint` looks at one file at a time and does not follow values: SQL that is built into a variable first is not noticed.
- Messages in the terminal have no colors.
- Debugger: no conditions at breakpoints, no changing of values, no joining a running program. In the terminal it does not stop inside tasks or requests of a server; in VS Code it does.
- Packages: no central list, no check for known problems. A repository holds one package.
- `reed build --exe` makes a program only for the system it runs on, with the sources inside. There are no desktop windows: a program has a terminal or a page in the browser.

## Browser
- Changes in long lists are found by position, so removing the first of many rows redraws the rest.
- No sound or cookies. Files: text only, up to 20 MB, no pictures. `web.canvas` draws rectangles, lines and circles: no text or pictures inside, and the whole drawing is made again after each change.
- The address is the part behind `#`, because a page opened as a file has no server for real paths.
- `web.run` cannot be used in the prompt.

## Speed and memory
- An interpreter: see the [benchmarks](benchmarks.md) for how much slower than others.
- A value takes 16 bytes, also a `Bool` in a list.
- A variable keeps its value until its function ends or it is assigned again. Changing a list while such an old copy exists costs one full copy.
- `.len()` and `.slice()` on text read the whole text. JSON of many megabytes needs about ten times its size in memory.
- `reed check`, `test` and `lint` look at a shared module once if it is imported by `main.reed` or `lib.reed`. A project without either of them can still take long: every file is then compiled with all that it imports.

## Not verified
- **Windows may refuse to start `reed.exe` or the installer**, because they are not signed ("An Application Control policy has blocked this file"). This happened once on the one Windows computer that was tried. [What signing needs](adr/0034-trust.md).
- **The installer for Windows** ran on one computer of a person, where Smart App Control was off, and on Windows Server at GitHub. With Smart App Control on, Windows may refuse it.
- **`.rpm`** was installed and removed in containers of Fedora and Rocky Linux 8, not on a desktop. New Fedora refuses it without `--nogpgcheck`, because it is not signed.
- **Windows:** the check by a person passed on one computer with Windows 11, with a build of 30 December 2026: installer, all kinds of projects, server, Chrome, VS Code with its debugger, Ctrl+C. The released files come from a later build, which passed the complete test suite and the test of the installer on Windows Server at GitHub. Never tried: Windows 10.
- **Browsers:** Google Chrome only, on Linux and Windows. Not Firefox, Safari or Edge.
- **macOS:** all tests and the installation pass on a Mac with Apple Silicon at GitHub. No person has used it, macOS warns because Apple does not know the program, and there is nothing for Macs with Intel.
- **ARM Linux:** only under emulation.
- **Upgrading from a server** was tested on this computer, not over the internet. There is no official address.
- **VS Code:** the extension was tested in VS Code 1.117 running in a browser on Linux (code-server), not in the Windows program.
- **`examples/weather`** was tested with a pretend service, because the real one could not be reached from the test computer.
- **`examples/chat`** was tested with a pretended AI service. The older chat of the owner worked with Groq on Windows.
- **Running a public service** for days, behind a proxy, started by the system.
- **Website:** documents have no button to copy code. The search looks for words, not for meaning.
- **Name:** a first search found no "SoftReed" in the register of the United States, in crates.io, npm or PyPI. Others use "Reed" alone. Nobody has looked at other countries or asked a lawyer ([what was searched](internal/name-search.md)).
- **`examples/payments`** ran only against a pretended Stripe, never the real one. It is not for real money.

## Open risks
1. Nobody outside the project has reviewed the security of the server, the permissions or the account example.
2. Value semantics may be too strict for real programs. Only use can tell.
3. The type checker is new code. Random testing found one crash in this version, now fixed, and no hole; that is evidence, not proof.
4. One maintainer.
