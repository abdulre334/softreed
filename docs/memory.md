# Memory, files and limits

You never free memory in SoftReed, and there is no garbage collector that stops the program. This page says what happens instead, and what a program can use up.

## Values are copies

```reed
var a = [1, 2]
var b = a
b.push(3)
print("{a} {b}")
```

This prints `[1, 2] [1, 2, 3]`. Assigning, passing, returning and storing all behave as if the value were copied. So nobody can change a list that you still use.

It is not slow: both share the contents until one of them changes. Only then the contents are really copied, once. A list with a single owner grows in place.

To let a function change your value, both sides say so:

```reed
fn add_twice(mut list: List[Int], n: Int) {
    list.push(n)
    list.push(n)
}

var numbers = [1]
add_twice(mut numbers, 7)
print(numbers)
```

## When memory is given back

At once, when the last user of a value is gone (*reference counting*). Since no value can hold itself, nothing can be left over in a circle. The machine also frees, compares and prints without recursion, so a chain of a million linked values does no harm.

SoftReed has no pointers, no manual freeing and no way to switch the checks off. So a program cannot read freed or foreign memory because of a mistake **in the program**. The program `reed` is written in Rust and brings SQLite, which is written in C. A mistake in those is possible, and nobody outside the project has looked for one yet.

## Several cores

A task gets copies and gives back a copy. Two tasks can never change the same value, so there are no data races and no locks.

```reed
import std.task

let sums = task.map([10, 20, 30], fn(n) {
    var sum = 0
    for i in 0..n { sum += i }
    sum
})
print(sums)
```

More: [several things at once](concurrency.md).

## Files, databases, connections

`fs.read_text` and `fs.write_text` open and close by themselves. A database closes when the last value that uses it is gone. A program that ends early leaves no locked file behind; SQLite undoes a change that was not finished.

## What stops a program that wants too much

| | Limit |
|---|---|
| Calls inside calls | 100,000, then a panic. The machine itself never overflows |
| One text or list from one step | 1 GB, then a panic instead of a dead computer |
| Brackets inside brackets in the source, and very long expressions | refused by the compiler |
| Variables, fields or lines in one block | 10,000 |
| An answer from another server | 64 MB |

A program on your own computer may otherwise use all the memory that there is, like any other.

**In a web server** visitors are strangers, so each request has limits of its own: 256 MB of memory, 10 seconds for the database, a size for the body, and a number of connections for each address. Whoever goes beyond gets 503 or 429, and the others are served. You can change [all of them](backend.md#limits).

What is still possible in spite of this is in the [known limitations](known-limitations.md).
