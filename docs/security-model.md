# Security and reliability

## What a program can do

| It wants to | Default | Allowed by |
|---|---|---|
| Print, read typed input, see its own arguments, know the time | yes | |
| Read files | **no** | `--allow-read` or `--allow-read=FOLDER` |
| Write files | **no** | `--allow-write` or `--allow-write=FOLDER` |
| Read environment variables | **no** | `--allow-env` |
| Use the network, start programs, load libraries | **impossible** | Not in the language yet |

In a project, `allow = ["read=data", "env"]` in `reed.toml` does the same. **Read that line before you run somebody else's project**: whoever wrote the project wrote it. To run unknown code, run its file directly (`reed run src/main.reed`), which ignores `reed.toml`.

Folder limits resolve links and `..` before comparing. A link that points outside, or to nothing, is refused.

## In a browser

A page made by `reed build` contains the program and may do three things: show a screen, react to its user, and keep up to 2 MB in that browser.

- The page's Content-Security-Policy forbids every network connection. Tested in Chrome.
- The program describes screens with a fixed set of elements. Text is never read as HTML, and links must start with `http:`, `https:` or `mailto:`.
- The WebAssembly module has no imports: it cannot reach the page or the network itself.
- It runs in a worker with at most 1 GB of memory, and can be stopped.
- **Not protected:** saved data is readable by anyone who uses the browser, and by other pages on the same address. The source code is in the page. The script rule `'unsafe-inline'` is needed for a single file; the protection against injected scripts is therefore that no HTML is ever parsed, not the policy.
- Passwords: see [logins and passwords](web-apps.md#logins-and-passwords).

## What the language rules out

Use after free, double free, buffer overflow, null, uninitialised variables, data races (there are no threads), silent number overflow, silent conversions, ignored `Result`s, and code that runs when something is imported. The compiler and VM are safe Rust: `unsafe` is forbidden in `Cargo.toml`, and there are no dependencies. The small WebAssembly crate `web/` needs an exception to export function names; it contains no `unsafe` block.

`reed` sends nothing over the network and collects nothing.

## What is **not** protected

- **This is not a sandbox for hostile code.** A program can use all memory and processor time. One text or list operation is limited to 1 GB, but a loop is not. For hostile code use a container or virtual machine as well.
- Between checking a path and using it, another program could swap a folder for a link. Do not give folder permission to a place where untrusted users can write.
- On Windows, device names such as `CON` and alternate data streams (`file.txt:x`) inside an allowed folder are not handled specially.
- Error messages from the VM can contain data from your program. Do not show them to strangers.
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
