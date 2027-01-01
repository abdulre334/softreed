# What is in SoftReed 0.1.0

**1 January 2027.** The first version that anybody can download: [files for Windows and Linux](../download.html). These notes say what it contains, so that you can decide whether it is for you.

## One program for the whole job

SoftReed is a statically typed language. The program `reed` holds the compiler and everything around it, about 10 MB, with nothing else to install.

| | |
|---|---|
| **The language** | functions, structs, enums, generics, traits, pattern matching, modules, `Result` and optional values instead of exceptions and null |
| **The library** | text, collections, files, JSON, CSV, dates, math, regular expressions, processes, logging, cryptography |
| **Terminal** | arguments, questions, and `reed build --exe` for one file that runs without SoftReed |
| **Browser** | apps from state, view and messages, built into one HTML file, or into a part of a page that you have |
| **Server** | HTTP routes, SQLite, accounts with hashed passwords, limits for each visitor |
| **Tools** | tests, formatter, linter, debugger, documentation, language server, VS Code extension, packages from Git |
| **Installation** | Windows installer and portable ZIP; `.deb`, `.rpm` and archive for Linux; archive for macOS; `reed doctor`, `reed upgrade` and the way back |

## Before you use it

- **It is a first version.** The language may still change in 0.2. The [rules for versions](versions.md) say how.
- **Nobody outside the project has reviewed its security.** Do not put other people's data at risk with it.
- **The files are not signed.** Windows warns, new Fedora refuses the `.rpm`, macOS refuses what came through the browser. [What to do](install.md).
- **Hardly anybody has used it.** All tests pass on Windows, Linux and macOS at GitHub, but one person has checked it by hand, on one computer with Windows 11.
- **It is an interpreter.** Against Python it is close at calls and files and up to three times slower at JSON; Go and Rust are 2 to 29 times faster ([benchmarks](benchmarks.md)).
- **The name** was looked for in the register of the United States, and nobody has "SoftReed" there. That is no legal advice, and other countries were not searched.

Everything that is missing is in the [known limitations](known-limitations.md), and how it was tested in [how SoftReed is tested](quality.md).

## Inside the project, before this version

SoftReed was built and tested inside the project before this version. Nothing of that was published, so there is nothing to upgrade from. The [design decisions](decisions.md) tell how the language became what it is.
