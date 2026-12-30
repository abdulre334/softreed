# Speed of the internal builds

Taken out of the public [benchmarks](../benchmarks.md) on 30 December 2026.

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
