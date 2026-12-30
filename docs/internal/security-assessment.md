# Release and supply chain: security assessment

Made on 29 December 2026 for 1.0.0-rc.7 and brought up to rc.9, **by the project itself. It is not an independent review.** The model of attackers is in the [security model](../security-model.md#who-might-attack-and-what-stops-them).

## What is inside

| | |
|---|---|
| Crates | 65 over all systems, exact versions and hashes in `Cargo.lock`. `cargo audit` against 1,701 advisories: no known problem |
| Licences | MIT, Apache-2.0, ISC, BSD, Zlib, Unlicense. None asks to publish your own code. All texts: `THIRD-PARTY.txt` |
| C and assembly | SQLite and `aws-lc` (TLS). They are the largest part that Rust does not protect |
| Unsafe Rust of our own | four blocks in `meter/`, which count memory ([why](../adr/0035-limits-for-requests.md)); everywhere else `Cargo.toml` forbids it |
| VS Code extension | no dependencies; one file of JavaScript |
| Pages for the browser | one crate, `regex-lite` |
| For building only | NSIS, zig, `markdown`; GitHub's own three actions, pinned to commits |

## What was looked at

| Part | Finding |
|---|---|
| Changing the `PATH` on Windows | **A mistake was found and corrected before release:** a first version of the installer replaced the whole `Path` by ours. The test that found it stays: 5,000 characters, foreign letters, `%NAMES%`, both kinds of values, entries that only begin alike, removing |
| Replacing the program | The old one stays until the new one has worked, in reserve afterwards. Tested: wrong SHA-256, a program that does not start, one that starts and fails, one that fails only in its place |
| Lists of releases | Only plain file names, only known channels, at most 1 MB; programs at most 100 MB; `https` only |
| Unpacking | `reed` unpacks no archives. Packages from Git are read file by file, with checked names |
| Path traversal, `CON`, `file.txt:x` | Refused; tests since rc.2 and rc.5 |
| Installer rights | Your account only; writes to its own folder, five keys of the registry and one shortcut |
| Starting other programs | By name: `git`, `code`, `reg` (Windows). No shell reads your text |
| Reports | `doctor` and the self-check replace your home folder by `~`, and show kinds of permissions, not hosts or folders. A test looks for a key and a host in the report |
| Paths of the build computer | Removed from the programs, except names of public crates |
| Secrets | `make.py` stops at files like `.env` or `.db` and at texts that look like keys. The whole Git history was searched for the same patterns: nothing |
| Network | `reed` connects only for `add`, `fetch`, `update`, `upgrade ADDRESS`, and for programs that you allowed to |

## What rc.9 corrected

We attacked rc.8 with programs, requests and files made for it. What held is in the [test report](test-report.md); this did not:

| | rc.8 | rc.9 | Test |
|---|---|---|---|
| **B1** Databases are never closed | After about 340 files the system gave no more; a server that opens a database in memory for each request grew without end | 32 files stay open, the one that rested longest is closed and opens again by itself, never in a transaction. Memory of a request ends with it. New: `db.close()` | `databases_do_not_pile_up` |
| **B2** Code that looks different from what it does | Invisible signs that turn text around were accepted ([CVE-2021-42574](https://nvd.nist.gov/vuln/detail/CVE-2021-42574)) | Refused everywhere in a source file | `signs_that_hide_code_are_refused` |
| **B3** A small file keeps the compiler busy for minutes | 70,000 names in one block | Refused above 10,000, at once | `endless_lists_of_names_are_refused_at_once` |
| **B4** A database in memory, used by another task | silently a new, empty one | an error | `databases_do_not_pile_up` |
| **B5** A route that can never fit | 404 for everybody, and no word to the developer | stops at the start, with the reason | `routes_that_cannot_work_stop_at_the_start` |
| **B6** Who is refused with 429 sometimes sees a broken connection | 2 of 7 runs of our own test | the answer arrives | `endless_queries_do_not_keep_others_waiting`, repeated |
| **B7** Wrong hints | a struct that holds itself was accepted; `ok` for something that may be missing gave six messages; `check` and `run` looked in different folders for the same import | corrected | `a_struct_cannot_hold_itself`, `the_wrong_pair_of_words_in_a_match_gives_one_error`, `a_file_beside_the_project_finds_its_neighbours` |

None of these gave a stranger access to files or data. B1 could stop a server.

**Three attacks are now part of the tests** (`tests/attack`): random programs that must do the same as in Python, damaged programs that must never crash the compiler, and malformed requests against a real server.

## What rc.8 corrected

Three ways for one visitor to stop a server, found by our own assessment of rc.7. Two of them contradicted these documents.

| | rc.7 | rc.8 | Test |
|---|---|---|---|
| **A1** A query without an end | ran for ever; 64 of them blocked the server | SQLite itself stops after 10 seconds of work for one request; the statement or transaction is undone | `one_request_cannot_stop_a_server`, `endless_queries_do_not_keep_others_waiting`, `a_task_can_end_the_work_of_a_database` |
| **A2** One request uses up the memory | the system ended the server | 256 MB for each request, 1 GB for all | `one_request_cannot_stop_a_server` (13 ways), `many_large_requests_share_what_there_is` |
| **A3** Half requests from one computer | nobody else got in for 20 seconds | 64 for each address; whoever has the most gives a place up; visitors take turns | `unfinished_requests_are_limited`, `nobody_can_take_all_places`, `clients_take_turns` |

While testing we found a fourth: visitors who ask for large answers and never read them. Those answers count now, and such visitors are ended after 30 seconds. Attacks with several addresses: `tests/load/load.py`, results in the [test report](test-report.md).

**Permissions and database access** were read again for these changes: a database still needs reading and writing for its folder, `ATTACH` stays refused, and each thread still has its own connection. After a stop the connection is closed, so nothing of a request stays open for the next one.

## Before the first push

Done on 29 December 2026, again, over all 36 commits and 8 tags:

| | Result |
|---|---|
| All 797 versions of all files, with `detect-secrets` | No secret. What it reported: letters inside the embedded WebAssembly that look like the name of a key by chance, the alphabet in the Base64 code, the published SHA-256 of `abc`, and words like `password: "long enough here"` in tests |
| Names of files that were ever committed: `.env`, databases, keys, logs, archives | none |
| Addresses of people | only authors of crates in their licences, and invented ones |
| Private facts | The name in the licence, on purpose. The account name `Hp` in one test of a Windows path. Notes in the test report about the owner's computer. Harmless in a private repository; look again before it becomes public |
| Unpacked packages, the same scan | the same findings, nothing else |
| Workflows, with `actionlint` and `zizmor` | nothing left. Corrected: the login of the checkout stayed on disk; `pip` would have been refused on new images; a second branch would have stopped the release |
| Every step of the CI job, from a fresh copy without a branch | passed on this Linux. **GitHub itself has not run them** |

## What is open

1. **Nothing is signed.** Whoever controls the place of a download controls the program. [What is needed](../adr/0034-trust.md).
2. **`web/reed.wasm` is a finished file in the sources.** A reviewer must build it again to trust it; CI does.
3. **The Windows program cannot be rebuilt byte for byte.** Its code comes out the same, but the time of building and the symbol table do not. The Linux program can.
4. **One maintainer, one build computer.** Until CI builds releases, you trust that computer.
5. **The installer for Windows has never run on a real Windows.**
6. `reed upgrade ADDRESS` trusts the server that you name.

## For an independent reviewer

There is a [package](security-review/README.md) with everything. In short:

Start where a mistake costs most:

1. `src/natives.rs`, `Perms`: permissions for files and hosts.
2. `src/server.rs`: the HTTP server, about 600 lines, our own.
3. `src/package.rs` and `src/setup.rs`: what comes from outside and ends up as a program.
4. `packaging/windows/setup.nsi`, `EditPath`.
5. `src/page.rs` and `web/runtime.js`: what a page may do.
6. `examples/notes/src/api.reed`: accounts. People will copy it.

`tests/fuzz.rs` damages programs at random; `FUZZ=100000 SEED=7 cargo test --release --test fuzz` runs more.
