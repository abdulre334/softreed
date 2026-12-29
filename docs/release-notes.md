# SoftReed 1.0.0, release candidate 9

SoftReed can now do a whole job: a program in the terminal, an app in the browser, and the service with a database behind it, in one small language and with one program to install.

**New since 0.2**

- **Web services:** `std.server`, `std.sqlite`, `std.crypto`. `reed new shop --api` starts one.
- **Browser apps** with their own design, pictures, fonts, addresses, timers and requests to servers. `reed new shop --web` starts one.
- **Traits**, conditions and alternatives in patterns, tasks on several cores.
- **Tools:** a VS Code extension with errors, completion and formatting; a debugger; documentation from comments; packages from folders and Git.
- **Eight example apps**, guides, and a language and library reference whose code is run by the tests.

**New since the second candidate:** packages from Git, channels and time limits for tasks, bytes and uploads, regular expressions, a linter, programs in one file, rename and references in the editor, a package for Linux, and much shorter JSON. Existing programs keep working; the one exception is in the [changelog](../CHANGELOG.md).

**New since the third candidate:** a debugger and a test panel in VS Code, versions of packages, answers that come piece by piece, servers that end in peace, typed JSON, drawing, keys and the clipboard in the browser, opening and saving files, CSV, and changing the tables of a database.

**New since the seventh candidate:** one visitor can no longer stop a server, with a query that never ends, with memory, or with hundreds of half requests. Checking a project with 200 modules takes a third of a second instead of 34. Over a hundred habits from other languages now get an answer that shows how it is written here. **Two unclear expressions are refused**: [what to change](migrating.md).

**New since the eighth candidate:** we attacked the program once more and corrected what we found, above all databases that were never closed: a service with a file for each customer stopped after about 340 of them. Browser apps can lead to other pages of their site and read their address. There are new guides about [types](types.md), [failures](failures.md) and [memory](memory.md).

**Read this before you use it**

- This is a *candidate*. Its self-check passed on one real Windows computer with release candidate 3; the full test suite ran only under Wine. `self-check.cmd` tells you in a minute whether it works on yours. Please send us `self-check.txt` if it finds a problem.
- Nobody outside the project has reviewed its security. Do not put data at risk with it.
- It is an interpreter: two to three times slower than Python at maps and JSON, about equal at calls and files, and 2 to 29 times slower than Go or Rust, the most at pure computing.
- The name has not been checked against trademarks.

What was tested, where, and what was not: [test report](test-report.md).

Everything that changed is in the [changelog](../CHANGELOG.md); everything that is missing is in the [limitations](known-limitations.md).
