# Security

Please read [what is and is not protected](docs/security-model.md) first.

**Report privately:** use *Report a vulnerability* on the Security tab of the GitHub repository. Please do not open a public issue for it.

Counts as a vulnerability: getting around a permission; one request to a server seeing data of another, or stopping the server; a header or path from outside doing more than it should; a page made by `reed build` reaching a server that was not named; memory corruption; `reed check`, `reed fmt` or `reed new` running code or writing where they should not; a crash of the compiler or the language server caused by a source file; `reed` using the network when no program was allowed to.

Does not count: a program that uses much memory or time when no visitor makes it do so; many computers together that flood a server.

You should get an answer within a week. This is a small project; a fix may take longer. Only the newest release gets fixes. Nobody outside the project has reviewed the code yet; if you want to, thank you.
