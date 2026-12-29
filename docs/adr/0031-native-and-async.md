# 31. Native code, `async`, other databases
**Status:** looked into, **not built**

**Native code.** The typed tree (`hir.rs`) is ready for a second back end.

| Way | Gain | Price |
|---|---|---|
| Better instructions for the VM | 1.2 to 1.5 times for what they touch, measured in rc.6 | days each. **Now** |
| Cranelift, compiling while the program runs | perhaps 5 to 20 times for arithmetic | months; memory that can be written and run, so `unsafe` |
| LLVM | the fastest | months; +50 MB or a tool that everybody must install |
| Making C or Rust | fast | everybody needs a compiler for it |

The gains in the last three rows are guesses from other languages, not measurements. A second back end must give the same results as the VM for overflow, errors and permissions, so every test has to run twice. This starts when a real program is too slow and better instructions do not help.

**`async`.** Threads with channels do the same for up to dozens of slow jobs ([decision 29](0029-streams.md)). Thousands of open connections would need more. No program has asked for it.

**PostgreSQL and MySQL.** The crate `postgres` works, but brings an async machine and some fifty crates. For one server SQLite is enough, and `db.migrate` now covers changing tables. PostgreSQL comes first when a program needs several servers.

**WebSockets.** See [decision 29](0029-streams.md).
