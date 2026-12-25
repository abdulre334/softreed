# Roadmap

What was really run, and where: [test report](test-report.md).

States: **works** (implemented and tested), **partial**, **planned**, **research** (nobody knows yet whether it will work). [Known limitations](known-limitations.md) has the details.

| Area | State | Notes |
|---|---|---|
| Functions, closures, structs, enums, generics, traits, patterns, modules | works | |
| Tasks, channels, limits | works | No `async` ([why](adr/0020-channels-and-limits.md)) |
| Library: text, collections, files, paths, JSON, math, dates, random, processes, logging, bytes, regular expressions | works | Dates in UTC only |
| HTTP client and server, SQLite, password hashing | works | Not reviewed from outside |
| `run check test fmt new repl build doc playground` | works | |
| Debugger in the terminal | works | Not connected to VS Code |
| Language server, VS Code extension | works | |
| Packages from folders and Git, lock file | works | No central list; [how](packages.md) |
| Linter, programs in one file | works | |
| Browser apps | works | Chrome on Linux tested |
| Linux x86-64 | works | glibc 2.39 or newer |
| Windows x86-64 | works | Self-check passed on one computer; the full suite ran only under Wine |
| macOS, ARM | planned | Never tried |
| Native code | planned | |
| Rights for each package, removing copies at compile time | research | |

## Before the final 1.0.0

This release candidate becomes 1.0.0 when all of these are true:

1. `self-check.cmd` passes on real Windows, with Chrome, for this candidate. **Passed on 25 December 2026** with 1.0.0-rc.3, 9 of 9. Not yet repeated for rc.4, which adds `web.canvas`.
2. The CI workflow has run on GitHub, on Windows and Linux.
3. The owner has settled the name. Nobody has searched trademark registers for "SoftReed".

## After 1.0

In this order, and each step only when real programs need it:

1. **What people trip over.** Several people who did not write SoftReed build something with it; what stops them comes first.
2. **Outside security review** of the server, the permissions and `examples/notes`. Until then: no promise that it is ready for production.
3. **Speed:** a faster VM first, native code later. Native code must give exactly the results of the VM.
4. **Editor:** breakpoints in VS Code.
5. **Browser:** rows of long lists that move instead of being redrawn, file upload, other browsers.
6. **Server:** connections that stay open, WebSockets, PostgreSQL.

Not planned: embedded systems, inheritance, exceptions, macros, a package registry of our own.
