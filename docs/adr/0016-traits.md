# 16. Traits without trait objects
**Status:** accepted

**Decision.** Traits name functions with `self`; impls cover a whole type and stand next to the trait or the type; calls through a type parameter look the function up by the value's type at run time.

**Rejected.** Trait objects ("any Shape"): a second way to do what enums do, with its own rules for size and equality. Impls for part of a type (`List[Int]`): they make two impls overlap, and the rules for that are long. Associated types and constants: useful, but every program can do without them. Compiling a copy of each generic function for each type: faster, but larger and slower to compile; better decided together with native code.

**Cost.** Functions like `from_text` cannot be in a trait, because there is no `self` to look at. A trait call inside generic code costs a table lookup.
