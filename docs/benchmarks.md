# Benchmarks

**SoftReed is not a fast language yet.** These numbers exist to notice when it gets slower and to be honest about where it stands, not to win.

Linux-6.18.44-fc-v5705-x86_64-with-glibc2.39, 2 CPU(s), 15 rounds, median

SoftReed 1.0.0-rc.1; Python 3.13.18; Lua 5.4.6 

| Program | SoftReed | Python | Lua |
|---|---:|---:|---:|
| hello | 3 ms | 14 ms | 1 ms |
| fib | 209 ms | 235 ms | 129 ms |
| sieve | 572 ms, 52 MB | 411 ms, 34 MB | 305 ms, 99 MB |
| words | 415 ms | 153 ms | 71 ms |
| nbody | 326 ms | 197 ms | - |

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

**Against 0.2.** Measured one after the other on the same machine, 0.2 needed 218, 534, 379 and 353 ms for fib, sieve, words and nbody: no difference beyond noise.

**Compiler.** A generated file with 90,000 lines (10,000 functions) was read, checked, compiled and started in 0.5 seconds (version 0.1). The program `reed` is about 9 MB; most of the growth since 0.2 is TLS and SQLite.

**Not measured yet:** input and output speed, long-running programs, tasks, databases, Windows, and comparisons with compiled languages, which would be much faster.
