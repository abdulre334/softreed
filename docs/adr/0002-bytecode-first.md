# 2. A bytecode VM first, native code later
**Status:** accepted

**Decision.** Compile the typed tree to bytecode for a stack machine. Add Cranelift later behind the same tree; keep the VM as the reference.

**Rejected.** Walking the tree: slower, and deep recursion crashes the native stack. LLVM or Cranelift now: every language rule would be debugged through machine code. Producing C: users would need a C compiler.

**Cost.** Interpreter speed for the first year.
