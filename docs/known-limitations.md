# Known limitations and open risks

**The three that matter most:** nobody outside the project has reviewed its security; it has not been verified on real Windows; it is an interpreter and slow for heavy computing.

## Language
- No tuples, default arguments, operators for your own types, or bit operators (methods exist).
- No type "anything with this trait": a list holds one type. Use an enum for mixed lists.
- Trait functions need `self`, and an impl covers a whole type (`List[T]`, not `List[Int]`). Traits have no constants and no types of their own.
- A pattern with `|` cannot give names to values.
- No `async`. Tasks copy what they use and what they return, which costs time for very large values; they cannot talk to each other while running. Tasks inside tasks run one after the other.
- No shared mutable objects. Graphs need a list and indexes.
- Function values cannot change outer variables, and functions with `mut` parameters cannot be used as values.
- `?` needs the same error type on both sides; use `.map_err`.
- `a ?? b >= c` means `a ?? (b >= c)`. The compiler usually refuses the mistake; write parentheses or a `let`.
- `-5.abs()` means `-(5.abs())`. Write `(-5).abs()`.
- Text length and slices count code points, so an emoji made of several counts as several.

## Library
- Text only: no type for bytes. A file or an HTTP body that is not UTF-8 text cannot be read, except that the server can send files of any kind and `fs.copy` copies them.
- Dates are in UTC. No time zones, no local time.
- HTTP server: no HTTPS (use a proxy), one request for each connection, no uploads, no WebSockets, no compression.
- HTTP client: whole answers up to 64 MB, no streaming, no cookies between requests.
- SQLite only, without bytes: a query that finds some returns an error; each thread has its own connection; a `:memory:` database belongs to one thread.
- `process.run` waits for the end and keeps all output in memory; there is no time limit. Output that is not UTF-8 arrives with `�` in the damaged places.

## Compiler and tools
- `match` coverage checking gives up on extremely complicated patterns and then asks for a `_` case.
- The formatter keeps your line breaks and does not split long lines.
- The prompt compiles everything again for each line and only imports `std` modules.
- The language server checks the whole file again after every change, and does not see unsaved changes in other files.
- Messages in the terminal have no colors.
- The debugger does not stop inside tasks or requests of a server.
- Packages come from folders only. Two packages that use a third each get a copy of it.

## Browser
- Changes in long lists are found by position, so removing the first of many rows redraws the rest.
- No drawing surface, sound, file upload or cookies. Line and bar charts only.
- The address is the part behind `#`, because a page opened as a file has no server for real paths.
- `web.run` cannot be used in the prompt.

## Speed and memory
- An interpreter: see the [benchmarks](benchmarks.md) for how much slower than others.
- A value takes 16 bytes, also a `Bool` in a list.
- A variable keeps its value until its function ends or it is assigned again. Changing a list while such an old copy exists costs one full copy.
- `.len()` and `.slice()` on text read the whole text. `json.parse` is written in SoftReed and slow for texts of many megabytes.

## Not verified
- **Windows:** the owner used version 0.1 on real Windows. This version has only run as a Windows program under Wine, which is not proof for Windows. Not tried on real Windows: the server, HTTPS with the certificates of Windows, `install.cmd` (above all its change of the `Path`), `self-check.cmd`, the look of the fonts.
- **Browsers:** Google Chrome 159 on Linux only. Not Chrome on Windows, nor Firefox, Safari or Edge.
- **macOS and ARM:** never tried.
- **VS Code:** the extension was tested in VS Code 1.117 running in a browser on Linux (code-server), not in the Windows program.
- **`examples/weather`** was tested with a pretend service, because the real one could not be reached from the test computer.
- **CI:** the workflow has never run.
- **Name:** nobody has searched trademark registers.

## Open risks
1. Nobody outside the project has reviewed the security of the server, the permissions or the account example.
2. Value semantics may be too strict for real programs. Only use can tell.
3. The type checker is new code. Random testing found one crash in this version, now fixed, and no hole; that is evidence, not proof.
4. One maintainer.
