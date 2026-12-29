//! Run-time values. Everything is a value: assigning or passing one can never let two
//! places change each other. Big values are shared until one side changes (copy-on-write),
//! and because no value can contain a reference to itself, plain reference counting frees
//! everything; there are no cycles to leak.
use crate::hir::TypeInfo;
use crate::task::Handle;
use crate::types::ids;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::mem::ManuallyDrop;
use std::rc::Rc;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub enum Value {
    Unit,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(Rc<String>),
    List(Rc<Vec<Value>>),
    Map(Rc<BTreeMap<Value, Value>>),
    Set(Rc<BTreeSet<Value>>),
    /// A struct, or an enum variant with contents.
    Obj(Rc<Obj>),
    /// An enum variant (or struct) without contents: (type, tag).
    Tag(u32, u32),
    Fn(Rc<Obj>),
    /// Everything rarer, in ONE variant: with a 13th the compiler makes much slower code for
    /// the whole machine (`nbody` lost 40%). Measure before adding another.
    Native(Arc<Native>),
}

/// Never changes in a way that a program could see by surprise, so threads can share it.
#[derive(Debug)]
pub enum Native {
    /// A channel or shared value (`std.task`).
    Handle(Handle),
    /// `std.bytes`
    Bytes(Vec<u8>),
    /// `std.http`: an answer that is still coming.
    Stream(Stream),
}

/// Copies of the value read from the same place.
pub struct Stream {
    pub head: Vec<String>,
    pub read: std::sync::Mutex<StreamState>,
}
pub struct StreamState {
    pub from: Box<dyn std::io::Read + Send>,
    /// Read already, not handed out yet.
    pub rest: Vec<u8>,
    pub ended: bool,
}
impl std::fmt::Debug for Stream {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Stream({:?})", self.head)
    }
}

impl Native {
    pub fn bytes(&self) -> Option<&Vec<u8>> {
        match self {
            Native::Bytes(b) => Some(b),
            Native::Handle(_) | Native::Stream(_) => None,
        }
    }
}

impl Native {
    fn kind(&self) -> u8 {
        match self {
            Native::Handle(_) => 0,
            Native::Bytes(_) => 1,
            Native::Stream(_) => 2,
        }
    }
}

impl PartialEq for Native {
    fn eq(&self, other: &Native) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}
