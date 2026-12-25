# Standard library

Taken from the declarations in [`lib/`](../lib), which are the source of truth. Functions with a wrong argument, such as a negative count, stop the program; functions that can fail for outside reasons return a `Result`.

## Always available

Types and functions that need no import.

### Int

```text
fn to_float(self) -> Float
fn min(self, other: Int) -> Int
fn max(self, other: Int) -> Int
fn pow(self, exponent: Int) -> Int
fn wrapping_add(self, other: Int) -> Int
fn wrapping_sub(self, other: Int) -> Int
fn wrapping_mul(self, other: Int) -> Int
fn bit_and(self, other: Int) -> Int
fn bit_or(self, other: Int) -> Int
fn bit_xor(self, other: Int) -> Int
fn shift_left(self, bits: Int) -> Int
fn shift_right(self, bits: Int) -> Int
fn abs(self) -> Int
fn clamp(self, low: Int, high: Int) -> Int
fn modulo(self, divisor: Int) -> Int   // Remainder that is never negative for a positive divisor: `(-1).modulo(5)` is 4.
```

### Float

```text
fn abs(self) -> Float
fn floor(self) -> Float
fn ceil(self) -> Float
fn round(self) -> Float
fn sqrt(self) -> Float
fn sin(self) -> Float
fn cos(self) -> Float
fn tan(self) -> Float
fn exp(self) -> Float
fn ln(self) -> Float
fn log10(self) -> Float
fn pow(self, exponent: Float) -> Float
fn atan2(self, x: Float) -> Float
fn to_int(self) -> Int?   // Drops the decimals; `none` if the value does not fit in an Int.
fn fixed(self, decimals: Int) -> Str
fn is_nan(self) -> Bool
fn min(self, other: Float) -> Float
fn max(self, other: Float) -> Float
```

### Bool

### Str

```text
fn len(self) -> Int   // Number of characters (Unicode scalar values).
fn byte_len(self) -> Int
fn upper(self) -> Str
fn lower(self) -> Str
fn trim(self) -> Str
fn chars(self) -> List[Str]
fn lines(self) -> List[Str]
fn words(self) -> List[Str]
fn split(self, separator: Str) -> List[Str]
fn join(self, items: List[Str]) -> Str   // The text is the separator: `", ".join(names)`
fn contains(self, part: Str) -> Bool
fn starts_with(self, part: Str) -> Bool
fn ends_with(self, part: Str) -> Bool
fn find(self, part: Str) -> Int?
fn replace(self, from: Str, to: Str) -> Str
fn slice(self, from: Int, to: Int) -> Str
fn repeat(self, count: Int) -> Str
fn to_int(self) -> Int?
fn to_float(self) -> Float?
fn code(self) -> Int?   // Code of the first character.
fn from_code(code: Int) -> Str?
fn is_empty(self) -> Bool
fn pad_left(self, width: Int, fill: Str) -> Str
fn pad_right(self, width: Int, fill: Str) -> Str
```

### List[T]

```text
fn len(self) -> Int
fn get(self, index: Int) -> T?
fn push(mut self, item: T)
fn pop(mut self) -> T?
fn insert(mut self, index: Int, item: T)
fn remove(mut self, index: Int) -> T
fn clear(mut self)
fn slice(self, from: Int, to: Int) -> List[T]
fn concat(self, other: List[T]) -> List[T]
fn reversed(self) -> List[T]
fn contains(self, item: T) -> Bool where T: Eq
fn index_of(self, item: T) -> Int? where T: Eq
fn sort(mut self) where T: Ord   // Smallest first; equal items keep their order. NaN sorts last.
fn filled(count: Int, item: T) -> List[T]
fn is_empty(self) -> Bool
fn first(self) -> T?
fn last(self) -> T?
fn sorted(self) -> List[T] where T: Ord
fn sort_by(mut self, before: fn(T, T) -> Bool)   // `before(a, b)` says whether `a` must come before `b`. Equal items keep their order.
fn map[U](self, change: fn(T) -> U) -> List[U]
fn filter(self, keep: fn(T) -> Bool) -> List[T]
fn fold[U](self, start: U, step: fn(U, T) -> U) -> U
fn find(self, test_item: fn(T) -> Bool) -> T?
fn any(self, test_item: fn(T) -> Bool) -> Bool
fn all(self, test_item: fn(T) -> Bool) -> Bool
fn min(self) -> T? where T: Ord
fn max(self) -> T? where T: Ord
```

