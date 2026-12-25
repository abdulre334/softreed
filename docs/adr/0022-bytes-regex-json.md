# 22. Bytes, regular expressions, and JSON in Rust
**Status:** accepted

**Bytes.** Pictures, uploads, keys and signatures are not text. `std.bytes.Bytes` never changes, so copies are free, also between threads. All rare kinds of values live in one variant of `Value` in Rust: with a thirteenth variant the compiler made the whole machine up to 40% slower. We measured this with an empty extra variant.

**Regular expressions** use the crate `regex-lite`: from the makers of `regex`, no dependencies, no `unsafe`, and searching takes time in proportion to the length of the text, whatever the pattern. So a pattern cannot be used to block a server. It is smaller and slower than `regex` and knows `\d`, `\w`, `\s` and `(?i)` only for ASCII. It is the only crate in the browser build; programs then behave the same everywhere.

**JSON** was written in SoftReed. Services do little else, so reading and writing moved to Rust, with the same rules and messages. `json.of(value)` makes JSON from any value and `at`/`item` read without steps in between, because real programs were full of `(x.get("a") ?? json.Json.Null).text()`.

**Signatures** use `hmac` from the same family as `sha2`.
