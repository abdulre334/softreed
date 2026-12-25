# 14. `web/reed.wasm` is in the repository
**Status:** accepted for now

**Decision.** The finished WebAssembly file is committed, so that `cargo build` needs no extra target and works offline. It carries a fingerprint of the sources; a test fails when they differ.

**Rejected.** Building it during `cargo build`: everybody would need the WebAssembly target. Downloading it: no code from the network.

**Cost.** Reviewers must trust or rebuild a binary. The fingerprint finds forgotten rebuilds, not bad intent; CI should publish its own build for releases.
