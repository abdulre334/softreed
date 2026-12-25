# Test report

**1.0.0-rc.4 (26 December 2026)** adds `web.canvas`. Run again for it: `cargo test` on Linux (87 passed), clippy, and the Chrome check (67 passed, with exact pixels of a drawing). Everything below is from rc.3 and was **not** repeated for rc.4, also not on real Windows.

SoftReed 1.0.0-rc.3, 25 December 2026. The programs were built from commit `3f4d17f`; only documents, packaging and the text of the VS Code extension changed after it. Every line was run on that day.

| Where | Result |
|---|---|
| Linux, native | All tests pass. One self-check question could not be tried |
| Wine | 85 of 86 tests pass; the last one needs `git`, which Wine did not have. **This does not prove that it works on Windows** |
| Windows, native | Self-check: 9 of 9 on one computer. The full test suite has not run there |
| Chrome 159 on Linux | All checks pass |
| VS Code 1.117 on Linux, in a browser | What was tried works |
| macOS | **Never tried** |

## Linux, native

| Test | Result |
|---|---|
| `cargo test --release` | 86 passed, 0 failed |
| `reed test tests/reed` (library) | 42 passed, 0 failed |
| `reed test examples` | 14 passed, 0 failed |
| `cargo clippy`, `cargo fmt --check`, `reed lint examples` | nothing reported |
| Damaged programs, a new seed | 60,000 programs, no crash |
| The tests of tasks and channels, 40 times in a row | no failure |
| `cargo audit`, 112 crates | no known vulnerability |
| Programs written for 0.2, rc.1 and rc.2, and the owner's chat app | 23 files, all still accepted by `reed check` |
| Building twice from the same folder | the same file, byte for byte |
| `self-check` | 8 of 9. Refusing a wrong certificate could not be tried, because this computer cannot reach `badssl.com` |

What the tests of the new parts cover: packages that were tampered with, moved tags, links and scripts in packages, dangerous addresses; deadlocks, stopping, lost updates; uploads that are damaged or cut off; the published examples for HMAC-SHA-256, SHA-256 and Base64; a pattern that blocks other engines; JSON that others might read differently; renaming to a name that is taken.

The code blocks of the guides and the reference are compiled and run by `cargo test`. Blocks marked `text` are not.

## Wine

Wine imitates Windows on Linux. It has no real PowerShell, and its console, fonts, locks and security checks differ.

| Test | Result |
|---|---|
| `cargo test` as Windows programs | 85 passed, 1 failed: `packages_from_git`, no `git` there |
| `self-check.cmd` from the package | 6 of 9. The other three need the internet or Chrome |

## Windows, native

**1.0.0-rc.3**, on the owner's computer, 25 December 2026, 18:55 UTC: `self-check.cmd` 9 of 9. That includes the 42 tests of the library, so also tasks, channels, bytes, uploads, regular expressions, JSON and signatures. The report does not name the version of Windows.

1.0.0-rc.2, on the same computer and day: `self-check.cmd` 9 of 9; `install.cmd`, after which `reed` worked in a new terminal; `reed test`, `new --web`, `build`; a page in Chrome with typing and clicking; and a chat app with its own server that asks a service over HTTPS.

Never tried on Windows: packages from Git, `reed build --exe`, `install.cmd remove`, rename in VS Code.

## Chrome

Google Chrome 159 on Linux, driven by `tests/browser/chrome.py`: 64 checks passed, 0 failed. Contrast and keyboard were checked for rc.2; the pages did not change since. No screen reader was used. Firefox, Safari and Edge were not tried.

## VS Code

The packaged extension in VS Code 1.117 (code-server on Linux): colors, errors while typing, completion, hover, formatting; renaming a variable and a function that is used in two files; a refused name with its reason; find all references. Not tried: the Windows program of VS Code.

## Not tested anywhere

- The CI workflow on GitHub. It has never run.
- macOS and ARM.
- Packages from a real server over https or ssh; the tests use repositories on the same computer.
- Hundreds of tasks at once, and servers that run for days.
- Security by anybody outside the project.
- The name against trademark registers.
