# 17. Tasks copy, and there is no async
**Status:** accepted; channels and limits came with [20](0020-channels-and-limits.md)

**Decision.** `task.all` and `task.map` run functions on threads of the system. Values are copied on the way in and out. The caller waits for all of them.

**Rejected.** Atomic reference counts, so that values can be shared: every copy of a value would cost more, also in programs without threads (not measured here). `async`: splits every library into two halves. Channels and free-running threads: bring back waiting forever and lost errors; a task here cannot outlive the call that started it.

**Cost.** Large values are copied. Tasks cannot report progress. A task that never ends blocks its caller.
