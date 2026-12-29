# 34. Signatures: what we have, and what is missing
**Status:** accepted; the signing itself waits for the owner

**Today.** Each release has `SHA256SUMS.txt`. That finds damaged files. It does not prove who made them: whoever can change a file on a server can change the list next to it.

## Windows

Windows shows a warning for programs that few people have downloaded, and may block them completely (Smart App Control). **No script can switch that off, and an installer cannot either.** What helps:

| Way | Cost | Open to an individual in Pakistan? | Needs a public repository? |
|---|---|---|---|
| [SignPath Foundation](https://signpath.org/terms) | free | yes, nothing says otherwise | in practice yes: the sources must be open, and the build must be traceable to them |
| [Microsoft Store](https://blogs.windows.com/windowsdeveloper/2025/09/10/free-developer-registration-for-individual-developers-on-microsoft-store/), as MSIX | free; Microsoft signs | nearly 200 countries; check when registering, with an identity document and a photo | no. But the app itself is public |
| [Certum Open Source](https://shop.certum.eu/code-signing.html) | from 49 euros a year | sold to individuals; check their documents list first | it is meant for software that is shared as open source |
| Certum Standard, others (OV) | from about 209 euros a year | usually | no |
| [Azure Artifact Signing](https://learn.microsoft.com/windows/apps/package-and-deploy/code-signing-options) | about 10 dollars a month | **no**, individuals only in the USA and Canada | no |

### SignPath: would SoftReed be accepted?

Compared on 29 December 2026 with their conditions, which call themselves a draft.

| Condition | SoftReed |
|---|---|
| A licence approved by the OSI, no commercial second licence | fits: MIT or Apache-2.0 |
| No parts that are not open | fits |
| Actively maintained | fits |
| **Already released, in the form that is to be signed** | **does not fit yet** |
| **What it does is described on the download page** | **no public page yet** |
| Built automatically from the repository | prepared (`release.yml`), never run |
| A page *Code signing policy* with roles, and their sentence about free signing | to write when applying |
| Second factor for everybody, at the repository and at SignPath | owner |
| A person approves each signature | owner |
| Changes to the system only with a warning; can be removed | the installer says that it adds to the `Path`, and has an uninstaller |
| No tools for attacking | fits |
| "A certain verifiable reputation" | **unclear**: not defined, and a new project has none |

The publisher that Windows shows would be *SignPath Foundation*, not ARSoft Labs.

### Recommendation

1. **Now: buy nothing, sign nothing.** The files go to one person, who can compare the SHA-256.
2. **Do not open the repository just for this.** Even then SignPath may refuse a project that nobody knows.
3. **When the owner decides to go public for other reasons:** release unsigned, with the warning explained, then apply to SignPath.
4. **If they refuse:** Certum Open Source is the cheapest certificate we found. The Store is free, but needs a different package (MSIX) and work to find out whether a compiler that starts other programs feels at home in it. We have not tried that.

According to Microsoft a signature alone does not end the warnings at once: the reputation grows with the downloads. That is true for the paid ways too.

## macOS

A program that was downloaded must be signed and notarized, or macOS refuses it until the person allows it. Both need the Apple Developer Program, about 99 dollars a year.

## The list of releases

Before SoftReed gets an address built in, `releases.txt` must be signed with Ed25519, and the public key must be inside `reed`. The means are already in the program (`aws-lc-rs`, used for HTTPS). What is missing is a person who keeps the secret key off the internet. We did not make a key ourselves: a key that a build machine or an assistant has seen is worth nothing.

**Order:** public repository, then SignPath, then the key for the list, then an address built in.
