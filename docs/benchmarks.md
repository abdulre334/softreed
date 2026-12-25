# Benchmarks

**SoftReed is not a fast language yet.** These numbers exist to notice when it gets slower and to be honest about where it stands, not to win.

Linux-6.18.44-fc-v5705-x86_64-with-glibc2.39, 2 CPU(s), 15 rounds, median

SoftReed 1.0.0-rc.2; Python 3.13.18; Lua 5.4.6 

| Program | SoftReed | Python | Lua |
|---|---:|---:|---:|
| hello | 4 ms | 16 ms | 2 ms |
| fib | 286 ms | 258 ms | 138 ms |
| sieve | 664 ms, 51 MB | 416 ms, 35 MB | 319 ms, 99 MB |
| words | 421 ms | 171 ms | 75 ms |
| nbody | 341 ms | 204 ms | - |

Processor: Intel Xeon at 2.10 GHz, shared virtual machine, so expect some noise. 25 December 2026. Release build with Rust 1.100.1. Python is CPython without its experimental JIT; Lua is the plain interpreter.

| Program | What it measures |
|---|---|
| hello | Starting up and ending |
| fib | Function calls: `fib(32)`, about 7 million calls |
| sieve | Changing items of a large list: primes up to 3,000,000 |
| words | Building text and counting in a map: 500,000 words. Our map is a sorted tree, the others use hash tables |
| nbody | Float arithmetic and struct fields inside a list: 50,000 steps |

**Method.** The programs do the same steps in each language, in the plain style of that language and without its special tricks. Whole processes are timed, the median of all rounds is shown, and the outputs are compared first. Run it yourself:

```text
python bench/run.py target/release/reed 15
```

**Against the first candidate.** Both programs were run in turns, 21 times each. Medians for fib, sieve, words and nbody: 236, 595, 372 and 338 ms before, 255, 590, 394 and 345 ms now. So `fib` became about 10% slower and the others stayed within 6%. The source of the engine did not change between the two; the likely reason is where the compiler places its machine code, which is not proven.

**Compiler.** A generated file with 90,000 lines (10,000 functions) was read, checked, compiled and started in 0.5 seconds (version 0.1). The program `reed` is about 9 MB; most of the growth since 0.2 is TLS and SQLite.

**Not measured yet:** input and output speed, long-running programs, tasks, databases, Windows, and comparisons with compiled languages, which would be much faster.
