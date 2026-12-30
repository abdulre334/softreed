# 36. Two expressions that people read differently
**Status:** accepted. **Refuses programs that earlier internal builds accepted**

`-5.abs()` gave `-5`: the minus belonged to the result. `a ?? b >= c` meant `a ?? (b >= c)`. Both are the rule in many languages, and both surprise people. The first one gives a wrong number without any message, which breaks our third principle: nothing goes wrong silently.

**Decision.** The compiler refuses both and shows the two ways to write it with parentheses. A minus before a *name* (`-x.abs()`) stays as it is, like in mathematics. So does `a ?? b + 1`, which means `a ?? (b + 1)`.

**Why now.** After a public version it could no longer change. All 103 example files since 0.2.0 and the owner's apps were checked: none uses either of them.

**Rejected.** Giving `-5.abs()` the other meaning: an old program would then compute something else without a word. A refusal cannot be overlooked.
