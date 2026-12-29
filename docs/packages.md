# Packages

A package is a SoftReed project that others use. Its public face is `src/lib.reed`.

## Using one

```text
reed add https://github.com/someone/reed-shapes     the newest version
reed add https://github.com/someone/reed-shapes --at=1.2.0
reed add ../shapes                                  a folder on your computer
reed remove shapes
reed update                                         newer versions that promise to break nothing
```

Then, in the program:

```text
import shapes          src/lib.reed of the package, used as shapes.name
import shapes.round    src/round.reed, used as round.name
```

`--as=NAME` chooses another name. Your own module wins over a package with the same name.

## Versions

A version is a Git tag such as `v1.2.0`. The first number changes when programs that use the package may have to change; for `0.x` versions the second one does. `reed add` takes the newest, or the newest state if there are no versions.

`version = "1.2.0"` means *1.2.0 or a later 1.x*. If your project needs `base` 1.2.0 and a package of yours needs `base` 1.4.0, both get 1.4.0: one copy, and its types are the same everywhere. Nobody gets a version that nobody named, so the result is the same tomorrow. `base` 1.x and `base` 2.x are two packages that can live side by side; a value of one is not a value of the other.

`reed update` looks for newer versions inside the same line, writes them down and says what changed. For a new line (`2.0.0`) use `reed add ... --at=2.0.0`.

`reed add` needs the program `git`, and nobody else's server: any address that you can `git clone` over https or ssh works. There is no central list of packages.

## What `reed add` writes

```text
[dependencies]
shapes = { git = "https://github.com/someone/reed-shapes", version = "1.2.0", rev = "3f1c...full commit..." }
near = "../shapes"
```

- **`reed.toml`** always names a full commit. A tag or branch can mean something else tomorrow, a commit cannot.
- **`reed.lock`** holds a SHA-256 of the files of every package, also of packages of packages. Keep it with your project.
- **`.reed/packages/`** holds the files. Do not keep that; `reed fetch` gets them again, for example after somebody else got your project.
- A copy on your computer (`%LOCALAPPDATA%\SoftReed\cache`, on Linux `~/.cache/softreed`) lets `reed fetch` work without the internet. It is checked by its SHA-256 before each use, and you can delete it. `REED_CACHE` names another folder.

## Is that safe?

| Danger | What happens |
|---|---|
| A package runs something while it is installed | Impossible. Only `reed.toml`, licences and `src/*.reed` are taken, straight out of the Git data. No scripts, hooks, links or submodules |
| Somebody changes a tag, or the server sends something else | The commit and the SHA-256 do not fit; `reed fetch` refuses |
| Somebody changes the copy in the cache | The SHA-256 does not fit; it is downloaded again |
| A package from Git points to a folder on your computer | Refused |
| Two packages need each other in a circle | Refused, with the circle in the message |
| Somebody changes the files on your computer | Every `run`, `check` and `build` compares them; it refuses |
| `run` or `build` downloads something behind your back | Never. Only `add` and `fetch` use the network |
| A package does something bad when your program runs | **Not prevented.** It has the same rights as your program, never more: only the `allow` line of the program counts |

So read what you use, and give your program few permissions. Rights for each package are [research](roadmap.md). Nobody checks SoftReed packages for known problems either; there is no such list yet.

## Making one

`reed new shapes`, rename `src/main.reed` to `src/lib.reed`, mark with `pub` what others may use, and push it to Git. `reed doc` writes its documentation.

**A new version:**

```text
version = "1.2.0"          in reed.toml
reed test
git commit -am "1.2.0"
git tag v1.2.0
git push --follow-tags
```

Never move a tag that others may have used: `reed fetch` would refuse it for them. There is no `reed publish`, because there is no central place to publish to ([why](adr/0028-package-versions.md)).
