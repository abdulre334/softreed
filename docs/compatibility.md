# Compatibility policy

**Release candidates** (1.0.0-rc.3): the language is meant to stay as it is. Something may still change if testing on real Windows or real use shows a mistake; the changelog will say so.

**From 1.0:** a program that compiles keeps compiling and keeps its meaning in all 1.x releases. Exceptions: a security problem, or a program that only worked because of a compiler bug. When a new default would change behaviour, it applies only to projects that ask for the newer language version in `reed.toml`.

**Never covered:** the wording of messages, the bytecode, the Rust interface of the `softreed` crate, speed, and the experimental parts below.

**Experimental:** `std.web`, `std.server` and `std.sqlite`, the pages that `reed build` makes, the debugger (`--break`), packages, `std.bytes`, `std.regex`, and in `std.task` everything except `all` and `map`. They work and are tested, but few real programs have used them. They may still change in a 1.x release, always with a note in the changelog. The language itself and the rest of the library are not experimental.
