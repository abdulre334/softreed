# Roadmap

Four states are used everywhere in this project: **works** (implemented and tested), **partial**, **planned**, **research** (nobody knows yet whether it will work).

## Where we are

| Area | State | Notes |
|---|---|---|
| Lexer, parser, checker, bytecode, VM | works | |
| Functions, closures, structs, enums, generics, `match`, modules | works | |
| Generic bounds | partial | Three fixed ones; no user-defined traits |
| Error messages | partial | Only the first syntax error of a file is shown |
| `run`, `check`, `test`, `fmt`, `new`, `repl` | works | |
| Library: text, lists, maps, sets, files, JSON, math, environment | works | |
| Library: time | partial | Clock only, no dates |
| Permissions | works | See its limits in the [security model](security-model.md) |
| VS Code highlighting | partial | Not yet tried inside VS Code |
| Windows | partial | Test suite passes under Wine; not yet run on a real Windows machine |
| macOS | planned | Nothing known against it; never tried |
| Traits, dates, HTTP, processes, logging | planned | |
| Language server, debugger, linter, documentation generator | planned | |
| Native code, WebAssembly, C interoperability | planned | |
| Tasks (concurrency) | planned | |
| Packages | planned | Design in the [report](design-report.md#12-packages) |
| Permissions per package | research | |
| Removing copies at compile time | research | |
| Embedded systems | not a goal | |

## Stages

I changed the order of the brief: tests, the command and the formatter came first, because they make every later step safer; the language server moves ahead of native code; packages move to the end.

Hours are **developer-hours for one experienced programmer who uses Claude Code and reviews everything it writes**. Calendar time assumes 15 hours a week. They are judgement, not measurement; for work of this kind being wrong by a factor of two is normal.

### Stage 0-1: foundation (done, needs review)
Research, design, compiler, VM, command, library core, tests, documents.
- **Accept when:** the owner has approved the name, used the language on real Windows, and read the specification without finding a rule he disagrees with.
- **Left:** 40-80 hours.

### Stage 2: 0.1, the first public release
- **Deliver:** three real programs of 300+ lines written in SoftReed and what they taught us; several syntax errors at once; installers or zip files built by CI for Windows and Linux; a trademark search.
- **Accept when:** (1) all tests pass in CI on real Windows, Linux and macOS; (2) 24 hours of random testing find nothing; (3) five people who did not write it finish the getting-started guide without help; (4) no known bug that gives a wrong result; (5) every document example runs.
- **Risk:** value semantics annoys people in real programs. Better to learn it here.
- **Estimate:** 200-400 hours, 3-6 months.

### Stage 3: 0.2, traits and dates
- **Deliver:** user-defined traits, private design notes first; dates and times; processes; `reed doc`.
- **Depends on:** what stage 2 taught. **Tests:** every trait rule with an accepted and a refused program.
- **Risk:** traits are where simple languages stop being simple.
- **Estimate:** 300-600 hours, 5-10 months.

### Stage 4: 0.3, the editor
- **Deliver:** a language server (errors while typing, go to definition, completion, rename), a published VS Code extension, a parser that recovers from errors.
- **Accept when:** an answer takes under 100 ms in a 10,000-line project.
- **Risk:** the checker works on whole programs; it must learn to redo only what changed.
- **Estimate:** 400-900 hours, 6-14 months.

### Stage 5: 0.4, network and tasks
- **Deliver:** block-bound tasks, sockets, HTTP client and server over vetted libraries, logging.
- **Accept when:** a small REST service runs for a week under load without growing.
- **Risk:** reference counting must become safe across threads without slowing everything.
- **Estimate:** 600-1,200 hours, 10-18 months. A security review by someone else is required.

### Stage 6: 0.5, native code
- **Deliver:** `reed build` through Cranelift; the VM stays the reference.
- **Accept when:** both back ends give identical results for the whole test suite and for random programs; at least 5 times faster than the VM on the benchmarks.
- **Risk:** the hardest stage. Reference counting, stack traces and calling conventions all move at once, and a mistake gives wrong answers instead of messages. It also needs the first `unsafe` code.
- **Estimate:** 800-1,800 hours, 13-28 months.

### Stage 7: 0.6 and later, packages and interoperability
- **Deliver:** `path` and `git` dependencies with a lock file; C interoperability; WebAssembly.
- **Accept when:** a changed byte in a dependency stops the build; two machines build identical output.
- **Estimate:** 600-1,300 hours, 10-20 months.

## The ten estimates the brief asked for

| # | Work | Hours | At 15 h/week | One person with Claude Code? |
|---|---|---:|---|---|
| 1 | Research and architecture | 60-120 | 1-2 months | Yes. First version done |
| 2 | First working compiler | 150-300 | 2.5-5 months | Yes. First version done, unreviewed |
| 3 | Usable first language | 300-600 | 5-10 months | Yes |
| 4 | Stable 0.1, counting 1-3 | 500-1,000 | 8-16 months | Yes, with outside testers |
| 5 | Native compilation | 800-1,800 | 13-28 months | Possible, slow; a compiler engineer would help a lot |
| 6 | Useful standard library | 600-1,200 | 10-18 months | Yes, except the security review |
| 7 | Package manager | 300-700 | 5-11 months | Client yes; running a public registry no |
| 8 | Editor tooling | 400-900 | 6-14 months | Yes |
| 9 | Mature on three systems | 300-800 | 5-12 months | Needs users with those systems |
| 10 | Production-ready ecosystem | 10,000-30,000+ | 5-10 years with a team | **No** |

**Why AI help does not shorten the last row much.** It writes a lexer quickly. It does not find out what users need, earn trust, keep compatibility for years, or notice that a design is wrong before people have used it. The first version here was written quickly; reading it critically, using it and changing it is the larger part and is still ahead.

**Hardest parts, in order:** native code that agrees exactly with the VM; tasks without slowing single-threaded code; traits that stay simple; a language server that is fast on large projects; keeping promises after 1.0.
