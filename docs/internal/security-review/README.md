# For an independent security review

This folder helps somebody from outside to review SoftReed. **No such review has happened.** Everything here was written by the project, so please treat it as claims to be tested.

| Question | Where |
|---|---|
| What is it, and how is it built? | [Architecture](../../architecture.md) |
| Who might attack, and what stops them? | [Threat model](../../security-model.md#who-might-attack-and-what-stops-them) |
| What may a program do? | [Permission model](#permission-model), and [the whole table](../../security-model.md#what-a-program-can-do) |
| What is it made of? Where is unsafe code? | [Dependencies and unsafe code](dependencies.md) |
| What is tested? | [Security tests](#security-tests) |
| What did you find yourselves? | [Assessment](../security-assessment.md), [changelog](../candidate-changelog.md) under *Fixed* |
| What is known to be missing? | [Limitations](../../known-limitations.md), [not protected](../../security-model.md#what-is-not-protected) |
| Where should we look? | [Areas](#areas-that-need-independent-eyes) |

## The version to review

Tag `v1.0.0-rc.9`; `git rev-parse v1.0.0-rc.9` tells its commit. About 16,500 lines of Rust, 420 of JavaScript, and the library in SoftReed itself.

```text
git clone softreed-1.0.0-rc.9-history.bundle softreed
cd softreed && git checkout v1.0.0-rc.9
cargo test --release
FUZZ=100000 SEED=7 cargo test --release --test fuzz
```

## Permission model

1. A program starts with **no** permission. Reading, writing, environment, network, listening and starting programs are six separate switches; reading, writing, network and programs can be limited to a folder, host or name.
2. Who gives them: the command line, or `allow` in `reed.toml` when a project is run by its folder. **The author of a project writes that line.** Running one file ignores it.
3. Where they are checked: only in native functions, in `src/natives.rs` and `src/system.rs`, against `Perms` in `Host`. The language has no other way out: no foreign functions, no `eval`, no loading of libraries.
4. Paths are resolved (links, `..`) and then compared. On Windows device names and hidden streams are refused.
5. Hosts are checked again after each redirect.
6. Packages have the rights of the program, not their own.
7. In a browser there are no such permissions; the page's Content-Security-Policy limits connections to the hosts named at build time.
8. A program made with `--exe` carries its permissions inside. They protect its user from mistakes, **not** from its author.

What we would like to see broken: a program without `--allow-write` that writes; one with `--allow-read=a` that reads `b`; one with `--allow-net=x` that reaches `y`.

## Security tests

| Topic | Test |
|---|---|
| Files: links, `..`, devices, streams, other folders | `file_permissions_cannot_be_escaped`, `files_need_permission` |
| Network, database, programs, listening closed by default | `every_new_power_needs_permission` |
| `reed.toml` cannot widen a single file | `manifest_permissions_and_errors` |
| The server against broken, long, slow and strange requests | `a_server_answers_and_survives` |
| Queries without an end, memory, half requests, taking turns, large answers | `one_request_cannot_stop_a_server`, `endless_queries_do_not_keep_others_waiting`, `many_large_requests_share_what_there_is`, `unfinished_requests_are_limited`, unit tests in `src/server.rs`, `tests/load/load.py` |
| Answers in pieces, a visitor who leaves, 40 slow visitors | `answers_that_come_bit_by_bit` |
| Programs that never end | `programs_that_hang_can_be_stopped` |
| Packages: changed files, moved tags, links, scripts, strange addresses, circles | `packages_from_git`, `packages_that_cannot_work`, `package_versions_conflicts_and_the_cache` |
| Upgrades: wrong SHA-256, programs that fail at each step, plain `http` | `installing_and_the_doctor`, `upgrading_and_going_back`, `a_damaged_list_is_refused` |
| Reports without keys and names | `installing_and_the_doctor` |
| The debugger's word and connection | `breakpoints_steps_and_values`, `errors_and_terminals` |
| Pages: only known elements, checked messages, HTML stays text | `only_the_library_can_make_elements`, `messages_from_the_page_are_checked`, `tests/browser/chrome.py` |
| Password hashes, HMAC, SHA-256 against published examples | `tests/reed/std/system_test.reed` |
| Deep nesting, growing types, damaged programs | `hostile_nesting_is_refused`, `growing_types_are_refused`, `tests/fuzz.rs` |
| `Path` on Windows | `packaging/windows/test_setup.py` |

**What these tests do not do:** random requests against the server, random messages against the debugger or language server, random `reed.toml`, `reed.lock` and `releases.txt`, measuring time, attacks on the browser runtime by a changed page, anything on a real Windows.

## Areas that need independent eyes

In this order:

1. **The HTTP server** (`src/server.rs`, about 840 lines, our own). Request smuggling behind a proxy, chunked answers, the change from 2 to 64 workers, ending. **The limits of rc.9 are new:** who gives up a place, whose turn it is, and the counting of memory in `src/memory.rs` and `meter/`.
2. **Paths** (`src/natives.rs`, `Perms`). The gap between checking and using; short names (`PROGRA~1`), junctions, UNC paths and letter case on a real Windows.
3. **`reed upgrade` and the installers** (`src/setup.rs`, `packaging/`). Programs from outside end up being run. Nothing is signed.
4. **Packages** (`src/package.rs`). `git` is started with addresses from other people.
5. **The accounts of `examples/notes`**, because people will copy them: sessions, timing, limits, SQL.
6. **The page** (`src/page.rs`, `web/runtime.js`). `'unsafe-inline'` is allowed; is it really true that no HTML is parsed?
7. **The type checker** (`src/check.rs`). A hole there makes values of the wrong kind; the VM stops with `internal error`, which should be harmless. Is it?
8. **The debugger** (`src/dap.rs`): a port on `127.0.0.1`, a word in the environment.
9. **`web/reed.wasm`**, a finished file in the sources. Does your build give the same behaviour?

Out of scope, please: the VM is not a sandbox for hostile code against using up memory or time. But one *visitor* who stops a server is in scope.

## What we ask for

Findings with a program or request that shows them, how bad you think they are, and which commit. See [SECURITY.md](../../../SECURITY.md). We would publish your report unchanged, with your name if you like, also if it is unpleasant.
