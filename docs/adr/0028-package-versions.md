# 28. Versions of packages, and a registry later
**Status:** accepted; extends [21](0021-packages-from-git.md)

**Decision.** A package names the *lowest* version it needs. For each line of versions (`1.x`, `0.3.x`) the project gets one copy: the highest version that anybody names. Versions are Git tags such as `v1.2.0`.

**Compared**

| Way | Who | Why (not) |
|---|---|---|
| Newest version that fits, then a lock file | npm, Cargo | The result changes with the day; needs a solver, whose errors are hard to read |
| Lowest version that satisfies everybody | Go | The same answer every day, a few lines of code, errors that name two packages. **Chosen** |
| A copy for each package | SoftReed until rc.5 | Types of two copies are two types, so packages could not work together |

**Cost.** A corrected version arrives only when somebody asks (`reed update`). That is meant: nothing changes by itself.

**No `reed publish`.** Publishing is `git tag v1.2.0` and `git push --tags`. A command would need a service with accounts, a way to handle stolen names, and people who react to abuse. Without these it would only look safe.

**If there is a registry one day**, it should be a Git repository with one text file for each package: name, address, versions, commit, SHA-256, and known problems. That costs nothing to host, can be copied, and shows every change in its history. `reed add shapes` would read it; the commit and the hash would still be checked on your computer, so the list could not replace a package that you already use. Open questions: who may take a name, and who removes harmful packages. Both need people, not code.
