# Packages

A package is a SoftReed project that others use. Its public face is `src/lib.reed`.

## Using one

```text
name = "my-app"
version = "0.1.0"

[dependencies]
shapes = "../shapes"
```

The text is a folder, relative to this `reed.toml`. In the program:

```text
import shapes          loads ../shapes/src/lib.reed, used as shapes.name
import shapes.round    loads ../shapes/src/round.reed, used as round.name
```

Your own module wins over a package with the same name. A package can use packages of its own; they stay its own business. If two packages use a third, each has its own copy, and the types of the two copies are different types.

**A package has the same rights as your program.** Only the `allow` line of the program counts, never that of a package; but what you allow, every package may do. Read what you use.

## What does not exist yet

Packages from the internet. An address in `[dependencies]` is refused with a clear message. Until then: download the project, look at it, and name its folder. The plan, so that you can judge it:

1. `shapes = { git = "https://...", rev = "<full commit>" }`, exact commits only, and a lock file with a hash of the contents.
2. `reed fetch` is the only command that downloads. `run` and `build` never use the network for packages.
3. No code of a package ever runs at install time.
4. Rights for each package, for example "this one may use the network, that one may not". This is research: nobody knows yet whether it stays simple enough.
5. A central registry only if many people need one.
