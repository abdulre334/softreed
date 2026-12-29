# 15. Vetted crates for what we must not write ourselves
**Status:** accepted; replaces [9](0009-zero-dependencies.md) for the native program

**Decision.** TLS, password hashing and a database are not written by hand. The native program uses:

| Crate | For | Licence |
|---|---|---|
| `ureq` with `rustls` and `rustls-platform-verifier` | HTTP client, TLS, certificates of the system | MIT / Apache-2.0 / ISC |
| `rusqlite` with SQLite built in | database | MIT; SQLite is in the public domain |
| `argon2`, `sha2`, `hmac` | password hashes, SHA-256, signatures | MIT / Apache-2.0 |
| `getrandom` | random bytes of the system | MIT / Apache-2.0 |
| `serde_json` | messages of the language server | MIT / Apache-2.0 |
| `ctrlc` | ending a server in peace ([since rc.6](0029-streams.md)) | MIT / Apache-2.0 |

With what they need these are 65 crates, counted for all systems; `THIRD-PARTY.txt` has all licences, none asks for more than its notice. They are behind the feature `native`; the browser build has one, `regex-lite` ([why](0022-bytes-regex-json.md)).

**The HTTP server is our own**, about 300 lines. We looked at `tiny_http` and found no setting for time limits; without them a few slow clients can hold up a server. A small server that reads only what it understands was easier to make strict.

**Cost.** The program grew from 2.2 to about 9 MB. Building needs a C compiler and a download. We now have to follow security news of these crates (`cargo audit`).
