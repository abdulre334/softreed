# Benchmarks

**SoftReed is not a fast language yet.** These numbers exist to notice when it gets slower and to be honest about where it stands, not to win.

Linux-6.18.44-fc-v5796-x86_64-with-glibc2.39, 2 CPU(s), 11 rounds, median

SoftReed 1.0.0-rc.6; Python 3.13.18; Lua 5.4.6; rustc 1.100.1; go1.27.5; Node.js v22.24.0 

| Program | SoftReed | Python | Lua | Rust | Go | TypeScript |
|---|---:|---:|---:|---:|---:|---:|
| hello | 2 ms | 11 ms | 1 ms | - | - | - |
| fib | 173 ms | 191 ms | 107 ms | 7 ms | 10 ms | 38 ms, 39 MB |
| sieve | 350 ms, 52 MB | 268 ms, 34 MB | 268 ms, 98 MB | 12 ms | 12 ms | 64 ms, 63 MB |
| words | 307 ms | 126 ms | 59 ms | 33 ms | 40 ms | 63 ms, 43 MB |
| nbody | 246 ms | 157 ms | - | - | - | - |
| records | 852 ms, 339 MB | 274 ms, 99 MB | - | 226 ms, 201 MB | 346 ms, 124 MB | 143 ms, 122 MB |
| strings | 195 ms, 59 MB | 130 ms, 52 MB | - | 53 ms, 23 MB | 105 ms, 42 MB | 182 ms, 142 MB |
| files | 36 ms | 52 ms | - | - | - | - |
| parallel | 219 ms | 354 ms, 17 MB | - | 9 ms | 11 ms | - |

Processor: Intel Xeon at 2.10 GHz, shared virtual machine, so expect some noise: on another day everything was 15 to 20% slower, all languages alike. 29 December 2026. Release build with Rust 1.100.1. Python is CPython without its experimental JIT; Lua is the plain interpreter.

| Program | What it measures |
|---|---|
| hello | Starting up and ending |
| fib | Function calls: `fib(32)`, about 7 million calls |
| sieve | Changing items of a large list: primes up to 3,000,000 |
| words | Building text and counting in a map: 500,000 words. Our map is a sorted tree, the others use hash tables |
| nbody | Float arithmetic and struct fields inside a list: 50,000 steps |
| records | JSON: makes 100,000 objects, writes them as text, reads them again |
| strings | Splitting, changing, joining and searching 200,000 lines |
| files | 2,000 small files: write, list, read, remove |
| parallel | Arithmetic in 8 tasks on 2 cores; Python uses processes, Rust threads, Go goroutines |

**Method.** The programs do the same steps in each language, in the plain style of that language and without its special tricks. Whole processes are timed, the median of all rounds is shown, and the outputs are compared first. Run it yourself:

```text
python bench/run.py target/release/reed 15
```

**What this says.** Go and Rust are 9 to 29 times faster at pure computing and maps, and 2 to 4 times at text and JSON. Against Python, SoftReed is a little faster at calling functions, handling files and using several cores, and faster to start; it needs 1.3 to 1.5 times as long for lists, floats and text, 2.4 times for maps, 3 times for JSON. TypeScript is compiled while it runs. The `words` of TypeScript needs BigInt for one step, because its numbers are too small.

## Against the candidate before

In turns, 15 times each, the best in milliseconds. rc.8 counts the memory of every thread, which costs up to 6%:

| | rc.7 | rc.8 |
|---|---:|---:|
| fib | 166 | 177 |
| hello | 2 | 3 |
| nbody | 247 | 252 |
| parallel | 213 | 212 |
| records | 857 | 878 |
| sieve | 352 | 368 |
| strings | 192 | 195 |
| words | 303 | 307 |
| **`reed check`, 201 modules, 73,601 lines** | **34,000** | **320** |
| web server, requests a second, 8 visitors | not measured | about 18,500 |

## rc.5 and rc.6

In turns, 15 times each, median in milliseconds:

| | rc.5 | rc.6 |
|---|---:|---:|
| fib | 173 | 175 |
| **sieve** | **458** | **350** |
| words | 307 | 310 |
| nbody | 255 | 258 |
| records | 850 | 854 |
| strings | 193 | 194 |
| files | 37 | 37 |
| parallel | 235 | 216 |
| hello | 3 | 3 |
| checking 10,000 functions (50,000 lines) | 117, 79 MB | 120, 80 MB |
| web server, requests a second (10 runs each) | about 12,000 | about 11,900 |
| memory of that server | 9 MB | 13 MB |

Differences of 2 or 3% are noise here. The server needs more memory because it can now have more workers.

**The 5% of rc.5.** rc.5 needed 5% more time for the sieve than rc.4, without a change in the code on its path. Counted with valgrind, both carry out the same number of processor instructions: 447,175,632 and 447,178,695. So it was only the place where the compiler had put the machine code. That moves with every release, in both directions. To see real changes, count instructions. rc.6 needs 37% fewer for this program, because writing into a list and adding to a variable have their own instructions now.

## Web server

One answer of JSON, `{"id":"7","name":"Tea"}`; 20,000 requests from 32 clients on the same machine, a new connection each time; the middle of three runs. `bench/http` has the programs.

| | requests a second | half within | 99% within | memory |
|---|---:|---:|---:|---:|
| SoftReed | 11,900 | 2.2 ms | 7.8 ms | 13 MB |
| Go, `net/http` | 20,300 | 1.3 ms | 4.8 ms | 15 MB |
| Node.js, `node:http` | 20,600 | 1.3 ms | 5.0 ms | 64 MB |
| Python, `http.server` | 1,390 | 1.7 ms | 3.5 ms | 18 MB |

No request failed. The others can keep a connection open for many requests and are then faster still; SoftReed cannot.

## Compiling

A file with 10,000 small functions (50,000 lines), the middle of three runs:

| | seconds |
|---|---:|
| `reed run`, until the program has ended | 0.18 |
| `tsc` | 0.79 |
| `rustc`, without and with optimizing | 1.43 and 1.79 |
| `go build` after a change | 2.09 |

These do very different amounts of work: SoftReed makes bytecode, `tsc` only removes types, Rust and Go make fast machine code.

The times of this section are from 25 December (rc.3); `reed` alone was measured again and has not changed.

**Not measured:** large files, long-running programs, databases, Windows and macOS.
