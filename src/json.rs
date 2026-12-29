//! Reading and writing JSON (RFC 8259) for `std.json`. In Rust because services do little
//! else; the same code runs in the browser build. The variants of `Json` are numbered in
//! the order of `lib/std/json.reed`.
use crate::hir::{Shape, TypeInfo};
use crate::memory::full;
use crate::natives::MAX_LEN;
use crate::types::ids;
use crate::value::{Obj, Value};
use std::collections::BTreeMap;
use std::rc::Rc;

const NULL: u32 = 0;
const BOOL: u32 = 1;
const INT: u32 = 2;
const FLOAT: u32 = 3;
const TEXT: u32 = 4;
const ARRAY: u32 = 5;
const OBJECT: u32 = 6;
/// Keeps the reader's own recursion far away from the end of the stack.
const MAX_DEPTH: usize = 200;

struct Reader<'a> {
    text: &'a str,
    at: usize,
    ty: u32,
}

type Bad = (usize, String);

/// `ty` is the type number of `Json`.
pub fn read(text: &str, ty: u32) -> Result<Value, String> {
    let mut r = Reader { text, at: 0, ty };
    let v = r.value(0).and_then(|v| if r.at < text.len() { Err(r.bad("unexpected text after the value")) } else { Ok(v) });
    v.map_err(|(at, why)| format!("invalid JSON at character {}: {why}", text[..at].chars().count() + 1))
}

