# 27. A debugger for editors
**Status:** accepted

**Decision.** `reed dap` speaks the Debug Adapter Protocol, which VS Code and other editors know. The program runs in its own process, in the editor's terminal, and connects back to the debugger.

**Why a second process.** The program can then read what you type and print where you expect it, and a program that hangs or crashes cannot take the debugger with it.

**How the two find each other.** The debugger listens on `127.0.0.1` only, on a port the system picks, for one connection. The program must first send a random word that it got through its environment, so another program on the computer cannot take its place.

**Rules**
- Debugging gives no extra rights: the permissions are those of the run.
- Looking at a value never runs code. That is why the watch window takes names, `.field` and `[n]`, not whole expressions.
- Without debugging nothing changes: the `Pause` instructions are only made when they are asked for.

**Left out:** conditional breakpoints, changing values, attaching to a program that already runs.
