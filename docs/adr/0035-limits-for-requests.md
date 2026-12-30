# 35. Limits for each request and each visitor
**Status:** accepted

**The problem.** Our own assessment found three ways for one visitor to stop a server: a database query without an end was not stopped by any limit; one request could use up all memory, and then the system ends the program; and unfinished requests from one computer could take all 512 places. Our documents said otherwise about the first two.

**Decision.**

| What | How |
|---|---|
| Databases | SQLite asks every 4,000 steps whether it may go on. It ends for real; nothing keeps running behind the scenes. The time counts for a whole request, not for each query, so a loop of queries ends as well |
| Memory | Every thread counts what it takes from the system and gives back. The machine compares one number at each jump, call and library function. A function that can make much from little (`replace`, text of nested values, JSON) also looks on its way |
| All requests together | They add up. Under pressure those that use more than 1/64 of the total end first, so small requests keep working |
| Connections | All 512 are taken: whoever has the most gives one up for somebody with fewer. Work that has begun is never thrown away |
| Unfinished requests | 64 for each address. A proxy sends requests whole, so it is not affected |
| Turns | The next request is that of the visitor for whom the fewest are worked on. One address gets at most 48 of the 64 workers |
| Slow readers | 30 seconds of waiting, plus one second for every 10 KB taken |

A request that reaches a limit cannot go on: this is a stop, not an error that a program could catch and ignore. The visitor gets `503`, the log gets the reason and the name of the setting.

**One small crate with `unsafe`.** An allocator can only be written with `unsafe`. The compiler, the machine and the server still forbid it for themselves. `meter/` has 40 lines of code; its four `unsafe` blocks hand a call on to the allocator of the system, unchanged.

**Programs without a server have no limit for memory.** They belong to whoever starts them. A single text stays limited to 1 GB, now also for `a + b`.

**What it costs.** Measured against the build before, best of 15 runs each: between 0 and 6%, most for programs that do nothing but call functions ([benchmarks](../benchmarks.md)).

**Rejected.** A process for each request: safe, but far too slow for this server and different on Windows. A limit from the operating system for the whole program: then one request still ends all others. Refusing every address above a fixed number of connections: behind a proxy all visitors have the same address.

**What stays open.** Many computers together still win; that is the work of a proxy or a provider. The memory of the program itself can be about twice the total for a moment, because a text that grows is copied. A regular expression or a sort is not stopped in the middle, only after it.
