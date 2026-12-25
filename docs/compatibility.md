# Compatibility policy

**Release candidates** (1.0.0-rc.1): the language is meant to stay as it is. Something may still change if testing on real Windows or real use shows a mistake; the changelog will say so.

**From 1.0:** a program that compiles keeps compiling and keeps its meaning in all 1.x releases. Exceptions: a security problem, or a program that only worked because of a compiler bug. When a new default would change behaviour, it applies only to projects that ask for the newer language version in `reed.toml`.

**Never covered:** the wording of messages, the bytecode, the Rust interface of the `softreed` crate, speed, and anything marked experimental.
