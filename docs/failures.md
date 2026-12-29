# When something fails

Three different things are often called an error. SoftReed keeps them apart.

| What | In SoftReed | Example |
|---|---|---|
| Something may not be there | `T?`: `some(x)` or `none` | the first item of a list |
| Something can go wrong | `Result[T]`: `ok(x)` or `err(e)` | reading a file |
| The program itself is wrong | it stops: a *panic* | item 7 of a list with 3 |

There are no exceptions. A function that can fail says so in its type.

## Something may be missing

```reed
let names = ["Ada", "Grace"]

// Another value instead
print(names.get(5) ?? "nobody")

// Only if it is there
if let some(first) = names.first() { print("first: {first}") }

// Both cases
match names.find(fn(n) { n.starts_with("G") }) {
    some(n) => print("found {n}")
    none => print("nobody with G")
}
```

## Something can fail

`?` after a call means: if this failed, give the error back to my caller; otherwise go on with the value.

```reed
fn read_age(text: Str) -> Result[Int] {
    let age = text.trim().to_int().or_fail("\"{text}\" is not a number")?
    if age < 0 or age > 150 { return fail("{age} is not an age") }
    ok(age)
}

fn both(a: Str, b: Str) -> Result[Int] { ok(read_age(a)? + read_age(b)?) }

for pair in [["30", "31"], ["30", "x"], ["30", "900"]] {
    match both(pair[0], pair[1]) {
        ok(sum) => print("together {sum}")
        err(e) => print("no: {e.message}")
    }
}
```

`or_fail` turns something missing into an error with your words. `fail("...")` makes an error, `ok(...)` a success.

**An error cannot be forgotten.** A line with only `fs.remove_file("a.txt")` does not compile. Either handle it, pass it on with `?`, or write `_ = fs.remove_file("a.txt")` and everybody sees that you did not care.

In `fn main() -> Result[()]` an error that arrives at the top is printed, and the program ends with the code 1.

## The program is wrong

An index that does not exist, dividing by zero, or `panic("...")` stops the program, says why, and shows the way there:

```text
panic: index 7 is out of range for a list of 3 item(s)
  at shop.reed:4:11 in total
  at shop.reed:9:1 in the script
```

You cannot catch a panic, because after a mistake in the program nobody knows what still holds. Two places limit the damage: in a web server a panic ends **one request** with 500 and the others go on, and in a [test](tools.md#tests) it fails that test.

## Which one to use

- Can the caller do something about it? `Result`.
- Is "there is none" an ordinary answer? `T?`.
- Would it be a mistake in your own code? Let it stop.

Messages of the compiler, one by one: [errors explained](errors.md).
