# 34. Signatures: what we have, and what is missing
**Status:** accepted; the signing itself waits for the owner

**Today.** Each release has `SHA256SUMS.txt`. That finds damaged files. It does not prove who made them: whoever can change a file on a server can change the list next to it.

## Windows

Windows shows a warning for programs that few people have downloaded, and may block them completely (Smart App Control). **No script can switch that off, and an installer cannot either.** What helps:

| Way | Cost | For this project |
|---|---|---|
| Azure Artifact Signing | about 10 dollars a month | Not possible now: [individuals only in the USA and Canada](https://learn.microsoft.com/windows/apps/package-and-deploy/code-signing-options) |
| Certificate from an authority (OV) | about 150 to 500 dollars a year | Possible from Pakistan |
| [SignPath Foundation](https://signpath.org/terms) | free for open source | **The way to try first.** Needs a public repository and builds that run there. The publisher shown is then SignPath Foundation |
| Microsoft Store | a developer account | The Store signs |

According to Microsoft a signature alone does not end the warnings at once: the reputation grows with the downloads. That is true for the paid ways too.

## macOS

A program that was downloaded must be signed and notarized, or macOS refuses it until the person allows it. Both need the Apple Developer Program, about 99 dollars a year.

## The list of releases

Before SoftReed gets an address built in, `releases.txt` must be signed with Ed25519, and the public key must be inside `reed`. The means are already in the program (`aws-lc-rs`, used for HTTPS). What is missing is a person who keeps the secret key off the internet. We did not make a key ourselves: a key that a build machine or an assistant has seen is worth nothing.

**Order:** public repository, then SignPath, then the key for the list, then an address built in.
