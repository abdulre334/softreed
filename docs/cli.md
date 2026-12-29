# Programs for the terminal

Start one with `reed new words --cli`. It has everything on this page, with tests.

## Arguments

```reed test
import std.env

struct Options {
    names: List[Str]
    loud: Bool
}

fn read(args: List[Str]) -> Result[Options] {
    var out = Options { names: [], loud: false }
    for a in args {
        match a {
            "--loud" => out.loud = true
            _ if a.starts_with("--") => return fail("unknown option {a}")
            _ => out.names.push(a)
        }
    }
    if out.names.is_empty() { return fail("name somebody: greet NAME [--loud]") }
    ok(out)
}

fn greeting(o: Options) -> Str {
    let text = "Hello, {" and ".join(o.names)}!"
    if o.loud { text.upper() } else { text }
}

fn main() -> Result[()] {
    let options = read(env.args())?
    print(greeting(options))
    ok()
}

test "options" {
    assert_eq(greeting(read(["Ali", "Sana", "--loud"])?), "HELLO, ALI AND SANA!")
    assert(not read(["--what"]).is_ok())
}
```

```text
reed run greet.reed Ali --loud
```

An error that `main` returns goes to the error output, and the program ends with 1. `env.exit(3)` ends it with another number.

## Files

```reed test
import std.csv
import std.fs

fn total(text: Str) -> Result[Float] {
    var sum = 0.0
    for row in csv.parse(text)?.skip(1) {
        sum += row[1].to_float().or_fail("not a number: {row[1]}")?
    }
    ok(sum)
}

fn main() -> Result[()] {
    // Without permission this stops and tells you what to add.
    print(total(fs.read_text("sales.csv")?)?)
    ok()
}

test "a total" { assert_eq(total("what,price\ntea,2.5\ncup,4\n")?, 6.5) }
```

```text
reed run --allow-read=. total.reed
```

A program may not touch anything until you say so. In a project the line `allow = ["read=data", "write=out"]` in `reed.toml` does it.

`std.path` puts paths together for Windows and Linux; `fs.walk` lists a folder with everything below it.

## Questions, other programs, time

```reed test
import std.process
import std.time

fn ask(question: Str) -> Str? {
    let answer = input(question)?.trim()
    if answer == "" { none } else { some(answer) }
}

fn commits() -> Result[Int] {
    // Every argument stays one argument; no shell reads your text.
    let out = process.run("git", ["log", "--oneline"])?
    if not out.is_ok() { return fail("git: {out.errors}") }
    ok(out.text.lines().len())
}

fn main() {
    let start = time.now_ms()
    let name = ask("Who are you? ") ?? "nobody"
    print("Hello, {name}. That took {time.now_ms() - start} ms.")
}

test "time goes forward" { assert(time.now_ms() <= time.now_ms()) }
```

`commits` needs `--allow-run=git`.

## Give it to others

```text
reed build --exe
```

makes one file of about 10 MB that runs without SoftReed, on the kind of system that made it. Its permissions are inside. Your source is inside too, so never put a secret into it.

## A larger example

`examples/report.reed` reads sales as JSON, and `examples/files/sales.reed` a folder of CSV files. The [three small projects](tutorials.md) build a word counter step by step.
