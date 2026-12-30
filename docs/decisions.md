# Design decisions

Every decision that is hard to take back is written down: what was decided, why, what was rejected, and what it costs. Whoever wants to change one of them finds the reasons here first.

The short version of the ones that shape the language:

- **It is small, and one program does everything**, because a beginner should not have to choose tools ([18](adr/0018-server.md), [27](adr/0027-debugger.md)).
- **Values never share changes**, so nobody is surprised by a list that changed elsewhere, and tasks need no locks ([3](adr/0003-value-semantics.md)).
- **An error is a value**, and ignoring it does not compile ([4](adr/0004-errors-are-values.md)).
- **Numbers are checked**: too large stops the program ([6](adr/0006-checked-integers.md)).
- **Nothing without permission**: files, network and other programs are closed until you open them ([8](adr/0008-permissions.md)).
- **An interpreter first**, because it starts at once and is the same on every system; machine code may come later ([2](adr/0002-bytecode-first.md), [31](adr/0031-native-and-async.md)).

## All of them

- [1. Rust for the compiler and VM](adr/0001-rust.md)
- [2. A bytecode VM first, native code later](adr/0002-bytecode-first.md)
- [3. Everything is a value](adr/0003-value-semantics.md)
- [4. `Result` and `?`; bugs stop the program](adr/0004-errors-are-values.md)
- [5. Types on signatures, inference inside](adr/0005-typed-signatures.md)
- [6. One Int, always checked](adr/0006-checked-integers.md)
- [7. Maps and sets are sorted](adr/0007-sorted-maps.md)
- [8. No access to the system by default](adr/0008-permissions.md)
- [9. No third-party code in 0.1](adr/0009-zero-dependencies.md)
- [10. MIT or Apache-2.0](adr/0010-licence.md)
- [11. The command is `reed`](adr/0011-command-name.md)
- [12. The VM runs in the page](adr/0012-vm-in-the-page.md)
- [13. Apps are state, view and update](adr/0013-state-view-update.md)
- [14. `web/reed.wasm` is in the repository](adr/0014-prebuilt-wasm.md)
- [15. Vetted crates for what we must not write ourselves](adr/0015-dependencies.md)
- [16. Traits without trait objects](adr/0016-traits.md)
- [17. Tasks copy, and there is no async](adr/0017-tasks.md)
- [18. A server without shared state](adr/0018-server.md)
- [19. Packages from folders first](adr/0019-packages.md)
- [20. Channels, shared values and limits, still without async](adr/0020-channels-and-limits.md)
- [21. Packages from Git, by commit and hash](adr/0021-packages-from-git.md)
- [22. Bytes, regular expressions, and JSON in Rust](adr/0022-bytes-regex-json.md)
- [23. A program in one file is a copy of `reed` with the program behind it](adr/0023-standalone-programs.md)
- [24. Drawings are a list of shapes](adr/0024-canvas.md)
- [25. JSON becomes your own type, and says no to what does not fit](adr/0025-typed-json.md)
- [26. Keys, places on a canvas, and the clipboard](adr/0026-keys-places-clipboard.md)
- [27. A debugger for editors](adr/0027-debugger.md)
- [28. Versions of packages, and a registry later](adr/0028-package-versions.md)
- [29. Answers in pieces, and a server that ends in peace](adr/0029-streams.md)
- [30. Desktop windows and phone apps](adr/0030-desktop-and-phones.md)
- [31. Native code, `async`, other databases](adr/0031-native-and-async.md)
- [32. Installers and packages](adr/0032-distribution.md)
- [33. Upgrades that can be taken back](adr/0033-upgrade.md)
- [34. Signatures: what we have, and what is missing](adr/0034-trust.md)
- [35. Limits for each request and each visitor](adr/0035-limits-for-requests.md)
- [36. Two expressions that people read differently](adr/0036-unclear-numbers.md)
- [37. The website is written in SoftReed](adr/0037-website.md)
