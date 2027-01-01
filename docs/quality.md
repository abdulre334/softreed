# How SoftReed is tested

This page says what is tested, how you can repeat it, and what nobody has tried yet. The same tests run [at GitHub](https://github.com/abdulre334/softreed/actions) after every change, on Windows, Linux and macOS, where everybody can look. No other company or expert has confirmed them.

## The tests

| What | How |
|---|---|
| Compiler and machine | 138 tests: programs that must run, programs that must be refused, and the exact help in each message |
| Library | 49 tests, written in SoftReed itself |
| Examples and documents | Every example has tests, and each block of SoftReed code in the documents is compiled and run. A document with a mistake stops the build |
| Tools | Formatter, linter, packages, debugger, language server, the VS Code extension |
| Apps in the browser | The real pages in Chrome: clicks, keys, a program that never ends, a program that wants more than it may |
| Server | Requests from several addresses at once, among them hundreds that never finish |
| Installation | Installing, upgrading, going back and removing, on clean systems without the internet |

Repeat it from the sources: `cargo test --release`, then `reed test tests/reed` and `reed test examples`.

## Attacks

Tests show that something works. Attacks look for what nobody thought of.

| Attack | What must happen |
|---|---|
| Random programs, run once in SoftReed and once in Python | the same output |
| Every simple function of the library with extreme values | an answer or a message, never a crash |
| Damaged programs, thousands of them | a message, never a crash |
| Malformed requests, tricks with paths and links | refused, and the server goes on |
| Programs that are extremely deep or large | refused at once |
| Nonsense for the editor and the debugger | an answer, never a crash |

The scripts are in the folder `tests/attack` of the sources. Everything they found was corrected and has a test now, so that it cannot come back unnoticed.

## This website

Its generator checks every link, title and description, and stops at the first that is wrong. Then every page is opened in Chrome at eight widths, from 320 to 1920 pixels. Nothing may be cut off or scroll sideways. The rules for accessibility are checked in light and dark, and so are the keyboard, the search, and the pages without JavaScript.

## What has not been tested

- **Windows** by more than one person: a person checked installer, projects, server, Chrome and VS Code on one computer with Windows 11. All tests pass on Windows Server at GitHub. Nothing ran on Windows 10.
- **macOS** by a person: only the tests ran, on a Mac at GitHub. **Linux on a real ARM computer:** never.
- **Fedora, Rocky Linux and Debian** outside of containers.
- **Firefox, Safari and Edge**, for apps made with SoftReed.
- **Screen readers:** the rules are checked by a program, not by somebody who needs one.
- **Months in public:** no service made with SoftReed has run for a long time.
- **Security:** nobody outside the project has reviewed it. See [security](../SECURITY.md).

The state of each feature is in [what works today](features.md).