impl Eq for Native {}
impl PartialOrd for Native {
    fn partial_cmp(&self, other: &Native) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Native {
    fn cmp(&self, other: &Native) -> Ordering {
        match (self, other) {
            (Native::Bytes(a), Native::Bytes(b)) => a.cmp(b),
            (Native::Handle(a), Native::Handle(b)) => a.id.cmp(&b.id),
            (Native::Stream(a), Native::Stream(b)) => std::ptr::from_ref(a).cmp(&std::ptr::from_ref(b)),
            (a, b) => a.kind().cmp(&b.kind()),
        }
    }
}

/// For functions `ty` is the function number and `fields` the captured values.
#[derive(Debug)]
pub struct Obj {
    pub ty: u32,
    pub tag: u32,
    pub fields: Vec<Value>,
}

impl Clone for Obj {
    /// Changing one field of a shared struct copies the others, so this has to be quick.
    fn clone(&self) -> Obj {
        let mut fields = Vec::with_capacity(self.fields.len());
        fields.extend(self.fields.iter().map(Value::dup));
        Obj { ty: self.ty, tag: self.tag, fields }
    }
}

/// Types nest without limit only through `Obj`, so freeing its contents with a loop
/// keeps a million-item linked list from overflowing the native stack.
impl Drop for Obj {
    fn drop(&mut self) {
        if !self.fields.iter().any(|v| v.heap() && !matches!(v, Value::Str(_))) {
            return;
        }
        let mut todo = std::mem::take(&mut self.fields);
        while let Some(v) = todo.pop() {
            match v {
                Value::Obj(o) | Value::Fn(o) => {
                    if let Ok(mut o) = Rc::try_unwrap(o) {
                        todo.append(&mut o.fields);
                    }
                }
                Value::List(l) => todo.extend(Rc::try_unwrap(l).unwrap_or_default()),
                Value::Map(m) => todo.extend(Rc::try_unwrap(m).unwrap_or_default().into_iter().flat_map(|(k, v)| [k, v])),
                Value::Set(s) => todo.extend(Rc::try_unwrap(s).unwrap_or_default()),
                _ => {}
            }
        }
    }
}

impl Value {
    /// Owns memory that must be freed.
    #[inline(always)]
    fn heap(&self) -> bool {
        !matches!(self, Value::Unit | Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::Tag(..))
    }
    /// `clone` and `drop` with the common small values handled in place: the compiler
    /// makes both a function call otherwise, which dominated the profile of the VM.
    #[inline(always)]
    pub fn dup(&self) -> Value {
        match self {
            Value::Int(n) => Value::Int(*n),
            Value::Bool(b) => Value::Bool(*b),
            Value::Float(f) => Value::Float(*f),
            v => v.clone(),
        }
    }
    #[inline(always)]
    pub fn free(self) {
        let v = ManuallyDrop::new(self);
        if v.heap() {
            drop(ManuallyDrop::into_inner(v));
        }
    }
    #[inline(always)]
    pub fn set(&mut self, v: Value) {
        std::mem::replace(self, v).free();
    }
    pub fn str(s: impl Into<String>) -> Value {
        Value::Str(Rc::new(s.into()))
    }
    pub fn bytes(v: Vec<u8>) -> Value {
        Value::Native(Arc::new(Native::Bytes(v)))
    }
    pub fn as_bytes(&self) -> Option<&Vec<u8>> {
        match self {
            Value::Native(n) => n.bytes(),
            _ => None,
        }
    }
    pub fn list(v: Vec<Value>) -> Value {
        Value::List(Rc::new(v))
    }
    pub fn make(ty: u32, tag: u32, fields: Vec<Value>) -> Value {
        if fields.is_empty() {
            Value::Tag(ty, tag)
        } else {
            Value::Obj(Rc::new(Obj { ty, tag, fields }))
        }
    }
    pub fn some(v: Value) -> Value {
        Value::make(ids::OPTION, 0, vec![v])
    }
    pub const NONE: Value = Value::Tag(ids::OPTION, 1);
    pub fn option(v: Option<Value>) -> Value {
        v.map_or(Value::NONE, Value::some)
    }
    pub fn ok(v: Value) -> Value {
        Value::make(ids::RESULT, 0, vec![v])
    }
    pub fn fail(msg: impl Into<String>) -> Value {
        Value::make(ids::RESULT, 1, vec![Value::make(ids::ERROR, 0, vec![Value::str(msg)])])
    }
    /// The type behind a value, where the value knows it.
    pub fn type_number(&self) -> Option<u32> {
        Some(match self {
            Value::Int(_) => ids::INT,
            Value::Float(_) => ids::FLOAT,
            Value::Bool(_) => ids::BOOL,
            Value::Str(_) => ids::STR,
            Value::List(_) => ids::LIST,
            Value::Map(_) => ids::MAP,
            Value::Set(_) => ids::SET,
            Value::Obj(o) => o.ty,
            Value::Tag(t, _) => *t,
            _ => return None,
        })
    }
    pub fn native_name(&self) -> &'static str {
        match self {
            Value::Native(n) => match &**n {
                Native::Bytes(_) => "Bytes",
                Native::Stream(_) => "Stream",
                Native::Handle(h) => h.name(),
            },
            _ => "",
        }
    }
    pub fn tag(&self) -> u32 {
        match self {
            Value::Obj(o) => o.tag,
            Value::Tag(_, t) => *t,
            _ => 0,
        }
    }

