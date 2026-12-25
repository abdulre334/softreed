# 23. A program in one file is a copy of `reed` with the program behind it
**Status:** accepted

**Decision.** `reed build --exe` copies the running `reed` and adds sources, permissions and a mark at the end. When it starts, `reed` looks at its own last bytes.

**Why.** It works today, for every program, with exactly the behaviour of `reed run`. Real native code stays a later step.

**Rules.** The permissions are fixed when it is built, and arguments cannot add any. Folders are meant from where it is started.

**Cost.** Each program has about 10 MB. The sources are inside and can be read. It is made only for the system that builds it. Signing a file for macOS or Windows has to happen after this step.
