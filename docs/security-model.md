# Security and reliability

## What a program can do

| It wants to | Default | Allowed by |
|---|---|---|
| Print, read typed input, see its own arguments, know the time | yes | |
| Read files | **no** | `--allow-read` or `--allow-read=FOLDER` |
| Write files | **no** | `--allow-write` or `--allow-write=FOLDER` |
| Read environment variables | **no** | `--allow-env` |
| Connect to servers | **no** | `--allow-net` or `--allow-net=HOST` (also `HOST:PORT`) |
| Listen for connections | **no** | `--allow-serve` |
| Start other programs | **no** | `--allow-run` or `--allow-run=PROGRAM` |
| Open a database file | **no** | reading and writing for its folder |
| Load native libraries | **impossible** | |

In a project, `allow = ["read=data", "env"]` in `reed.toml` does the same. **Read that line before you run somebody else's project**: whoever wrote the project wrote it. To run unknown code, run its file directly (`reed run src/main.reed`), which ignores `reed.toml`.

`--allow-run` is the widest of them: a program that you let start others can do whatever those can. `--allow-net=HOST` is checked again for every redirect. A redirect to another address takes only harmless headers along, never your own, and one from `https` to `http` is refused. The body of a 307 or 308 goes to the new address, as in browsers; set `redirects = 0` if it is secret. SQL cannot leave its database file: `ATTACH` and `VACUUM INTO` are refused. [Packages](packages.md) have the rights of the program, never more; they are pinned to a commit and a SHA-256, and nothing of them runs while they are installed.

A program made with `reed build --exe` carries its permissions. **Starting somebody's `.exe` is like starting any other program**: whoever made it chose the permissions, and could have changed the machine inside.

Folder limits resolve links and `..` before comparing, and on Windows they refuse device names such as `CON` and hidden streams such as `file.txt:x`. A link that points outside, or to nothing, is refused.

## In a browser

A page made by `reed build` contains the program and may do four things: show a screen, react to its user, keep up to 2 MB in that browser, and ask the servers that were named when it was built.