    /// `==` in the language. Floats follow IEEE 754: NaN is not equal to itself.
    pub fn equals(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::Str(a), Value::Str(b)) => return a == b,
            (Value::Tag(_, a), Value::Tag(_, b)) => return a == b,
            _ => {}
        }
        let mut todo = vec![(self, other)];
        while let Some((a, b)) = todo.pop() {
            let same = match (a, b) {
                (Value::Unit, Value::Unit) => true,
                (Value::Bool(a), Value::Bool(b)) => a == b,
                (Value::Int(a), Value::Int(b)) => a == b,
                (Value::Float(a), Value::Float(b)) => a == b,
                (Value::Str(a), Value::Str(b)) => a == b,
                (Value::Native(a), Value::Native(b)) => a == b,
                (Value::Tag(_, a), Value::Tag(_, b)) => a == b,
                (Value::List(a), Value::List(b)) => {
                    todo.extend(a.iter().zip(b.iter()));
                    a.len() == b.len()
                }
                (Value::Map(a), Value::Map(b)) => {
                    todo.extend(a.iter().zip(b.iter()).flat_map(|((k, v), (l, w))| [(k, l), (v, w)]));
                    a.len() == b.len()
                }
                (Value::Set(a), Value::Set(b)) => {
                    todo.extend(a.iter().zip(b.iter()));
                    a.len() == b.len()
                }
                (Value::Obj(a), Value::Obj(b)) => {
                    todo.extend(a.fields.iter().zip(&b.fields));
                    a.tag == b.tag
                }
                _ => false,
            };
            if !same {
                return false;
            }
        }
        true
    }

    /// Text form. `quoted` is false only for a string printed on its own.
    pub fn show(&self, types: &[TypeInfo]) -> String {
        if let Value::Str(s) = self {
            return s.to_string();
        }
        enum Part<'a> {
            V(&'a Value),
            S(&'a str),
            Own(String),
        }
        fn seq<'a>(todo: &mut Vec<Part<'a>>, open: &'a str, items: impl DoubleEndedIterator<Item = Vec<Part<'a>>>, close: &'a str) {
            todo.push(Part::S(close));
            let mut later = vec![];
            for (i, it) in items.enumerate() {
                if i > 0 {
                    later.push(Part::S(", "));
                }
                later.extend(it);
            }
            todo.extend(later.into_iter().rev());
            todo.push(Part::S(open));
        }
        let mut out = String::new();
        let mut todo = vec![Part::V(self)];
        while let Some(p) = todo.pop() {
            // The machine refuses what is unfinished.
            if out.len() > crate::natives::MAX_LEN || crate::memory::full() {
                break;
            }
            let v = match p {
                Part::S(s) => {
                    out += s;
                    continue;
                }
                Part::Own(s) => {
                    out += &s;
                    continue;
                }
                Part::V(v) => v,
            };
            match v {
                Value::Unit => out += "()",
                Value::Bool(b) => out += if *b { "true" } else { "false" },
                Value::Int(n) => out += &n.to_string(),
                Value::Float(f) => out += &format!("{f:?}"),
                Value::Str(s) => {
                    out.push('"');
                    for c in s.chars() {
                        match c {
                            '"' | '\\' | '{' | '}' => out.extend(['\\', c]),
                            '\n' => out += "\\n",
                            '\r' => out += "\\r",
                            '\t' => out += "\\t",
                            c if c.is_control() => out += &format!("\\u{{{:x}}}", c as u32),
                            c => out.push(c),
                        }
                    }
                    out.push('"');
                }
                Value::List(l) => seq(&mut todo, "[", l.iter().map(|v| vec![Part::V(v)]), "]"),
                Value::Set(s) => seq(&mut todo, "Set[", s.iter().map(|v| vec![Part::V(v)]), "]"),
                Value::Map(m) if m.is_empty() => out += "[:]",
                Value::Map(m) => seq(&mut todo, "[", m.iter().map(|(k, v)| vec![Part::V(k), Part::S(": "), Part::V(v)]), "]"),
                Value::Fn(_) => out += "fn(...)",
                Value::Native(n) => match n.bytes() {
                    Some(b) => out += &format!("Bytes({})", b.len()),
                    None if v.native_name() == "Stream" => out += "Stream(...)",
                    None => out += "(shared between tasks)",
                },
                Value::Tag(ty, tag) => out += &variant_name(types, *ty, *tag),
                Value::Obj(o) => {
                    let t = types.get(o.ty as usize);
                    if t.is_some_and(|t| !t.is_enum) {
                        let names = t.into_iter().flat_map(|t| &t.fields).collect::<Vec<_>>();
                        let items = o
                            .fields
                            .iter()
                            .enumerate()
                            .map(|(i, v)| vec![Part::Own(format!("{}: ", names.get(i).map_or("_", |s| s.as_str()))), Part::V(v)]);
                        seq(&mut todo, " { ", items, " }");
                        out += t.map_or("", |t| &t.name);
                    } else {
                        seq(&mut todo, "(", o.fields.iter().map(|v| vec![Part::V(v)]), ")");
                        out += &variant_name(types, o.ty, o.tag);
                    }
                }
            }
        }
        out
    }
}

