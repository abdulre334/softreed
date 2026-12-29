//! What people write who know another language, and how it is written here. Only for the
//! `help:` line below an error: nothing in this file changes what a program means.
use crate::lexer::Tok;

/// The parser found something it did not expect: the two tokens before it, and the token.
pub fn syntax(first: Option<&Tok>, before: Option<&Tok>, now: &Tok) -> Option<&'static str> {
    let p = |t: Option<&Tok>, s: &str| matches!(t, Some(Tok::P(x)) if *x == s);
    let here = |s: &str| p(Some(now), s);
    let word = |t: Option<&Tok>| match t {
        Some(Tok::Ident(w)) => Some(w.clone()),
        _ => None,
    };
    Some(match now {
        _ if p(before, "+") && here("+") || p(before, "-") && here("-") => "write `x += 1` or `x -= 1`",
        _ if p(before, "..") && here("=") => "the end of a range is not part of it: write `0..n + 1`",
        _ if p(before, "*") && here("*") => "use `.pow(n)`",
        _ if p(before, "<") && here("<") => "use `.shift_left(bits)`",
        _ if p(before, ">") && here(">") => "use `.shift_right(bits)`",
        _ if here("=>") => "a function value is written `fn(x) { ... }`",
        _ if here("|") && matches!(before, None | Some(Tok::P(_))) => "a function value is written `fn(x) { ... }`",
        _ if here("|") => "for bits use `a.bit_or(b)`; for logic use `or`",
        _ if here("<") && matches!(before, Some(Tok::Type(_))) => "the type inside is written in square brackets: `List[Int]`",
        _ if here("[") && (p(before, ":") || p(before, "->")) => "a list is written `List[Int]`",
        _ if p(before, "?") && !matches!(now, Tok::P(_) | Tok::Newline | Tok::Eof) => {
            "to choose between two values write `if condition { a } else { b }`"
        }
        _ if here(":") && p(first, "{") => "a map is written `[\"a\": 1]`, a struct value `Name { a: 1 }`",
        Tok::Kw("in") => "use `list.contains(value)`, `text.contains(part)` or `map.has(key)`",
        Tok::Str(_) if word(before).as_deref() == Some("f") => "text needs no `f`: \"{value}\" always puts the value in",
        _ => {
            // `def f()` fails at `f`, so the word to explain is the one before.
            return [before, Some(now), first].into_iter().find_map(|t| wrong_word(&word(t)?));
        }
    })
}

fn wrong_word(w: &str) -> Option<&'static str> {
    Some(match w {
        "print" => "write `print(...)`",
        "elif" | "elsif" | "elseif" => "write `else if`",
        "def" | "func" | "function" => "functions start with `fn`",
        "class" => "use `struct`",
        "switch" => "use `match`",
        "try" => "there is no `try`: a function that can fail returns `Result`; pass an error on with `?`, or look at it with `match`",
        "raise" | "throw" => "return `fail(\"what went wrong\")` from a function that gives a `Result`",
        "loop" => "write `while true { ... }`",
        "do" => "write `while true { ... }` with `if done { break }` at its end",
        "async" | "await" => "functions are not marked: use `task.all` or `task.map` from `import std.task` to do things at the same time",
        "type" => "a type cannot have a second name; use a `struct` with one field if it means something of its own",
        "interface" | "protocol" => "use `trait`",
        "from" | "using" | "use" | "include" | "require" => "write `import std.json`, then `json.parse(...)`",
        "as" => "use `.to_float()`, `.to_int()`, or \"{value}\" for text",
        "defer" | "finally" => "there is no `defer`: files and connections close by themselves",
        "yield" => "build a list with `.push(value)` and return it",
        "del" | "delete" => "values are freed by themselves; use `.remove(key)` for a list or map",
        "global" => "a function sees constants only; pass values as parameters and return what changed",
        "lambda" => "a function value is written `fn(x) { ... }`",
        "new" => "write `Point { x: 1, y: 2 }`",
        "val" | "auto" | "local" => "write `let name = value`, or `var` if it changes",
        "int" | "float" | "string" | "bool" | "double" | "char" => {
            "write `let name = value`; the type is found by itself, or `let name: Int = value`"
        }
        "public" | "export" => "write `pub`",
        "static" => "a function without `self` inside the struct is called as `Name.function()`",
        _ => return None,
    })
}

/// A name that is not known and is called or read like something from another language.
pub fn name(n: &str) -> Option<&'static str> {
    Some(match n {
        "null" | "nil" | "undefined" => "there is no null; an optional value is `some(x)` or `none`",
        "this" => "the current value is called `self`",
        "self" => "`self` exists only in functions of a struct, enum or impl that name it as their first parameter",
        "println" | "echo" | "puts" | "printf" | "console" => "use `print(...)`",
        "len" => "write `value.len()`",
        "str" | "string" => "write \"{value}\" to turn a value into text",
        "int" | "parseInt" | "parse_int" => "write `text.to_int()`, which gives `Int?`",
        "float" | "parseFloat" | "parse_float" => "write `value.to_float()`",
        "range" => "write `for i in 0..5 { ... }`",
        "enumerate" => "write `for i, item in list { ... }`",
        "sorted" => "write `list.sorted()`",
        "sum" => "use `math.sum(list)` from `import std.math`",
        "min" | "max" => "write `a.min(b)`, or `list.min()`; the same for `max`",
        "abs" => "write `value.abs()`",
        "round" | "floor" | "ceil" | "sqrt" => "write it after the value, like `x.round()`",
        "typeof" | "type" | "isinstance" => "types are known before the program runs; an enum with `match` tells different kinds apart",
        "pass" => "an empty block is written `{ }`",
        "open" => "use `fs.read(path)` from `import std.fs`",
        "exit" => "use `env.exit(code)` from `import std.env`",
        "require" => "write `import std.json`, then `json.parse(...)`",
        _ => return None,
    })
}

