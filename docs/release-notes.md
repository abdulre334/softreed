# SoftReed 1.0.0, release candidate 2

SoftReed can now do a whole job: a program in the terminal, an app in the browser, and the service with a database behind it, in one small language and with one program to install.

**New since 0.2**

- **Web services:** `std.server`, `std.sqlite`, `std.crypto`. `reed new shop --api` starts one.
- **Browser apps** with their own design, pictures, fonts, addresses, timers and requests to servers. `reed new shop --web` starts one.
- **Traits**, conditions and alternatives in patterns, tasks on several cores.
- **Tools:** a VS Code extension with errors, completion and formatting; a debugger; documentation from comments; packages from folders.
- **Seven example apps**, guides, and a language and library reference whose code is run by the tests.

**New since the first candidate:** a professional pass over the look, the installer and the documents, and nine corrected faults. No new features.

**Read this before you use it**

- This is a *candidate*. Its self-check passed on one real Windows computer; the full test suite ran only under Wine. `self-check.cmd` tells you in a minute whether it works on yours. Please send us `self-check.txt` if it finds a problem.
- Nobody outside the project has reviewed its security. Do not put data at risk with it.
- It is an interpreter and slower than Python in most of our measurements.
- The name has not been checked against trademarks.

What was tested, where, and what was not: [test report](test-report.md).

Everything that changed is in the [changelog](../CHANGELOG.md); everything that is missing is in the [limitations](known-limitations.md).