### Map[K: Key, V]

Keys are always kept in order, so a loop gives the same result on every run.

```text
fn len(self) -> Int
fn has(self, key: K) -> Bool
fn get(self, key: K) -> V?
fn remove(mut self, key: K) -> V?
fn keys(self) -> List[K]
fn values(self) -> List[V]
fn is_empty(self) -> Bool
```

### Set[T: Key]

```text
fn from(items: List[T]) -> Set[T]
fn len(self) -> Int
fn has(self, item: T) -> Bool
fn add(mut self, item: T) -> Bool   // `true` if the item is new.
fn remove(mut self, item: T) -> Bool   // `true` if the item was there.
fn to_list(self) -> List[T]
fn union(self, other: Set[T]) -> Set[T]
fn intersect(self, other: Set[T]) -> Set[T]
fn difference(self, other: Set[T]) -> Set[T]
fn is_empty(self) -> Bool
```

### Option[T]

```text
Some(T)
None
fn is_some(self) -> Bool
fn is_none(self) -> Bool
fn map[U](self, change: fn(T) -> U) -> U?
fn or_fail(self, message: Str) -> Result[T]
fn expect(self, why: Str) -> T   // The value, or stop the program: only for cases that cannot happen.
```

### Result[T, E]

```text
Ok(T)
Err(E)
fn is_ok(self) -> Bool
fn map[U](self, change: fn(T) -> U) -> Result[U, E]
fn map_err[F](self, change: fn(E) -> F) -> Result[T, F]
fn to_option(self) -> T?   // Drops the error.
fn expect(self, why: Str) -> T
```

### Error

The usual error: a message for a person.

```text
fn print[T](value: T)
fn eprint[T](value: T)   // Prints to the error output.
fn input(prompt: Str) -> Str?   // Asks for one line; `none` at the end of the input.
fn panic(message: Str) -> Never   // Stops the program because of a bug. For expected problems return a `Result`.
fn fail[T](message: Str) -> Result[T]
fn assert(condition: Bool)
fn assert_eq[T: Eq](actual: T, expected: T)
```

## std.math

`import std.math`

```text
const pi = 3.141592653589793
const e = 2.718281828459045
const max_int = 9223372036854775807
const min_int = -9223372036854775808
fn gcd(a: Int, b: Int) -> Int
fn sum(items: List[Int]) -> Int
fn sum_floats(items: List[Float]) -> Float
```

## std.json

`import std.json`. `json.parse(text)` reads, `value.encode()` writes. Rejects duplicate names, trailing text and nesting deeper than 200.

### Json

```text
Null
Bool(Bool)
Int(Int)
Float(Float)
Text(Str)
Array(List[Json])
Object(Map[Str, Json])
fn get(self, name: Str) -> Json?   // The value under a name; `none` if this is not an object or has no such name.
fn text(self) -> Str?
fn int(self) -> Int?
fn number(self) -> Float?
fn items(self) -> List[Json]?
fn encode(self) -> Str   // Compact JSON text. Names come out sorted.
fn parse(text: Str) -> Result[Json]
```

## std.fs

`import std.fs`. Needs permission, see the [security model](security-model.md).