/// A method or field that a type does not have. `has` tells which it does have.
pub fn member(name: &str, ty: &str, has: impl Fn(&str) -> bool) -> Option<&'static str> {
    let known = [
        (&["length", "size", "count", "Length"][..], "len", "use `.len()`"),
        (&["append", "add", "push_back"], "push", "use `.push(value)`"),
        (&["toUpperCase", "to_upper", "to_uppercase", "ToUpper"], "upper", "use `.upper()`"),
        (&["toLowerCase", "to_lower", "to_lowercase", "ToLower"], "lower", "use `.lower()`"),
        (&["strip"], "trim", "use `.trim()`"),
        (
            &["trim_end", "trim_start", "trimEnd", "trimStart", "rstrip", "lstrip"],
            "trim",
            "use `.trim()`; it takes the space away on both sides",
        ),
        (&["substring", "substr", "slice_from"], "slice", "use `.slice(from, to)`"),
        (&["charAt", "char_at"], "slice", "use `.slice(i, i + 1)`, or `.chars()` for all of them"),
        (&["padStart", "rjust"], "pad_left", "use `.pad_left(width, \" \")`"),
        (&["padEnd", "ljust"], "pad_right", "use `.pad_right(width, \" \")`"),
        (&["format"], "upper", "put the value into the text: \"{name}: {value}\""),
        (&["capitalize", "title"], "upper", "write `text.slice(0, 1).upper() + text.slice(1, text.len())`"),
        (&["isdigit", "isnumeric", "is_digit"], "to_int", "use `text.to_int().is_some()`"),
        (&["indexOf", "index"], "index_of", "use `.index_of(value)`"),
        (&["indexOf", "index"], "find", "use `.find(part)`"),
        (&["includes", "has", "contains_key", "containsKey"], "contains", "use `.contains(value)`"),
        (&["contains", "contains_key", "containsKey", "includes"], "has", "use `.has(key)`"),
        (&["delete", "del", "pop"], "remove", "use `.remove(key)`"),
        (&["getOrDefault", "get_or", "get_or_default", "setdefault"], "get", "use `.get(key) ?? fallback`"),
        (&["items", "entries", "iteritems", "iter"], "keys", "write a loop: `for key, value in map { ... }`"),
        (
            &["map", "filter", "forEach", "for_each", "each"],
            "keys",
            "write a loop: `for key, value in map { ... }`, or use `.keys()` and `.values()`",
        ),
        (&["forEach", "for_each", "each"], "map", "write a loop: `for item in list { ... }`"),
        (&["enumerate", "iter_mut", "entries"], "push", "write `for i, item in list { ... }`"),
        (&["iter", "into_iter", "collect", "to_vec"], "push", "a list has `.map`, `.filter` and `for` itself; leave this out"),
        (&["sum"], "fold", "use `math.sum(list)` from `import std.math`"),
        (&["reduce", "inject"], "fold", "use `.fold(start, fn(so_far, item) { ... })`"),
        (&["reverse"], "reversed", "use `.reversed()`"),
        (&["every"], "all", "use `.all(fn(x) { ... })`"),
        (&["some", "exists"], "any", "use `.any(fn(x) { ... })`"),
        (&["shift", "popleft"], "remove", "use `.remove(0)`"),
        (&["unshift", "prepend"], "insert", "use `.insert(0, value)`"),
        (&["extend", "addAll", "push_all"], "concat", "use `list = list.concat(other)`"),
        (
            &["unwrap_or", "unwrapOr", "orElse", "or_else", "getOrElse", "unwrap_or_else", "unwrap_or_default"],
            "is_some",
            "use `value ?? fallback`",
        ),
        (
            &["unwrap_or", "unwrapOr", "orElse", "or_else", "getOrElse", "unwrap_or_else", "unwrap_or_default"],
            "is_ok",
            "use `value.to_option() ?? fallback`",
        ),
        (
            &["and_then", "flatMap", "flat_map", "then"],
            "is_some",
            "use `match value { some(x) => ..., none => none }`, or `?` in a function that gives an optional",
        ),
        (&["and_then", "flatMap", "flat_map", "then", "catch"], "is_ok", "use `?` to pass the error on: `let x = first()?`"),
    ];
    if let Some(k) = known.iter().find(|k| k.0.contains(&name) && has(k.1)) {
        return Some(k.2);
    }
    match name {
        "to_string" | "toString" | "to_str" => Some("write \"{value}\" to turn a value into text"),
        "unwrap" => Some("use `match`, `?`, `??`, or `.expect(\"why this cannot fail\")`"),
        "join" if ty == "List" => Some("join from the text between: `\", \".join(list)`"),
        _ => None,
    }
}

/// Modules of other languages.
pub fn module(name: &str) -> Option<&'static str> {
    Some(match name {
        "os" | "sys" => "std.env`, `std.fs`, `std.process",
        "io" | "file" | "files" => "std.fs",
        "datetime" | "date" => "std.time",
        "requests" | "axios" | "fetch" | "net" | "urllib" => "std.http",
        "re" => "std.regex",
        "hashlib" | "bcrypt" => "std.crypto",
        "threading" | "asyncio" | "sync" => "std.task",
        "sqlite3" | "sql" | "database" => "std.sqlite",
        "logging" => "std.log",
        "express" | "flask" => "std.server",
        "react" => "std.web",
        _ => return None,
    })
}
