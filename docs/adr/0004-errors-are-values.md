# 4. `Result` and `?`; bugs stop the program
**Status:** accepted

**Decision.** Expected problems are values. Ignoring a `Result` is an error. Bugs (index, overflow, `panic`) stop the program and cannot be caught.

**Rejected.** Exceptions: invisible in signatures. Go's pairs: easy to ignore. A `catch` for bugs: becomes control flow.

**Cost.** A server cannot survive a bug in one request until tasks exist.
