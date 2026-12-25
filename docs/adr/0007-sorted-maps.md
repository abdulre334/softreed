# 7. Maps and sets are sorted
**Status:** accepted

**Decision.** `Map` and `Set` are ordered trees. Loops always go in key order.

**Why.** The same run gives the same output; nobody can slow a program down with chosen keys; no hash function to design.

**Rejected.** Random order: surprises beginners. Insertion order: needs a hash table and an index.

**Cost.** Lookup is logarithmic. `Float` cannot be a key, because NaN has no place in an order. If speed demands it, a separate `HashMap` can be added.
