# 32. Installers and packages
**Status:** accepted

**Decision.** One program file with everything inside, in the form that each system expects:

| System | For most people | Without installing |
|---|---|---|
| Windows | `setup.exe`, for one account, no administrator | portable `.zip` |
| Linux | `.deb`, `.rpm`; or `install.sh` without root | the same `.tar.gz` |
| macOS | `.tar.gz` with `install.sh` | the same `.tar.gz` |

**The installer does little.** The new `reed` tries itself out, keeps the old one, and puts itself in place (`reed upgrade --into`). `setup.exe`, `install.cmd`, `install.sh` and `reed upgrade` all use that code, so there is one thing to test. `setup.exe` adds what only Windows needs: the Path, the list of programs, the documents.

**Tools for Windows compared**

| | Judgement |
|---|---|
| **NSIS** | Free for every use, small, and runs on Linux too, so every release can be made and tried on one computer. Its texts hold 1,024 characters, which would cut a long Path; we change the Path through functions of Windows instead, with a test for 5,000 characters. **Chosen** |
| Inno Setup | Handles long texts by itself. Its authors [ask commercial users to buy a licence](https://jrsoftware.org/isorder.php), and it needs Windows or Wine to build |
| WiX, `.msi` | Right for companies that manage many computers. Installing for one account is awkward. Later, if a company asks |
| MSIX, Microsoft Store | Must be signed. The Store would sign it for us; needs an account, so it is the owner's decision |
| winget, Scoop, Homebrew | Only lists that point to a public download. After the first public release |

**The fixed folder** (`%LOCALAPPDATA%\Programs\SoftReed`) is deliberate: removing SoftReed can then never delete something else.

**Linux.** The programs are linked against glibc 2.28 with `cargo-zigbuild`, so they start on systems since 2018; until rc.6 they needed 2.39 from 2024. **Not taken:** musl, because its memory allocator would slow the VM down; Snap and Flatpak, because a sandbox around a compiler gets in the way; AppImage, because the program is one file already.

**macOS.** The sources compile for Apple Silicon; the last step, linking, needs files that only a Mac may have. The release workflow does it on GitHub. Until it has run, **there is no macOS package**. Intel Macs can build it themselves; Apple's last macOS for them is 26.

**No repository for `apt` or `dnf`** yet: it needs a server and a key that somebody guards.