impl Reader<'_> {
    fn bad(&self, why: &str) -> Bad {
        (self.at.min(self.text.len()), why.into())
    }
    fn peek(&self) -> u8 {
        self.text.as_bytes().get(self.at).copied().unwrap_or(0)
    }
    fn space(&mut self) {
        while matches!(self.peek(), b' ' | b'\n' | b'\r' | b'\t') {
            self.at += 1;
        }
    }
    fn eat(&mut self, c: u8) -> bool {
        let yes = self.peek() == c;
        self.at += usize::from(yes);
        yes
    }
    fn make(&self, tag: u32, v: Value) -> Value {
        Value::Obj(Rc::new(Obj { ty: self.ty, tag, fields: vec![v] }))
    }
    fn word(&mut self, word: &str, v: Value) -> Result<Value, Bad> {
        for c in word.bytes() {
            if !self.eat(c) {
                return Err(self.bad(&format!("expected `{word}`")));
            }
        }
        Ok(v)
    }

    fn value(&mut self, depth: usize) -> Result<Value, Bad> {
        if depth > MAX_DEPTH {
            return Err(self.bad("nested too deeply"));
        }
        if full() {
            return Err(self.bad("no memory left"));
        }
        self.space();
        let v = match self.peek() {
            b'{' => self.object(depth)?,
            b'[' => self.array(depth)?,
            b'"' => {
                let s = self.string()?;
                self.make(TEXT, Value::str(s))
            }
            b't' => self.word("true", self.make(BOOL, Value::Bool(true)))?,
            b'f' => self.word("false", self.make(BOOL, Value::Bool(false)))?,
            b'n' => self.word("null", Value::Tag(self.ty, NULL))?,
            _ if self.at >= self.text.len() => return Err(self.bad("unexpected end")),
            _ => self.number()?,
        };
        self.space();
        Ok(v)
    }

    fn array(&mut self, depth: usize) -> Result<Value, Bad> {
        self.at += 1;
        let mut items = vec![];
        self.space();
        if !self.eat(b']') {
            loop {
                items.push(self.value(depth + 1)?);
                if self.eat(b']') {
                    break;
                }
                if !self.eat(b',') {
                    return Err(self.bad("expected `,` or `]`"));
                }
            }
        }
        Ok(self.make(ARRAY, Value::list(items)))
    }

    fn object(&mut self, depth: usize) -> Result<Value, Bad> {
        self.at += 1;
        let mut out = BTreeMap::new();
        self.space();
        if !self.eat(b'}') {
            loop {
                self.space();
                if self.peek() != b'"' {
                    return Err(self.bad("expected a name in quotes"));
                }
                let name = self.string()?;
                self.space();
                if !self.eat(b':') {
                    return Err(self.bad("expected `:`"));
                }
                let name = Value::str(name);
                // Two readers could disagree about which one counts.
                if out.contains_key(&name) {
                    return Err(self.bad(&format!("the name {} appears twice", quoted(&name))));
                }
                out.insert(name, self.value(depth + 1)?);
                if self.eat(b'}') {
                    break;
                }
                if !self.eat(b',') {
                    return Err(self.bad("expected `,` or `}`"));
                }
            }
        }
        Ok(self.make(OBJECT, Value::Map(Rc::new(out))))
    }

    fn string(&mut self) -> Result<String, Bad> {
        self.at += 1;
        let mut out = String::new();
        loop {
            // Everything up to the next special byte at once; those bytes are never part of
            // a longer character.
            let rest = &self.text.as_bytes()[self.at..];
            let Some(n) = rest.iter().position(|b| *b == b'"' || *b == b'\\' || *b < 32) else {
                self.at = self.text.len();
                return Err(self.bad("the text is never closed"));
            };
            out += &self.text[self.at..self.at + n];
            self.at += n + 1;
            match rest[n] {
                b'"' => return Ok(out),
                b'\\' => out.push(self.escape()?),
                _ => return Err(self.bad("control character in text")),
            }
        }
    }

    fn escape(&mut self) -> Result<char, Bad> {
        let c = self.peek();
        self.at += 1;
        Ok(match c {
            b'"' => '"',
            b'\\' => '\\',
            b'/' => '/',
            b'b' => '\u{8}',
            b'f' => '\u{c}',
            b'n' => '\n',
            b'r' => '\r',
            b't' => '\t',
            b'u' => {
                let mut code = self.hex4()?;
                // Two halves of one character beyond U+FFFF.
                if (0xD800..0xDC00).contains(&code) && self.eat(b'\\') && self.eat(b'u') {
                    let low = self.hex4()?;
                    if !(0xDC00..0xE000).contains(&low) {
                        return Err(self.bad("invalid character code"));
                    }
                    code = 0x10000 + (code - 0xD800) * 1024 + low - 0xDC00;
                }
                char::from_u32(code).ok_or_else(|| self.bad("invalid character code"))?
            }
            _ => {
                // Back to the start of what may be a longer character.
                self.at -= 1;
                return Err(self.bad("unknown escape"));
            }
        })
    }

    fn hex4(&mut self) -> Result<u32, Bad> {
        let mut n = 0;
        for _ in 0..4 {
            let Some(d) = (self.peek() as char).to_digit(16) else { return Err(self.bad("expected four hex digits")) };
            n = n * 16 + d;
            self.at += 1;
        }
        Ok(n)
    }

    fn digits(&mut self) -> Result<usize, Bad> {
        let from = self.at;
        while self.peek().is_ascii_digit() {
            self.at += 1;
        }
        if self.at == from {
            return Err(self.bad("expected a value"));
        }
        Ok(self.at - from)
    }

    fn number(&mut self) -> Result<Value, Bad> {
        let from = self.at;
        self.eat(b'-');
        let zero = self.peek() == b'0';
        if self.digits()? > 1 && zero {
            return Err(self.bad("a number cannot start with 0"));
        }
        let mut whole = true;
        if self.eat(b'.') {
            whole = false;
            self.digits()?;
        }
        if self.eat(b'e') || self.eat(b'E') {
            whole = false;
            if !self.eat(b'-') {
                self.eat(b'+');
            }
            self.digits()?;
        }
        let text = &self.text[from..self.at];
        if let (true, Ok(n)) = (whole, text.parse::<i64>()) {
            return Ok(self.make(INT, Value::Int(n)));
        }
        match text.parse::<f64>() {
            Ok(f) if f.is_finite() => Ok(self.make(FLOAT, Value::Float(f))),
            Ok(_) => Err(self.bad("this number is too large")),
            Err(_) => Err(self.bad("invalid number")),
        }
    }
}

fn quoted(v: &Value) -> String {
    let mut out = String::new();
    if let Value::Str(s) = v {
        quote(s, &mut out);
    }
    out
}

fn quote(s: &str, out: &mut String) {
    out.push('"');
    let mut from = 0;
    for (i, b) in s.bytes().enumerate() {
        let short = match b {
            b'"' => "\\\"",
            b'\\' => "\\\\",
            b'\n' => "\\n",
            b'\r' => "\\r",
            b'\t' => "\\t",
            0..=31 => "",
            _ => continue,
        };
        *out += &s[from..i];
        from = i + 1;
        if short.is_empty() {
            *out += &format!("\\u{b:04x}");
        } else {
            *out += short;
        }
    }
    *out += &s[from..];
    out.push('"');
}

