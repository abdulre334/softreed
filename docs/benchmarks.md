# Benchmarks

**SoftReed is not a fast language yet.** These numbers exist to notice when it gets slower and to be honest about where it stands, not to win.

Linux-6.18.44-fc-v5705-x86_64-with-glibc2.39, 2 CPU(s), 15 rounds, median

SoftReed 1.0.0-rc.3; Python 3.13.18; Lua 5.4.6; rustc 1.100.1; go1.27.5; Node.js v22.24.0 

| Program | SoftReed | Python | Lua | Rust | Go | TypeScript |
|---|---:|---:|---:|---:|---:|---:|
| hello | 3 ms | 14 ms | 1 ms | - | - | - |
| fib | 211 ms | 241 ms | 130 ms | 8 ms | 13 ms | 49 ms, 39 MB |
| sieve | 616 ms, 52 MB | 439 ms, 34 MB | 304 ms, 99 MB | 15 ms | 18 ms | 87 ms, 63 MB |
| words | 407 ms | 162 ms | 74 ms | 42 ms | 60 ms | 83 ms, 43 MB |
| nbody | 320 ms | 193 ms | - | - | - | - |
| records | 1112 ms, 339 MB | 316 ms, 99 MB | - | 245 ms, 201 MB | 394 ms, 125 MB | 165 ms, 122 MB |
| parallel | 296 ms | 430 ms | - | 11 ms | 13 ms | - |

Processor: Intel Xeon at 2.10 GHz, shared virtual machine, so expect some noise. 25 December 2026. Release build with Rust 1.100.1. Python is CPython without its experimental JIT; Lua is the plain interpreter.

| Program | What it measures |
|---|---|
| hello | Starting up and ending |
| fib | Function calls: `fib(32)`, about 7 million calls |
| sieve | Changing items of a large list: primes up to 3,000,000 |
| words | Building text and counting in a map: 500,000 words. Our map is a sorted tree, the others use hash tables |
| nbody | Float arithmetic and struct fields inside a list: 50,000 steps |
| records | JSON: makes 100,000 objects, writes them as text, reads them again |
| parallel | Arithmetic in 8 tasks on 2 cores; Python uses processes, Rust threads, Go goroutines |

**Method.** The programs do the same steps in each language, in the plain style of that language and without its special tricks. Whole processes are timed, the median of all rounds is shown, and the outputs are compared first. Run it yourself:

```text
python bench/run.py target/release/reed 15
```

**What this says.** Compiled languages are 10 to 40 times faster at pure computing. SoftReed is about as fast as Python at calling functions, slower with lists, maps and JSON, and faster to start. TypeScript is compiled while it runs. The `words` of TypeScript needs BigInt for one step, because its numbers are too small.

**Against the candidate before.** In turns, 15 times each: fib 234, sieve 574, words 378 and nbody 329 ms before; 214, 569, 373 and 313 ms now. JSON is now read and written by Rust code.

## Web server

One answer of JSON, `{"id":"7","name":"Tea"}`; 20,000 requests from 32 clients on the same machine, a new connection each time; the middle of three runs. `bench/http` has the programs.

| | requests a second | half within | 99% within |
|---|---:|---:|---:|
| SoftReed | 8,020 | 3.2 ms | 12.5 ms |
| Go, `net/http` | 14,175 | 1.8 ms | 6.0 ms |
| Node.js, `node:http` | 14,438 | 1.8 ms | 6.8 ms |
| Python, `http.server` | 1,381 | 2.4 ms | 6.5 ms |

No request failed. SoftReed needed 9 MB of memory, Go 15 MB. The others can keep a connection open for many requests and are then faster still; SoftReed cannot.

## Compiling

A file with 10,000 small functions (50,000 lines), the middle of three runs:

| | seconds |
|---|---:|
| `reed run`, until the program has ended | 0.18 |
| `tsc` | 0.79 |
| `rustc`, without and with optimizing | 1.43 and 1.79 |
| `go build` after a change | 2.09 |

These do very different amounts of work: SoftReed makes bytecode, `tsc` only removes types, Rust and Go make fast machine code.

**Not measured:** files and disks, long-running programs, databases, Windows and macOS.
