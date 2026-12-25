# Test report

SoftReed 1.0.0-rc.2, 25 December 2026. Programs built from commit `0d771ef`; only documents and the packaging script changed after it. Every line was run on that day. Lines marked *rc.1* were run on the first candidate and not repeated.

| Where | Result |
|---|---|
| Linux, native | All tests pass. One self-check question could not be tried |
| Wine | All tests pass. **This does not prove that it works on Windows** |
| Windows, native | Self-check: 9 of 9 on one computer. The full test suite has not run there |
| Chrome 159 on Linux | All checks pass |
| VS Code 1.117 on Linux, in a browser | What was tried works |

## Linux, native

| Test | Result |
|---|---|
| `cargo test --release` | 76 passed, 0 failed |
| `reed test tests/reed` (library) | 21 passed, 0 failed |
| `reed test examples` | 14 passed, 0 failed |
| `cargo clippy`, `cargo fmt --check` | nothing reported |
| Damaged programs, two new seeds | 120,000 programs, no crash |
| `cargo audit`, 110 crates | no known vulnerability |
| Programs written for 0.2 and rc.1 | 20 files, all still accepted by `reed check` |
| `self-check` | 8 of 9. Refusing a wrong certificate could not be tried, because this computer cannot reach `badssl.com` |
| Refusing a wrong certificate, own test server | refused (*rc.1*) |
| 16,000 requests to `examples/notes` | no error, 30 MB of memory (*rc.1*) |

The code blocks of the guides and the reference are compiled and run by `cargo test`. Blocks marked `text` are not.

## Wine

Wine imitates Windows on Linux. It has no real PowerShell, and its console, fonts, locks and security checks differ.

| Test | Result |
|---|---|
| `cargo test` as Windows programs | 76 passed, 0 failed |
| `self-check.cmd` from the package | 6 of 9. The other three need the internet or Chrome, which Wine did not have |
| `install.cmd` from the package | copies the files and starts `reed`. **The change of the `Path` was not tested** |
| First steps with the packaged `reed.exe`, in a folder with a space | `new`, `run`, `test`, `check`, `fmt`, `build`, `playground`, both templates and the tour work |

## Windows, native

The owner ran `self-check.cmd` on his computer on 25 December 2026 at 16:50 UTC and sent the result: **9 of 9 checks passed.**

- `reed new`, `run`, `test`, `fmt`, `check`, and `build`
- the tests of the library
- files are closed without permission
- umlauts, Urdu and emoji in names and text
- HTTPS with the certificates of Windows; a wrong certificate is refused
- a server with a database and passwords
- a page in Chrome: address, saved data, timer, server, picture, style

The report did not name the version of SoftReed or of Windows. It came minutes after 1.0.0-rc.2 was handed over. The self-check prints the version of SoftReed since then.

Not confirmed on Windows:

- `install.cmd`: does `reed` work in a new terminal? Does `install.cmd remove` leave the `Path` as it was?
- clicking and typing in the pages, and the look of the typefaces
- the 76 tests of `cargo test`; they ran as Windows programs only under Wine
- other computers and other versions of Windows

## Chrome

Google Chrome 159 on Linux, driven by `tests/browser/chrome.py`: 64 checks passed, 0 failed. They cover the playground, all example apps, the notes service with accounts, addresses, saved data, blocked connections, phone width and the bundled typefaces.

Contrast is at least 4.5 to 1 for all text of the playground and five apps, in the light and the dark theme. The playground can be used with the keyboard alone; Escape, then Tab, leaves the editor. No screen reader was used. Firefox, Safari and Edge were not tried.

## VS Code

The packaged extension in VS Code 1.117 (code-server on Linux): installing, colors, errors while typing that disappear after the fix, warnings, completion, hover and formatting work. Not tried: the Windows program of VS Code.

## Not tested anywhere

- The CI workflow on GitHub. It has never run.
- macOS and ARM.
- The real weather service; `examples/weather` was tried with a pretend one.
- Security by anybody outside the project.
- The name against trademark registers.
