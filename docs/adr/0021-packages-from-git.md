# 21. Packages from Git, by commit and hash
**Status:** accepted; carries out the plan of [19](0019-packages.md). The parts about versions and copies are replaced by [28](0028-package-versions.md)

**Decision.** `reed add ADDRESS` writes a full commit into `reed.toml`, and `reed.lock` keeps a SHA-256 of the files. Files are read from the Git objects (`ls-tree`, `cat-file`), never through a checkout. Every compile compares the hash.

**Why Git and no registry.** A registry needs a server, money and people who react to abuse. Git addresses exist already, and a commit is a name that cannot be moved.

**Why the program `git`** and not a library: `git2` and `gix` bring a megabyte or more and their own security news. Almost everybody who shares code has `git`. It is called with only https, ssh and local addresses allowed; other kinds (`ext::`) could start programs.

**Why no checkout.** Checking out runs filters and hooks, changes line ends, and creates links.

**Versions.** There is no solving of version ranges. Two packages may use two commits of a third; each gets its own copy.

**Cost.** `git` must be installed. A type of a package that is there twice is two types.
