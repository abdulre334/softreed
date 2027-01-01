# Making a release

For the people who maintain SoftReed. **Nothing here publishes anything.** Publishing is a decision of the owner, by hand.

1. Set the version in `Cargo.toml`, `web/Cargo.toml` and `editors/vscode/package.json` (both `version` and `softreed`). A test fails if they differ.
2. [Changelog](../../CHANGELOG.md), [release notes](../release-notes.md) with what programs must change, [limitations](../known-limitations.md), [test report](test-report.md). **Only on the day of the release:** `grep -rln "not released yet" docs *.md` names every document that must stop saying so, and `site/src/download.reed` changes by itself. The website refuses to offer files while one of them still says it.
3. `web/reed.wasm`, `docs/library.md` and `THIRD-PARTY.txt` as in [contributing](../../CONTRIBUTING.md). Tests again.
4. Commit, then `git tag v0.1.0`.
5. On GitHub: *Actions*, *Release files*, *Run workflow*. It builds every program on its own system, makes the packages, installs them on fresh systems without a network, and keeps them as artifacts. When it and *CI* are green, push the tag and run *Draft of a release* with the number of the run: GitHub puts the tested files into a draft, with the notes from `.github/release-notes`. A person publishes it. By hand:

```text
python packaging/make.py OUT windows-x86_64=reed.exe linux-x86_64=reed linux-aarch64=reed
python packaging/windows/test_setup.py OUT/...-setup.exe older-reed.exe
sudo sh packaging/linux/test_install.sh OUT older.tar.gz          on a system that is thrown away
```

6. `self-check.cmd` on a real Windows, and send the result to the project.

`make.py` refuses to work with changes that are not committed, with programs of another version, and with files that look like keys or databases.

| File | For |
|---|---|
| `...-windows-x86_64-setup.exe` | Windows |
| `...-windows-x86_64-portable.zip` | Windows, without installing |
| `...-linux-x86_64.deb`, `.rpm`, `.tar.gz` | Linux; the same for `aarch64` |
| `...-macos-aarch64.tar.gz` | macOS, once the workflow has made and tested it |
| `...-vscode.vsix` | the extension alone |
| `...-upgrade.zip` | all programs with their list, for `reed upgrade` |
| `...-source.zip` | the sources with their Git history |
| `...-history.bundle` | the history alone, as a backup: `git clone FILE` |
| `SHA256SUMS.txt`, `CHANGELOG.md`, `THIRD-PARTY.txt` | |

Installation guide, migration guide, limitations and security notes are inside every package.

**The website** is a SoftReed program: `cd site`, then `reed run` makes it from these documents ([guide](../../site/README.md), [decision 37](../adr/0037-website.md)). `reed run release=FOLDER` also offers the files of a release; without it the download page describes the version and says that it is not released yet. Test it with `tests/browser/site.py` before it goes online.

`python3 packaging/verify.py FOLDER` looks at finished files without changing them: sums, whole archives, the extension, nothing that looks like a key.

**The exact build.** Set `SOFTREED_BUILD` to the commit while building; `reed doctor` shows it. The version itself never carries it.

**Tags.** `internal/...` are the builds before the first public version. They were called `v0.2.0` and `v1.0.0-rc.1` to `rc.9` until 30 December 2026 and point to the same commits. They are not pushed to GitHub, or they would look like versions.

**A real Windows:** `packaging/windows/verify/make.py NEW OLDER OUT.zip` puts the check together from released files: one file to start, one report.

**What may be called stable?** The [checklist](release-checklist.md) has the state and the blockers. Any version without a word behind it, such as 0.1.0. That needs, for this very version: all tests green on real Windows and Linux, the installer and `self-check.cmd` on real Windows, the installation tests, and no open problem that loses data or opens a permission. macOS is not a condition; without its test there is simply no macOS package.

**Before the first public release:** settle the name, read [what is signed and what is not](../adr/0034-trust.md), and look once more for secrets in the whole history.
