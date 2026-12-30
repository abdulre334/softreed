# What SoftReed is, and why there is a new language

SoftReed is a new, statically typed programming language for the terminal, the browser and the server, with all its tools in one program called `reed`. You write a text file with the ending `.reed`. `reed` checks it, runs it, tests it, formats it, turns it into a page for the browser, or serves it to others.

It is made by one developer, Abdulrehman of ARSoft Labs, and is free under MIT or Apache-2.0. Its first public version, [0.1.0](versions.md), is being prepared. It is complete enough to build real things, and too young to trust with things that matter to other people.

## Why another one

Small programs are usually written in a language that starts at once and finds its mistakes late: a name that is missing, a number that is text, an error that nobody looked at. Languages that find those mistakes early often ask for a compiler, a build file, a package manager, a formatter and a test library first.

SoftReed tries to have both: **as quick to begin as a script, and checked like a large project.**

```reed
fn average(numbers: List[Float]) -> Float? {
    if numbers.is_empty() { return none }
    some(numbers.fold(0.0, fn(sum, n) { sum + n }) / numbers.len().to_float())
}

print(average([2.0, 4.0]) ?? 0.0)
print(average([]) ?? 0.0)
```

The question mark in `Float?` says that there may be no answer. Whoever calls `average` has to say what happens then; without `?? 0.0` the program does not start.

## What is different

- **One program.** No second tool for tests, formatting, packages, the debugger, the web server or the browser. No configuration to begin.
- **Nothing missing goes unnoticed.** There is no null. A value that may be absent has another type, and so has a function that can fail.
- **A program may do nothing until you allow it.** Reading, writing, network, other programs: each is opened by name, on the command line or in `reed.toml`.
- **Values never change behind your back.** Two variables never share a list. That also makes tasks on several processor cores safe without locks.
- **The page and the server speak one language.** The same function can check a form in the browser and again on the server.
- **Messages that help.** The compiler knows more than a hundred habits from other languages and shows how each is written here.

None of these ideas is new. Rust, Swift, Kotlin, Go, Elm and Deno have some of them, and SoftReed learned from them. New is only that a small language has all of them together.

## Who it is for

**A good choice today:** learning to program with types; tools for your own terminal; reading, checking and rewriting files; pages with some logic; a small service for yourself or a team that you know.

**Not yet:** anything where a mistake hurts people or costs them money; programs that compute for hours, where Go and Rust are 2 to 29 times faster; apps for phones or for the desktop; anything that needs a library which nobody has written for SoftReed.

An honest look at the others is in the [comparison](comparison.md), and all that is missing in the [known limitations](known-limitations.md).

## Go on

| You want to | Read |
|---|---|
| try it now | [Playground](../playground.html), in the browser |
| learn to program | [Your first programming language](beginners.md) |
| learn SoftReed | [Getting started](getting-started.md), then [three small projects](tutorials.md) |
| see the whole syntax | [Syntax at a glance](syntax.md) |
| know what holds | [Types](types.md), [when something fails](failures.md), [memory and resources](memory.md), [security model](security-model.md) |
| know how it works inside | [How it is built](architecture.md) |
