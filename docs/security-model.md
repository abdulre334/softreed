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

`--allow-run` is the widest of them: a program that you let start others can do whatever those can. `--allow-net=HOST` is checked again for every redirect. SQL cannot leave its database file: `ATTACH` and `VACUUM INTO` are refused. [Packages](packages.md) have the rights of the program, never more; they are pinned to a commit and a SHA-256, and nothing of them runs while they are installed.

A program made with `reed build --exe` carries its permissions. **Starting somebody's `.exe` is like starting any other program**: whoever made it chose the permissions, and could have changed the machine inside.

Folder limits resolve links and `..` before comparing. A link that points outside, or to nothing, is refused.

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

Use after free, double free, buffer overflow, null, uninitialised variables, data races (threads never share a value that can change; channels hand over copies), silent number overflow, silent conversions, ignored `Result`s, and code that runs when something is imported. The compiler and VM are safe Rust: `unsafe` is forbidden in `Cargo.toml`. The crates it uses for TLS, cryptography and SQLite do contain unsafe Rust, C and assembly; they are widely used ([why these](adr/0015-dependencies.md)). The browser build has no dependencies. The small WebAssembly crate `web/` needs an exception to export function names; it contains no `unsafe` block.

`reed` itself sends nothing over the network and collects nothing. Only a program that you allowed to can connect to anything.

## A server written in SoftReed

The server is small on purpose. It reads strictly (one `Host`, one length, no folded lines, no chunked bodies), limits headers to 16 KB, bodies to 1 MB unless you ask for more, a request to 20 seconds, connections to 512 and work to some ten seconds. Line breaks in headers are refused, so text from outside cannot add one. `server.file` never leaves its folder. A panic answers 500 without details.

What it does **not** do: HTTPS, limiting how often somebody asks, protection against floods, and deciding who may do what. Put a proxy in front, and see the [backend guide](backend.md#accounts) for accounts.

Passwords: `crypto.hash_password` is Argon2id with the parameters OWASP names as a minimum (19 MB, 2 passes, 1 lane) and 16 random bytes of salt. Random tokens are 32 bytes from the operating system.

## What is **not** protected

- **This is not a sandbox for hostile code.** A program can use all memory and processor time. One text or list operation is limited to 1 GB, but a loop is not. For hostile code use a container or virtual machine as well.
- Between checking a path and using it, another program could swap a folder for a link. Do not give folder permission to a place where untrusted users can write.
- On Windows, `.bat` and `.cmd` files interpret their arguments themselves. Do not pass text from outside to them.
- On Windows, device names such as `CON` and alternate data streams (`file.txt:x`) inside an allowed folder are not handled specially.
- Error messages from the VM can contain data from your program. Do not show them to strangers.
- `examples/notes` refuses a name after ten wrong passwords in ten minutes, so somebody who knows a name can keep its owner out. Behind a proxy it cannot tell visitors apart; limit requests for each address in the proxy.
- A task can use a processor forever unless you set a limit with `task.within`; a request to a server is stopped after some ten seconds of computing, but not while it waits for a channel.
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
