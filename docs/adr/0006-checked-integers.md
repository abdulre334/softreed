# 6. One Int, always checked
**Status:** accepted

**Decision.** `Int` has 64 bits and leaving the range stops the program in every build. Wrapping has its own methods.

**Rejected.** Silent wrapping: wrong results. Checks only in test builds: programs behave differently when it counts. Unlimited size: slower, and memory grows without warning.

**Cost.** One check per operation. Sized integers must come with C interoperability.