- The page's Content-Security-Policy forbids every connection except to those servers; without `net=` there are none. Tested in Chrome.
- Pictures and fonts are inside the page; a program cannot load others.
- The program describes screens with a fixed set of elements. Text is never read as HTML, and links must start with `http:`, `https:`, `mailto:` or `#/`.
- The WebAssembly module has no imports: it cannot reach the page or the network itself.
- It runs in a worker with at most 1 GB of memory, and can be stopped.
- **Not protected:** saved data is readable by anyone who uses the browser, and by other pages on the same address. The source code is in the page. The script rule `'unsafe-inline'` is needed for a single file; the protection against injected scripts is therefore that no HTML is ever parsed, not the policy.
- Passwords: see [logins and passwords](web-apps.md#logins-and-passwords).

## What the language rules out

Use after free, double free, buffer overflow, null, uninitialised variables, data races (threads never share a value that can change; channels hand over copies), silent number overflow, silent conversions, ignored `Result`s, and code that runs when something is imported. The compiler and VM are safe Rust: `unsafe` is forbidden in `Cargo.toml`. One crate of 40 lines beside them, `meter/`, counts memory and needs four `unsafe` blocks ([why](adr/0035-limits-for-requests.md)). The crates it uses for TLS, cryptography and SQLite do contain unsafe Rust, C and assembly; they are widely used ([why these](adr/0015-dependencies.md)). The browser build has no dependencies. The small WebAssembly crate `web/` needs an exception to export function names; it contains no `unsafe` block.

`reed` itself sends nothing over the network and collects nothing. Only a program that you allowed to can connect to anything.

## A server written in SoftReed

The server is small on purpose. It reads strictly (one `Host`, one length, no folded lines, no chunked bodies), limits headers to 16 KB, bodies to 1 MB unless you ask for more, a request to 20 seconds (more for a large body that keeps coming), and connections to 512. Line breaks in headers are refused, so text from outside cannot add one. `server.file` never leaves its folder. A panic answers 500 without details.

One request cannot stop it ([how](adr/0035-limits-for-requests.md), [settings](backend.md#limits)):

| One visitor tries | What happens |
|---|---|
| a query without an end | The database stops after 10 seconds of work for this request; 503 |
| computing without an end | Stopped after about a billion steps, some ten seconds; 500 |
| using up the memory | 256 MB for each request, 1 GB for all together; 503 |
| hundreds of half requests | 64 for each address; then 429 |
| hundreds of slow requests | At most 48 of the 64 workers; others take turns |
| taking all 512 connections | Gives one up for each visitor who has fewer |
| never reading a large answer | Ended after 30 seconds of waiting |

These are tested with several addresses at once (`tests/load/load.py`).

What it does **not** do: HTTPS, limiting how often somebody asks, protection against floods from many addresses, and deciding who may do what. Put a proxy in front, and see the [backend guide](backend.md#accounts) for accounts.

Passwords: `crypto.hash_password` is Argon2id with the parameters OWASP names as a minimum (19 MB, 2 passes, 1 lane) and 16 random bytes of salt. Only as many passwords are worked on at once as the computer has cores; the others wait, so that many logins at the same moment cannot use up the memory. Random tokens are 32 bytes from the operating system.

## Who might attack, and what stops them

| Attacker | Wants to | What stops it | Tested by |
|---|---|---|---|
| Author of a program you run | read files, send them away | permissions, closed by default | `tests/cli.rs`, `tests/system.rs` |
| Author of a program | break out through a link, `..`, `CON`, `x.txt:y` | paths are resolved before comparing | the same |
| Author of a package | run something while it is installed; reach your folders; fill your disk or time | only sources are taken; no folder dependencies; limits, circles are refused | `packages_from_git`, `packages_that_cannot_work` |
| Somebody who takes over a package | change what you already use | commit and SHA-256 in your project | `packages_from_git` |
| Somebody on your computer without your account | join the debugger | only `127.0.0.1`, one connection, a random word | `tests/dap.rs` |
| Visitor of your server | send broken or endless requests | strict reading, limits | `tests/system.rs` |
| Visitor | read files next to the public folder | `server.file` never leaves it | the same |
| Visitor | hold up the server with slow or half requests | limits for each address, taking turns. **A flood from many addresses still wins**: use a proxy | `unfinished_requests_are_limited`, `nobody_can_take_all_places`, `clients_take_turns`, `tests/load/load.py` |
| Visitor | use up memory, or start a query that never ends | limits for each request that a program cannot ignore | `one_request_cannot_stop_a_server`, `endless_queries_do_not_keep_others_waiting`, `many_large_requests_share_what_there_is` |
| Visitor | inject SQL or HTML | `?` for values; the page never parses HTML; `reed lint` warns | `tests/system.rs`, Chrome |
| Page of somebody else | use the login of your visitor | cookies with `SameSite`, JSON must say that it is JSON | `tests/system.rs` |
| Whoever changes a download | give you another program | SHA-256, if you compare it. **No signature yet** ([more](../SECURITY.md#what-is-open)) | `installing_and_the_doctor` |
| Author of a source file | crash the compiler or editor | random damage tests | `tests/fuzz.rs` |
| Author of a page made with `reed build` | send your data somewhere | the list of servers in the page | Chrome |

**Not looked at:** attacks on the build of Rust and its crates beyond `cargo audit`, timing of the processor, a stolen account at the place where the sources are kept.

**Debugging** opens one port on `127.0.0.1` for a moment and gives no further rights. The word that protects it is in the environment of the program, so a program with `--allow-env` can read it; it is of no use after the first connection.

**The package cache** belongs to your account. Whoever can change it can change your programs as well; still, every file is compared with its SHA-256 before use.

**Answers piece by piece:** one line of an answer may have 1 MB, so another server cannot fill your memory with one endless line. A stream may take ten minutes unless you set another limit.

## What is **not** protected

- **This is not a sandbox for hostile code.** A program that is not a server can use all memory and processor time. One text is limited to 1 GB, but many of them are not. For hostile code use a container or virtual machine as well.
- Between checking a path and using it, another program could swap a folder for a link. Do not give folder permission to a place where untrusted users can write.
- On Windows, `.bat` and `.cmd` files interpret their arguments themselves. Do not pass text from outside to them.
- Error messages from the VM can contain data from your program. Do not show them to strangers.
- `examples/notes` refuses a name after ten wrong passwords in ten minutes, so somebody who knows a name can keep its owner out. Behind a proxy it cannot tell visitors apart; limit requests for each address in the proxy.
- A task can use a processor forever unless you set a limit with `task.within`; a request to a server is stopped after some ten seconds of computing, but not while it waits for a channel, sleeps, or waits for another service.
- The limits of a server count what the program holds. For a moment the whole process can need about twice as much, because a text that grows is copied. Give the machine that much.
- One step of the library is not interrupted: a sort or a regular expression over many megabytes ends first, then the limit is looked at. Password hashing takes 19 MB and some hundredths of a second for each try; limit how often a visitor may try.
- `json.of` writes every field of a struct. A struct with a password hash in it must not go to a visitor.
- Nobody outside the project has reviewed the code.

We do not claim that SoftReed is free of bugs or vulnerabilities.

## Standards we hold ourselves to

1. Every bug gets a test that fails without the fix.
2. No test is disabled without a written reason in this repository.
3. Every wrong program we care about has a test for its message.
4. Random damage tests run on every change; a crash or an `internal error` is always a bug.
5. A change to permission code or the type checker is read by a second person before a release (from 1.0 on; before that, when there is one).
6. A new dependency needs a decision record with its licence, its size and why we cannot do without it.

Reporting a problem: see [SECURITY.md](../SECURITY.md).
