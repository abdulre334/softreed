# Built-in testing

SoftReed has tests in the language. There is no library to choose, nothing to configure and no second program: you write a `test` block next to the code, and `reed test` runs it.

```reed test
fn price(cups: Int) -> Int {
    if cups >= 10 { cups * 250 } else { cups * 300 }
}

test "ten cups are cheaper" {
    assert_eq(price(1), 300)
    assert_eq(price(10), 2500)
}

test "nothing costs nothing" {
    assert_eq(price(0), 0)
}
```

```text
$ reed test price.reed
ok    ten cups are cheaper
ok    nothing costs nothing

2 passed, 0 failed
```

## Three ways to say what must be true

| | |
|---|---|
| `assert_eq(found, expected)` | The two are equal. If not, the message shows both |
| `assert(x > 0)` | This is true |
| `value()?` | It must work. An error ends the test and is shown |

`assert_eq` compares whole values: lists, maps, structs and enums too. So one line can check everything a function gave back.

## When a test fails

```text
$ reed test price.reed
FAIL  ten cups are cheaper  (price.reed)
      panic: assertion failed
        actual:   3000
        expected: 2500
        at price.reed:7:5 in test "ten cups are cheaper"
ok    nothing costs nothing

1 passed, 1 failed
```

The other tests still run. `reed test` ends with 1, so a script or a build server notices.

What a test prints is only shown when it fails.

## Failures are worth a test too

A function that can fail gives a `Result`, and that is a value like any other. No special words are needed to test it:

```reed test
fn cups(text: Str) -> Result[Int] {
    let n = text.to_int().or_fail("\"{text}\" is not a number")?
    if n < 1 { return fail("at least one cup, please") }
    ok(n)
}

test "a number is needed" {
    assert_eq(cups("three"), fail("\"three\" is not a number"))
    assert_eq(cups("0"), fail("at least one cup, please"))
    assert_eq(cups("4")?, 4)
}
```

## Where tests live

- **Next to the code**, in the same file. They can use everything in it, also what is not `pub`. In the finished program they are left out.
- **In the folder `tests/`** of a project, for what belongs to no single module.

`reed test` finds both. `reed test src/price.reed` runs one file, and `reed test --only="nothing costs nothing"` one test. In VS Code each test has a button beside it, and the test panel lists all of them ([VS Code](vscode.md)).

## Tests may do nothing either

Like every program, a test cannot read files or use the network until you allow it:

```text
reed test --allow-read=data
```

That keeps a test from changing something real by accident. It also shows you which part of the program needs the outside world. The rest is easier to test.

## Testing an app or a service

**A browser app** is a function from a state and a message to the next state. Call `update` and compare; no browser is needed.

**A service** is a function from a request to an answer. Make a request, call the function, look at the answer: [the example with a database](backend.md#a-database) has tests that do this.

## Finding the reason

`reed run --break=12 file.reed` stops before line 12, and F5 does the same in VS Code. [Debugging and the other tools](tools.md#debugger).
