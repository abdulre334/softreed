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
| Debugger, in the terminal and in VS Code | works | No conditions, no changing of values |
| Language server, VS Code extension | works | |
| Packages from folders and Git, versions, lock file | works | No central list ([why](adr/0028-package-versions.md)) |
| Linter, programs in one file | works | |
| Limits for each request and visitor of a server | works | Not against many computers together |
| Browser apps | works | Chrome on Linux tested |
| Answers piece by piece, in client, server and page | works | |
| Linux x86-64 | works | glibc 2.28 or newer; `.deb`, `.rpm`, archive |
| Linux ARM64 | partial | Tested under emulation |
| Windows x86-64 | works | Self-check of rc.3 passed on one computer; the full suite and the new installer ran only under Wine |
| `reed doctor`, upgrades that can be taken back | works | |
| Signed programs and lists | planned | [Needs the owner](adr/0034-trust.md) |
| macOS | planned | Compiles; the workflow would link and test it |
| Native code | planned | [What it would take](adr/0031-native-and-async.md) |
| Desktop windows, phone apps | research | [What it would take](adr/0030-desktop-and-phones.md) |
| Rights for each package, removing copies at compile time | research | |

## Before the final 1.0.0

The [checklist](release-checklist.md) has every point and what blocks the release. In short:

This release candidate becomes 1.0.0 when all of these are true:

1. `self-check.cmd` passes on real Windows, with Chrome, for this candidate. **Passed on 25 December 2026** with 1.0.0-rc.3, 9 of 9. Not yet repeated for a later one. Now also: the installer, F5 in VS Code, `reed doctor`.
2. The CI workflow has run on GitHub, on Windows and Linux.
3. The owner has settled the name. Nobody has searched trademark registers for "SoftReed".

## After 1.0

In this order, and each step only when real programs need it:

1. **What people trip over.** Several people who did not write SoftReed build something with it; what stops them comes first.
2. **Outside security review** of the server, the permissions and `examples/notes`. Until then: no promise that it is ready for production.
3. **Speed:** a faster VM first, native code later. Native code must give exactly the results of the VM.
4. **Browser:** rows of long lists that move instead of being redrawn, apps for the home screen of a phone, other browsers.
5. **A window of its own** on the desktop, once somebody can test it on real Windows.
6. **Server:** connections that stay open, PostgreSQL.

Not planned: embedded systems, inheritance, exceptions, macros.
