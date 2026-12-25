# 12. The VM runs in the page
**Status:** accepted, December 2026

**Decision.** Compiler and VM are built for WebAssembly. A page contains the program's source, the VM and a small JavaScript runtime. The program runs in a worker. Text goes in and out; the module imports nothing.

**Rejected.** Compiling to WebAssembly directly: right in the long run, months of work now. Compiling to JavaScript: a second set of rules for numbers.

**Cost.** 1 MB per page, interpreter speed, source visible in the page.
