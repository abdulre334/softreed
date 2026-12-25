# Benchmarks

**SoftReed is not a fast language yet.** These numbers exist to notice when it gets slower and to be honest about where it stands, not to win.

Linux-6.18.44-fc-v5705-x86_64-with-glibc2.39, 2 CPU(s), 15 rounds, median

SoftReed 0.1.0; Python 3.13.18; Lua 5.4.6 

| Program | SoftReed | Python | Lua |
|---|---:|---:|---:|
| hello | 2 ms | 13 ms | 1 ms |
| fib | 208 ms | 236 ms | 130 ms |
| sieve | 548 ms, 50 MB | 383 ms, 34 MB | 298 ms, 99 MB |
| words | 382 ms | 155 ms | 70 ms |
| nbody | 317 ms | 191 ms | - |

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

**Compiler.** A generated file with 90,000 lines (10,000 functions) was read, checked, compiled and started in 0.5 seconds (version 0.1). The program `reed` is 2.2 MB on Windows; 0.8 MB of that is the browser build.

**Not measured yet:** input and output speed, long-running programs, concurrency (does not exist), Windows, and comparisons with compiled languages, which would be much faster.
