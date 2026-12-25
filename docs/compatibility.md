# Compatibility policy

**Before 1.0:** anything may change in a 0.x release. Every breaking change is listed in the changelog with the way to update. Patch releases (0.1.x) never break programs on purpose.

**From 1.0:** a program that compiles keeps compiling and keeps its meaning in all 1.x releases. Exceptions: a security problem, or a program that only worked because of a compiler bug. When a new default would change behaviour, it applies only to projects that ask for the newer language version in `reed.toml`.

**Never covered:** the wording of messages, the bytecode, the Rust interface of the `softreed` crate, speed, and anything marked experimental.
