# Versions and compatibility

**The first public version is SoftReed 0.1.0**, of 1 January 2027. This page says how versions are counted, what may change between two of them, and what each system has been tested on.

## How versions are counted

SoftReed follows [Semantic Versioning](https://semver.org). A version has three numbers, `MAJOR.MINOR.PATCH`:

| Step | Example | What it means for your programs |
|---|---|---|
| Patch | 0.1.0 to 0.1.1 | Corrections only. A program that compiles keeps compiling. The exception is a security problem, and then the notes say so |
| Minor, before 1.0 | 0.1.x to 0.2.0 | New parts, and changes that may ask you to edit something. The notes list each of them, with what to write instead |
| 1.0.0 | | The promise below begins |
| Minor, from 1.0 | 1.0.x to 1.1.0 | New parts only |
| Major | 1.x to 2.0.0 | Changes that break programs. None is planned |

**Why 0.1.0 and not 1.0.0?** The number 1.0.0 is a promise: that the language stays as it is, on systems where it was really tried, after people who did not write it have built things with it. The compiler, the library and the tools are there and tested, but that second half is still missing. [What must be true for 1.0](roadmap.md#before-10).

## The promise from 1.0 on

A program that compiles keeps compiling and keeps its meaning in all 1.x versions. There are two exceptions: a security problem, and a program that only worked because of a mistake in the compiler.

**Never covered:** the wording of messages, the bytecode, the Rust interface of the `softreed` crate, speed, and the experimental parts.

**Experimental:** `std.web`, `std.server` and `std.sqlite`, what `reed build` makes, the debugger, packages, `std.bytes`, `std.regex`, and in `std.task` everything except `all` and `map`. They work and are tested, but few real programs have used them. The language itself and the rest of the library are not experimental.

## Which version do I have?

```text
reed version          SoftReed 0.1.0
reed doctor           the same, with the exact build and the state of your installation
reed upgrade          which versions are kept on this computer
```

`reed doctor` may name a build, a few letters after the version. It says from which sources the program was made. It is meant for reports about mistakes and is not a version.

Install and return to an older version: [a new version](install.md#a-new-version).

## What belongs together

- **The VS Code extension** has the same number as the `reed` it came with. Others mostly work together, and the extension says when they differ.
- **Projects** made with an older version work with a newer one, within the rules above.
- **Finished programs and pages** from `reed build` do not change when you upgrade: they carry the version that made them.
- **Packages** have versions of their own ([packages](packages.md#versions)).

## Systems

| System | How it was tested |
|---|---|
| Linux, 64-bit Intel and AMD | All tests, and the packages on clean Ubuntu, Debian, Fedora and Rocky Linux |
| Windows 10 and 11, 64-bit | All tests and the installer on Windows Server at GitHub. By a person: installer, projects, server, VS Code and Chrome on one computer with Windows 11 |
| Linux, 64-bit ARM | Library and examples in an emulator |
| macOS, Apple Silicon | All tests and the installation at GitHub. No person has tried it |
| Chrome, for apps in the browser | Version 159 on Linux |
| VS Code | 1.117 on Linux. The extension asks for 1.75 or newer |

More about this: [how SoftReed is tested](quality.md).
