# What works, and what does not

Four words, used the same way everywhere on this site:

| | Means |
|---|---|
| **Available** | Tested, and meant to stay as it is |
| **Experimental** | Works and is tested, but few real programs have used it. It may still change, with a note in the [changelog](../CHANGELOG.md) |
| **Planned** | Decided, not there yet |
| **Not supported** | Not there, and nobody has promised it |

All of it belongs to version 0.1.0, [the first public one](versions.md). "Tested" means tests of the project itself on Linux and in Chrome; [how SoftReed is tested](quality.md) says what was run where.

## The language and its tools

| | |
|---|---|
| Functions, structs, enums, generics, traits, patterns, modules, tests | **Available** |
| Text, collections, files, paths, JSON, CSV, dates in UTC, math, processes, logging | **Available** |
| `run`, `check`, `test`, `fmt`, `lint`, `doc`, `new` | **Available** |
| Programs in one file with `reed build --exe`, for the system that makes them | **Available** |
| Tasks: `task.all`, `task.map` | **Available** |
| Channels, shared values, time limits | **Experimental** |
| Bytes, regular expressions | **Experimental** |
| Packages from folders and Git | **Experimental** |
| Debugger, in the terminal and in VS Code | **Experimental** |
| Compiling to native machine code | **Planned** ([what it takes](adr/0031-native-and-async.md)) |
| A central list of packages | **Not supported** |
| `async`, operators for your own types, tuples | **Not supported** |

## What you can build

| | |
|---|---|
| Programs for the terminal | **Available** |
| Apps in the browser, `std.web` | **Experimental** |
| Services, `std.server`, with limits for each visitor | **Experimental** |
| SQLite databases, `std.sqlite` | **Experimental** |
| Apps that use an AI service | **Experimental**: they are made of the three above |
| Apps with a window of their own on the desktop | **Not supported** ([what it takes](adr/0030-desktop-and-phones.md)) |
| Apps for phones | **Not supported** (the same) |
| Other databases, WebSockets, HTTPS without a proxy | **Not supported** |

## Where it runs

| | |
|---|---|
| Linux, 64-bit Intel and AMD | **Available** |
| Windows 10 and 11 | **Experimental**: all tests and the installer pass on Windows Server at GitHub; checked by a person on one computer with Windows 11, never on Windows 10 |
| Linux on ARM | **Experimental**: tested under emulation only |
| Chrome, for the apps | **Available**. Firefox, Safari and Edge: nobody has tried them |
| macOS | **Experimental**: all tests pass on a Mac with Apple Silicon at GitHub. No person has tried the package |
| Signed installers | **Planned** ([what it takes](adr/0034-trust.md)) |

## What nobody has done yet

- No security expert from outside has reviewed SoftReed.
- No public service has run with it for a long time.
- No program in it has more than a few thousand lines. This website, with about 1,700, is one of the largest.

The [known limitations](known-limitations.md) have every detail, and the [roadmap](roadmap.md) what comes next.
