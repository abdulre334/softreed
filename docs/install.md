# Install SoftReed

SoftReed is one program, `reed`, with compiler, library, debugger, templates and the VS Code extension inside. You do not need Rust, Python or Node.js.

| System | State |
|---|---|
| Windows 10 and 11, 64-bit Intel or AMD | All tests and the installer pass on Windows Server at GitHub. Checked by a person on one computer with Windows 11, with VS Code and Chrome. Never tried on Windows 10 |
| Linux, 64-bit Intel or AMD, glibc 2.28 or newer | Installed on clean Ubuntu 20.04 and 24.04, Debian 12 and 13, Fedora and Rocky Linux 8 |
| Linux, 64-bit ARM | The tests pass under emulation (QEMU). Never tried on a real one |
| macOS 11 and newer, Apple Silicon | All tests pass on a Mac at GitHub. No person has tried the package yet. Not for Macs with Intel |
| 32-bit systems, Alpine Linux | No |

The files are on the [download page](../download.html). To try the language first, without installing anything: [Playground](../playground.html).

## Windows

1. Double-click `softreed-...-windows-x86_64-setup.exe`. It installs for your account, without an administrator.
2. Open a **new** terminal (PowerShell or Command Prompt):

```text
reed version
reed new myapp
cd myapp
reed run
```

If VS Code is there, the installer offers its extension.

