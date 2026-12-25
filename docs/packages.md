# Packages

A package is a SoftReed project that others use. Its public face is `src/lib.reed`.

## Using one

```text
reed add https://github.com/someone/reed-shapes     the newest state
reed add https://github.com/someone/reed-shapes --at=v1.2
reed add ../shapes                                  a folder on your computer
reed remove shapes
```

Then, in the program:

```text
import shapes          src/lib.reed of the package, used as shapes.name
import shapes.round    src/round.reed, used as round.name
```

`--as=NAME` chooses another name. Your own module wins over a package with the same name.

`reed add` needs the program `git`, and nobody else's server: any address that you can `git clone` over https or ssh works. There is no central list of packages.

## What `reed add` writes

```text
[dependencies]
shapes = { git = "https://github.com/someone/reed-shapes", rev = "3f1c...full commit..." }
near = "../shapes"
```

- **`reed.toml`** always names a full commit. A tag or branch can mean something else tomorrow, a commit cannot.
- **`reed.lock`** holds a SHA-256 of the files of every package, also of packages of packages. Keep it with your project.
- **`.reed/packages/`** holds the files. Do not keep that; `reed fetch` gets them again, for example after somebody else got your project.

## Is that safe?

| Danger | What happens |
|---|---|
| A package runs something while it is installed | Impossible. Only `reed.toml`, licences and `src/*.reed` are taken, straight out of the Git data. No scripts, hooks, links or submodules |
| Somebody changes a tag, or the server sends something else | The commit and the SHA-256 do not fit; `reed fetch` refuses |
| Somebody changes the files on your computer | Every `run`, `check` and `build` compares them; it refuses |
| `run` or `build` downloads something behind your back | Never. Only `add` and `fetch` use the network |
| A package does something bad when your program runs | **Not prevented.** It has the same rights as your program, never more: only the `allow` line of the program counts |

So read what you use, and give your program few permissions. Rights for each package are [research](roadmap.md). Nobody checks SoftReed packages for known problems either; there is no such list yet.

## Making one

`reed new shapes`, rename `src/main.reed` to `src/lib.reed`, mark with `pub` what others may use, and push it to Git. `reed doc` writes its documentation. If two packages use a third, each gets its own copy, and the types of the two copies are different types.
