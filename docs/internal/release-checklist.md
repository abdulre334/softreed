# Is 1.0.0 ready?

**No.** State of 29 December 2026, for 1.0.0-rc.9. A line is only *passed* if it was really run, for this version, on that system.

## Blockers

These must be done before anything is called 1.0.0.

| | What | Who | State |
|---|---|---|---|
| B1 | The Windows check (`START-HERE.cmd`, made by `packaging/windows/verify/make.py`) on a real Windows, without FAILED or BLOCKED | owner | waiting |
| B2 | CI green on Windows and Linux at GitHub: compiler, library, examples, extension, Chrome | needs a private repository and the owner's yes | never run |
| B3 | The *Release files* workflow: installer on a fresh Windows, packages on Ubuntu, Debian, Fedora, Rocky | the same | never run |
| B4 | The name: a search in trademark registers, and a decision | owner | never done |
| B5 | B1 to B3 once more for the **final** 1.0.0 files. rc.9 cannot be renamed; the version is inside | after B1 to B4 | open |
| B6 | A way to report security problems that works. `SECURITY.md` points to a page that only a public repository has | owner | open |
| B7 | Every failure from B1 to B3 is corrected and has a test, or is written down as a limitation that loses no data and opens no permission | project | open |

## Not blockers, but the owner's decision

| | What | Consequence without it |
|---|---|---|
| D1 | Independent security review | 1.0.0 may be released, but must say clearly: *not reviewed, not for data that could hurt people* |
| D2 | Signed files | Windows warns, and some computers refuse completely ([options](../adr/0034-trust.md)) |
| D3 | macOS | 1.0.0 without a macOS package |
| D4 | Real ARM | The ARM packages stay *tested under emulation* |

## What does not hold back 1.0.0

Results of AI assistants (none yet), a real domain, more examples. They are worth doing, but nothing breaks without them.

## Everything, one by one

| | Check | rc.9 |
|---|---|---|
| **Windows** | Self-check on a real computer | rc.3 passed; **rc.7, rc.8 and rc.9 not run** |
| | All tests | 125 of 128 under Wine; three need Git there. Wine proves nothing about Windows |
| | The new Windows check itself | under Wine: everything but the three parts that need the internet and Chrome there. Its questions for a person were not tried |
| | Debugger in VS Code, Ctrl+C, PowerShell | **not run** |
| **Linux** | All tests | passed |
| | `.deb`, archive on clean Ubuntu 20.04 and 24.04, offline | passed |
| | Debian, Fedora, RHEL | **not run** |
| **macOS** | Compiles for Apple Silicon | yes |
| | Runs | **not run**, no package |
| **Installer integrity** | The same program in installer, zip, `.deb`, `.rpm`, archive, upgrade | passed: compared by SHA-256 |
| | Linux program built again from the tag | passed: the same bytes |
| | Windows program built again from the tag | the same size and code; time of building, checksum and symbol table differ |
| | Signed | **no** |
| **VS Code** | Extension in the release belongs to the program | passed, a test compares them |
| | Works in VS Code on Linux | passed |
| | Works in VS Code on Windows | **not run** |
| **Documents** | Code in them compiles, links lead somewhere | passed |
| | Install guide followed by somebody else | **not done** |
| **History** | Source zip and bundle have the same commit and files as the tag, all commits and tags | passed |
| | Secrets in 797 versions of files | none ([how](security-assessment.md#before-the-first-push)) |
| **Checksums** | `SHA256SUMS.txt` fits all 12 files | passed |
| **Security** | `cargo audit` | nothing known |
| | Attacks: 24,000 random programs against Python, 10,000 damaged programs, 60 malformed requests, 500 rounds of nonsense for the editor and the debugger | passed, after the corrections of rc.9 ([list](security-assessment.md#what-rc9-corrected)) |
| | One visitor cannot stop a server: queries, memory, connections | passed on Linux, with several addresses |
| | [Package for reviewers](security-review/README.md) | ready |
| | Review from outside | **not done** |
| **Website** | Every page in Chrome at eight widths from 320 to 1920: nothing scrolls sideways; links, light and dark, accessibility rules, nothing foreign | passed |
| | On Netlify and Vercel | their own programs read the settings; **not put online** |
| **AI assistants** | Kit grades right and wrong answers of our own | passed |
| | ChatGPT, Gemini, Claude | **not tested** |
| **Older programs** | 119 files of all versions since 0.2, the chat app, the contrast extension | passed |
| **Upgrade, going back** | rc.8 to rc.9 and back | Linux passed; Windows only under Wine |
| **Limitations** | [Written down](../known-limitations.md) | yes |
