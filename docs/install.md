# Install

SoftReed is one program, `reed`. It needs nothing else, changes nothing on your computer and sends nothing over the network by itself.

## Windows 10 and 11 (64-bit)

1. Unpack `softreed-windows.zip`.
2. Double-click `install.cmd`. If Windows shows a blue box, choose *More info*, then *Run anyway*.

It copies `reed.exe` to `%LOCALAPPDATA%\Programs\SoftReed`, adds that folder to the `Path` of your account, and gives `.reed` files their icon. It needs no administrator. `install.cmd remove` undoes all of it.

3. Open a **new** terminal:

```text
reed version
```

By hand instead: put `reed.exe` in any folder, and add that folder under *Edit environment variables for your account* > `Path`.

**Windows warns about an unknown publisher?** The file is not signed; that costs money every year. *More info*, then *Run anyway* starts it. Compare its SHA-256 with `SHA256SUMS.txt` (`Get-FileHash reed.exe`), or build it yourself.

**Check it on your computer.** `self-check.cmd` in the same folder tries the commands, files, HTTPS, a server with a database, and Chrome, and writes `self-check.txt`. It is a SoftReed program itself; you can read it in `self-check/check.reed`. It asks `example.com` and `badssl.com` once each, to see that good certificates are accepted and wrong ones refused.

## Linux (x86-64)

There is no ready-made file for Linux in this release; build it as below. Then:

```text
install -m 755 target/release/reed ~/.local/bin/reed
reed version
```

## Build it yourself

You need Rust 1.89 or newer from https://rustup.rs and a C compiler, because SQLite is written in C.

- **Linux:** `sudo apt install build-essential`, or the same for your system.
- **Windows:** the installer of Rust offers the free Visual Studio Build Tools; take the C++ part.
- **macOS:** `xcode-select --install`. Nobody has tried SoftReed on macOS yet.

```text
cargo build --release
cargo test --release
```

Cargo downloads the crates that `Cargo.lock` names, once. The program is `target/release/reed`.

## VS Code

```text
code --install-extension softreed.vsix --force
```

If `reed` is not in your `Path`, set `softreed.path` in the settings. More in [tools](tools.md).

## Remove it

Windows: `install.cmd remove`. Elsewhere: delete the one file. SoftReed keeps no settings and no cache.
