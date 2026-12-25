# 18. A server without shared state
**Status:** accepted

**Decision.** The handler is an ordinary function from a request to a response. Several workers run it in parallel, each with its own VM and its own copy of all values. What requests share lives in the database.

**Why.** It is the only model in which one request cannot see or damage the data of another by mistake, and it makes every service testable without a network.

**Rejected.** One thread for everything: a slow request stops all others. Shared state with locks: the mistakes that value semantics exist to prevent.

**Cost.** A counter in memory is impossible. Each worker holds its own constants. Things that many requests read are read from the database each time.