/// Compact text. With a list of work instead of recursion, because a program can build
/// values as deep as it likes.
pub fn write(v: &Value) -> Option<String> {
    enum Part<'a> {
        Json(&'a Value),
        Name(&'a str),
        Text(&'static str),
    }
    let (mut out, mut todo) = (String::new(), vec![Part::Json(v)]);
    while let Some(p) = todo.pop() {
        // Values inside can be the same one many times, so little can become very much text.
        if out.len() > MAX_LEN || full() {
            return None;
        }
        let v = match p {
            Part::Text(t) => {
                out += t;
                continue;
            }
            Part::Name(n) => {
                quote(n, &mut out);
                out.push(':');
                continue;
            }
            Part::Json(v) => v,
        };
        let o = match v {
            Value::Tag(..) => {
                out += "null";
                continue;
            }
            Value::Obj(o) => o,
            _ => return None,
        };
        match (o.tag, &o.fields[0]) {
            (BOOL, Value::Bool(b)) => out += if *b { "true" } else { "false" },
            (INT, Value::Int(n)) => out += &n.to_string(),
            (FLOAT, Value::Float(f)) => out += &if f.is_finite() { format!("{f:?}") } else { "null".into() },
            (TEXT, Value::Str(s)) => quote(s, &mut out),
            (ARRAY, Value::List(l)) => {
                out.push('[');
                todo.push(Part::Text("]"));
                for (i, v) in l.iter().enumerate().rev() {
                    todo.push(Part::Json(v));
                    if i > 0 {
                        todo.push(Part::Text(","));
                    }
                }
            }
            (OBJECT, Value::Map(m)) => {
                out.push('{');
                todo.push(Part::Text("}"));
                for (i, (k, v)) in m.iter().enumerate().rev() {
                    let Value::Str(k) = k else { return None };
                    todo.push(Part::Json(v));
                    todo.push(Part::Name(k));
                    if i > 0 {
                        todo.push(Part::Text(","));
                    }
                }
            }
            _ => return None,
        }
    }
    Some(out)
}

/// Any value as `Json`. Works through a list of steps instead of calling itself, because
/// values can be nested as deeply as a program likes.
pub fn convert(v: &Value, ty: u32, types: &[TypeInfo]) -> Result<Value, String> {
    enum Step<'a> {
        Look(&'a Value),
        Array(usize),
        Object(Vec<String>),
    }
    let make = |tag: u32, v: Value| Value::Obj(Rc::new(Obj { ty, tag, fields: vec![v] }));
    let (mut done, mut todo) = (vec![], vec![Step::Look(v)]);
    while let Some(step) = todo.pop() {
        if full() {
            return Err("no memory left".into());
        }
        let v = match step {
            Step::Array(n) => {
                let items = done.split_off(done.len() - n);
                done.push(make(ARRAY, Value::list(items)));
                continue;
            }
            Step::Object(names) => {
                let items = done.split_off(done.len() - names.len());
                done.push(make(OBJECT, Value::Map(Rc::new(names.into_iter().map(Value::str).zip(items).collect()))));
                continue;
            }
            Step::Look(v) => v,
        };
        match v {
            Value::Unit => done.push(Value::Tag(ty, NULL)),
            Value::Bool(_) => done.push(make(BOOL, v.clone())),
            Value::Int(_) => done.push(make(INT, v.clone())),
            Value::Float(_) => done.push(make(FLOAT, v.clone())),
            Value::Str(_) => done.push(make(TEXT, v.clone())),
            Value::List(l) => {
                todo.push(Step::Array(l.len()));
                todo.extend(l.iter().rev().map(Step::Look));
            }
            Value::Set(s) => {
                todo.push(Step::Array(s.len()));
                todo.extend(s.iter().rev().map(Step::Look));
            }
            Value::Map(m) => {
                let mut names = vec![];
                for k in m.keys() {
                    names.push(match k {
                        Value::Str(s) => s.to_string(),
                        Value::Int(n) => n.to_string(),
                        _ => return Err("JSON needs text as names, so only maps with Str or Int as keys can become JSON".into()),
                    });
                }
                todo.push(Step::Object(names));
                todo.extend(m.values().rev().map(Step::Look));
            }
            v if v.type_number() == Some(ty) => done.push(v.clone()),
            Value::Tag(ids::OPTION, _) => done.push(Value::Tag(ty, NULL)),
            Value::Obj(o) if o.ty == ids::OPTION => todo.push(Step::Look(&o.fields[0])),
            Value::Tag(t, tag) => {
                let info = types.get(*t as usize).ok_or("internal error: unknown type")?;
                done.push(match info.variants.get(*tag as usize) {
                    Some(name) if info.is_enum => make(TEXT, Value::str(name.as_str())),
                    _ => make(OBJECT, Value::Map(Rc::new(BTreeMap::new()))),
                });
            }
            Value::Obj(o) => {
                let info = types.get(o.ty as usize).ok_or("internal error: unknown type")?;
                if info.is_enum {
                    todo.push(Step::Object(vec![info.variants.get(o.tag as usize).cloned().unwrap_or_default()]));
                    if o.fields.len() > 1 {
                        todo.push(Step::Array(o.fields.len()));
                    }
                } else {
                    todo.push(Step::Object(info.fields.clone()));
                }
                todo.extend(o.fields.iter().rev().map(Step::Look));
            }
            Value::Fn(_) => return Err("a function cannot become JSON".into()),
            Value::Native(n) if n.bytes().is_none() => return Err("a channel or shared value cannot become JSON".into()),
            Value::Native(_) => return Err("bytes cannot become JSON; use `.base64()` or `.hex()`".into()),
        }
    }
    done.pop().ok_or_else(|| "internal error: nothing converted".into())
}

/// Makes a value of a known type from a `Json` value, or says what does not fit and where.
pub fn decode(v: &Value, shape: u32, shapes: &[Shape]) -> Result<Value, String> {
    let mut path = String::new();
    Decoder { shapes }.value(v, shape, &mut path, 0)
}

struct Decoder<'a> {
    shapes: &'a [Shape],
}

impl Decoder<'_> {
    fn value(&self, v: &Value, shape: u32, path: &mut String, depth: usize) -> Result<Value, String> {
        let at = |path: &str| if path.is_empty() { "the value".to_string() } else { path.trim_start_matches('.').to_string() };
        // `parse` stops at 200 too; a program can build deeper ones itself.
        if depth > MAX_DEPTH {
            return Err(format!("{}: nested more than {MAX_DEPTH} levels deep", at(path)));
        }
        let inside = match v {
            Value::Obj(o) => o.fields.first(),
            _ => None,
        };
        let wrong = |path: &str, want: &str| {
            let found = match (v.tag(), inside) {
                (NULL, _) => "null",
                (BOOL, _) => "true or false",
                (INT, _) => "a whole number",
                (FLOAT, _) => "a number with decimals",
                (TEXT, _) => "text",
                (ARRAY, _) => "a list",
                _ => "an object",
            };
            Err(format!("{}: expected {want}, found {found}", at(path)))
        };
        let step = |path: &mut String, part: &str, v: &Value, shape: u32| {
            let before = path.len();
            // A message needs the start of a path, not all of it.
            if before < 300 {
                *path += part;
            }
            let out = self.value(v, shape, path, depth + 1);
            path.truncate(before);
            out
        };
        let items = |path: &mut String, list: &[Value], shape: u32| -> Result<Vec<Value>, String> {
            list.iter().enumerate().map(|(i, v)| step(path, &format!("[{i}]"), v, shape)).collect()
        };
        Ok(match (self.shapes.get(shape as usize).ok_or("internal error: unknown shape")?, v.tag(), inside) {
            (Shape::Json, ..) => v.clone(),
            (Shape::Unit, NULL, _) => Value::Unit,
            (Shape::Unit, ..) => return wrong(path, "null"),
            (Shape::Int, INT, Some(n)) => n.clone(),
            (Shape::Int, ..) => return wrong(path, "a whole number"),
            (Shape::Float, FLOAT, Some(n)) => n.clone(),
            (Shape::Float, INT, Some(Value::Int(n))) => Value::Float(*n as f64),
            (Shape::Float, ..) => return wrong(path, "a number"),
            (Shape::Bool, BOOL, Some(b)) => b.clone(),
            (Shape::Bool, ..) => return wrong(path, "true or false"),
            (Shape::Str, TEXT, Some(t)) => t.clone(),
            (Shape::Str, ..) => return wrong(path, "text"),
            (Shape::Option(_), NULL, _) => Value::NONE,
            (Shape::Option(s), ..) => Value::some(self.value(v, *s, path, depth + 1)?),
            (Shape::List(s), ARRAY, Some(Value::List(l))) => Value::list(items(path, l, *s)?),
            (Shape::Set(s), ARRAY, Some(Value::List(l))) => Value::Set(Rc::new(items(path, l, *s)?.into_iter().collect())),
            (Shape::List(_) | Shape::Set(_), ..) => return wrong(path, "a list"),
            (Shape::Map(numbers, s), OBJECT, Some(Value::Map(m))) => {
                let mut out = BTreeMap::new();
                for (k, v) in m.iter() {
                    let Value::Str(name) = k else { return Err("internal error: a name is not text".into()) };
                    let key = match name.parse::<i64>() {
                        _ if !numbers => k.clone(),
                        // `json.of` writes numbers like this; anything else could make two names one.
                        Ok(n) if n.to_string() == name.as_str() => Value::Int(n),
                        _ => return Err(format!("{}: the name \"{}\" is not a whole number", at(path), short(name))),
                    };
                    out.insert(key, step(path, &format!(".{}", short(name)), v, *s)?);
                }
                Value::Map(Rc::new(out))
            }
            (Shape::Struct(ty, fields), OBJECT, Some(Value::Map(m))) => {
                let mut out = Vec::with_capacity(fields.len());
                for (name, s) in fields {
                    out.push(match m.get(&Value::str(name.as_str())) {
                        Some(v) => step(path, &format!(".{name}"), v, *s)?,
                        None if matches!(self.shapes.get(*s as usize), Some(Shape::Option(_))) => Value::NONE,
                        None => return Err(format!("{}: `{name}` is missing", at(path))),
                    });
                }
                Value::make(*ty, 0, out)
            }
            (Shape::Map(..) | Shape::Struct(..), ..) => return wrong(path, "an object"),
            (Shape::Enum(ty, variants), tag, inside) => {
                let (name, content) = match (tag, inside) {
                    (TEXT, Some(Value::Str(name))) => (name.as_str(), None),
                    (OBJECT, Some(Value::Map(m))) if m.len() == 1 => match m.iter().next() {
                        Some((Value::Str(name), v)) => (name.as_str(), Some(v)),
                        _ => return wrong(path, "one variant"),
                    },
                    _ => return wrong(path, "the name of a variant, or an object with one name"),
                };
                let names = || variants.iter().map(|v| v.0.as_str()).take(12).collect::<Vec<_>>().join(", ");
                let Some(i) = variants.iter().position(|v| v.0 == name) else {
                    return Err(format!("{}: \"{}\" is not one of {}", at(path), short(name), names()));
                };
                let payload = &variants[i].1;
                let part = format!(".{name}");
                let fields = match (payload.as_slice(), content) {
                    ([], None) => vec![],
                    ([one], Some(v)) => vec![step(path, &part, v, *one)?],
                    ([_, _, ..], Some(Value::Obj(o))) if o.tag == ARRAY => match &o.fields[0] {
                        Value::List(l) if l.len() == payload.len() => {
                            let each = l.iter().zip(payload).enumerate();
                            each.map(|(i, (v, s))| step(path, &format!("{part}[{i}]"), v, *s)).collect::<Result<_, _>>()?
                        }
                        _ => return Err(format!("{}: \"{name}\" needs a list of {} values", at(path), payload.len())),
                    },
                    ([], Some(_)) => return Err(format!("{}: \"{name}\" has no contents, write only its name", at(path))),
                    (_, _) => return Err(format!("{}: \"{name}\" needs its contents: {{\"{name}\": ...}}", at(path))),
                };
                Value::make(*ty, i as u32, fields)
            }
        })
    }
}

/// The start of a text from outside, for a message.
fn short(s: &str) -> String {
    match s.char_indices().nth(40) {
        Some((i, _)) => format!("{}...", &s[..i]),
        None => s.into(),
    }
}
