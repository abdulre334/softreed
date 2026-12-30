# SoftReed: research and design report

> **Historical.** Written for an earlier version and kept for its reasons. What works today is in the [specification](../spec.md), the [guides](../../README.md#documents) and the [limitations](../known-limitations.md).

Stage 0 report, 25 December 2026, describing version 0.1. The browser work that followed is in the [audit](audit.md). It explains what was decided and why. Decisions in short form are in [`adr/`](../adr); what works today is in the [specification](../spec.md).

How to read the evidence: **[n]** points to a source at the end that was read for this report. Statements without a number are general engineering knowledge or my own judgement, not something I verified for this report. Numbers about SoftReed were measured and can be repeated.

## Summary

| Question | Answer |
|---|---|
| What is it | A small, statically typed language where everything is a value, errors are visible in types, and a program can touch nothing without permission |
| Written in | Rust, with no dependencies and no `unsafe` |
| Runs on | A bytecode virtual machine. Native code comes later, from the same typed tree |
| Memory | Value semantics with copy-on-write reference counting. No borrow checker, no garbage collector, no cycles |
| Errors | `Result` and `T?` with `?`; bugs stop the program |
| Licence | MIT or Apache-2.0, user's choice |
| Name | **SoftReed** is my recommendation. It needs the owner's approval and a trademark search before publishing |
| Biggest risk | Not the compiler. It is years of work on libraries, tools and users |

## 1. Name

I looked up each name on crates.io, npm and PyPI on 25 December 2026 and searched the web for the strongest ones.

| Name | crates.io / npm / PyPI | Finding | Verdict |
|---|---|---|---|
| **SoftReed** | free / free / free | Web search found no product with this name | **Recommended** |
| SoftQalam | free / free / free | Same idea, but hard to spell for much of the world | Good second choice |
| SoftLoom | free / free / free | SoftLoom IT Solutions, a software company in Kerala, India [1] | Reject |
| SoftWick | free / free / free | No meaning that fits a language | Weak |
| SoftLang | free / free / free | Very generic; as far as I know also the name of a university research group on software languages | Reject |
| SoftScript | free / free / free | Suggests a scripting add-on, impossible to search for | Reject |
| SoftFlint, SoftWren, SoftCedar, SoftMint, SoftSpark | free | The second word is, as far as I know, already a language or major developer tool | Reject |

A reed pen is the original *qalam*: a simple tool, cut by hand, used to write for centuries. The name is short, easy to say and fits a writing tool.

**Conflicts to know about.** The plain word "reed" is taken on all three registries, and a small project called Reed translates between programming languages [2]. That is why the product must always be called SoftReed.

**The command is `reed`, not `soft`.** The brief suggested `soft new`. The `soft` command already belongs to Soft Serve, a popular Git server that is packaged for Windows, macOS and Linux [3]. Installing both would break one of them.

**Not checked:** GitHub names (the search needs a signed-in account), domains, and trademarks. Before publishing, search USPTO, EUIPO, WIPO and IPO-Pakistan for "SoftReed" in classes 9 and 42. The name is defined in two constants in `src/lib.rs` and in `Cargo.toml`, so changing it is cheap until the first release.

## 2. What other languages teach

| Language | What to learn from it | What to avoid |
|---|---|---|
| Rust | Safety without a garbage collector; enums, `match`, `Result`; error messages that teach | Learning cost and compile time. 61% of people in the 2020 survey found lifetimes tricky or very difficult [4]; slow compilation is still the most reported everyday problem in 2025 [5] |
| Go | One formatter, fast builds, one binary, a written compatibility promise [6] | Errors that are easy to ignore, `nil`. Seven years and three official proposals for better error syntax failed, and the team stopped trying in June 2025 [7]: **error handling must be right in version 1** |
| Swift | Value types as the normal case; optionals | Its type checker can need exponential time, because overloading and inference in both directions multiply [8] |
| Python | Reads like a description; interactive prompt | Mistakes in types appear at run time; packaging has many competing ways |
| JavaScript | Reach; closures everywhere | Silent conversions, two kinds of nothing (`null`, `undefined`) |
| TypeScript | Types can be pleasant and local | Types are unsound on purpose and disappear at run time |
| PHP | Trivial to start; honest about repair: version 8 changed `0 == "foo"` from true to false [9] | That repair had to break existing programs. Loose rules are cheap to add and expensive to remove |
| Java, C# | Compatibility over decades; excellent tools | Null in every reference; ceremony. (C# later added null checking as an option; retrofits stay partial) |
| Kotlin | Null safety and data classes in little code | Many ways to write the same thing |
| C, C++ | Control, and the C ABI that everything speaks | Memory errors. In Android, memory-safety bugs fell below 20% of all vulnerabilities in 2025 as new code moved to safe languages [10] |
| Zig | No hidden control flow; cross-compiling as a normal feature | Manual memory management is wrong for our audience |
| Julia | A numeric language can be friendly and fast | Delay before first result |
| Ruby | Joy matters | Anything can change anything at run time, so tools can prove little |
| Hylo, Koka | Research that values without references [11] and precise reference counting [12] can be fast | Young, small ecosystems |

### Answers to the fourteen questions

1. **Why people enjoy a language:** quick feedback, few surprises, messages that help, one obvious way.
2. **What makes one hard to learn:** ideas needed before the first useful program (lifetimes, build systems, module systems).
3. **Decisions that hurt for decades:** null, silent conversions, ignorable errors, code that runs at install time.
4. **Memory safety:** garbage collection, reference counting, ownership, or by hand. See section 6.
5. **Type errors:** checking before running, with no "any" type to fall into.
6. **Null and bad input:** optional types the compiler makes you open; parsing that returns a `Result`.
7. **Errors:** section 7.
8. **Concurrency:** the direction of travel is tasks that cannot outlive the block that started them; Swift accepted this design after four reviews [13]. Not in 0.1; see section 13.
9. **Dependencies:** section 12.
10. **Compatibility:** a written promise, plus a language version in each project so that new defaults do not change old programs, as Go does [6].
11. **A reliable compiler:** small stages, tests for wrong programs as well as right ones, random damaged input, no silent "should not happen".
12. **A successful ecosystem:** a real use where it is the best choice, tools that work on the first day, and people who answer questions. Not the feature list.
13. **What can be simplified:** references, null, exceptions, inheritance, overloading, header files, statement terminators, configuration.
14. **What to leave out on purpose:** the list in section 3.

## 3. Philosophy

> You can tell what a line does by reading that line.

1. **Local reasoning.** Values never share changes; a change to an argument is marked `mut` where it happens.
2. **Problems are visible.** A function that can fail or return nothing says so in its type.
3. **One way.** One loop over things, one string type, one formatter without options.
4. **Nothing by default.** No permissions, no conversions, no telemetry, no code that runs on import.
5. **Small enough to learn in a weekend.** A feature must remove more confusion than it adds.

Left out on purpose: null, exceptions, inheritance, operator and function overloading, implicit conversions, macros, global variables, shared mutable references, default and named arguments (perhaps later), semicolons.

## 4. Syntax

```reed
struct Item {
    name: Str
    price: Float
    count: Int
}

fn total(items: List[Item]) -> Float {
    items.fold(0.0, fn(sum, item) { sum + item.price * item.count.to_float() })
}

fn parse_count(text: Str) -> Result[Int] {
    let n = text.to_int().or_fail("\"{text}\" is not a number")?
    if n < 0 { fail("a count cannot be negative") } else { ok(n) }
}

let count = parse_count("3")?
let items = [Item { name: "tea", price: 2.5, count: count }]
print("total: {total(items).fixed(2)}")
```

**Changes to the examples in the brief**

- `fn greet(name) { ... }` without a type is refused. Types on function signatures are the cheapest documentation there is, they keep errors where the mistake is, and they keep checking fast (section 5). Inside functions types are inferred.
- `"Hello, " + name` works, but `"Hello, {name}"` is the normal way.
- `and`, `or`, `not` instead of `&&`, `||`, `!`: easier to read, and `!` is easy to miss.
- `List[Int]` instead of `List<Int>`: `<` stays "less than", so the parser never has to guess.
- `let` and `var` instead of `let mut`: changing is a normal thing to want, and needs one word.

## 5. Types

Static, sound, inferred inside functions, written out on signatures. Structs, enums with contents, generics, exhaustive `match`.

**Why inference stops at the function.** Swift shows what happens otherwise: a dozen lines can keep the compiler busy for 42 seconds before it gives up [14]. With no overloading and no conversions, each operator has one meaning, so one pass is enough. Measured: a generated file of 90,000 lines is parsed, checked, compiled and started in about 0.5 seconds on the test machine.

**Generics** are checked once, at the definition. In 0.1 they have three fixed bounds (`Eq`, `Ord`, `Key`). User-defined traits are the most important missing piece of the type system and are planned for 0.2. I held them back because they affect everything and cannot be taken back.

**Only `Int` and `Float`.** Eight integer sizes are a burden for the 95% of programs that count things. Sized integers will come with C interoperability, where they are needed. Overflow stops the program instead of wrapping, also in release builds.

## 6. Memory

| Approach | Safe | Easy | Predictable | Implementation | Problem for us |
|---|---|---|---|---|---|
| By hand (C, Zig) | no | no | yes | easy | Rules itself out |
| Ownership and borrowing (Rust) | yes | no | yes | very hard | The learning cost is the thing we want to remove |
| Tracing garbage collector (Go, Java) | yes | yes | pauses, more memory | hard | Shared changes stay possible, so reading code is not local; heavy for embedding and WebAssembly |
| Reference counting with references (Swift classes, Python) | yes | mostly | yes | medium | Cycles leak or need a second collector |
| **Values with copy-on-write** (Swift structs, Hylo) | **yes** | **yes** | **yes** | **medium** | Graphs need indexes; some copies surprise |

I chose the last one, and went further than Swift: there are **no** shared mutable references. Research calls this mutable value semantics: it bans sharing instead of mutation, so parts can change in place while each variable stays independent [11]. Three results follow for free:

- A value cannot contain itself, so counting frees everything. No cycle collector.
- Nothing is shared, so a future `task` cannot have a data race.
- The copies can largely be removed by a compiler later. Koka shows this with its Perceus algorithm, which is competitive with good garbage collectors [12].

**The honest cost.** Graphs and doubly linked structures are written with a list and indexes. Objects that many parts update (a cache, a window) need a different design or a future explicit `Shared[T]`. If that turns out to hurt too often in real programs, this decision has to be opened again; it is the largest bet in the design.

## 7. Errors

| Approach | Visible | Short | Problem |
|---|---|---|---|
| Exceptions | no | yes | Any line may leave; nobody knows what can be thrown |
| Error codes, Go's pair | half | no | Easy to ignore; much repeated text |
| **`Result` with `?`** | **yes** | **yes** | Joining different error types takes work |

Ignoring a `Result` is an error, not a warning. The usual `Error` holds a message; programs that react to different causes use their own enum. Bugs are not errors: they stop the program and cannot be caught, so nobody builds control flow on them. A server will later need to survive one failed request; the boundary for that will be a task, not a `catch`.

## 8. Compiler

```text
source -> tokens -> syntax tree -> checker -> typed tree (HIR) -> bytecode -> VM
          lexer.rs  parser.rs     check.rs   hir.rs             codegen.rs  vm.rs
                                                 \-> later: native code, WebAssembly
```

The typed tree is the important joint. In it every name is resolved, every operator has one meaning and no question is open. A native back end replaces the last two boxes and nothing before them. More in [architecture](../architecture.md).

## 9. Technology

**Implementation language.** Rust was your preference, so I tried to argue against it. Go would build faster and be easier for contributors, but brings its own runtime and is awkward to embed. Zig is attractive but not yet at 1.0. C++ repeats the memory problem in the one program that must not have it. C# would be pleasant on Windows but ties the language to a large runtime. Rust stays: enums and `match` fit compilers well, one source builds for all systems, and the result here is a single 1.3 MB program. Its cost is build time (about 20 seconds for a release build on two slow cores) and fewer people who can contribute.

**Back end**

| Option | Compile speed | Program speed | Work | Judgement |
|---|---|---|---|---|
| Walking the tree | instant | slowest | small | Deep recursion crashes the native stack |
| **Bytecode VM** | instant | interpreter class | medium | **Now** |
| Cranelift | fast | about like unoptimised LLVM | large | **Next** |
| LLVM | slow | best | large, heavy on Windows | Perhaps, for release builds |
| Producing C | slow | best | medium | Needs a C compiler on every machine |
| WebAssembly | fast | good | large | A target later, not the base |

An academic comparison found Cranelift only 20-35% faster at compiling than LLVM tuned for speed, with run time like unoptimised LLVM [15]. The Rust project measured 5-12% shorter incremental builds with it in early 2026 [16]. So the reason to prefer Cranelift is not magic speed: it is written in Rust, needs no separate installation on Windows, and is far smaller.

**Why not native code first?** Every rule of the language would have been debugged through machine code. With the VM, thousands of damaged programs can be tried in a few seconds. It stays useful for the prompt, for tests and as the reference that native code is compared with.

## 10. Runtime

A stack machine with specialised instructions, chosen by the checker (`AddI` never asks for types). Calls use heap memory, so endless recursion is an error message, not a crash; the limit is 100,000 calls. Output is buffered. A step counter lets a host stop a program that never ends.

Measured speed is in [benchmarks](../benchmarks.md). In short: start-up is quicker than Python's; on four compute programs it is about equal once and roughly 1.5 to 2.5 times slower three times. It is **not** a fast language yet and must not be advertised as one.

## 11. Standard library

Small, consistent, and written in SoftReed where possible (JSON is). Rules: arguments that can only be a bug stop the program; outside problems return `Result`; order is always defined (maps are sorted, folder listings too), so runs are repeatable. Sorted maps also cannot be attacked with chosen hash keys.

Next, in this order: dates, a better file API, processes, HTTP client. **HTTP and TLS will wrap a vetted Rust library; no cryptography will be written here.** That will end the zero-dependency rule for an optional part of the tool.

## 12. Packages

Not built. `reed.toml` refuses a `[dependencies]` section instead of ignoring it.

The threat is real: in September 2025 a self-copying worm infected over 500 npm packages [17], helped by scripts that npm runs on install [18]. The design:

1. **No code runs on install or import.** Already true of the language.
2. **Lowest version that satisfies everyone**, as in Go: a new release never enters a build by itself, and no solver is needed [19].
3. A lock file with SHA-256 of the contents; a mismatch stops the build.
4. First only `path` and `git` dependencies with an exact commit. No registry until there are packages worth sharing.
5. **Permissions per package.** A text-formatting package that wants the network must be visible as such. This is the feature that would be new; it needs the module system to carry permissions, so it is research, not a promise.
6. Two major versions of one package may exist side by side; two minor ones may not.

## 13. Interoperability and wider use

| Target | Plan | Honest view |
|---|---|---|
| Command line, automation | Works today | First home of the language |
| JSON, data processing | Works today for small data | Speed limits it |
| C ABI | After native code, in modules marked `unsafe` | Needed before most of the rest |
| Rust | Through the C ABI; embedding the VM in Rust programs is easier and possible now | |
| WebAssembly | The VM compiled to WebAssembly first (a playground), real output later | |
| JavaScript | Through WebAssembly | |
| Backend, REST | Needs networking and tasks | Second home, about 0.4 |
| Desktop, games | Through C libraries | Community, not core |
| AI, high-performance computing | Calling native libraries | Never by competing in raw speed |
| Embedded systems | **Not a goal** | Reference counting and a VM do not fit; Rust and Zig do this well. I recommend dropping it |

**Concurrency plan:** tasks tied to a block, results collected at its end, no shared variables (there are none), and no separate "async" kind of function. Reference counts are not thread-safe today; values will be copied or moved when they cross to another task.

## 14. Security and reliability risks

See the [security model](../security-model.md) and [known limitations](../known-limitations.md). The main ones:

| Risk | Level | Answer |
|---|---|---|
| A hole in the type checker | medium | The VM checks types again and reports an internal error instead of misbehaving; random tests look for exactly that message |
| Permissions bypassed | medium | Paths are resolved before comparing; tests cover `..`, links and absolute paths. A race between check and use remains |
| Wrong design discovered late | high | No stability promise before 1.0 |
| One maintainer | **very high** | Plain code, written decisions, no dependencies |
| Nobody uses it | high | Choose one niche and be better there |

## 15. Testing

Tests of accepted programs, rejected programs (with the message), run-time failures, the command line, the library (in SoftReed), the examples and every code block in the documentation. Random damage to real programs looks for crashes and holes. Numbers for this version are in the [changelog](candidate-changelog.md). The same suite runs on Linux and on the Windows build.

## 16. Repository

```text
src/        the compiler, VM and command (Rust)
lib/        the standard library (SoftReed)
tests/      Rust tests; tests/reed: tests written in SoftReed
examples/   programs to read
bench/      benchmarks in three languages and the script that runs them
docs/       specification, design, decisions
editors/    VS Code highlighting
```

One crate, on purpose. Splitting it helps when a second program (the language server) needs the front end.

## 17 and 18. Roadmap and time

The stages, their acceptance criteria and the time estimates are in the [roadmap](../roadmap.md). In short: a trustworthy 0.1 is months of part-time work, native code about a year, and a production-ready ecosystem is many person-years, whatever tools are used.

## 19. The trade-offs that matter

| We get | We pay |
|---|---|
| No aliasing bugs, no borrow checker | Graphs need indexes; some hidden copies |
| Types on every signature | A little more typing in tiny scripts |
| Overflow always stops | A check on every addition |
| Sorted maps | Lookup is logarithmic, not constant |
| A VM first | Slow programs for the first year |
| No dependencies | We wrote our own argument and TOML reading, and have no HTTP |
| Bugs cannot be caught | Servers must wait for tasks |

## 20. My recommendations

1. **Do not try to be a language for everything.** Your list of targets covers what Rust, Python, Go and JavaScript do together. Start with *small tools and automation that people can trust*: one file to install, permissions, clear errors. Nobody serves that well on Windows.
2. **Move the language server ahead of native code.** People judge a language in the editor within ten minutes; they measure speed much later.
3. **Move the package manager to the end.** It can only be designed well when modules and permissions have been used.
4. **Drop embedded systems.** It pulls against every other goal.
5. **Write three real programs before adding features.** Value semantics is a bet; only real use can confirm it.
6. **Get one outside reviewer** for the checker and the permission code before calling anything 1.0.

## Sources

Read on 25 December 2026, some only in the extract that the search showed.

1. SoftLoom IT Solutions, CB Insights: https://www.cbinsights.com/company/softloom-it-solutions
2. Reed, rhizome-lab: https://rhizome-lab.github.io/projects/reed.html
3. Soft Serve, "single binary called `soft`": https://git.secluded.site/soft-serve/blob/b4795733518be4ca1507e4221ee972e82171c28e/README.md
4. Rust Survey 2020: https://blog.rust-lang.org/2020/12/16/rust-survey-2020/
5. State of Rust Survey 2025: https://blog.rust-lang.org/2026/03/02/2025-State-Of-Rust-Survey-results and https://heise.de/-11205023 (27.3% name slow compilation)
6. Go, Backward Compatibility, Go 1.21, and Go 2: https://go.dev/blog/compat and https://go.dev/doc/godebug
7. Go, On | No syntactic support for error handling: https://go.dev/blog/error-syntax
8. Swift, Roadmap for improving the type checker: https://forums.swift.org/t/roadmap-for-improving-the-type-checker/82952
9. PHP RFC, Saner string to number comparisons: https://wiki.php.net/rfc/string_to_number_comparison
10. Google, Rust in Android: move fast and fix things: https://blog.google/security/rust-in-android-move-fast-fix-things/
11. Racordon and others, Native Implementation of Mutable Value Semantics: https://arxiv.org/abs/2106.12678, and Implementation Strategies, JOT 21 (2022): https://research.google/pubs/mutable-value-semantics/
12. Reinking and others, Perceus, PLDI 2021: https://www.microsoft.com/en-us/research/publication/perceus-garbage-free-reference-counting-with-reuse-2/
13. Swift, SE-0304 accepted: https://forums.swift.org/t/accepted-with-modifications-se-0304-structured-concurrency/51850
14. Why Swift's Type Checker Is So Slow: https://danielchasehooper.com/posts/why-swift-is-slow/
15. Comparison of the compile times of JIT back ends, CGO 2024: https://home.cit.tum.de/~engelke/pubs/2403-cgo.pdf
16. Rust project goal, improve rustc_codegen_cranelift: https://rust-lang.github.io/rust-project-goals/2026/improve-cg_clif-performance.html
17. CISA alert, 23 September 2025: https://www.cisa.gov/news-events/alerts/2025/09/23/widespread-supply-chain-compromise-impacting-npm-ecosystem
18. CERT/CC VU#534320: https://kb.cert.org/vuls/id/534320
19. Russ Cox, Minimal Version Selection: https://research.swtch.com/vgo-mvs
