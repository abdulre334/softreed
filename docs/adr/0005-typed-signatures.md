# 5. Types on signatures, inference inside
**Status:** accepted. **Differs from the brief**, whose first example had an untyped parameter

**Decision.** Parameters and results always have written types. Bodies are inferred. No overloading, no conversions.

**Why.** Errors stay where the mistake is; checking is one pass; a signature is documentation that cannot be wrong.

**Rejected.** Inferring whole programs: a mistake here shows up there. Optional typing: two languages in one.
