# Standard library

Made from the declarations in [`lib/`](../lib) with `reed doc --std`; do not edit it by hand. A function with a wrong argument, such as a negative count, stops the program. A function that can fail for outside reasons returns a `Result`.

## Always available

Types and functions that need no import.

```text
fn print[T](value: T)
fn eprint[T](value: T)   // Prints to the error output.
fn repl_show[T](value: T)   // Used by the interactive prompt.
fn input(prompt: Str) -> Str?   // Asks for one line; `none` at the end of the input.
fn panic(message: Str) -> Never   // Stops the program because of a bug. For expected problems return a `Result`.
fn fail[T](message: Str) -> Result[T]
fn assert(condition: Bool)
fn assert_eq[T: Eq](actual: T, expected: T)
```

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
fn flat_map[U](self, change: fn(T) -> List[U]) -> List[U]   // Several items for each one, joined into one list.
fn count(self, test_item: fn(T) -> Bool) -> Int
fn take(self, count: Int) -> List[T]   // The first `count` items, or fewer if there are not so many.
fn skip(self, count: Int) -> List[T]   // Everything after the first `count` items.
fn chunks(self, size: Int) -> List[List[T]]   // Parts of `size` items; the last one may be shorter.
fn unique(self) -> List[T] where T: Key   // Each item once, in the order of its first place.
fn group_by[K: Key](self, key: fn(T) -> K) -> Map[K, List[T]]   // Lists of the items that have the same key.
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
message: Str
```

## std.bytes

Data that is not text: pictures, archives, keys. `Bytes` never change; copying is free.

```text
fn from_text(text: Str) -> Bytes   // The UTF-8 bytes of a text.
fn from_list(items: List[Int]) -> Bytes   // Stops the program if a number is not 0 to 255.
fn from_hex(text: Str) -> Bytes?
fn from_base64(text: Str) -> Bytes?   // Reads both kinds of Base64, with or without `=` at the end.
```

### Bytes

```text
fn len(self) -> Int
fn get(self, index: Int) -> Int?   // The byte at a place, 0 to 255.
fn slice(self, from: Int, to: Int) -> Bytes   // From `from` up to, but not including, `to`.
fn concat(self, other: Bytes) -> Bytes
fn find(self, part: Bytes, from: Int) -> Int?   // The first place of `part`, at `from` or later.
fn to_list(self) -> List[Int]
fn text(self) -> Str?   // `none` if this is not UTF-8 text.
fn hex(self) -> Str   // Two digits for each byte, in lower case.
fn base64(self) -> Str
fn base64_url(self) -> Str   // Base64 for addresses and tokens: `-` and `_`, without `=` at the end.
fn is_empty(self) -> Bool
fn starts_with(self, part: Bytes) -> Bool
```

## std.crypto

Secrets. Not available in a browser app: what a page checks, its visitor can change.

```text
fn hash_password(password: Str) -> Result[Str]   // A text to store instead of the password. It cannot be turned back (Argon2id, own salt).
fn verify_password(password: Str, stored: Str) -> Bool   // Is this the password that `stored` was made from?
fn random_token() -> Str   // 64 characters that nobody can guess, for sessions and links.
fn sha256(text: Str) -> Str   // SHA-256 as 64 hex digits. For comparing data and for storing tokens; never for passwords.
fn same(a: Str, b: Str) -> Bool   // Compares two secrets without showing through its time where they differ.
fn sha256_bytes(data: bytes.Bytes) -> bytes.Bytes   // SHA-256 of any data, as 32 bytes.
fn hmac_sha256(key: bytes.Bytes, data: bytes.Bytes) -> bytes.Bytes   // Signs data with a secret key (HMAC-SHA-256), for example to check that a webhook is real. Compare signatures with `same`, never with `==`.
fn random_bytes(count: Int) -> bytes.Bytes   // Bytes that nobody can guess, 1 to 1024.
```

## std.csv

Tables as text (RFC 4180), as spreadsheets read and write them.

```text
fn parse(text: Str) -> Result[List[List[Str]]]   // The rows with their cells. Empty lines are left out.
fn parse_with(text: Str, between: Str) -> Result[List[List[Str]]]   // The same for another character between the cells, for example `;` or a tab.
fn records(text: Str) -> Result[List[Map[Str, Str]]]   // Each row by the names in the first one: `row["price"]`. Every row needs as many cells.
fn named(rows: List[List[Str]]) -> Result[List[Map[Str, Str]]]   // The same for rows that were read already, for example with `parse_with`.
fn write(rows: List[List[Str]]) -> Str   // Text for a file. Spreadsheets run cells that start with `=`, `+`, `-` or `@`: put `'` before such text if it comes from strangers.
```

## std.env

```text
fn args() -> List[Str]   // The words after the program name on the command line.
fn get(name: Str) -> Str?   // Needs --allow-env.
fn exit(code: Int) -> Never
fn load(path: Str) -> Result[Map[Str, Str]]   // Reads settings from a file with lines like `NAME=value`. Needs --allow-read. Empty lines and lines that start with `#` are skipped; quotes around a value are removed.
```

## std.fs

Every function needs permission: --allow-read, --allow-write, or `allow` in reed.toml.
Text is always UTF-8; use the functions with `bytes` for everything else.

```text
fn read_text(path: Str) -> Result[Str]
fn write_text(path: Str, text: Str) -> Result[()]   // Creates the file, or replaces its contents.
fn append_text(path: Str, text: Str) -> Result[()]
fn read_bytes(path: Str) -> Result[bytes.Bytes]
fn write_bytes(path: Str, data: bytes.Bytes) -> Result[()]   // Creates the file, or replaces its contents.
fn exists(path: Str) -> Bool
fn list_dir(path: Str) -> Result[List[Str]]   // Names in the folder, sorted.
fn create_dir(path: Str) -> Result[()]   // Also creates missing parent folders.
fn remove_file(path: Str) -> Result[()]
fn is_dir(path: Str) -> Bool
fn size(path: Str) -> Result[Int]   // Size in bytes.
fn modified(path: Str) -> Result[Int]   // When the file was changed last, in milliseconds since 1970: `time.from_ms(fs.modified(path)?)`.
fn rename(from: Str, to: Str) -> Result[()]   // Moves or renames. Replaces a file that is already there.
fn copy(from: Str, to: Str) -> Result[()]   // Copies one file, of any kind, not only text.
fn remove_dir(path: Str) -> Result[()]   // Only an empty folder.
fn walk(path: Str) -> Result[List[Str]]   // Every file below a folder, as paths, sorted. Does not follow links to folders.
```

## std.http

Asks other servers over HTTP and HTTPS. Needs permission: --allow-net or --allow-net=HOST.
Certificates are checked against those of the system.

```text
fn request(method: Str, url: Str) -> Request   // A request to change before sending: `var r = http.request("PUT", url)`.
fn get(url: Str) -> Result[Response]
fn get_bytes(url: Str) -> Result[BytesResponse]   // Loads a picture, an archive or anything else.
fn post_json(url: Str, value: json.Json) -> Result[Response]
fn encode(text: Str) -> Str   // Makes text safe inside an address: `"a b&c"` becomes `a%20b%26c`.
```

### Stream

An answer that is still coming, for example from an AI service: read it with `while let some(text) = stream.next()? \{ ... \}`.

```text
fn status(self) -> Int
fn is_ok(self) -> Bool   // Is the status 200 to 299?
fn headers(self) -> Map[Str, Str]   // Names are in lower case.
fn next(self) -> Result[Str?]   // Waits for more text; `none` at the end.
fn next_line(self) -> Result[Str?]   // The next line, without its end.
fn next_event(self) -> Result[Str?]   // The data of the next event of a `text/event-stream`, the form that most AI services use.
fn rest(self) -> Result[Str]   // All that is left, for example the reason of an error.
```

### Response

```text
status: Int
headers: Map[Str, Str]   // Names are in lower case.
body: Str
fn is_ok(self) -> Bool   // Is the status 200 to 299?
fn json(self) -> Result[json.Json]
```

### Request

```text
method: Str
url: Str
headers: Map[Str, Str]
body: Str
timeout_ms: Int   // The whole exchange must be done in this time.
redirects: Int   // Follow at most this many redirects.
fn send(self) -> Result[Response]   // An error means that no answer came. An answer like 404 is a `Response`.
fn open(self) -> Result[Stream]   // Like `send`, but does not wait for the end: gives a `Stream` when the answer begins. `timeout_ms` counts until then; the whole may take ten minutes.
fn send_bytes(self, body: bytes.Bytes) -> Result[BytesResponse]   // Like `send`, for pictures and other data: sends `body` instead of the text, and the answer may hold anything.
```

### BytesResponse

```text
status: Int
headers: Map[Str, Str]   // Names are in lower case.
body: bytes.Bytes
fn is_ok(self) -> Bool
```

## std.json

JSON (RFC 8259).

```text
fn of[T](value: T) -> Json   // Makes JSON from any value: `json.of(["name": "Sana"])`, `json.of(notes)`. A struct becomes an object with **all** its fields, also private ones, so give out a struct without secrets. `none` becomes `null`, a variant without contents its name, and one with contents `\{"Name": contents\}`. Json inside stays as it is, for objects with values of several kinds: `json.of(["name": json.of("Sana"), "age": json.of(30)])`. Stops the program for functions, bytes and channels, and for a map whose keys are not Str or Int.
fn to[T](j: Json) -> Result[T]   // Makes a value of your own type: `let notes: List[Note] = json.to(j)?`. The opposite of `of`. An error says where: `[2].age: expected a whole number, found text`. A missing field is an error, or `none` if it is optional; names that the type does not have are ignored. The type must be known at the call, and must not have private fields of another module.
fn parse(text: Str) -> Result[Json]   // Reads JSON text. A name that appears twice is an error, and so is nesting deeper than 200.
```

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
fn bool(self) -> Bool?
fn at(self, name: Str) -> Json   // Like `get`, but a missing name gives `Null`. So a deep value needs no steps in between: `answer.at("user").at("name").text() ?? "nobody"`.
fn item(self, index: Int) -> Json   // The item at a place, or `Null` if this is not an array or is shorter.
fn encode(self) -> Str   // Compact JSON text. Names come out sorted.
```

