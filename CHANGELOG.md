# Changelog

Versions follow [Semantic Versioning](https://semver.org); [what that means here](docs/versions.md).

## 0.1.0 (1 January 2027)

The first public version. [What is in it](docs/release-notes.md).

Before this version SoftReed was built and tested inside the project. New since the last internal build:

- `reed build --part` makes an app for a place inside a page that you have. The machine is a file of its own, which several apps share.
- `std.web`: `.with_arrows()` for the arrow keys in a list of results, `.announced()` for text that is read aloud when it changes, `web.link_around` for a link around several things.
- `reed doctor` names the exact build.
- A server can run beside other tasks: `task.race([serve, work])`. Before, it refused to start there.
- The versions begin at 0.1.0.

Found by attacking a [shop with payments](docs/internal/payment-exercise.md) that was written in SoftReed, and corrected:

- `transaction`: when the commit itself failed, the transaction stayed open. Everything written later counted as a part of it, said `ok` and was lost.
- SQLite: what was committed could be lost when the power failed. Now it is on the disk first; each commit costs a little more.
- A new database could be read by every user of the computer. Now only by its owner.
- `std.http`: a redirect took headers such as `x-api-key` to other addresses, and `https` could lead to `http`.
- Many passwords at the same time used 19 MB each, without a limit.
- `std.log`: control characters from outside reached the terminal.
- `reed build` made a page from a server program, with all its text inside. Now it explains what to do instead.
- `examples/notes`: many wrong passwords at the same moment got past the limit.
