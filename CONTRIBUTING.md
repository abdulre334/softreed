# Contributing

Thank you for looking at SoftReed.

1. **Bug?** Open an issue with the smallest program that shows it, what you expected and what happened.
2. **Idea for the language?** Open an issue before writing code. Say which real program is hard to write today. Most ideas are answered with "not now", because everything added stays for ever.
3. **Code?** Small changes are easiest to accept.

Before you send a change:

```text
cargo fmt
cargo clippy --all-targets
cargo test --release
python3 tests/load/load.py target/release/reed   # Linux; after changes to the server
cargo run --release -- fmt --check lib
cargo run --release -- doc --std > docs/library.md
node tests/editor/extension.js target/release/reed
```

- A bug fix comes with a test that fails without it.
- A new rule comes with a program that is accepted and one that is refused, in `tests/lang.rs`.
- Change the specification and the changelog in the same commit. Code in `docs/` marked `reed` is run by the tests.
- A decision that is hard to undo gets a page in `docs/adr/`.
- Changes in `src/`, `lib/` or `web/src/` need a new `web/reed.wasm`; a test reminds you, and [architecture](docs/architecture.md#the-browser-build) says how.
- A new crate needs a decision record, and `python tools/third_party.py` writes its licence down.
- Never disable a failing test without writing down why.
- AI-written code is welcome if you have read it, understood it and can answer questions about it.

Your contribution is licensed under MIT and Apache-2.0, like the project. Do not copy code whose licence does not allow that.
