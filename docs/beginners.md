# Your first programming language

You have never written a program? This page is for you. It explains the ideas that almost every programming language has: values, names, decisions, repetition, functions. You learn them with SoftReed, and most of what you learn stays true in any other language.

You need no installation: open the [Playground](../playground.html), write into the left side, press **Run**. Every example here can be copied into it.

## A program is a list of orders

```reed
print("Good morning")
print("The tea is ready")
```

The computer does one line after the other. `print` shows something. The text stands between quotation marks, so that the computer knows where it begins and ends.

**Try it:** change the text, and add a third line.

## Values and names

```reed
let cups = 3
let price = 250
print(cups * price)
```

`let` gives a value a name. Afterwards you use the name instead of the value. That has two advantages: the program says what the number means, and if the price changes, you change one place.

A name made with `let` keeps its value. If it must change, use `var`:

```reed
var cups = 3
cups = cups + 1
print("Now there are {cups} cups")
```

In a text, `{cups}` is replaced by the value. The other signs for computing are `-`, `*` and `/`.

## Every value has a type

`3` is a number and `"3"` is a text. They look alike, but you can only multiply one of them. This is what a **type** is: what kind of value something is, and what can be done with it.

| Type | What it is | Example |
|---|---|---|
| `Int` | a whole number | `3` |
| `Float` | a number with a point | `2.5` |
| `Str` | text | `"tea"` |
| `Bool` | yes or no | `true`, `false` |

SoftReed looks at all types **before** the program starts. Mix them up, and it tells you the line and what is wrong:

```reed reject
let cups = "3"
print(cups * 250)
```

This feels strict on the first day. But the mistake shows now, on your screen, and not in three weeks in front of somebody else. That is why a language with *static types* is a good teacher.

## Decisions

```reed
let age = 15
if age >= 18 {
    print("You may vote")
} else {
    print("In {18 - age} years")
}
```

What stands between `{` and `}` belongs together. `>=` means *at least*; there are also `<`, `>`, `<=`, `==` for *equal* and `!=` for *not equal*.

## Repetition

A **list** holds many values, and a **loop** does something with each of them:

```reed
let shopping = ["milk", "bread", "tea"]
for thing in shopping {
    print("Buy {thing}")
}
print("{shopping.len()} things")
```

To count, use a range. The last number is not included, so this prints 1, 2 and 3:

```reed
for n in 1..4 {
    print(n)
}
```

## Functions: your own orders

```reed
fn price(cups: Int) -> Int {
    if cups >= 10 {
        cups * 250
    } else {
        cups * 300
    }
}

print(price(2))
print(price(12))
```

A **function** is a small program with a name. This one takes a number of cups and gives back a price. In the first line you read what goes in, `cups: Int`, and what comes out, `-> Int`. The last value inside is the answer.

Functions are how programs grow without getting confusing. When you do something twice, give it a name.

## When something may be missing

Not every question has an answer. What is the first thing on an empty list?

```reed
let shopping: List[Str] = []
let first = shopping.first() ?? "nothing"
print("First: {first}")
```

Many languages let you forget this case, and the program breaks later. SoftReed asks you to say what happens then: `?? "nothing"` is the answer for a value that is missing.

## A whole program

Here is everything together. Read it slowly, line by line, and guess what it prints. Then run it.

```reed
fn grade(points: Int) -> Str {
    if points >= 80 { return "very good" }
    if points >= 50 { return "passed" }
    "try again"
}

let results = ["Ali": 91, "Omar": 43, "Sana": 67]
var passed = 0
for name, points in results {
    print("{name}: {points} points, {grade(points)}")
    if points >= 50 { passed += 1 }
}
print("{passed} of {results.len()} passed")
```

`["Ali": 91]` is a **map**: it finds a value by a name, like a phone book.

**Try it:** add yourself. Then change the program so that it also shows the best result.

## Mistakes are normal

Everybody makes them, also after twenty years. Read the message; it names the line and usually shows what to write instead. [Messages explained](errors.md) has the ones that everybody meets.

## What to do next

1. [Install SoftReed](install.md), or stay in the [Playground](../playground.html).
2. [Getting started](getting-started.md) goes on where this page ends: files, projects, an app with buttons.
3. [Three small projects](tutorials.md) builds a word counter, a shopping list, and the same list for a whole family.

**Is SoftReed the right first language?** It is small, its messages explain, and one program is enough. But it is new: there are no books, no courses and few people to ask. If you learn with others or for a job, Python or JavaScript have far more of both. What you learn here helps you there too ([a comparison](comparison.md)).