```text
fn read_text(path: Str) -> Result[Str]
fn write_text(path: Str, text: Str) -> Result[()]   // Creates the file, or replaces its contents.
fn append_text(path: Str, text: Str) -> Result[()]
fn exists(path: Str) -> Bool
fn list_dir(path: Str) -> Result[List[Str]]   // Names in the folder, sorted.
fn create_dir(path: Str) -> Result[()]   // Also creates missing parent folders.
fn remove_file(path: Str) -> Result[()]
```

## std.env

`import std.env`

```text
fn args() -> List[Str]   // The words after the program name on the command line.
fn get(name: Str) -> Str?   // Needs --allow-env.
fn exit(code: Int) -> Never
```

## std.time

`import std.time`

```text
fn now_ms() -> Int   // Milliseconds since 1970-01-01 UTC. May jump if the clock is changed.
fn elapsed_ms() -> Float   // Milliseconds since the program started; never goes back. For measuring.
```

## std.web

`import std.web`. **Experimental.** See [apps for the browser](web-apps.md). `M` is your message type.

```text
enum Look { Primary, Quiet, Danger }
struct Bar { label: Str, value: Float }
fn run[S, M](start: S, view: fn(S) -> Node[M], update: fn(S, M) -> S)   // Shows the app and keeps it running. Build the page with `reed build`.
fn save(key: Str, text: Str)   // Keeps text in this browser, on this computer. Not secret: anyone using the browser can read it.
fn load(key: Str) -> Str?
fn heading[M](text: Str) -> Node[M]
fn subheading[M](text: Str) -> Node[M]
fn text[M](text: Str) -> Node[M]
fn note[M](text: Str) -> Node[M]   // Small, quiet text.
fn alert[M](text: Str) -> Node[M]   // A problem the user should see. Screen readers announce it.
fn link[M](label: Str, address: Str) -> Node[M]   // Opens in a new tab. Only http, https and mailto addresses work.
fn stat[M](label: Str, value: Str) -> Node[M]   // A large number with a label.
fn nothing[M]() -> Node[M]   // Shows nothing; useful in `if`.
fn page[M](title: Str, items: List[Node[M]]) -> Node[M]   // The whole screen. The title is also shown in the browser tab.
fn column[M](items: List[Node[M]]) -> Node[M]
fn row[M](items: List[Node[M]]) -> Node[M]
fn grid[M](items: List[Node[M]]) -> Node[M]   // Equal boxes, as many next to each other as fit.
fn card[M](items: List[Node[M]]) -> Node[M]
fn button[M](label: Str, message: M) -> Node[M]
fn button_as[M](look: Look, label: Str, message: M) -> Node[M]
fn field[M](label: Str, value: Str, on_change: fn(Str) -> M) -> Node[M]   // A line of text. `on_change` gets the new text after every key.
fn secret_field[M](label: Str, value: Str, on_change: fn(Str) -> M) -> Node[M]   // Hides what is typed. This does not make an app secure; see docs/web-apps.md.
fn number_field[M](label: Str, value: Str, on_change: fn(Str) -> M) -> Node[M]   // The value is text: read it with `.to_int()` or `.to_float()`.
fn text_area[M](label: Str, value: Str, on_change: fn(Str) -> M) -> Node[M]
fn checkbox[M](label: Str, on: Bool, on_change: fn(Bool) -> M) -> Node[M]
fn choice[M](label: Str, options: List[Str], chosen: Str, on_change: fn(Str) -> M) -> Node[M]
fn form[M](items: List[Node[M]], label: Str, message: M) -> Node[M]   // Fields with a button; the Enter key works too.
fn tabs[M](names: List[Str], chosen: Str, on_choose: fn(Str) -> M) -> Node[M]   // A bar of buttons to move between screens.
fn table[M](headers: List[Str], rows: List[List[Node[M]]]) -> Node[M]
fn cell[M](text: Str) -> Node[M]   // Text inside a table cell or a row, without the space of a paragraph.
fn bars[M](items: List[Bar]) -> Node[M]   // A horizontal bar chart. Bars are compared with the largest value.
```
