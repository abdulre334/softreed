# 9. No third-party code in 0.1
**Status:** replaced by [15](0015-dependencies.md); still true for the browser build

**Decision.** Only the Rust standard library. Licence audit: nothing to audit. Building works offline.

**Cost.** A hand-written reader for a small part of TOML and simple option handling. HTTP, TLS and cryptography will **not** be written by hand; they will use vetted libraries and end this rule for that part.
