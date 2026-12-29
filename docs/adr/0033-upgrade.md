# 33. Upgrades that can be taken back
**Status:** accepted

**Decision.** `reed upgrade FOLDER` or `reed upgrade ADDRESS`. Several versions can lie side by side; one is in use.

**Steps**
1. Read `releases.txt` (channel, version, system, SHA-256, file). Candidates are offered only to people who use one, or with `--preview`.
2. Ask. Without somebody to answer it needs `--yes`.
3. Compare the SHA-256.
4. Copy the version in use to `versions/`.
5. Let the new one make, test and run a project in a temporary folder.
6. Swap, by renaming. Windows allows that also while the old one runs.
7. Start the new one in its place. If that fails, the old one goes back.

Whatever goes wrong until 7, the old version still works. `reed upgrade --back` returns to the version before.

**`upgrade`, not `update`:** `reed update` already means the packages of a project.

**Never by itself.** SoftReed does not look for new versions. It has no address built in, because there is no public place yet, and an address that is built in must not come before signed lists ([34](0034-trust.md)).

**Left out:** a different version for each project. `reed.toml` could name one, as Rust's toolchain files do. That is worth its complexity only when there are versions that differ.
