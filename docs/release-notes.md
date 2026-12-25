# SoftReed 1.0.0, release candidate 1

SoftReed can now do a whole job: a program in the terminal, an app in the browser, and the service with a database behind it, in one small language and with one program to install.

**New since 0.2**

- **Web services:** `std.server`, `std.sqlite`, `std.crypto`. `reed new shop --api` starts one.
- **Browser apps** with their own design, pictures, fonts, addresses, timers and requests to servers. `reed new shop --web` starts one.
- **Traits**, conditions and alternatives in patterns, tasks on several cores.
- **Tools:** a VS Code extension with errors, completion and formatting; a debugger; documentation from comments; packages from folders.
- **Seven example apps**, guides, and a language and library reference whose code is run by the tests.

**Read this before you use it**

- This is a *candidate*. It has not yet run on real Windows; under Wine it passes every test. `self-check.cmd` tells you in a minute whether it works on yours. Please send us `self-check.txt`.
- Nobody outside the project has reviewed its security. Do not put data at risk with it.
- It is an interpreter and slower than Python in most of our measurements.
- The name has not been checked against trademarks.

What was tested, and where: 73 tests in Rust and 34 in SoftReed on Linux and, as Windows programs, under Wine; 61 checks in Google Chrome 159 on Linux; 300,000 damaged programs without a crash; the VS Code extension in VS Code 1.117. No known vulnerability in the crates it uses on 25 December 2026.

Everything that changed is in the [changelog](../CHANGELOG.md); everything that is missing is in the [limitations](known-limitations.md).