**Windows shows a warning, because the file is not signed** ([why](adr/0034-trust.md)). Compare its SHA-256 first, then *More info*, *Run anyway*. If Windows says that a policy has *blocked* it, there is no such button: see [Troubleshooting](#troubleshooting).

**Portable:** unpack `...-portable.zip` anywhere, also on a USB stick, open a terminal in that folder and type `.\reed version`. It changes nothing on the computer. `install.cmd` in it installs without a window.

## Linux

```text
sudo apt install ./softreed-...-linux-x86_64.deb      Debian, Ubuntu, Mint
sudo dnf install ./softreed-...-linux-x86_64.rpm      Fedora, RHEL (openSUSE: zypper)
```

**Fedora since 2026, and others with RPM 6, refuse packages without a signature** ("does not verify: no signature"), and ours have none yet. Compare the SHA-256 first. Then either use the archive below, or:

```text
sudo dnf install --nogpgcheck ./softreed-...-linux-x86_64.rpm
```

Without root, on any of them:

```text
tar xf softreed-...-linux-x86_64.tar.gz
cd softreed-...
./install.sh
```

It copies `reed` to `~/.local/bin`. Most systems have that folder in the `PATH` once it exists and you have logged in again; if not, `./install.sh --add-path` adds it in `~/.profile`. Or do not install at all: `./reed` works from its folder.

For ARM take the files with `aarch64`.

## macOS

For Macs with Apple Silicon. macOS refuses programs from the browser that Apple does not know, so take the archive with `curl`, compare it, and install it:

```text
curl -LO https://github.com/abdulre334/softreed/releases/download/v0.1.0/softreed-0.1.0-macos-aarch64.tar.gz
shasum -a 256 softreed-0.1.0-macos-aarch64.tar.gz
tar xzf softreed-0.1.0-macos-aarch64.tar.gz
cd softreed-0.1.0-macos-aarch64
./install.sh --add-path
```

All tests passed on a Mac at GitHub, but no person has tried this yet. Please [tell us](https://github.com/abdulre334/softreed/issues) how it went.

## VS Code

```text
reed vscode
```

installs the extension that belongs to your SoftReed, without the internet. By hand: `reed vscode --out=softreed.vsix`, then in VS Code *Extensions*, *...*, *Install from VSIX*. The extension finds `reed` in the `PATH` and where the installers put it. For another place set `softreed.path`. If extension and program do not fit, it says so. It is not in the Marketplace.

## Does it work?

```text
reed doctor
```

checks the program, the `PATH`, the library, the project in this folder, the packages and VS Code, and says how to correct what is wrong. It uses no network. The report has no names, keys or settings in it, so you can share it.

`self-check.cmd` (Linux: `self-check.sh`) in the portable package tries much more: HTTPS, a server with a database, and Chrome. It asks `example.com` and `badssl.com` once each, to see that good certificates are accepted and wrong ones refused.

## A new version

Run the new installer, or install the new `.deb` or `.rpm`. The new version tries itself out first; if it does not work on your computer, the old one stays. Your projects, packages and settings are not touched.

```text
reed upgrade                     which versions are here
reed upgrade --back              return to the version before
reed upgrade --to=0.1.0          another version that is kept here
reed upgrade D:\new-version      from an unpacked package or upgrade.zip
```

`--back` works for Windows and for `install.sh`. With `.deb` and `.rpm` install the older package again.

SoftReed never looks for new versions by itself. `reed upgrade https://...` can take one from a server that has the files of `upgrade.zip`; you trust that server, because the list is not signed yet. `--check` only looks.

After an upgrade: `reed vscode`, and read the [release notes](release-notes.md). [What may change between versions](versions.md).

## Without the internet

| Works offline | Needs the internet |
|---|---|
| installing, upgrading from a file, removing | downloading these files |
| `reed new`, `run`, `check`, `test`, `lint`, `fmt`, `doc`, `build`, `build --exe`, `playground` | |
| the VS Code extension, the debugger | VS Code itself |
| all documents: `README.html` in every package; `reed doc --std` prints the library | |
| `reed fetch` for packages that were downloaded once on this computer | `reed add` and `reed update`, which ask the Git server what is new, and packages for the first time |
| servers and databases on your own computer | programs that ask other servers: AI services, web interfaces |
| | two of the ten questions of the self-check |

The offline tests ran on a Linux without any network.

## Is it the right file?

```text
Get-FileHash softreed-...-setup.exe        PowerShell
sha256sum -c SHA256SUMS.txt                Linux
```

The numbers must be the ones in `SHA256SUMS.txt`. Take that list from the project, not from the place where you found the file.

## Remove it

| Installed with | Remove with |
|---|---|
| `setup.exe` | Settings, Apps, SoftReed |
| `install.cmd` | `install.cmd remove` |
| `.deb`, `.rpm` | `sudo apt remove softreed`, `sudo dnf remove softreed` |
| `install.sh` | `./install.sh remove` |

This removes the program, the versions in reserve, its entry in the `PATH`, and the cache of packages. Your projects stay. The extension you remove in VS Code.

## Troubleshooting

Start with `reed doctor`.

| What you see | Why, and what to do |
|---|---|
| *reed is not recognized*, *command not found* | The terminal was open before the installation. Open a new one; on Linux log out and in |
| *An Application Control policy has blocked this file*, or *Smart App Control blocked an app* | Windows refuses unsigned programs here. On a computer of a company ask its administrator. On your own, *Windows Security*, *App & browser control* shows whether Smart App Control is on. Turning it off lowers the protection of the whole computer, and we do not advise it for one program; [the browser version](getting-started.md#an-app-in-chrome) `playground.html` runs without `reed.exe` |
| A virus scanner deletes `reed.exe` | Compare the SHA-256. If it is right, report a false alarm to the maker of the scanner |
| *nothing has changed* after the installer | The message says which step failed. The old version still works |
| *reed.exe is in use* | Close VS Code and every program made with SoftReed |
| `GLIBC_2.28 not found` | The Linux is older than 2018. Build it yourself |
| VS Code shows no colors or errors | `reed vscode`, then start VS Code again. *Output*, *SoftReed* shows messages |
| *a terminal starts another reed* | There are two. `reed doctor` names both; remove one |

## Build it yourself

You need Rust 1.89 or newer from https://rustup.rs and a C compiler, because SQLite is written in C.

- **Linux:** `sudo apt install build-essential`, or the same for your system.
- **Windows:** the installer of Rust offers the free Visual Studio Build Tools; take the C++ part.
- **macOS:** `xcode-select --install`.

```text
cargo build --release
cargo test --release
```

Cargo downloads the crates that `Cargo.lock` names, once. The program is `target/release/reed`; `packaging/macos/install.sh` next to it installs it.

**The same file again.** Built twice from the same sources, in the same folder and with the same version of Rust, the program is byte for byte the same (tested on Linux).
