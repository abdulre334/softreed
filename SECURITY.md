# Security

SoftReed is a 0.x project. Please read [what is and is not protected](docs/security-model.md) first.

**Report privately:** use *Report a vulnerability* on the Security tab of the GitHub repository. Please do not open a public issue for it.

Counts as a vulnerability: getting around file or environment permissions; memory corruption; `reed check`, `reed fmt` or `reed new` running code or writing where they should not; a crash of the compiler caused by a source file.

Does not count: a program that uses much memory or time.

You should get an answer within a week. This is a small project; a fix may take longer. Only the newest release gets fixes.
