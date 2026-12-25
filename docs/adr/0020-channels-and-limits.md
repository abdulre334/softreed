# 20. Channels, shared values and limits, still without async
**Status:** accepted; adds to [17](0017-tasks.md), which rejected channels

**What changed.** 17 feared two things: waiting forever, and lost errors. Real programs needed progress, pipelines and time limits, so we looked for a form without the two.

**Decision.** Tasks stay inside the call that started them. Added are `Channel`, `Shared`, `try_all`, `race` and `within`.

- **Waiting forever is found.** The runtime counts the threads that looked at their channel since the last change and found nothing. If that is every thread, nobody can wake them, and the program stops with a message. A thread that was woken but did not run yet does not count, or the message could be wrong.
- **No locks in the language.** `Shared.update` computes a new value from a copy and stores it only if nobody was faster; else it starts again. A panic in between cannot leave a lock behind.
- **Values stay copies.** Handles to channels are the only thing that threads share, besides `Bytes`, which never change.
- **Stopping** is a flag that a task looks at every 4096 steps and whenever it waits.

**async/await rejected again.** It splits functions into two kinds, and every library with them. Its gain is many thousands of waiting jobs in little memory. A thread here reserves 32 MB of addresses but uses little real memory, and we allow 64 at once. Who needs ten thousand open connections in one program should not use SoftReed today.

**Cost.** Waiting tasks wake up 50 times a second to see whether they should stop.
