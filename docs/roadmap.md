# Roadmap

**Next: version 0.1.0**, the first public one. It is built and tested, and waits for the steps [below](#before-010).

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
| Windows x86-64 | works | Checked on one computer with Windows 11; the complete suite ran only under Wine |
| `reed doctor`, upgrades that can be taken back | works | |
| Signed programs and lists | planned | [Needs the owner](adr/0034-trust.md) |
| macOS | planned | Compiles; the workflow would link and test it |
| Native code | planned | [What it would take](adr/0031-native-and-async.md) |
| Desktop windows, phone apps | research | [What it would take](adr/0030-desktop-and-phones.md) |
| Rights for each package, removing copies at compile time | research | |

## Before 0.1.0

1. The installer and `self-check.cmd` pass on a real Windows computer, with Chrome. **Done on 30 December 2026.** Two faults in the look of the installer were found and corrected.
2. The tests run on GitHub, on Windows and on Linux.
3. There is a public place for the sources, the files and reports about security.
4. A search for the name. **Done on 1 January 2027**: nobody has "SoftReed" in the register of the United States. Other countries were not searched, and no lawyer was asked.

## Before 1.0

The number 1.0.0 is a [promise](versions.md#the-promise-from-10-on), so these come first:

1. People who did not write SoftReed have built something with it, and what stopped them is better.
2. Somebody from outside has reviewed the server, the permissions and the example with accounts.
3. A service has run in public for months.
4. Programs and lists are signed.

## Later

In this order, and each step only when real programs need it:

1. **What people trip over.** Several people who did not write SoftReed build something with it; what stops them comes first.
2. **Outside security review** of the server, the permissions and `examples/notes`. Until then: no promise that it is ready for production.
3. **Speed:** a faster VM first, native code later. Native code must give exactly the results of the VM.
4. **Browser:** rows of long lists that move instead of being redrawn, apps for the home screen of a phone, other browsers.
5. **A window of its own** on the desktop, once somebody can test it on real Windows.
6. **Server:** connections that stay open, PostgreSQL.

Not planned: embedded systems, inheritance, exceptions, macros.
