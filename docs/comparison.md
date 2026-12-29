# SoftReed next to other languages

Written on 26 December 2026, last changed on the 29th. Speed is measured ([benchmarks](benchmarks.md)); the rest is judgement, and the sources are named. SoftReed has one maintainer and almost no users, so every other language here is ahead in libraries, experience and trust.

| | What it does better than SoftReed | What people struggle with | What SoftReed takes from it |
|---|---|---|---|
| **Rust** | Speed, control over memory, a huge library | Slow compiling and high complexity ([survey 2025](https://blog.rust-lang.org/2026/03/02/2025-State-Of-Rust-Survey-results)) | `Result`, `match` that covers everything, helpful errors. Not the borrow checker: values are copied when needed |
| **Go** | Speed, one simple tool, servers under real load | Error handling and enums are common points of friction ([survey 2025](https://go.dev/blog/survey2025)); missing JSON fields become zero ([example](https://www.ardanlabs.com/blog/2025/05/json-the-fine-print-part-3.html)) | One program for everything, one format. But errors cannot be ignored, and `json.to` refuses missing fields |
| **Python** | Libraries for nearly everything; easy first steps | Type mistakes show up at run time | Readable code and a prompt. Types are checked before it runs |
| **TypeScript** | The whole web, the best editor support | Types vanish at run time: JSON has any shape it likes | Types that need few annotations. JSON is checked when it arrives |
| **Kotlin** | Android, a mature library, coroutines | Many ways to write one thing | Optional values with `?` and `??` |
| **Swift** | Native apps for Apple, fast native code | Its team calls the built-in JSON support [not the end state](https://forums.swift.org/t/serialization-in-swift/46641) | Values that never share changes |
| **C#** | Desktop, games, tools, databases | A large language with much history | Tools that come with the language |

**Where SoftReed can be better:** one small program with checker, tests, formatter, server, database and web pages; nothing opens files or the network without permission; page and server in one language with the same types; no silent zero, null, overflow or ignored error.

**Where it is worse today:** 2 to 29 times slower than Go and Rust, the most at pure computing; no native programs; few libraries; no `async`; one real Windows computer tested, no Mac; no outside security review.

## What can be built

| Target | State |
|---|---|
| Command-line tools, automation, data processing | works |
| Browser apps | works; one HTML file, state and screen in SoftReed, look in CSS |
| Web services, REST, SQLite, accounts with hashed passwords | works; not reviewed from outside, no HTTPS of its own |
| Apps that ask an AI service | works, answers appear while they are written |
| Developer tools | works |
| Desktop windows | **no.** A program has a terminal or a page in the browser ([ways to get there](adr/0030-desktop-and-phones.md)) |
| Phones | **no apps.** Pages open in the browser of a phone |
| PostgreSQL, MySQL | **no** |
