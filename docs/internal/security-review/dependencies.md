# Dependencies and unsafe code

Made by `tools/inventory.py` from `Cargo.lock`. 65 crates are inside the programs for Windows, Linux and macOS together; each program has fewer.

**The compiler, the machine and the server have no unsafe Rust.** `Cargo.toml` forbids it for `src/`. The small crate `meter/` counts memory; its four `unsafe` blocks hand a call on to the allocator of the system ([why](../../adr/0035-limits-for-requests.md)). The small crate `web/` only denies it, because exporting function names for the browser needs the attribute `no_mangle`; it has no `unsafe` block.

48 of the crates have unsafe code. The column counts places in the text, not mistakes. *C* is the size of C and assembly sources in the crate, not all of which is built.

| Crate | Version | Licence | Asked for by us | Unsafe places | C, KB |
|---|---|---|---|---:|---:|
| argon2 | 0.5.3 | MIT OR Apache-2.0 | yes | 2 |  |
| aws-lc-rs | 1.20.0 | ISC AND (Apache-2.0 OR ISC) |  | 395 |  |
| aws-lc-sys | 0.48.0 | ISC AND (Apache-2.0 OR ISC) AND Apache-2.0 AND MIT AND BSD-3-Clause AND (Apache-2.0 OR ISC OR MIT) AND (Apache-2.0 OR ISC OR MIT-0) |  | 11301 | 42063 |
| base64 | 0.23.1 | MIT OR Apache-2.0 |  | 20 |  |
| base64ct | 1.8.3 | Apache-2.0 OR MIT |  | 4 |  |
| bitflags | 2.13.2 | MIT OR Apache-2.0 |  | 2 |  |
| blake2 | 0.10.6 | MIT OR Apache-2.0 |  | 26 |  |
| block-buffer | 0.10.4 | MIT OR Apache-2.0 |  | 4 |  |
| block2 | 0.6.2 | MIT |  | 91 |  |
| bytes | 1.12.2 | MIT |  | 141 |  |
| cfg-if | 1.0.5 | MIT OR Apache-2.0 |  | 0 |  |
| core-foundation | 0.10.1 | MIT OR Apache-2.0 |  | 204 |  |
| core-foundation-sys | 0.8.7 | MIT OR Apache-2.0 |  | 13 |  |
| cpufeatures | 0.2.17 | MIT OR Apache-2.0 |  | 9 |  |
| crypto-common | 0.1.7 | MIT OR Apache-2.0 |  | 0, forbidden |  |
| ctrlc | 3.5.4 | MIT OR Apache-2.0 | yes | 17 |  |
| digest | 0.10.7 | MIT OR Apache-2.0 |  | 0, forbidden |  |
| dispatch2 | 0.3.1 | Zlib OR Apache-2.0 OR MIT |  | 230 |  |
| fallible-iterator | 0.3.0 | MIT/Apache-2.0 |  | 0 |  |
| fallible-streaming-iterator | 0.1.9 | MIT/Apache-2.0 |  | 0 |  |
| foldhash | 0.2.0 | Zlib |  | 10 |  |
| generic-array | 0.14.7 | MIT |  | 78 |  |
| getrandom | 0.3.4 | MIT OR Apache-2.0 | yes | 92 |  |
| hashbrown | 0.17.2 | MIT OR Apache-2.0 |  | 453 |  |
| hashlink | 0.12.3 | MIT OR Apache-2.0 |  | 104 |  |
| hmac | 0.12.1 | MIT OR Apache-2.0 | yes | 0, forbidden |  |
| http | 1.6.0 | MIT OR Apache-2.0 |  | 64 |  |
| httparse | 1.10.1 | MIT OR Apache-2.0 |  | 78 |  |
| itoa | 1.0.19 | MIT OR Apache-2.0 |  | 16 |  |
| libc | 0.2.192 | MIT OR Apache-2.0 |  | 793 |  |
| libsqlite3-sys | 0.41.0 | MIT |  | 4172 | 10309 |
| log | 0.4.35 | MIT OR Apache-2.0 |  | 6 |  |
| memchr | 2.8.4 | Unlicense OR MIT |  | 333 |  |
| nix | 0.32.0 | MIT |  | 984 |  |
| objc2 | 0.6.5 | MIT |  | 881 |  |
| objc2-encode | 4.1.0 | MIT |  | 2 |  |
| once_cell | 1.21.4 | MIT OR Apache-2.0 |  | 47 |  |
| openssl-probe | 0.2.2 | MIT OR Apache-2.0 |  | 5 |  |
| password-hash | 0.5.0 | MIT OR Apache-2.0 |  | 0, forbidden |  |
| percent-encoding | 2.3.2 | MIT OR Apache-2.0 |  | 4 |  |
| rand_core | 0.6.4 | MIT OR Apache-2.0 |  | 2 |  |
| regex-lite | 0.1.9 | MIT OR Apache-2.0 | yes | 0, forbidden |  |
| rusqlite | 0.44.0 | MIT | yes | 517 |  |
| rustls | 0.23.49 | Apache-2.0 OR ISC OR MIT |  | 0 |  |
| rustls-native-certs | 0.8.5 | Apache-2.0 OR ISC OR MIT |  | 0 |  |
| rustls-pki-types | 1.16.0 | MIT OR Apache-2.0 |  | 2 |  |
| rustls-platform-verifier | 0.7.1 | MIT OR Apache-2.0 |  | 26 |  |
| rustls-webpki | 0.103.17 | ISC |  | 0 |  |
| security-framework | 3.7.0 | MIT OR Apache-2.0 |  | 401 |  |
| security-framework-sys | 2.17.0 | MIT OR Apache-2.0 |  | 4 |  |
| serde_core | 1.0.230 | MIT OR Apache-2.0 |  | 2 |  |
| serde_json | 1.0.157 | MIT OR Apache-2.0 | yes | 13 |  |
| sha2 | 0.10.9 | MIT OR Apache-2.0 | yes | 29 |  |
| smallvec | 1.16.7 | MIT OR Apache-2.0 |  | 83 |  |
| subtle | 2.6.1 | BSD-3-Clause |  | 2 |  |
| typenum | 1.20.1 | MIT OR Apache-2.0 |  | 0, forbidden |  |
| untrusted | 0.9.0 | ISC |  | 0 |  |
| ureq | 3.6.0 | MIT OR Apache-2.0 | yes | 0, forbidden |  |
| ureq-proto | 0.7.2 | MIT OR Apache-2.0 |  | 0, forbidden |  |
| utf8-zero | 0.8.1 | MIT OR Apache-2.0 |  | 3 |  |
| webpki-roots | 1.0.12 | CDLA-Permissive-2.0 |  | 0 |  |
| windows-link | 0.2.1 | MIT OR Apache-2.0 |  | 0 |  |
| windows-sys | 0.61.2 | MIT OR Apache-2.0 |  | 12530 |  |
| zeroize | 1.9.2 | Apache-2.0 OR MIT |  | 18 |  |
| zmij | 1.0.23 | MIT |  | 70 |  |
