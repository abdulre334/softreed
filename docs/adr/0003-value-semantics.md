# 3. Everything is a value
**Status:** accepted; the largest bet in the design

**Decision.** No references in the language. Contents are shared with reference counts and copied when one side changes them. `mut` lends a variable to a function.

**Why.** Reading a line is enough to know what it changes. No borrow checker, no cycles, no collector, and no data races later.

**Rejected.** Ownership and borrowing: too much to learn. Tracing collector: keeps shared changes. Swift's mix of value and reference types: two rules to remember.

**Cost.** Graphs need indexes. Sometimes a copy surprises. **Look again if** two of the three trial programs of stage 2 need workarounds.