fn variant_name(types: &[TypeInfo], ty: u32, tag: u32) -> String {
    let Some(t) = types.get(ty as usize) else { return String::new() };
    if !t.is_enum {
        return format!("{} {{}}", t.name);
    }
    let v = &t.variants[tag as usize];
    match ty {
        ids::OPTION | ids::RESULT => v.to_lowercase(),
        _ => format!("{}.{v}", t.name),
    }
}

/// The total order behind Map, Set and sorting. Never recurses, so depth is not a risk.
impl Ord for Value {
    fn cmp(&self, other: &Self) -> Ordering {
        // The usual keys, without the work list below.
        match (self, other) {
            (Value::Str(a), Value::Str(b)) => return a.cmp(b),
            (Value::Int(a), Value::Int(b)) => return a.cmp(b),
            _ => {}
        }
        let mut todo = vec![(self, other)];
        while let Some((a, b)) = todo.pop() {
            // Items are pushed in reverse so that the first pair is compared first.
            fn push<'a>(t: &mut Vec<(&'a Value, &'a Value)>, i: impl Iterator<Item = (&'a Value, &'a Value)>) {
                let at = t.len();
                t.extend(i);
                t[at..].reverse();
            }
            let o = match (a, b) {
                (Value::Int(a), Value::Int(b)) => a.cmp(b),
                (Value::Str(a), Value::Str(b)) => a.cmp(b),
                // NaN goes last whatever its sign bit is; that bit differs between processors.
                (Value::Float(a), Value::Float(b)) => a.partial_cmp(b).unwrap_or_else(|| a.is_nan().cmp(&b.is_nan())),
                (Value::Bool(a), Value::Bool(b)) => a.cmp(b),
                (Value::Native(a), Value::Native(b)) => a.cmp(b),
                (Value::List(a), Value::List(b)) => {
                    push(&mut todo, a.iter().zip(b.iter()));
                    a.len().cmp(&b.len())
                }
                (Value::Set(a), Value::Set(b)) => {
                    push(&mut todo, a.iter().zip(b.iter()));
                    a.len().cmp(&b.len())
                }
                (Value::Map(a), Value::Map(b)) => {
                    push(&mut todo, a.iter().zip(b.iter()).flat_map(|((k, v), (l, w))| [(k, l), (v, w)]));
                    a.len().cmp(&b.len())
                }
                (Value::Obj(a), Value::Obj(b)) => {
                    push(&mut todo, a.fields.iter().zip(&b.fields));
                    a.tag.cmp(&b.tag)
                }
                (a, b) => a.tag().cmp(&b.tag()),
            };
            if o != Ordering::Equal {
                return o;
            }
        }
        Ordering::Equal
    }
}
impl PartialOrd for Value {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}
impl Eq for Value {}
