# Test report

## 0.1.0, 1 January 2027, at GitHub

The first runs on computers that are not ours. [All of them](https://github.com/abdulre334/softreed/actions).

| | Windows Server | Ubuntu | macOS, Apple Silicon |
|---|---|---|---|
| Format, `clippy`, 138 tests, library, examples, lint, doctor, VS Code extension | passed | passed | passed |
| Apps in Chrome | passed | passed | not run |
| Load, attacks on the server, random programs, payment shop, AI kit | not run | passed | not run |
| Website: 61 pages in Chrome | not run | passed | not run |
| Packages: install, use, upgrade, back, remove | installer and portable: passed | six systems: passed | archive: passed, without upgrade |
| Known problems of 120 crates | | none | |

## 0.1.0, 30 December 2026, after the payment exercise

A [shop with Stripe Checkout](payment-exercise.md) was written in SoftReed and attacked. Ten weaknesses of SoftReed were found that way and corrected. Afterwards, on Linux x86-64:

| | Result |
|---|---|
| All tests | 138 and 1 of the meter: passed (7 are new) |
| Library, examples | 49 and 19: passed |
| Chrome 159: apps, playground, parts | passed |
| Old example files, `check` before and after | 64 files that stand alone: the same output |
| `cargo audit` | 120 crates against 1,709 known problems: none |
| Random programs against Python; damaged programs; extreme values in the library | 1,500; 1,500; 3,440 with new numbers: no difference, no crash |
| Load, one and several addresses | passed. Highest memory 2.4 GB for a moment, as before |
| Windows program under Wine: the system tests | 18 of 22 passed; the other 4 need Linux signals, paths or file rights |
| Installing on Ubuntu 20.04 and 24.04 and under Wine | passed |
| Cost of safe commits | 0.13 ms instead of 0.01 ms each on this disk |


## 0.1.0, 30 December 2026

The first version that will be public. Not published. What changed since 1.0.0-rc.9: `reed build --part`, four functions of `std.web`, the order of versions in `reed upgrade`, the documents and the website.

| Linux x86-64 | Result |
|---|---|
| All tests | 131 and 1 of the meter: passed |
| Library, examples | 49 and 19: passed |
| VS Code extension | passed |
| Chrome 159: apps, playground, five new checks for apps inside a page | passed |
| Every example of every earlier build | 135 files: accepted |
| `cargo audit` | 120 crates against 1,709 known problems: none |
| Load, one and several addresses | passed. Highest memory under attack 2.35 GB for a moment, as before |

| Attack | How many | Result |
|---|---|---|
| Random programs, once in SoftReed and once in Python | 12,000 with new numbers | no difference |
| Damaged programs for `check`, `lint`, `fmt` | 8,000 with new numbers | no crash |
| **New:** 172 functions of the library with extreme values | 10,320 calls | no crash, no hanging |
| Malformed requests and tricks with paths | 35 | refused, the server went on |

| Website, in Chrome | Result |
|---|---|
| 57 documents and 4 apps at eight widths, light and dark, keyboard, without JavaScript, accessibility | passed |
| Every link, button, list and old address; back, forward, reload | passed |
| The search: 263 results followed, keyboard, strange input, phone, a machine that does not load | passed |
| Addresses asked of Netlify's and Vercel's own programs on this computer | passed |

**Found and corrected while testing this version**

- The answer to `?q=` came after the first letters and removed what somebody had typed into the search. Test: *the address does not replace what was typed*.
- Two apps on one page would have brought the same names twice, and the second would not have started. Test in `tests/browser/chrome.py`.

**A real Windows, 30 December 2026.** Windows 11 (10.0.26300) of the owner, over 1.0.0-rc.3, Smart App Control off: **40 passed, 1 failed, 0 blocked, 1 skipped**; the self-check 10 of 10. Passed for the first time on a real one: the installer, back and forward, removal, Path, VS Code with extension and F5, Ctrl+C on a server, Chrome. Failed: the look of the installer (picture over the text, last lines cut off), corrected afterwards. Skipped: a project of his own.

**Not run for 0.1.0:** Windows 10, macOS, GitHub, Fedora and RHEL, real ARM, Firefox and Safari, a screen reader, a real Netlify or Vercel address, any AI assistant.

## 1.0.0-rc.9, 29 December 2026

| Linux x86-64 | Result |
|---|---|
| All tests, three times in a row | 130 and 1 of the meter: passed |
| Library, examples | 49 and 19: passed |
| Every example of every version since 0.2 | 119 files: accepted |
| Speed against rc.8, nine programs | the same, within 3% |
| Known holes in dependencies, `cargo audit` | 120 crates against 1,709 known problems: none |
| Load, one and several addresses | passed |

**Attacks.** All of them can be repeated with `tests/attack`.

| What | How many | Result |
|---|---|---|
| Random programs, once in SoftReed and once in Python | 44,400 | the same output, or both stop. One reached the limit of 1 GB and was ended with a message |
| Damaged programs for `check`, `lint` and `fmt` | 18,000 | no crash, no hanging, no text changed by `fmt` |
| Malformed requests and tricks with paths | 35 | all refused, and the server went on |
| Nonsense for the editor and the debugger | 500 rounds | no crash |
| Programs that are extremely deep or large | 30 kinds | refused at once; two of them were slow in rc.8 and are corrected |
| SQL that wants to leave its database, links and redirects of the web client, a hostile package, odd files | about 50 | all refused |
| Paths of Windows such as `\\?\`, `C:x`, `file::$DATA`, `CON` | 19, under Wine | no way out of the allowed folder |

What these attacks found is in [what rc.9 corrected](security-assessment.md#what-rc9-corrected).

| Website, in Chrome | Result |
|---|---|
| 105 documents at 320, 390, 600, 768, 960, 1024, 1280 and 1920 pixels | nothing scrolls sideways, nothing is cut off |
| Accessibility rules, light and dark; keyboard; without JavaScript; reduced motion | passed |
| Search, playground, three apps | passed |
| Deployment zips, unpacked again | the start page is at the top, every link leads to a file |
| Netlify's reader of `_headers`, `vercel build` | both accept them |
| On a real address, in Firefox or Safari, with a screen reader | **not tested** |

| Wine, **not a proof for Windows** | Result |
|---|---|
| All tests as Windows programs | 125 of 128. The other three need `git`, which Wine does not have |
| Installer, upgrade from rc.8, back, forward, Path, removal; the Windows check | see the [checklist](release-checklist.md) |

**Not run for rc.9:** real Windows, macOS, GitHub, Fedora and RHEL, real ARM, any AI assistant.

## After rc.8: 29 December 2026, second website

The program is that of rc.8: nothing in `src`, `lib`, `meter`, `web`, `editors`, `templates` or `examples` has changed.

| Linux | Result |
|---|---|
| All tests of rc.8 once more | 123 and 1 of the meter, 49 of the library, 19 of the examples: passed |
| Website | 15 tests of the generator, 2 of the search. Every page in Chrome: no request to others, not wider than 360 px, accessibility rules in light and dark, keyboard, reduced motion: passed |
| Settings | Netlify's reader of `_headers` and `vercel build` accept them. **Not put online** |
| AI test kit | our own 7 right programs pass, wrong ones are found, one that reads another file is stopped. **No assistant was tested** |

| Wine, **not a proof for Windows** | Result |
|---|---|
| The new Windows check | 32 passed, 1 failed (self-check: Wine has no internet and no Chrome there), 2 left out (VS Code, Ctrl+C). A blocked program and a changed file are reported as such. The questions for a person were not tried |

## 1.0.0-rc.8, 29 December 2026

| Linux, really run | Result |
|---|---|
| `cargo test --release`, and the crate `meter` | 123 and 1 passed, 0 failed |
| `reed test tests/reed`, `reed test examples` | 49 and 19 passed |
| `cargo clippy -D warnings`, `cargo fmt --check`, `reed lint examples` | nothing reported |
| Damaged programs, a new seed | 20,000, no crash |
| Chrome 159 | 84 checks passed |
| `tests/editor/extension.js` | 8 of 8 |
| Programs from the examples of 0.2.0 to rc.7; the owner's chat app and contrast extension | 103 files accepted; 12 tests pass |
| `cargo audit`, 120 crates | no known vulnerability |
| 160,000 requests from 8 addresses, some of them greedy | about 18,500 a second; memory, open files and threads stay the same from the first round to the fifth |

**Attacks from several addresses**, 5 seconds each, while five ordinary visitors ask (`tests/load/load.py`, 2 processors):

| Attack | rc.7: visitors who got no answer | rc.8 | rc.8: slowest answer |
|---|---|---|---|
| none | 0 of 1,205 | 0 of 1,200 | 2 ms |
| 300 half requests, 1 address | 0 of 1,176 | 0 of 1,910 | 6 ms |
| 1,200 half requests, 4 addresses | **552 of 998** | 0 of 1,846 | 1.0 s |
| 100 endless queries | **5 of 5** | 0 of 645 | 72 ms |
| 20 endless texts | **the server died** | 0 of 626 | 0.6 s |
| 200 slow requests | 0 of 10, each waited 6 s | 0 of 1,910 | 3 ms |
| readers who never read | 0 of 1,214, 2.6 GB of memory | 0 of 1,917, 0.7 GB | 7 ms |
| broken requests | 0 of 915 | 0 of 1,423 | 1.0 s |

The answers of a full second are the network code of Linux trying a connection again, not work of the server. During the endless texts the whole server used up to 2.4 GB for a moment, although the requests may hold 1 GB.

| Installing | Where | Result |
|---|---|---|
| `.deb`: install, use as another user, upgrade, remove; the archive: portable, installed, removed | clean Ubuntu 20.04 and 24.04, **without any network** | all passed, 19 steps each |
| rc.7 to rc.8, back, and forward again | the same two | passed |
| ARM64 programs, `.rpm` | library and examples under QEMU: 49 and 19 passed. The packages for ARM and the `.rpm` were **not installed** for rc.8 |

| Wine, **not a proof for Windows** | Result |
|---|---|
| All tests as Windows programs | 118 of 121. The other three need `git`, which Wine does not have |
| `setup.exe`: fresh, ten kinds of `Path`, upgrade from rc.7 while it runs, back, removing | 45 steps passed |

| The website (`tests/browser/site.py`) | Result |
|---|---|
| 95 documents in Chrome, with HTTPS and the headers of Netlify | no error, no request to anybody else, nothing wider than 360 pixels |
| Accessibility with axe-core, all documents, light; eight also dark; the search | nothing found. That is what a program can find, not a test by people |
| Search, playground, three apps, wrong address, without JavaScript | passed |
| Start page | 128 KB, 9 requests, no movement while loading |
| `vercel build` with the finished folder; `_headers` read by Netlify's own parser | accepted. **Not deployed anywhere** |

| **Not run for rc.8** | |
|---|---|
| Real Windows, macOS, real ARM, Fedora, the workflows at GitHub | nothing |


## 1.0.0-rc.7, 29 December 2026

| Linux, really run | Result |
|---|---|
| All tests of rc.6 before the work began | passed |
| `cargo test --release` | 110 passed, 0 failed |
| `reed test tests/reed`, `reed test examples` | 49 and 19 passed |
| `cargo clippy -D warnings`, `cargo fmt --check`, `reed lint examples` | nothing reported |
| Damaged programs, a new seed | 20,000, no crash |
| Chrome 159 | 84 checks passed |
| VS Code 1.117 in a browser (code-server) | the new extension: installed with `reed vscode`, rename, references, breakpoint, steps, values, test panel |
| `tests/editor/extension.js`, the extension against `reed` | 8 of 8 |
| Programs from the examples of 0.2.0 to rc.6; the owner's chat app and contrast extension | 87 files accepted; 12 tests pass |
| `cargo audit`, 119 crates | no known vulnerability |

| Installing | Where | Result |
|---|---|---|
| `.deb`: install, use as another user, upgrade, remove | clean Ubuntu 20.04 and 24.04, **without any network** | all passed |
| archive: portable, `install.sh`, a new login, `doctor`, remove, `.profile` as before | the same two | all passed |
| upgrade from rc.6, back, and forward again | Ubuntu 24.04 (rc.6 cannot start on 20.04) | passed |
| `.rpm`: install, start, remove | with `rpm` on an Ubuntu 20.04, without its check of dependencies | passed. **Not tried on Fedora or RHEL** |
| ARM64 program: library and examples | QEMU | 49 and 19 passed |

| Wine, **not a proof for Windows** | Result |
|---|---|
| All tests as Windows programs | 105 of 108. The other three need `git`, which Wine does not have |
| `setup.exe`: fresh, `Path`, a new terminal, `new`, `run`, `test`, `doctor`, removing | passed |
| ten kinds of `Path`, up to 5,000 characters with Urdu letters: added, not added twice, taken out | passed |
| upgrade from rc.6 while it runs, back, forward | passed |

| **Not run** | |
|---|---|
| Real Windows | **Nothing of rc.7.** Installer, SmartScreen, Smart App Control, virus scanners, PowerShell, VS Code there, the debugger there |
| macOS | The sources compile for Apple Silicon. Nothing was linked or run |
| The two workflows | They have never run on GitHub |
| Real ARM, Fedora, RHEL, Debian | |
| `reed upgrade` over the internet | Only from a server on the same computer |

## 1.0.0-rc.6, 29 December 2026

| Linux, really run | Result |
|---|---|
| `cargo test --release` | 103 passed, 0 failed |
| `reed test tests/reed`, `reed test examples` | 49 and 19 passed, 0 failed |
| `cargo clippy --all-targets`, `cargo fmt --check`, `reed lint examples` | nothing reported |
| Damaged programs, a new seed | 20,000 programs, no crash |
| The tests of the debugger, servers and streams, 25 times in a row | no failure |
| Chrome 159 | 84 checks passed. New: files, and the chat with a pretended AI service: growing answers, Stop, a refused question, an answer that breaks off, the key stays out of the page |
| VS Code 1.117 in a browser (code-server) | errors, completion, hover, format, rename, references; breakpoint, steps, values, calls; the test panel with a failed test at its line |
| Programs from the examples of 0.2.0 and rc.1 to rc.5 | 71 files, all accepted |
| The owner's chat app and contrast extension | accepted, their 12 tests pass |
| `cargo audit`, 119 crates | no known vulnerability |
| `self-check` | 8 of 9. Refusing a wrong certificate could not be tried: this computer cannot reach `badssl.com` |

| Wine, **not a proof for Windows** | Result |
|---|---|
| All tests as Windows programs | 99 of 102. The other three need `git`, which Wine does not have |

| **Not run for rc.6** | |
|---|---|
| Real Windows | Nothing at all. New and only seen under Wine there: the debugger. Never seen in a Windows program: ending a server with Ctrl+C, packages with versions |
| Real AI services | Groq and others could not be reached from here |
| macOS, ARM, Firefox, Safari, Edge | |
| The CI workflow, packages over a real https or ssh server, a public service for days | |

Speed against rc.5 and other languages: [benchmarks](../benchmarks.md).

## 1.0.0-rc.5, 26 December 2026

| What was run for rc.5 | Result |
|---|---|
| `cargo test --release`, Linux | 91 passed, 0 failed |
| `reed test tests/reed`, `reed test examples` | 45 and 14 passed, 0 failed |
| `cargo clippy --all-targets`, `cargo fmt --check` | no warnings |
| Damaged programs, a new seed | 20,000 programs, no crash |
| Chrome 159 on Linux | 75 checks passed: also keys, places on a canvas, the clipboard |
| Programs from the examples of 0.2.0, rc.1, rc.2, rc.3 and rc.4 | 58 files, all accepted |
| The owner's chat app and contrast extension | accepted, their 11 tests pass |
| `cargo audit`, 112 crates | no known vulnerability |
| Tests as Windows programs under Wine | 90 of 91; `packages_from_git` needs `git`. **Not a proof for Windows** |
| Speed against rc.4, 15 runs, median | fib 210 to 205 ms, words 367 to 362, nbody 308 to 313, sieve 565 to 598 |

**Not run for rc.5:** real Windows, VS Code, the Linux installer, comparing two builds byte by byte, the benchmarks against other languages.

## 1.0.0-rc.3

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