## std.log

Lines with a time and a level on the error output: `2026-01-31T09:00:00Z warn  slow answer`.

```text
fn info(message: Str)
fn warn(message: Str)
fn error(message: Str)
```

## std.math

```text
const pi
const e
const max_int
const min_int
```

```text
fn gcd(a: Int, b: Int) -> Int
fn sum(items: List[Int]) -> Int
fn sum_floats(items: List[Float]) -> Float
```

## std.path

Paths as text. `/` works on every system; on Windows `\` is understood too.

```text
fn join(folder: Str, name: Str) -> Str   // Joins two parts with one `/`.
fn name(path: Str) -> Str   // The last part: `name("a/b.txt")` is `b.txt`.
fn folder(path: Str) -> Str   // Everything before the last part, or `.`.
fn extension(path: Str) -> Str   // Without the dot, or "": `extension("a/b.txt")` is `txt`.
fn stem(path: Str) -> Str   // The name without its extension.
```

## std.process

Starts other programs. Needs permission: --allow-run or --allow-run=PROGRAM.

```text
fn run(program: Str, arguments: List[Str]) -> Result[Output]   // Starts a program and waits until it ends. No shell is involved: each argument arrives exactly as written, so text from outside cannot add commands. Waits as long as it takes: use `run_within` for programs that may hang.
fn run_with_input(program: Str, arguments: List[Str], input: Str) -> Result[Output]
fn run_within(ms: Int, program: Str, arguments: List[Str]) -> Result[Output]   // Like `run`, but stops the program after `ms` milliseconds and then gives an error. Programs that it started itself are not stopped.
```

### Output

```text
code: Int   // 0 usually means that all went well.
text: Str   // What it printed. Bytes that are not UTF-8 become `\u{FFFD}`, the sign for an unknown character.
errors: Str
fn is_ok(self) -> Bool
```

## std.random

For games and samples. Never for passwords or tokens: use std.crypto for those.

```text
fn seed(number: Int)   // Makes the numbers that follow the same on every run, for tests.
fn int(low: Int, high: Int) -> Int   // A whole number from `low` up to and including `high`.
fn float() -> Float   // From 0.0 up to, but not including, 1.0.
fn choice[T](items: List[T]) -> T?   // `none` for an empty list.
fn shuffled[T](items: List[T]) -> List[T]
```

## std.regex

Patterns for text (regular expressions). The time for a search grows only with the length
of pattern and text, so a pattern cannot be tricked into running forever.
`\d`, `\w`, `\s` and `(?i)` know ASCII only; write other letters as ranges, like `[؀-ۿ]`.
Write patterns as raw text: r"\d+".

```text
fn compile(pattern: Str) -> Result[Regex]   // Fails if the pattern is not understood.
```

### Regex

```text
fn is_match(self, text: Str) -> Bool
fn find(self, text: Str) -> Match?   // The first match.
fn find_all(self, text: Str) -> List[Match]   // All matches from left to right; they do not overlap.
fn replace(self, text: Str, change: fn(Match) -> Str) -> Str   // Replaces every match by what `change` returns.
fn split(self, text: Str) -> List[Str]   // The parts of the text between the matches.
```

### Match

```text
text: Str
start: Int   // Where it begins and ends, counted like `Str.slice`.
end: Int
groups: List[Str?]   // What each `(...)` of the pattern matched; number 0 is the whole match.
fn group(self, number: Int) -> Str   // The text of a group, or empty text if that part did not take part.
```

## std.server

Answers HTTP requests. Needs permission: --allow-serve. Experimental: may still change in a 1.x release.
Speaks plain HTTP: put a reverse proxy with HTTPS in front before others use it.

```text
fn data(kind: Str, content: bytes.Bytes) -> Response   // Any data, for example `server.data("image/png", picture)`.
fn text(content: Str) -> Response
fn html(content: Str) -> Response   // Put text from outside through `escape` first.
fn reply(value: json.Json) -> Response   // A JSON answer.
fn problem(status: Int, message: Str) -> Response   // A status with a message as JSON: `\{"error":"..."\}`.
fn stream(kind: Str, work: fn(fn(Str) -> Bool)) -> Response   // An answer that is sent while it is made. `work` gets a function that sends text at once; it returns `false` when nobody listens any more or the server stops, and then `work` should end:  `server.stream("text/plain", fn(send) \{ for i in 1..4 \{ if not send("\{i\}") \{ break \} \} \})`
fn empty(status: Int) -> Response
fn redirect(to: Str) -> Response
fn file(folder: Str, path: Str) -> Response   // A file below `folder`, of any kind. Needs --allow-read. `path` may come from outside: names that lead out of the folder, and names that start with a dot, are not found.
fn escape(text: Str) -> Str   // Makes text safe inside HTML.
fn route(method: Str, path: Str, handler: fn(Request) -> Response) -> Route   // `path` may name parts with `:`, as in `/notes/:id`; a last part `*` takes the rest.
fn get(path: Str, handler: fn(Request) -> Response) -> Route
fn post(path: Str, handler: fn(Request) -> Response) -> Route
fn put(path: Str, handler: fn(Request) -> Response) -> Route
fn delete(path: Str, handler: fn(Request) -> Response) -> Route
fn dispatch(routes: List[Route], request: Request) -> Response   // Finds the first route that fits and calls it: 404 without one, 405 if only the method differs. `HEAD` uses the route for `GET`. Call this from tests; no network is involved.
fn request(method: Str, target: Str, body: Str) -> Request   // A request for tests: `server.request("GET", "/notes?page=2", "")`.
fn request_bytes(method: Str, target: Str, body: bytes.Bytes) -> Request   // Like `request`, with a body that is not text.
fn limits() -> Limits   // The limits that `serve` and `serve_with` use.
fn serve(port: Int, routes: List[Route]) -> Result[()]   // Serves the routes on this computer until somebody presses Ctrl+C or the system ends the program. Then it takes no more requests, finishes those that run (at most 10 seconds) and returns, so that lines after it can clean up. A second Ctrl+C ends everything at once.
fn serve_with(options: Options, answer: fn(Request) -> Response) -> Result[()]   // `answer` runs on several threads, each with its own copy of all values: keep what requests share in a database. A panic answers 500 and is written to the error output.
fn serve_limited(options: Options, limits: Limits, answer: fn(Request) -> Response) -> Result[()]   // Like `serve_with`, with your own limits.
```

### Request

```text
method: Str
path: Str   // Already decoded, for example `/notes/7`.
query: Map[Str, Str]   // What the address holds after `?`.
headers: Map[Str, Str]   // Names are in lower case.
body: Str   // Empty if the body is not text; then use `bytes()` or `parts()`.
address: Str   // The other side. Behind a proxy this is the proxy.
params: Map[Str, Str]   // The parts of the path that the route names with `:`.
fn json(self) -> Result[json.Json]   // The body as JSON. Refuses other content types, so that a form on a foreign page cannot pretend to be your app.
fn bytes(self) -> bytes.Bytes   // The body as it came, for example a picture.
fn parts(self) -> Result[List[Part]]   // The fields and files of a form with `enctype="multipart/form-data"`.
fn form(self) -> Map[Str, Str]   // The fields of an HTML form.
fn cookie(self, name: Str) -> Str?
fn bearer(self) -> Str?   // The token of an `authorization: Bearer ...` header.
```

### Part

One field or file of a form.

```text
name: Str
filename: Str?   // What the visitor's computer calls the file. Never use it as a path: make your own name.
kind: Str   // What the browser thinks it is; the visitor can make it say anything.
data: bytes.Bytes
```

### Response

```text
status: Int
fn with_status(self, status: Int) -> Response
fn with_header(self, name: Str, value: Str) -> Response
fn with_cookie(self, name: Str, value: Str, seconds: Int, secure: Bool) -> Response   // A cookie that scripts cannot read and that other sites cannot send along. `secure: true` keeps it off plain HTTP; use it everywhere but on your own computer.
fn body(self) -> Str   // The text of the answer, for tests.
fn header(self, name: Str) -> Str?   // The first header with this name, for tests.
```

### Route

### Options

```text
address: Str   // `127.0.0.1` can only be reached from this computer; `0.0.0.0` from the network.
port: Int
max_body: Int   // Longer bodies are refused.
```

### Limits

What one request, and one visitor, may use. Start from `server.limits()` and change what you need.

```text
request_memory: Int   // Bytes that one request may hold. Asking for more ends it with 503.
all_memory: Int   // Bytes for all requests together. When they are used up, large requests end first.
database_ms: Int   // How long the database may work for one request, in milliseconds.
connections: Int   // Open connections. When all are taken, whoever has the most gives one up.
per_client: Int   // Requests of one address that are not complete yet; more get 429.
busy_per_client: Int   // Requests of one address that are worked on at the same time; more wait. All workers are 64.
```

## std.sqlite

An SQLite database in one file. Needs --allow-read and --allow-write for that file.
Experimental: may still change in a 1.x release.

```text
fn int(n: Int) -> Cell
fn real(f: Float) -> Cell
fn text(s: Str) -> Cell
fn blob(b: bytes.Bytes) -> Cell
fn open(path: Str) -> Result[Db]   // Opens or creates a database. `:memory:` is a new, empty one that is gone at the end; it cannot be shared with tasks or a server.
```

### Cell

```text
Null
Int(Int)
Real(Float)
Text(Str)
Bytes(bytes.Bytes)
```

### Row

```text
fn cell(self, column: Str) -> Cell   // Stops the program if there is no such column.
fn int(self, column: Str) -> Int?   // `none` for NULL and for values of another kind; the same for the next three.
fn real(self, column: Str) -> Float?
fn text(self, column: Str) -> Str?
fn blob(self, column: Str) -> bytes.Bytes?
```

### Changed

```text
rows: Int   // Number of rows that were changed.
id: Int   // Number of the row that was added last.
```

### Db

```text
fn close(self)   // Closes the database. That is only needed for many databases, or to delete the file: at the end of the program all are closed. One in memory is gone then; a file opens again when you use it.
fn execute(self, sql: Str, values: List[Cell]) -> Result[Changed]   // Changes data. Write `?` for each value and give the values in `values`; never build SQL out of text from outside.
fn query(self, sql: Str, values: List[Cell]) -> Result[List[Row]]   // Reads rows.
fn first(self, sql: Str, values: List[Cell]) -> Result[Row?]   // The first row, if there is one.
fn script(self, sql: Str) -> Result[()]   // Several statements without values, for example to create tables.
fn migrate(self, steps: List[Str]) -> Result[Int]   // Brings the tables up to date. Each step is SQL that runs once in the life of a database; how many have run is kept in the database. Never change a step that others have used: add one. All new steps work, or none. Returns how many ran.
fn transaction[T](self, work: fn() -> Result[T]) -> Result[T]   // Everything that `work` changes, or nothing if it returns an error.
```

## std.task

Several things at the same time. A task gets a copy of everything it uses and gives back
its result; two tasks can never change the same value, so there are no locks to forget.
To talk while they run, tasks use a `Channel`; to keep something together, a `Shared` value.

```text
fn all[T](jobs: List[fn() -> T]) -> List[T]   // Calls every function, several at the same time, and waits for all of them. The results are in the order of `jobs`. If one stops with a panic, the others are stopped and so is the caller. In a browser app the jobs run one after the other.
fn map[T, U](items: List[T], change: fn(T) -> U) -> List[U]   // Like `items.map(change)`, but several at the same time.
fn try_all[T, E](jobs: List[fn() -> Result[T, E]]) -> Result[List[T], E]   // Like `all` for jobs that can fail: all results, or the first error in the order of `jobs` that was seen. After an error the other jobs are stopped.
fn race[T](jobs: List[fn() -> T]) -> T?   // The result of the job that is done first; the others are stopped. `none` without jobs.
fn within[T](ms: Int, job: fn() -> T) -> T?   // The result of `job`, or `none` if it needs longer. A job that waits for the network or another program is stopped when that step ends. Not in a browser app.
fn channel[T](room: Int) -> Channel[T]   // A channel with room for `room` values that nobody has received yet.
fn shared[T](value: T) -> Shared[T]
```

### Channel[T]

A queue between tasks. Every value reaches exactly one receiver, as a copy.

```text
fn send(self, value: T) -> Bool   // Waits while the channel is full. `false` if it is closed.
fn receive(self) -> T?   // The oldest value; waits for one. `none` when the channel is closed and empty. If every task waits, the program stops with a message instead of hanging.
fn close(self)   // Nothing more will be sent. What is inside can still be received.
fn each(self, work: fn(T))   // Calls `work` for every value until the channel is closed and empty.
```

### Shared[T]

One value that several tasks, or all requests of a server, read and replace. It lives in memory only: what must survive belongs into a file or database.

```text
fn get(self) -> T   // A copy of the value now.
fn set(self, value: T)
fn update(self, change: fn(T) -> T) -> T   // Replaces the value by `change(value)` and returns the new one. Nothing that others do in between is lost: then `change` is called again, so it should only compute.
```

## std.time

```text
fn now_ms() -> Int   // Milliseconds since 1970-01-01 UTC. May jump if the clock is changed.
fn elapsed_ms() -> Float   // Milliseconds since the program started; never goes back. For measuring.
fn sleep(ms: Int)   // Waits. Not in a browser app: use `web.after` there.
fn is_leap_year(year: Int) -> Bool
fn days_in_month(year: Int, month: Int) -> Int
fn now() -> Time
fn from_ms(ms: Int) -> Time   // Stops the program outside the years 0 to 9999.
fn date(year: Int, month: Int, day: Int) -> Result[Time]   // Midnight of a day; an error if the day does not exist.
fn parse(text: Str) -> Result[Time]   // Reads `2026-01-31`, `2026-01-31T09:05:00`, and the same with `Z` or an offset like `+05:00`.
```

### Time

A date and time in UTC. Make one with `now`, `from_ms`, `date` or `parse`.

```text
fn to_ms(self) -> Int   // Milliseconds since 1970-01-01 UTC.
fn year(self) -> Int
fn month(self) -> Int
fn day(self) -> Int
fn hour(self) -> Int
fn minute(self) -> Int
fn second(self) -> Int
fn weekday(self) -> Int   // 1 is Monday, 7 is Sunday.
fn add_ms(self, ms: Int) -> Time
fn add_days(self, days: Int) -> Time
fn add_months(self, months: Int) -> Time   // The same day in another month; a day that does not exist becomes the last one.
fn days_since(self, other: Time) -> Int   // Whole days from `other` to this, by date.
fn is_before(self, other: Time) -> Bool
fn date_text(self) -> Str   // `2026-01-31`
fn text(self) -> Str   // `2026-01-31T09:05:00Z`, the form that `parse` reads.
```

## std.web

Apps that run in a browser, written in SoftReed. Experimental: may still change in a 1.x release.

A program describes the whole screen as a value; the page works out what changed.
start value -> view(state) -> screen -> message -> update(state, message) -> new state
`M` is your own message type, so a button can only send something `update` understands.
Only this module can create elements. Text is always shown as text, never read as HTML.

```text
fn run[S, M](start: S, view: fn(S) -> Node[M], update: fn(S, M) -> S)   // Shows the app and keeps it running. Build the page with `reed build`.
fn launch[S, M](start: Step[S, M], view: fn(S) -> Node[M], update: fn(S, M) -> Step[S, M], on_path: fn(Str) -> M)   // Like `run`, for apps that also ask servers, wait, or have several addresses. `on_path` makes a message from the address: once at the start, then whenever it changes, also through the back button. Links to `web.link_to` lead to such addresses.
fn step[S, M](state: S) -> Step[S, M]
fn step_with[S, M](state: S, jobs: List[Job[M]]) -> Step[S, M]
fn fetch[M](address: Str, on_done: fn(Result[Answer]) -> M) -> Job[M]   // Asks a server. The app may only reach hosts that `allow` in reed.toml or `reed build --allow-net=HOST` names; `net=self` is the server that the page came from.
fn post_json[M](address: Str, value: json.Json, on_done: fn(Result[Answer]) -> M) -> Job[M]
fn send[M](method: Str, address: Str, headers: Map[Str, Str], body: Str, on_done: fn(Result[Answer]) -> M) -> Job[M]   // Any request. An answer like 404 is an `Answer`; an error means that none came.
fn stream[M](address: Str, value: json.Json, on_part: fn(Str) -> M, on_done: fn(Result[Answer]) -> M) -> Job[M]   // Sends JSON and gets the answer while it comes, for example from an AI service through your server (`server.stream`). `on_part` gets each new piece of text, then `on_done` an answer with an empty body. If the status is not 200 to 299 there are no parts, and the body says why.
fn save_file[M](name: Str, text: Str) -> Job[M]   // Gives the person a text file, as a download.
fn after[M](ms: Int, message: M) -> Job[M]   // Sends a message after some time.
fn copy[M](text: Str, on_done: fn(Bool) -> M) -> Job[M]   // Puts text into the clipboard, as an answer to a click or a key. The message gets `false` if the browser refused; show the text then, so that people can copy it themselves.
fn go[M](path: Str) -> Job[M]   // Opens another address of this app, for example `/projects/3`; `on_path` hears about it.
fn back[M]() -> Job[M]   // Like the back button.
fn parameter[M](name: Str, on_value: fn(Str) -> M) -> Job[M]   // What stands behind `?` in the address of the page: `web.parameter("q", Msg.Ask)` for `search.html?q=tea`. Empty if there is none. It may come from anybody, like the text of a field.
fn segments(path: Str) -> List[Str]   // The parts of a path: `/projects/3` is `["projects", "3"]`, and `/` is empty.
fn save(key: Str, text: Str)   // Keeps text in this browser, on this computer. Not secret: anyone using the browser can read it.
fn load(key: Str) -> Str?
fn heading[M](text: Str) -> Node[M]
fn subheading[M](text: Str) -> Node[M]
fn text[M](text: Str) -> Node[M]
fn note[M](text: Str) -> Node[M]   // Small, quiet text.
fn alert[M](text: Str) -> Node[M]   // A problem the user should see. Screen readers announce it.
fn link[M](label: Str, address: Str) -> Node[M]   // An address that starts with `https:`, `http:` or `mailto:` opens in a new tab. Any other, such as `docs/start.html`, is a page of the same site and opens in the same tab.
fn link_around[M](address: Str, items: List[Node[M]]) -> Node[M]   // A link around several things: a picture with its name, a result with a line about it.
fn link_to[M](label: Str, path: Str) -> Node[M]   // Leads to another address of this app, for example `/projects/3`. Needs `web.launch`.
fn image[M](path: Str, description: Str) -> Node[M]   // A picture from the folder `assets` next to the program: `web.image("assets/logo.svg", "Logo")`. The second text says what it shows; leave it empty for decoration.
fn stat[M](label: Str, value: Str) -> Node[M]   // A large number with a label.
fn nothing[M]() -> Node[M]   // Shows nothing; useful in `if`.
fn page[M](title: Str, items: List[Node[M]]) -> Node[M]   // The whole screen. The title is also shown in the browser tab.
fn screen[M](title: Str, items: List[Node[M]]) -> Node[M]   // A whole screen without a fixed width, for your own layout of `header`, `content` and `footer`.
fn header[M](items: List[Node[M]]) -> Node[M]
fn footer[M](items: List[Node[M]]) -> Node[M]
fn navigation[M](items: List[Node[M]]) -> Node[M]
fn content[M](items: List[Node[M]]) -> Node[M]   // The main part of a `screen`.
fn box[M](class: Str, items: List[Node[M]]) -> Node[M]   // A plain box for your own CSS.
fn list[M](items: List[Node[M]]) -> Node[M]
fn column[M](items: List[Node[M]]) -> Node[M]
fn row[M](items: List[Node[M]]) -> Node[M]
fn grid[M](items: List[Node[M]]) -> Node[M]   // Equal boxes, as many next to each other as fit.
fn card[M](items: List[Node[M]]) -> Node[M]
fn button[M](label: Str, message: M) -> Node[M]
fn button_as[M](look: Look, label: Str, message: M) -> Node[M]
fn field[M](label: Str, value: Str, on_change: fn(Str) -> M) -> Node[M]   // A line of text. `on_change` gets the new text after every key.
fn secret_field[M](label: Str, value: Str, on_change: fn(Str) -> M) -> Node[M]   // Hides what is typed. This does not make an app secure; see docs/web-apps.md.
fn date_field[M](label: Str, value: Str, on_change: fn(Str) -> M) -> Node[M]   // The value is text like `2026-01-31`, or empty.
fn number_field[M](label: Str, value: Str, on_change: fn(Str) -> M) -> Node[M]   // The value is text: read it with `.to_int()` or `.to_float()`.
fn text_area[M](label: Str, value: Str, on_change: fn(Str) -> M) -> Node[M]
fn file_field[M](label: Str, kinds: Str, on_file: fn(Str, Result[Str]) -> M) -> Node[M]   // Lets people open a text file from their computer. `kinds` limits what they can choose, for example `".json,.csv"`; still check what comes. The message gets the name and the text, or an error if it is not text or larger than 20 MB. The file stays on their computer.
fn checkbox[M](label: Str, on: Bool, on_change: fn(Bool) -> M) -> Node[M]
fn choice[M](label: Str, options: List[Str], chosen: Str, on_change: fn(Str) -> M) -> Node[M]
fn form[M](items: List[Node[M]], label: Str, message: M) -> Node[M]   // Fields with a button; the Enter key works too.
fn tabs[M](names: List[Str], chosen: Str, on_choose: fn(Str) -> M) -> Node[M]   // A bar of buttons to move between screens.
fn table[M](headers: List[Str], rows: List[List[Node[M]]]) -> Node[M]
fn cell[M](text: Str) -> Node[M]   // Text inside a table cell or a row, without the space of a paragraph.
fn bars[M](items: List[Bar]) -> Node[M]   // A horizontal bar chart. Bars are compared with the largest value.
fn line_chart[M](items: List[Bar]) -> Node[M]   // A line through the values, from left to right, for example one for each month.
fn canvas[M](description: Str, width: Int, height: Int, shapes: List[Shape]) -> Node[M]   // A drawing of `width` times `height` pixels. Later shapes cover earlier ones. The text says what it shows, for people who cannot see it. At most 4096 pixels wide and high.
```

### Node[M]

```text
fn class(self, name: Str) -> Node[M]   // Adds a class for your own CSS: the file next to the program with the ending `.css`.
fn described(self, text: Str) -> Node[M]   // Says in words what this is, for people who cannot see it.
fn error(self, message: Str) -> Node[M]   // Shows a problem below a field; nothing if the text is empty.
fn on_key(self, message: fn(Str, Bool) -> M) -> Node[M]   // Hears every key while this part is on the screen, except while somebody types in a field: the name (`"a"`, `"ArrowLeft"`, `" "`), then `true` when it goes down and `false` when it comes up. Offer buttons too: phones have no keys.
fn on_point(self, message: fn(Int, Int, Bool) -> M) -> Node[M]   // For `canvas`: x and y in its pixels when somebody presses there, and again while they move with the button down. The last value is `true` for the first place. Offer another way for people who use the keyboard.
fn with_cursor(self) -> Node[M]   // Puts the cursor into this field when it appears. For the one field that people came for; on a page with something to read first it takes the reading place away.
fn with_arrows(self) -> Node[M]   // The arrow keys go up and down through the field and the links inside, and Enter in the field opens the first link: for a search with a list of results.
fn announced(self) -> Node[M]   // When the text inside changes, it is read aloud to people who cannot see it: how many results there are, that something was saved. Not for much text.
```

### Look

```text
Primary
Quiet
Danger
```

### Shape

One part of a drawing: a place and size in pixels, counted from the top left, then a CSS color like `#0b5cff`.

```text
Rect(Int, Int, Int, Int, Str)   // x, y, width, height. A width and height of 1 is one pixel.
Line(Int, Int, Int, Int, Int, Str)   // From x, y to x, y, then how thick.
Circle(Int, Int, Int, Str)   // x and y of the middle, then the radius.
```

### Bar

One bar of a chart.

```text
label: Str
value: Float
```

### Step[S, M]

The new state, and what the page must do next.

```text
state: S   // For tests: `update(s, Msg.Add).state`.
```

### Job[M]

Something that the page does and that may send a message later.

```text
Fetch(Str, Str, List[Str], Str, fn(Int, Str) -> M)
Wait(Int, M)
Go(Str)
Back
Copy(Str, fn(Int, Str) -> M)
Stream(Str, Str, fn(Str) -> M, fn(Int, Str) -> M)
Save(Str, Str)
Ask(Str, fn(Int, Str) -> M)
```

### Answer

```text
status: Int
body: Str
fn is_ok(self) -> Bool
fn json(self) -> Result[json.Json]
```
