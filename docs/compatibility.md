# Compatibility policy

**Release candidates** (1.0.0-rc.7): the language is meant to stay as it is. Something may still change if testing on real Windows or real use shows a mistake; the changelog will say so.

**From 1.0:** a program that compiles keeps compiling and keeps its meaning in all 1.x releases. Exceptions: a security problem, or a program that only worked because of a compiler bug. When a new default would change behaviour, it applies only to projects that ask for the newer language version in `reed.toml`.

**Never covered:** the wording of messages, the bytecode, the Rust interface of the `softreed` crate, speed, and the experimental parts below.

**Experimental:** `std.web`, `std.server` and `std.sqlite`, the pages that `reed build` makes, the debugger (`--break`), packages, `std.bytes`, `std.regex`, and in `std.task` everything except `all` and `map`. They work and are tested, but few real programs have used them. They may still change in a 1.x release, always with a note in the changelog. The language itself and the rest of the library are not experimental.

## Systems

| | Tested how |
|---|---|
| Linux x86-64 | All tests natively; packages on clean Ubuntu 20.04 and 24.04 |
| Windows x86-64 | Self-check of rc.3 on one real computer. rc.7: under Wine, which is **not** a proof |
| Linux ARM64 | Library and examples under QEMU |
| macOS | Not tested. No package |
| Chrome | 159 on Linux |
| VS Code | 1.117 on Linux. The extension asks for 1.75 or newer |

An extension and a `reed` of the same release belong together; others mostly work, and the extension says when they differ. A project made with an older version works with a newer one of the same 1.x. Programs from `reed build` do not change when you upgrade: they carry the version that made them.
