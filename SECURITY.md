# Security

SoftReed has not been reviewed by anybody outside the project. This page says what was checked, what is open, and how to report a problem. What a program may do, and what stops an attacker, is in the [security model](docs/security-model.md).

## Reporting a problem

**Please report privately, and do not write about it in public before it is corrected.** There is no public repository and no address for reports yet; both come with the first public version, 0.1.0. Until then, tell the person who gave you SoftReed. With the repository, *Report a vulnerability* on its Security tab reaches the owner alone.

You should get an answer within a week. This is a small project; a fix may take longer. Only the newest version gets fixes.

## What counts

- a program gets around a permission
- one visitor of a server sees the data of another, or stops the server
- a header or a path from outside does more than it should
- a page made by `reed build` reaches a server that was not named
- memory is damaged
- `reed check`, `reed fmt` or `reed new` run code, or write where they should not
- a source file crashes the compiler or the language server
- `reed` uses the network although no program was allowed to

What does not count: a program that uses much memory or time when no visitor makes it do so, and many computers together that flood a server.

## What was checked

By the project itself, with attacks written for it:

| Part | What was tried |
|---|---|
| Permissions | links, `..`, device names, redirects, SQL that wants to leave its file |
| Server | malformed and endless requests, visitors who take all places or all memory |
| Compiler and editor | damaged, extremely deep and extremely large programs, invisible signs that hide code |
| Packages | hostile names, circles, changed files, folders outside |
| Installation | wrong checksums, programs that do not start, returning to the old version |
| Browser apps and this website | text that looks like HTML, connections to other servers |
| Other people's code inside | compared with the public list of known problems (`cargo audit`): none |

What was found is corrected and has a test. How: [how SoftReed is tested](docs/quality.md).

## What is open

1. **No independent review.**
2. **Nothing is signed.** Whoever controls the place of a download controls the program. Compare the [SHA-256](docs/install.md#is-it-the-right-file) with the one from the project.
3. **One maintainer and one build computer.** You have to trust both.
4. **The Windows installer has not run on a real Windows computer** in this version.

We do not say that SoftReed is secure. If you can review it: thank you, and please write to us.
