# Project audit and browser plan

> **Historical.** Written for an earlier version and kept for its reasons. What works today is in the [specification](../spec.md), the [guides](../../README.md#documents) and the [limitations](../known-limitations.md).

25 December 2026, before and during the first browser phase. The original brief, the real Windows results reported by the owner, all documents and the whole source were reviewed. Evidence is marked: **[W]** real Windows (reported by the owner), **[Wine]**, **[L]** Linux, **[C]** Google Chrome 159 on Linux.

## A. Original vision against what existed

| The brief asked for | State at the audit | Verdict |
|---|---|---|
| Research, naming, decisions, honest estimates | Done, 11 decision records | Matches |
| Safe, statically checked, no null, no silent conversions or overflow | Works | Matches |
| Runs on Windows with free tools | Works [W] | Matches |
| `new run check build test fmt` | All but `build` | Mostly |
| Specification that is true | Its examples run in the tests | Matches |
| Useful library | Text, collections, files, JSON, math; no dates, network, processes | Partly |
| Applications: web, desktop, services | **Nothing: terminal only** | **Largest gap** |
| Generics with traits | Three fixed bounds | Partly |
| Concurrency, native code, packages, editor | Nothing | Planned |

The core was sound. What it lacked was a reason to use it. That decided the next step.

## B. Technical state

**Claims checked again, not trusted:**

| Claim | Result |
|---|---|
| 45 Rust tests | True: 30 + 12 + 2 + 1 |
| 15 SoftReed tests | True: 5 + 8 + 2 |
| 450,000 damaged programs without a crash | Two runs, 250,000 and 200,000, **with the same seed**, the first on an earlier version. So the second mostly repeated the first. A fresh run with a new seed and more programs was made for this phase: 450,000 programs, no crash, no hole found |
| Windows | `run`, `new`, `test`, `fmt --check`, `check`, `repl` and `version` [W]. The whole suite only [Wine] |

**Bugs the audit and browser work found:**
1. `reed fmt` refused every file without a final line break. Nobody had tested that. Fixed, with a test.
2. The random test itself crashed on an empty program. Fixed.
3. Warnings were mixed with errors, so a beginner saw "never used" before the real mistake. Errors now come alone.

## C. Architecture

| Weakness | Blocks | What happened |
|---|---|---|
| The runtime used the system clock, terminal and disk directly | Browser | **Fixed**: the host supplies them |
| A program could only run from start to end; nothing could call back into it | Every app with events | **Fixed**: kept function values can be called |
| Modules came only from disk | Browser, packages | **Fixed**: modules can come from memory |
| `Msg.Typed` was not usable as a function | Pleasant UI code | **Fixed** |
| Functions with `mut` parameters are not values | `update` must copy its state first | Open. One shallow copy per event |
| No user-defined traits | Reusable libraries | Open, next language step |
| The parser stops at the first mistake | Editor support | Open, needed for the language server |
| Checking always covers the whole program | Editor support on large projects | Open. Half a second for 90,000 lines, so not urgent |
| Reference counts are not thread-safe | Tasks | Open, planned with tasks |
| Core types are found by their position in `core.reed` | Nothing yet; fragile | Open, guarded by a check |
| A ready-made `reed.wasm` in the repository | Trust, reproducibility | Accepted, with a test that it matches the sources ([ADR 14](../adr/0014-prebuilt-wasm.md)) |

Nothing required a redesign. The typed tree and VM carried over unchanged, and value semantics turned out to be an advantage (section D).

## D. What Chrome needs

**1. Running code.** Chrome runs JavaScript and WebAssembly. SoftReed's compiler and VM are Rust, so they can be built for WebAssembly as they are. *Works [C].*

**2. Reaching the page.** WebAssembly has no access to the page. Mozilla describes it as a second-class language on the web that needs JavaScript "glue" for every Web API [1]; a standard way around that, the Component Model, is being worked on but is not in browsers [1]. So some JavaScript is unavoidable today. *Works [C]: about 200 lines in `web/runtime.js`, with no app logic in it.*

**3. A way to describe screens.** Not HTML strings: they allow injection, know nothing about events, and cannot be checked. *Works [C], experimental: `std.web`.*

**4. Not freezing.** An endless loop must not take the tab with it. *Works [C]: programs run in a worker and can be stopped.*

**5. Data.** *Works [C]: `web.save` and `web.load`, kept by the browser.*

**6. Network, addresses per screen, own styles, drawing.** *Do not exist yet.*

**7. Accounts.** A login **cannot** be made safe by browser code alone: its user can read and change all of it. The server has to check again whatever the page checked [2], and has to store passwords with a slow hash; OWASP puts Argon2id first [3]. SoftReed has no server yet. The example is therefore a form that checks its input, says so, and stores nothing.

**Playground and app framework are different things.** The playground is a page to write and run code. An app is a page made from one program, without editor. They share the runtime.

## E. Comparisons

### How to get into the browser

| Option | Good | Bad | |
|---|---|---|---|
| **The VM as WebAssembly** | One implementation and one behaviour everywhere; compiler errors work in the page; ready now | About 1 MB per page; interpreter speed | **Now** |
| Compile SoftReed to WebAssembly | Fast, small | Months: memory management, traps and traces again in a second back end | Later, behind the same typed tree |
| Compile to JavaScript | Small, easy to debug | 64-bit checked integers are slow in JavaScript; a second set of semantics to keep equal | No |
| WASI and components | Standard for servers and plugins; 0.3 with async was ratified in June 2026 [4] | Not for browsers | For servers, later |

### How to describe an app

| Option | Fits SoftReed? |
|---|---|
| Calling the page's objects directly | No. Shared, changing objects are what the language rules out, and every call crosses the border |
| Components with hidden state (React hooks) | No. Rules about call order that a compiler cannot see |
| Signals | Partly. Needs shared cells |
| **State, view, update** (from Elm [5]) | **Yes.** State is a value, a screen is a value, each event gives a new state. Exactly value semantics. Messages are an enum, so `match` proves that none is forgotten, and `update` can be tested without a browser |

### Other choices

| Question | Choice | Why |
|---|---|---|
| Binding generator (`wasm-bindgen`) or by hand? | By hand | Text in, text out needs nine small functions. No imports means the module can reach nothing by itself |
| Several files or one? | One `.html` | Opens with a double click, no server, any free host |
| Find changes in Rust or JavaScript? | JavaScript | The page side must know the elements anyway |
| Protection | Content-Security-Policy with no network, and `wasm-unsafe-eval`, which allows WebAssembly without allowing `eval` [6] | An app cannot send data anywhere |

## F. Roadmap

The full plan with criteria, risks and hours is in [roadmap.md](../roadmap.md). Changed order: **browser first**, before traits and the editor, because it is what the owner wants to use, and use is what finds mistakes.

1. Browser foundation - this phase
2. Traits, dates, several syntax errors at once
3. Browser part 2: network requests with permission, addresses, own styles
4. Language server and VS Code
5. Server: tasks, HTTP, vetted password hashing. Only then real accounts
6. Native code and direct WebAssembly
7. Packages

## G. The chosen next step

**The browser foundation: WebAssembly build, `std.web`, `reed build`, playground.** Before traits, because a browser app can be written without them, but nobody can enjoy a language that only prints. Before network requests, because an app that keeps its data locally is useful and safe today.

**Finished when, and the result:**

| Criterion | Result |
|---|---|
| Existing tests still pass | Yes [L], [Wine] |
| A program written only in SoftReed makes a page that works by double click | Yes [C]: calculator, expense dashboard, registration form |
| Data survives a reload | Yes [C] |
| HTML typed by a user is shown, not run | Yes [C] |
| The page cannot reach the network | Yes [C] |
| An endless loop and running out of memory do not freeze the page | Yes [C] |
| Compiler errors are shown in the playground and lead to the line | Yes [C] |
| Tried in Chrome on real Windows | **Not yet** |

## Sources

1. Mozilla Hacks, February 2026: https://hacks.mozilla.org/2026/02/making-webassembly-a-first-class-language-on-the-web/
2. MDN, Insecure passwords: https://developer.mozilla.org/docs/Web/Security/Insecure_passwords
3. OWASP, Password Storage Cheat Sheet: https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html
4. Bytecode Alliance, WASI 0.3: https://bytecodealliance.org/articles/WASI-0.3
5. The Elm Architecture: https://guide.elm-lang.org/architecture
6. MDN, script-src: https://developer.mozilla.org/docs/Web/HTTP/Headers/Content-Security-Policy/script-src

The comparisons with React, signals and compiling to JavaScript, and those in the [design report](design-report.md) (LLVM, Cranelift, languages), partly rest on general engineering knowledge.
