# 29. Answers in pieces, and a server that ends in peace
**Status:** accepted

**Decision.** `request.open()` reads an answer while it comes, `server.stream` sends one while it is made, `web.stream` shows one while it arrives. No `async`: the code reads from top to bottom, and a thread waits.

**Why.** An AI service writes for half a minute. Without this the person looks at an empty page.

**Why threads.** `async` would divide the language into two kinds of functions. A waiting thread costs memory for a stack and little else; that is fine for dozens of slow answers, not for thousands. So the server now adds workers when all are busy, up to 64.

**Rules**
- `send` says `false` when the other side is gone or the server stops. A program that ignores it is stopped by the limit on computing time.
- An answer that breaks off is not closed properly, so the reader knows that something is missing.
- Ctrl+C, or `SIGTERM` from a service manager: no new requests, running ones have ten seconds, then `serve` returns. A second Ctrl+C ends at once.

**Cost.** One dependency more, `ctrlc`, because catching signals needs unsafe code, which this project forbids itself.

**Left out:** WebSockets. Everything that asked for them so far was one direction, from server to page.
