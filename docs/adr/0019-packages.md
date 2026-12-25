# 19. Packages from folders first
**Status:** accepted; downloads came with [21](0021-packages-from-git.md)

**Decision.** `[dependencies]` in `reed.toml` names folders. Addresses are refused with a message that says so. The plan for downloads is in [packages](../packages.md).

**Why.** Downloading code is the part that can hurt people. It needs exact versions, hashes and a lock file from the first day, and nobody has a SoftReed package to download yet.

**Cost.** Sharing code means copying a folder.
