//! Functions the library declares as `native fn`. Types are already checked, so a wrong
//! argument type here is a bug in the language and reported as such.
use crate::codegen::Code;
use crate::debug::Debugger;
use crate::diag::{Sources, Span};
use crate::hir::TypeInfo;
use crate::memory::{full, refuse, room};
use crate::task::{self, Cancel, Until};
use crate::value::Value;
use crate::vm::Stop;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

/// What a running program may touch. Nothing by default.
#[derive(Clone, Debug, Default)]
pub struct Perms {
    pub read: Access,
    pub write: Access,
    pub env: bool,
    /// Listening for connections
    pub serve: bool,
    /// Hosts to connect to
    pub net: Names,
    /// Programs to start
    pub run: Names,
}

#[derive(Clone, Debug, Default)]
pub enum Names {
    #[default]
    None,
    Only(Vec<String>),
    All,
}

impl Names {
    pub fn has(&self, any: &[&str]) -> bool {
        match self {
            Names::None => false,
            Names::Only(v) => v.iter().any(|x| any.contains(&x.as_str())),
            Names::All => true,
        }
    }
    pub fn add(&mut self, name: Option<&str>) {
        match (name, &mut *self) {
            (None, _) => *self = Names::All,
            (Some(_), Names::All) => {}
            (Some(n), Names::Only(v)) => v.push(n.into()),
            (Some(n), Names::None) => *self = Names::Only(vec![n.into()]),
        }
    }
}

/// A compiled program with its texts, shared by all threads.
pub struct Program {
    pub src: Sources,
    pub code: Code,
}

impl Program {
    pub fn new(src: Sources, code: Code) -> Arc<Program> {
        Arc::new(Program { src, code })
    }

    /// Lines of a source file where a program made for the debugger can stop.
    pub fn lines(&self, file: usize) -> BTreeSet<usize> {
        let mut out = BTreeSet::new();
        for f in &self.code.funcs {
            for (op, span) in f.code.iter().zip(&f.spans) {
                if *op == crate::codegen::Op::Pause && span.file as usize == file {
                    out.insert(self.src.line_col(*span).0);
                }
            }
        }
        out
    }
}

/// The part of a host that another thread may start from.
#[derive(Clone)]
pub struct Settings {
    perms: Perms,
    args: Vec<String>,
    sink: bool,
    start: Option<std::time::Instant>,
    fuel: u64,
    program: Option<Arc<Program>>,
    pub nesting: usize,
    cancel: Arc<Cancel>,
    debugger: Option<Debugger>,
    purse: Option<Arc<crate::memory::Purse>>,
    db_time: Option<std::time::Duration>,
}

#[derive(Clone, Debug, Default)]
pub enum Access {
    #[default]
    None,
    /// Only below these folders (already resolved).
    Under(Vec<PathBuf>),
    All,
}

pub struct Host {
    pub perms: Perms,
    pub args: Vec<String>,
    /// Waiting output. `None` for the sink means: keep it (tests).
    pub out: Vec<u8>,
    pub sink: bool,
    pub line_mode: bool,
    /// `None` in a browser, where Rust has no clock; the page then sets `clock_ms`.
    pub start: Option<std::time::Instant>,
    /// Milliseconds since 1970 when the running call began (browser only).
    pub clock_ms: f64,
    pub begin_ms: f64,
    /// Lines for `input()` when there is no terminal.
    pub lines: Option<VecDeque<String>>,
    /// Set by the page: `web.run` and `web.launch` are allowed.
    pub browser: bool,
    /// What `web.launch` was given: first step, view, update, what to do with a new address.
    pub app: Option<[Value; 4]>,
    pub storage: BTreeMap<String, String>,
    /// Keys changed since the page last looked.
    pub saved: BTreeSet<String>,
    /// Jumps and calls left before the program is stopped; practically endless by default.
    pub fuel: u64,
    /// Lets tasks and the server run functions on other threads.
    pub program: Option<Arc<Program>>,
    /// How many tasks this one is inside of.
    pub nesting: usize,
    /// Set for tasks: somebody may want them to stop.
    pub cancel: Option<Arc<Cancel>>,
    /// The calls inside a task that panicked, innermost first.
    pub deeper: Vec<(String, Span)>,
    pub debugger: Option<Debugger>,
    /// State of the random numbers; 0 means: not started.
    pub random: u64,
    pub shapes: Arc<Vec<crate::hir::Shape>>,
    /// Patterns that were read already.
    patterns: BTreeMap<String, regex_lite::Regex>,
    /// The part of a request's memory that this thread holds. `mark`: when it must be looked at.
    pub share: Option<crate::memory::Share>,
    pub mark: isize,
    /// Set when a request was stopped by one of its limits, not by a mistake.
    pub limited: bool,
    /// How long databases may still work for this request.
    pub db_time: Option<std::time::Duration>,
    #[cfg(feature = "native")]
    pub dbs: Vec<(String, crate::system::Db)>,
    /// Databases in memory so far: each gets a name of its own.
    pub db_count: u64,
    /// Functions that write answers bit by bit (`server.stream`).
    #[cfg(feature = "native")]
    pub writers: Vec<Value>,
    #[cfg(feature = "native")]
    pub writing: crate::server::Writing,
}

impl Host {
    pub fn child(&self, cancel: Arc<Cancel>) -> Settings {
        Settings {
            perms: self.perms.clone(),
            args: self.args.clone(),
            sink: self.sink,
            start: self.start,
            fuel: self.fuel,
            program: self.program.clone(),
            nesting: self.nesting + 1,
            cancel,
            debugger: self.debugger.as_ref().and_then(Debugger::child),
            purse: self.share.as_ref().map(crate::memory::Share::purse),
            db_time: self.db_time,
        }
    }
    pub fn from_settings(s: Settings) -> Host {
        let mut h = Host::new(s.perms, s.args, s.sink);
        (h.start, h.fuel, h.program) = (s.start, s.fuel, s.program);
        (h.nesting, h.cancel) = (s.nesting, Some(s.cancel));
        h.lines = Some(VecDeque::new());
        h.debugger = s.debugger;
        h.db_time = s.db_time;
        if let Some(p) = s.purse {
            h.count_memory(p, 0);
        }
        h
    }
    /// From now on this thread may only use what `purse` allows.
    pub fn count_memory(&mut self, purse: Arc<crate::memory::Purse>, already: usize) {
        // The old share must be gone before the new one starts at zero.
        self.share = None;
        self.share = Some(crate::memory::Share::new(purse, already));
        self.mark = 0;
        self.limited = false;
    }
    /// Is there still memory for this request?
    #[cold]
    pub fn measure(&mut self) -> Result<(), Stop> {
        if let Some(s) = &mut self.share {
            match s.check() {
                Ok(mark) => self.mark = mark,
                Err(why) => {
                    self.limited = true;
                    return Err(why.into());
                }
            }
        }
        Ok(())
    }
    pub fn new(perms: Perms, args: Vec<String>, sink: bool) -> Host {
        use std::io::IsTerminal;
        let line_mode = sink && std::io::stdout().is_terminal();
        Host {
            perms,
            args,
            out: vec![],
            sink,
            line_mode,
            start: (!cfg!(target_family = "wasm")).then(std::time::Instant::now),
            clock_ms: 0.0,
            begin_ms: 0.0,
            lines: None,
            browser: false,
            app: None,
            storage: BTreeMap::new(),
            saved: BTreeSet::new(),
            fuel: u64::MAX,
            program: None,
            nesting: 0,
            cancel: None,
            deeper: vec![],
            debugger: None,
            random: 0,
            shapes: Arc::default(),
            patterns: BTreeMap::new(),
            share: None,
            mark: isize::MAX,
            limited: false,
            db_time: None,
            #[cfg(feature = "native")]
            dbs: vec![],
            db_count: 0,
            #[cfg(feature = "native")]
            writers: vec![],
            #[cfg(feature = "native")]
            writing: Default::default(),
        }
    }
    pub fn flush(&mut self) -> std::io::Result<()> {
        if !self.sink {
            return Ok(());
        }
        let mut o = std::io::stdout().lock();
        o.write_all(&self.out)?;
        self.out.clear();
        o.flush()
    }
    fn write_line(&mut self, s: &str) -> Result<(), Stop> {
        self.out.extend_from_slice(s.as_bytes());
        self.out.push(b'\n');
        if self.sink && (self.line_mode || self.out.len() > 1 << 13) {
            // The reader went away (`reed run x | head`): stop quietly.
            self.flush().map_err(|_| Stop::Exit(1))?;
        }
        Ok(())
    }

    /// Resolves `..` and links before comparing, so a path cannot step outside.
    fn allow(&self, access: &Access, flag: &str, path: &str) -> Result<PathBuf, Stop> {
        if self.browser {
            return Err("there are no files in a browser app; keep data with `web.save` and `web.load`".into());
        }
        let denied = || {
            Stop::Panic(format!(
                "this program is not allowed to {} \"{path}\"\n  to allow it, run with --allow-{flag} or --allow-{flag}=FOLDER",
                if flag == "read" { "read" } else { "write" }
            ))
        };
        let p = Path::new(path);
        match access {
            Access::None => Err(denied()),
            Access::All => Ok(p.to_path_buf()),
            Access::Under(roots) => {
                if cfg!(windows) && special_on_windows(path) {
                    return Err(denied());
                }
                let full = resolve(p).ok_or_else(denied)?;
                if roots.iter().any(|r| full.starts_with(r)) {
                    Ok(full)
                } else {
                    Err(denied())
                }
            }
        }
    }
    fn regex(&mut self, pattern: &str) -> Result<&regex_lite::Regex, String> {
        if !self.patterns.contains_key(pattern) {
            if self.patterns.len() >= 100 {
                self.patterns.clear();
            }
            let re = regex_lite::Regex::new(pattern).map_err(|e| format!("this pattern is not understood: {e}"))?;
            self.patterns.insert(pattern.into(), re);
        }
        self.patterns.get(pattern).ok_or_else(|| "internal error: a pattern is missing".into())
    }
    pub fn read_path(&self, p: &str) -> Result<PathBuf, Stop> {
        self.allow(&self.perms.read, "read", p)
    }
    pub fn write_path(&self, p: &str) -> Result<PathBuf, Stop> {
        self.allow(&self.perms.write, "write", p)
    }
}

/// Names that Windows does not treat as a file in that folder: devices like `CON`, also with an
/// ending, and hidden streams like `notes.txt:secret`. A limit to a folder must not let them through.
pub fn special_on_windows(path: &str) -> bool {
    let path = path.strip_prefix(r"\\?\").unwrap_or(path);
    let bytes = path.as_bytes();
    let drive = bytes.len() > 1 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
    path[if drive { 2 } else { 0 }..].split(['/', '\\']).any(|part| {
        let name = part.split(['.', ':']).next().unwrap_or("").trim_end().to_lowercase();
        let port = name.strip_prefix("com").or(name.strip_prefix("lpt")).is_some_and(|n| {
            let mut n = n.chars();
            n.next().is_some_and(|c| c.is_ascii_digit() || "¹²³".contains(c)) && n.next().is_none()
        });
        part.contains(':') || port || ["con", "prn", "aux", "nul", "conin$", "conout$"].contains(&name.as_str())
    })
}

/// The real path; for something that does not exist yet, that of its nearest existing parent.
pub fn resolve(p: &Path) -> Option<PathBuf> {
    if let Ok(full) = p.canonicalize() {
        return Some(full);
    }
    // A dangling link could be created into a forbidden place: refuse.
    if p.symlink_metadata().is_ok() {
        return None;
    }
    let name = p.file_name()?; // `None` for paths ending in `..`
    let parent = match p.parent() {
        Some(q) if !q.as_os_str().is_empty() => q,
        _ => Path::new("."),
    };
    Some(resolve(parent)?.join(name))
}

pub type R = Result<Value, Stop>;
pub type NativeFn = fn(&mut Host, &[TypeInfo], &mut [Value]) -> R;

pub fn wrong() -> Stop {
    "internal error: wrong argument type (please report this as a bug in the language)".into()
}

#[macro_export]
macro_rules! get {
    ($a:expr, $i:expr, $k:ident) => {
        match &$a[$i] {
            $crate::value::Value::$k(v) => v,
            _ => return Err($crate::natives::wrong()),
        }
    };
}
/// The first argument, ready to change in place.
macro_rules! edit {
    ($a:expr, $k:ident) => {
        match &mut $a[0] {
            Value::$k(v) => Rc::make_mut(v),
            _ => return Err(wrong()),
        }
    };
}
fn int(n: usize) -> Value {
    Value::Int(n as i64)
}
fn take(v: &mut Value) -> Value {
    std::mem::replace(v, Value::Unit)
}
fn f1(a: &[Value], f: fn(f64) -> f64) -> R {
    Ok(Value::Float(f(*get!(a, 0, Float))))
}
fn i2(a: &[Value], f: fn(i64, i64) -> i64) -> R {
    Ok(Value::Int(f(*get!(a, 0, Int), *get!(a, 1, Int))))
}
fn strs<'s>(i: impl Iterator<Item = &'s str>) -> Value {
    Value::list(i.take_while(|_| !full()).map(Value::str).collect())
}
/// Never seen: the machine asks the share of the request, which knows more.
const FULL: &str = "no memory left";
/// Refuses a list of `count()` small new values before it is made, if there is a limit.
pub fn fits(count: impl FnOnce() -> usize) -> Result<(), Stop> {
    let room = room();
    if room == usize::MAX || count().saturating_mul(80) <= room {
        return Ok(());
    }
    refuse();
    Err(FULL.into())
}

/// Of one text, list or `Bytes` that a single step makes.
pub const MAX_LEN: usize = 1 << 30;
fn sized(count: i64, each: usize) -> Result<usize, Stop> {
    match usize::try_from(count) {
        Ok(n) if n.saturating_mul(each) <= MAX_LEN.min(room()) => Ok(n),
        Ok(n) if n.saturating_mul(each) <= MAX_LEN => {
            refuse();
            Err(FULL.into())
        }
        Ok(_) => Err(format!("{count} is too many: the result would be larger than 1 GB").into()),
        Err(_) => Err(format!("the count must not be negative, found {count}").into()),
    }
}

fn io(r: std::io::Result<Value>, doing: &str, path: &str) -> R {
    Ok(match r {
        Ok(v) => Value::ok(v),
        Err(e) => {
            let why = match e.kind() {
                std::io::ErrorKind::NotFound => "it does not exist".into(),
                std::io::ErrorKind::PermissionDenied => "the system denied access".into(),
                std::io::ErrorKind::AlreadyExists => "it already exists".into(),
                std::io::ErrorKind::InvalidData => "it is not valid UTF-8 text".into(),
                _ => e.to_string(),
            };
            Value::fail(format!("cannot {doing} \"{path}\": {why}"))
        }
    })
}

fn slice_bounds(from: i64, to: i64, len: usize) -> Result<(usize, usize), Stop> {
    match (usize::try_from(from), usize::try_from(to)) {
        (Ok(f), Ok(t)) if f <= t && t <= len => Ok((f, t)),
        _ => Err(format!("slice {from}..{to} is out of range for length {len}").into()),
    }
}

fn bytes(v: Vec<u8>) -> Value {
    Value::bytes(v)
}
pub fn get_bytes(v: &Value) -> Result<&Vec<u8>, Stop> {
    v.as_bytes().ok_or_else(wrong)
}

/// Looks for the first byte with the fast search of the library, then compares.
fn find_bytes(all: &[u8], part: &[u8]) -> Option<usize> {
    let Some(first) = part.first() else { return Some(0) };
    let mut at = 0;
    while let Some(i) = all.get(at..)?.iter().position(|b| b == first) {
        if all[at + i..].starts_with(part) {
            return Some(at + i);
        }
        at += i + 1;
    }
    None
}

fn to_base64(b: &[u8], url: bool) -> String {
    let digits = if url {
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_"
    } else {
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"
    };
    let mut out = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = u32::from(c[0]) << 16 | u32::from(*c.get(1).unwrap_or(&0)) << 8 | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..4 {
            if i <= c.len() {
                out.push(digits[(n >> (18 - 6 * i)) as usize & 63] as char);
            } else if !url {
                out.push('=');
            }
        }
    }
    out
}

fn from_base64(s: &str) -> Option<Vec<u8>> {
    let body = s.trim_end_matches('=');
    let pad = s.len() - body.len();
    // `=` may be missing, but not wrong.
    if body.len() % 4 == 1 || pad > 0 && (pad > 2 || !s.len().is_multiple_of(4)) {
        return None;
    }
    let mut out = Vec::with_capacity(body.len() / 4 * 3 + 3);
    let (mut n, mut bits) = (0u32, 0);
    for b in body.bytes() {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        };
        n = n << 6 | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((n >> bits) as u8);
            n &= (1 << bits) - 1;
        }
    }
    // Left-over bits must be zero, or two texts would mean the same bytes.
    (n == 0).then_some(out)
}

/// (name, function, number of parameters)
pub type Native = (&'static str, NativeFn, u8);
pub static TABLE: &[Native] = &[
    ("print", |h, t, a| h.write_line(&a[0].show(t)).map(|()| Value::Unit), 1),
    (
        "eprint",
        |h, t, a| {
            h.flush().ok();
            let _ = writeln!(std::io::stderr(), "{}", a[0].show(t));
            Ok(Value::Unit)
        },
        1,
    ),
    (
        "input",
        |h, _, a| {
            h.out.extend_from_slice(get!(a, 0, Str).as_bytes());
            if let Some(lines) = &mut h.lines {
                let line = lines.pop_front();
                h.out.push(b'\n');
                return Ok(Value::option(line.map(Value::str)));
            }
            h.flush().map_err(|_| Stop::Exit(1))?;
            let mut s = String::new();
            match std::io::stdin().lock().read_line(&mut s) {
                Ok(0) => Ok(Value::NONE),
                Ok(_) => Ok(Value::some(Value::str(s.trim_end_matches(['\n', '\r'])))),
                Err(e) => Err(format!("cannot read input: {e}").into()),
            }
        },
        1,
    ),
    (
        "repl_show",
        |h, t, a| match &a[0] {
            Value::Unit => Ok(Value::Unit),
            // As an item of a list, text keeps its quotes.
            v => {
                let s = Value::list(vec![v.clone()]).show(t);
                h.write_line(&s[1..s.len() - 1]).map(|()| Value::Unit)
            }
        },
        1,
    ),
    ("panic", |_, _, a| Err(Stop::Panic(get!(a, 0, Str).to_string())), 1),
    // ---- Int ----
    ("Int.to_float", |_, _, a| Ok(Value::Float(*get!(a, 0, Int) as f64)), 1),
    ("Int.min", |_, _, a| i2(a, |x, y| x.min(y)), 2),
    ("Int.max", |_, _, a| i2(a, |x, y| x.max(y)), 2),
    (
        "Int.pow",
        |_, _, a| {
            let (b, e) = (*get!(a, 0, Int), *get!(a, 1, Int));
            if e < 0 {
                return Err("the power of an Int must not be negative; use Float for that".into());
            }
            // Beyond 63 only -1, 0 and 1 stay in range, and for those only odd/even matters.
            let e = if e > 64 { 64 + (e % 2) as u32 } else { e as u32 };
            b.checked_pow(e).map(Value::Int).ok_or_else(|| "the result does not fit in an Int (64-bit)".into())
        },
        2,
    ),
    ("Int.wrapping_add", |_, _, a| i2(a, i64::wrapping_add), 2),
    ("Int.wrapping_sub", |_, _, a| i2(a, i64::wrapping_sub), 2),
    ("Int.wrapping_mul", |_, _, a| i2(a, i64::wrapping_mul), 2),
    ("Int.bit_and", |_, _, a| i2(a, |x, y| x & y), 2),
    ("Int.bit_or", |_, _, a| i2(a, |x, y| x | y), 2),
    ("Int.bit_xor", |_, _, a| i2(a, |x, y| x ^ y), 2),
    ("Int.shift_left", |_, _, a| i2(a, |x, y| if (0..64).contains(&y) { x << y } else { 0 }), 2),
    ("Int.shift_right", |_, _, a| i2(a, |x, y| x >> y.clamp(0, 63)), 2),
    // ---- Float ----
    ("Float.abs", |_, _, a| f1(a, f64::abs), 1),
    ("Float.floor", |_, _, a| f1(a, f64::floor), 1),
    ("Float.ceil", |_, _, a| f1(a, f64::ceil), 1),
    ("Float.round", |_, _, a| f1(a, f64::round), 1),
    ("Float.sqrt", |_, _, a| f1(a, f64::sqrt), 1),
    ("Float.sin", |_, _, a| f1(a, f64::sin), 1),
    ("Float.cos", |_, _, a| f1(a, f64::cos), 1),
    ("Float.tan", |_, _, a| f1(a, f64::tan), 1),
    ("Float.exp", |_, _, a| f1(a, f64::exp), 1),
    ("Float.ln", |_, _, a| f1(a, f64::ln), 1),
    ("Float.log10", |_, _, a| f1(a, f64::log10), 1),
    ("Float.pow", |_, _, a| Ok(Value::Float(get!(a, 0, Float).powf(*get!(a, 1, Float)))), 2),
    ("Float.atan2", |_, _, a| Ok(Value::Float(get!(a, 0, Float).atan2(*get!(a, 1, Float)))), 2),
    (
        "Float.to_int",
        |_, _, a| {
            let f = get!(a, 0, Float).trunc();
            // -2^63 is exact as a Float; 2^63 is the first value too large.
            Ok(if (-9223372036854775808.0..9223372036854775808.0).contains(&f) { Value::some(Value::Int(f as i64)) } else { Value::NONE })
        },
        1,
    ),
    (
        "Float.fixed",
        |_, _, a| {
            let n = *get!(a, 1, Int);
            if !(0..=100).contains(&n) {
                return Err(format!("the number of decimals must be 0 to 100, found {n}").into());
            }
            Ok(Value::str(format!("{:.*}", n as usize, get!(a, 0, Float))))
        },
        2,
    ),
    // ---- Str ----
    ("Str.len", |_, _, a| Ok(int(get!(a, 0, Str).chars().count())), 1),
    ("Str.byte_len", |_, _, a| Ok(int(get!(a, 0, Str).len())), 1),
    ("Str.upper", |_, _, a| Ok(Value::str(get!(a, 0, Str).to_uppercase())), 1),
    ("Str.lower", |_, _, a| Ok(Value::str(get!(a, 0, Str).to_lowercase())), 1),
    ("Str.trim", |_, _, a| Ok(Value::str(get!(a, 0, Str).trim())), 1),
    (
        "Str.chars",
        |_, _, a| {
            let s = get!(a, 0, Str);
            fits(|| s.chars().count())?;
            Ok(Value::list(s.chars().map(Value::str).collect()))
        },
        1,
    ),
    ("Str.lines", |_, _, a| Ok(strs(get!(a, 0, Str).lines())), 1),
    ("Str.words", |_, _, a| Ok(strs(get!(a, 0, Str).split_whitespace())), 1),
    (
        "Str.split",
        |_, _, a| {
            let sep = get!(a, 1, Str);
            if sep.is_empty() {
                return Err("cannot split on empty text; use `.chars()`".into());
            }
            Ok(strs(get!(a, 0, Str).split(sep.as_str())))
        },
        2,
    ),
    (
        "Str.join",
        |_, _, a| {
            let mut out = String::new();
            for (i, s) in get!(a, 1, List).iter().enumerate() {
                let Value::Str(s) = s else { return Err(wrong()) };
                sized((out.len() + s.len()) as i64, 1)?;
                if i > 0 {
                    out += get!(a, 0, Str);
                }
                out += s;
            }
            Ok(Value::str(out))
        },
        2,
    ),
    ("Str.contains", |_, _, a| Ok(Value::Bool(get!(a, 0, Str).contains(get!(a, 1, Str).as_str()))), 2),
    ("Str.starts_with", |_, _, a| Ok(Value::Bool(get!(a, 0, Str).starts_with(get!(a, 1, Str).as_str()))), 2),
    ("Str.ends_with", |_, _, a| Ok(Value::Bool(get!(a, 0, Str).ends_with(get!(a, 1, Str).as_str()))), 2),
    (
        "Str.find",
        |_, _, a| {
            let s = get!(a, 0, Str);
            Ok(Value::option(s.find(get!(a, 1, Str).as_str()).map(|i| int(s[..i].chars().count()))))
        },
        2,
    ),
    (
        "Str.replace",
        |_, _, a| {
            let (s, from, to) = (get!(a, 0, Str), get!(a, 1, Str), get!(a, 2, Str));
            if from.is_empty() {
                return Err("cannot replace empty text".into());
            }
            let n = s.matches(from.as_str()).count();
            sized((s.len() - n * from.len()).saturating_add(n.saturating_mul(to.len())).min(i64::MAX as usize) as i64, 1)?;
            Ok(Value::str(s.replace(from.as_str(), to)))
        },
        3,
    ),
    (
        "Str.slice",
        |_, _, a| {
            let s = get!(a, 0, Str);
            let (f, t) = slice_bounds(*get!(a, 1, Int), *get!(a, 2, Int), s.chars().count())?;
            Ok(Value::str(s.chars().skip(f).take(t - f).collect::<String>()))
        },
        3,
    ),
    (
        "Str.repeat",
        |_, _, a| {
            let s = get!(a, 0, Str);
            Ok(Value::str(s.repeat(sized(*get!(a, 1, Int), s.len())?)))
        },
        2,
    ),
    ("Str.to_int", |_, _, a| Ok(Value::option(get!(a, 0, Str).parse::<i64>().ok().map(Value::Int))), 1),
    ("Str.to_float", |_, _, a| Ok(Value::option(get!(a, 0, Str).parse::<f64>().ok().map(Value::Float))), 1),
    ("Str.code", |_, _, a| Ok(Value::option(get!(a, 0, Str).chars().next().map(|c| Value::Int(c as i64)))), 1),
    ("Str.from_code", |_, _, a| Ok(Value::option(u32::try_from(*get!(a, 0, Int)).ok().and_then(char::from_u32).map(Value::str))), 1),
    // ---- List ----
    ("List.len", |_, _, a| Ok(int(get!(a, 0, List).len())), 1),
    (
        "List.get",
        |_, _, a| {
            let l = get!(a, 0, List);
            Ok(Value::option(usize::try_from(*get!(a, 1, Int)).ok().and_then(|i| l.get(i)).cloned()))
        },
        2,
    ),
    (
        "List.push",
        |_, _, a| {
            let v = take(&mut a[1]);
            edit!(a, List).push(v);
            Ok(Value::Unit)
        },
        2,
    ),
    ("List.pop", |_, _, a| Ok(Value::option(edit!(a, List).pop())), 1),
    (
        "List.insert",
        |_, _, a| {
            let (i, v) = (*get!(a, 1, Int), take(&mut a[2]));
            let l = edit!(a, List);
            match usize::try_from(i) {
                Ok(n) if n <= l.len() => l.insert(n, v),
                _ => return Err(format!("cannot insert at {i} in a list of {} item(s)", l.len()).into()),
            }
            Ok(Value::Unit)
        },
        3,
    ),
    (
        "List.remove",
        |_, _, a| {
            let i = *get!(a, 1, Int);
            let l = edit!(a, List);
            match usize::try_from(i) {
                Ok(n) if n < l.len() => Ok(l.remove(n)),
                _ => Err(format!("cannot remove item {i} from a list of {} item(s)", l.len()).into()),
            }
        },
        2,
    ),
    (
        "List.clear",
        |_, _, a| {
            a[0] = Value::list(vec![]);
            Ok(Value::Unit)
        },
        1,
    ),
    (
        "List.slice",
        |_, _, a| {
            let l = get!(a, 0, List);
            let (f, t) = slice_bounds(*get!(a, 1, Int), *get!(a, 2, Int), l.len())?;
            Ok(Value::list(l[f..t].to_vec()))
        },
        3,
    ),
    (
        "List.concat",
        |_, _, a| {
            let b = take(&mut a[1]);
            let mut first = take(&mut a[0]);
            let (Value::List(x), Value::List(y)) = (&mut first, b) else { return Err(wrong()) };
            Rc::make_mut(x).extend(y.iter().cloned());
            Ok(first)
        },
        2,
    ),
    ("List.reversed", |_, _, a| Ok(Value::list(get!(a, 0, List).iter().rev().cloned().collect())), 1),
    ("List.contains", |_, _, a| Ok(Value::Bool(get!(a, 0, List).iter().any(|x| x.equals(&a[1])))), 2),
    ("List.index_of", |_, _, a| Ok(Value::option(get!(a, 0, List).iter().position(|x| x.equals(&a[1])).map(int))), 2),
    (
        "List.sort",
        |_, _, a| {
            edit!(a, List).sort();
            Ok(Value::Unit)
        },
        1,
    ),
    ("List.filled", |_, _, a| Ok(Value::list(vec![a[1].clone(); sized(*get!(a, 0, Int), std::mem::size_of::<Value>())?])), 2),
    // ---- Map ----
    ("Map.len", |_, _, a| Ok(int(get!(a, 0, Map).len())), 1),
    ("Map.has", |_, _, a| Ok(Value::Bool(get!(a, 0, Map).contains_key(&a[1]))), 2),
    ("Map.get", |_, _, a| Ok(Value::option(get!(a, 0, Map).get(&a[1]).cloned())), 2),
    (
        "Map.remove",
        |_, _, a| {
            let k = take(&mut a[1]);
            Ok(Value::option(edit!(a, Map).remove(&k)))
        },
        2,
    ),
    ("Map.keys", |_, _, a| Ok(Value::list(get!(a, 0, Map).keys().cloned().collect())), 1),
    ("Map.values", |_, _, a| Ok(Value::list(get!(a, 0, Map).values().cloned().collect())), 1),
    // ---- Set ----
    ("Set.from", |_, _, a| Ok(Value::Set(Rc::new(get!(a, 0, List).iter().cloned().collect::<BTreeSet<_>>()))), 1),
    ("Set.len", |_, _, a| Ok(int(get!(a, 0, Set).len())), 1),
    ("Set.has", |_, _, a| Ok(Value::Bool(get!(a, 0, Set).contains(&a[1]))), 2),
    (
        "Set.add",
        |_, _, a| {
            let v = take(&mut a[1]);
            Ok(Value::Bool(edit!(a, Set).insert(v)))
        },
        2,
    ),
    (
        "Set.remove",
        |_, _, a| {
            let v = take(&mut a[1]);
            Ok(Value::Bool(edit!(a, Set).remove(&v)))
        },
        2,
    ),
    ("Set.to_list", |_, _, a| Ok(Value::list(get!(a, 0, Set).iter().cloned().collect())), 1),
    ("Set.union", |_, _, a| Ok(Value::Set(Rc::new(get!(a, 0, Set).union(get!(a, 1, Set)).cloned().collect()))), 2),
    ("Set.intersect", |_, _, a| Ok(Value::Set(Rc::new(get!(a, 0, Set).intersection(get!(a, 1, Set)).cloned().collect()))), 2),
    ("Set.difference", |_, _, a| Ok(Value::Set(Rc::new(get!(a, 0, Set).difference(get!(a, 1, Set)).cloned().collect()))), 2),
    // ---- std.fs ----
    (
        "std.fs.read_text",
        |h, _, a| {
            let p = get!(a, 0, Str);
            let full = h.read_path(p)?;
            if std::fs::metadata(&full).is_ok_and(|m| m.len() > room() as u64) {
                refuse();
                return Err(FULL.into());
            }
            io(std::fs::read_to_string(full).map(Value::str), "read", p)
        },
        1,
    ),
    (
        "std.fs.write_text",
        |h, _, a| {
            let p = get!(a, 0, Str);
            io(std::fs::write(h.write_path(p)?, get!(a, 1, Str).as_bytes()).map(|()| Value::Unit), "write", p)
        },
        2,
    ),
    (
        "std.fs.append_text",
        |h, _, a| {
            let p = get!(a, 0, Str);
            let (f, text) = (std::fs::OpenOptions::new().append(true).create(true).open(h.write_path(p)?), get!(a, 1, Str));
            io(f.and_then(|mut f| f.write_all(text.as_bytes())).map(|()| Value::Unit), "write", p)
        },
        2,
    ),
    (
        "std.fs.read_bytes",
        |h, _, a| {
            let p = get!(a, 0, Str);
            let full = h.read_path(p)?;
            if std::fs::metadata(&full).is_ok_and(|m| m.len() > room() as u64) {
                refuse();
                return Err(FULL.into());
            }
            io(std::fs::read(full).map(bytes), "read", p)
        },
        1,
    ),
    (
        "std.fs.write_bytes",
        |h, _, a| {
            let p = get!(a, 0, Str);
            io(std::fs::write(h.write_path(p)?, get_bytes(&a[1])?).map(|()| Value::Unit), "write", p)
        },
        2,
    ),
    ("std.fs.exists", |h, _, a| Ok(Value::Bool(h.read_path(get!(a, 0, Str))?.exists())), 1),
    (
        "std.fs.list_dir",
        |h, _, a| {
            let p = get!(a, 0, Str);
            let names = std::fs::read_dir(h.read_path(p)?).and_then(|d| {
                let mut v = d.map(|e| e.map(|e| e.file_name().to_string_lossy().into_owned())).collect::<Result<Vec<_>, _>>()?;
                v.sort(); // The system's order differs between machines.
                Ok(strs(v.iter().map(|s| s.as_str())))
            });
            io(names, "list", p)
        },
        1,
    ),
    (
        "std.fs.create_dir",
        |h, _, a| {
            let p = get!(a, 0, Str);
            io(std::fs::create_dir_all(h.write_path(p)?).map(|()| Value::Unit), "create", p)
        },
        1,
    ),
    (
        "std.fs.remove_file",
        |h, _, a| {
            let p = get!(a, 0, Str);
            // Never through a link: `resolve` followed it, and the target is not what was named.
            if Path::new(p.as_str()).symlink_metadata().is_ok_and(|m| m.is_symlink()) {
                h.write_path(p)?;
                return Ok(Value::fail(format!("cannot remove \"{p}\": it is a link")));
            }
            io(std::fs::remove_file(h.write_path(p)?).map(|()| Value::Unit), "remove", p)
        },
        1,
    ),
    ("std.fs.is_dir", |h, _, a| Ok(Value::Bool(h.read_path(get!(a, 0, Str))?.is_dir())), 1),
    (
        "std.fs.is_link",
        |h, _, a| {
            let p = get!(a, 0, Str);
            h.read_path(p)?;
            Ok(Value::Bool(Path::new(p.as_str()).is_symlink()))
        },
        1,
    ),
    (
        "std.fs.size",
        |h, _, a| {
            let p = get!(a, 0, Str);
            io(std::fs::metadata(h.read_path(p)?).map(|m| Value::Int(m.len() as i64)), "read", p)
        },
        1,
    ),
    (
        "std.fs.modified",
        |h, _, a| {
            let p = get!(a, 0, Str);
            let time = std::fs::metadata(h.read_path(p)?).and_then(|m| m.modified());
            let ms = |t: std::time::SystemTime| t.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
            io(time.map(|t| Value::Int(ms(t))), "read", p)
        },
        1,
    ),
    (
        "std.csv.split",
        |_, _, a| {
            let between = get!(a, 1, Str).chars().next().unwrap_or(',');
            Ok(match split_table(get!(a, 0, Str), between) {
                Ok(rows) => {
                    Value::ok(Value::list(rows.into_iter().map(|r| Value::list(r.into_iter().map(Value::str).collect())).collect()))
                }
                Err(line) => Value::fail(format!("line {line}: a quote is missing or in the wrong place")),
            })
        },
        2,
    ),
    (
        "std.fs.rename",
        |h, _, a| {
            let (p, q) = (get!(a, 0, Str), get!(a, 1, Str));
            h.read_path(p)?;
            io(std::fs::rename(h.write_path(p)?, h.write_path(q)?).map(|()| Value::Unit), "rename", p)
        },
        2,
    ),
    (
        "std.fs.copy",
        |h, _, a| {
            let (p, q) = (get!(a, 0, Str), get!(a, 1, Str));
            io(std::fs::copy(h.read_path(p)?, h.write_path(q)?).map(|_| Value::Unit), "copy", p)
        },
        2,
    ),
    (
        "std.fs.remove_dir",
        |h, _, a| {
            let p = get!(a, 0, Str);
            io(std::fs::remove_dir(h.write_path(p)?).map(|()| Value::Unit), "remove", p)
        },
        1,
    ),
    // ---- std.env, std.time ----
    ("std.env.args", |h, _, _| Ok(strs(h.args.iter().map(|s| s.as_str()))), 0),
    (
        "std.env.get",
        |h, _, a| {
            if !h.perms.env {
                return Err("this program is not allowed to read environment variables\n  to allow it, run with --allow-env".into());
            }
            let k = get!(a, 0, Str);
            // `std::env::var` rejects names that the system cannot hold.
            Ok(Value::option(std::env::var(k.as_str()).ok().map(Value::str)))
        },
        1,
    ),
    ("std.env.exit", |_, _, a| Err(Stop::Exit(*get!(a, 0, Int) as i32)), 1),
    (
        "std.time.now_ms",
        |h, _, _| {
            if h.start.is_none() {
                return Ok(Value::Int(h.clock_ms as i64));
            }
            let d = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
            Ok(Value::Int(d.map_or(0, |d| d.as_millis() as i64)))
        },
        0,
    ),
    (
        "std.time.sleep",
        |h, _, a| {
            if h.start.is_none() {
                return Err("a browser app cannot sleep; use `web.after`".into());
            }
            h.flush().map_err(|_| Stop::Exit(1))?;
            task::sleep(h, (*get!(a, 0, Int)).max(0) as u64)?;
            Ok(Value::Unit)
        },
        1,
    ),
    ("std.time.elapsed_ms", |h, _, _| Ok(Value::Float(h.start.map_or(h.clock_ms - h.begin_ms, |s| s.elapsed().as_secs_f64() * 1000.0))), 0),
    ("std.task.parallel", |h, _, _| Ok(Value::Bool(h.program.is_some() && h.nesting < task::MAX_NESTING && !h.browser)), 0),
    (
        "std.json.read",
        |_, _, a| {
            let Value::Tag(ty, _) = a[1] else { return Err(wrong()) };
            Ok(match crate::json::read(get!(a, 0, Str), ty) {
                Ok(v) => Value::ok(v),
                Err(e) => Value::fail(e),
            })
        },
        2,
    ),
    (
        "std.json.convert",
        |_, t, a| {
            let Value::Tag(ty, _) = a[1] else { return Err(wrong()) };
            crate::json::convert(&a[0], ty, t).map_err(Stop::Panic)
        },
        2,
    ),
    (
        "std.json.to",
        |h, _, a| {
            let shape = u32::try_from(*get!(a, 1, Int)).map_err(|_| wrong())?;
            Ok(match crate::json::decode(&a[0], shape, &h.shapes) {
                Ok(v) => Value::ok(v),
                Err(e) => Value::fail(e),
            })
        },
        2,
    ),
    (
        "std.json.write",
        |_, _, a| crate::json::write(&a[0]).map(Value::str).ok_or_else(|| "this JSON text would be larger than 1 GB".into()),
        1,
    ),
    // ---- Bytes ----
    ("Bytes.len", |_, _, a| Ok(int(get_bytes(&a[0])?.len())), 1),
    (
        "Bytes.get",
        |_, _, a| {
            let (i, b) = (usize::try_from(*get!(a, 1, Int)).ok(), get_bytes(&a[0])?);
            Ok(Value::option(i.and_then(|i| b.get(i)).map(|b| Value::Int(i64::from(*b)))))
        },
        2,
    ),
    (
        "Bytes.slice",
        |_, _, a| {
            let b = get_bytes(&a[0])?;
            let (f, t) = slice_bounds(*get!(a, 1, Int), *get!(a, 2, Int), b.len())?;
            Ok(bytes(b[f..t].to_vec()))
        },
        3,
    ),
    (
        "Bytes.concat",
        |_, _, a| {
            let (x, y) = (get_bytes(&a[0])?, get_bytes(&a[1])?);
            sized((x.len() + y.len()) as i64, 1)?;
            Ok(bytes([x.as_slice(), y.as_slice()].concat()))
        },
        2,
    ),
    (
        "Bytes.find",
        |_, _, a| {
            let (b, part) = (get_bytes(&a[0])?, get_bytes(&a[1])?);
            let from = usize::try_from(*get!(a, 2, Int)).unwrap_or(0);
            let at = b.get(from..).and_then(|rest| find_bytes(rest, part));
            Ok(Value::option(at.map(|i| int(i + from))))
        },
        3,
    ),
    (
        "Bytes.to_list",
        |_, _, a| {
            let b = get_bytes(&a[0])?;
            fits(|| b.len() / 4)?;
            Ok(Value::list(b.iter().map(|b| Value::Int(i64::from(*b))).collect()))
        },
        1,
    ),
    ("Bytes.text", |_, _, a| Ok(Value::option(std::str::from_utf8(get_bytes(&a[0])?).ok().map(Value::str))), 1),
    ("Bytes.hex", |_, _, a| Ok(Value::str(get_bytes(&a[0])?.iter().map(|b| format!("{b:02x}")).collect::<String>())), 1),
    ("Bytes.base64", |_, _, a| Ok(Value::str(to_base64(get_bytes(&a[0])?, false))), 1),
    ("Bytes.base64_url", |_, _, a| Ok(Value::str(to_base64(get_bytes(&a[0])?, true))), 1),
    ("std.bytes.from_text", |_, _, a| Ok(bytes(get!(a, 0, Str).as_bytes().to_vec())), 1),
    (
        "std.bytes.from_list",
        |_, _, a| {
            let mut out = vec![];
            for v in get!(a, 0, List).iter() {
                let Value::Int(n) = v else { return Err(wrong()) };
                out.push(u8::try_from(*n).map_err(|_| Stop::Panic(format!("a byte is 0 to 255, found {n}")))?);
            }
            Ok(bytes(out))
        },
        1,
    ),
    (
        "std.bytes.from_hex",
        |_, _, a| {
            let s = get!(a, 0, Str).as_bytes();
            let digit = |b: u8| (b as char).to_digit(16).map(|d| d as u8);
            let all = s.chunks(2).map(|c| Some(digit(c[0])? * 16 + digit(*c.get(1)?)?)).collect::<Option<Vec<u8>>>();
            Ok(Value::option(all.map(bytes)))
        },
        1,
    ),
    ("std.bytes.from_base64", |_, _, a| Ok(Value::option(from_base64(get!(a, 0, Str)).map(bytes))), 1),
    // ---- regular expressions ----
    ("std.regex.problem", |h, _, a| Ok(Value::option(h.regex(get!(a, 0, Str)).err().map(Value::str))), 1),
    (
        "std.regex.places",
        |h, _, a| {
            let (text, count) = (get!(a, 1, Str), if *get!(a, 2, Bool) { usize::MAX } else { 1 });
            // The language counts characters, the engine bytes. Matches come in order, so
            // walking along the text once is enough.
            let (mut byte, mut chars) = (0, 0);
            let mut place = |to: usize| {
                chars += text[byte..to].chars().count();
                byte = to;
                int(chars)
            };
            let re = h.regex(get!(a, 0, Str)).map_err(Stop::Panic)?;
            Ok(Value::list(
                re.find_iter(text)
                    .take(count)
                    .take_while(|_| !full())
                    .map(|m| Value::list(vec![place(m.start()), place(m.end())]))
                    .collect(),
            ))
        },
        3,
    ),
    (
        "std.regex.pieces",
        |h, _, a| {
            let (text, count) = (get!(a, 1, Str), if *get!(a, 2, Bool) { usize::MAX } else { 1 });
            let re = h.regex(get!(a, 0, Str)).map_err(Stop::Panic)?;
            let (mut at, mut out) = (0, vec![]);
            for c in re.captures_iter(text).take(count) {
                let Some(whole) = c.get(0) else { continue };
                let mut row = vec![Value::some(Value::str(&text[at..whole.start()]))];
                row.extend(c.iter().map(|g| Value::option(g.map(|g| Value::str(g.as_str())))));
                out.push(Value::list(row));
                at = whole.end();
            }
            out.push(Value::list(vec![Value::some(Value::str(&text[at..]))]));
            Ok(Value::list(out))
        },
        3,
    ),
    (
        "std.task.run",
        |h, _, a| {
            let until = [Until::All, Until::FirstDone, Until::FirstError][(*get!(a, 1, Int)).clamp(0, 2) as usize];
            task::run(h, &a[0], until, *get!(a, 2, Int))
        },
        3,
    ),
    ("Channel.send", |h, _, a| task::send(h, &a[0], &a[1]), 2),
    ("Channel.receive", |h, _, a| task::receive(h, &a[0]), 1),
    ("Channel.close", |_, _, a| task::close(&a[0]), 1),
    ("std.task.channel", |_, _, a| task::channel(*get!(a, 0, Int)), 1),
    ("std.task.shared", |_, _, a| task::shared(&a[0]), 1),
    ("Shared.get", |_, _, a| task::look(&a[0]).map(|r| r.1), 1),
    ("Shared.changes", |_, _, a| task::look(&a[0]).map(|r| Value::Int(r.0)), 1),
    ("Shared.swap", |_, _, a| task::swap(&a[0], *get!(a, 1, Int), &a[2]).map(Value::Bool), 3),
    (
        "std.random.bits",
        |h, _, _| {
            if h.random == 0 {
                h.random = crate::system::seed();
            }
            // splitmix64: good enough for games and samples, not for secrets.
            h.random = h.random.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = h.random;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            Ok(Value::Int(((z ^ (z >> 31)) >> 1) as i64))
        },
        0,
    ),
    (
        "std.random.seed",
        |h, _, a| {
            h.random = (*get!(a, 0, Int) as u64).max(1);
            Ok(Value::Unit)
        },
        1,
    ),
    // ---- std.web ----
    (
        "std.web.open",
        |h, _, a| {
            if !h.browser {
                return Err("this is a browser app\n  make its page with `reed build FILE`, then open the .html file".into());
            }
            if h.app.is_some() {
                return Err("an app is already running; a page shows one app".into());
            }
            h.app = Some([take(&mut a[0]), take(&mut a[1]), take(&mut a[2]), take(&mut a[3])]);
            Ok(Value::Unit)
        },
        4,
    ),
    (
        "std.web.save",
        |h, _, a| {
            let (k, v) = (get!(a, 0, Str), get!(a, 1, Str));
            let used: usize = h.storage.iter().filter(|(q, _)| *q != &**k).map(|(q, w)| q.len() + w.len()).sum();
            if used + k.len() + v.len() > MAX_STORAGE {
                return Err("`web.save`: an app can keep at most 2 MB".into());
            }
            h.storage.insert(k.to_string(), v.to_string());
            h.saved.insert(k.to_string());
            Ok(Value::Unit)
        },
        2,
    ),
    ("std.web.load", |h, _, a| Ok(Value::option(h.storage.get(get!(a, 0, Str).as_str()).map(|s| Value::str(s.clone())))), 1),
];

/// Browsers allow about 5 MB per site, counted in two-byte units.
const MAX_STORAGE: usize = 2 << 20;

pub fn find(name: &str) -> Option<u16> {
    table().position(|t| t.0 == name).map(|i| i as u16)
}
pub fn arity(id: u16) -> u8 {
    get(id).2
}

fn table() -> impl Iterator<Item = &'static Native> {
    TABLE.iter().chain(crate::system::TABLE)
}
#[inline(always)]
pub fn get(id: u16) -> &'static Native {
    let i = id as usize;
    TABLE.get(i).unwrap_or_else(|| &crate::system::TABLE[i - TABLE.len()])
}

/// The cells of a table (RFC 4180), or the line of a mistake.
fn split_table(text: &str, between: char) -> Result<Vec<Vec<String>>, usize> {
    let mut chars = text.strip_prefix('\u{feff}').unwrap_or(text).chars().peekable();
    let (mut rows, mut row, mut line) = (vec![], vec![], 1);
    while chars.peek().is_some() {
        let mut cell = String::new();
        let start = line;
        while between != ' ' && chars.next_if_eq(&' ').is_some() {
            cell.push(' ');
        }
        let quoted = chars.next_if_eq(&'"').is_some();
        if quoted {
            cell.clear();
            loop {
                match chars.next() {
                    // Two quotes are one.
                    Some('"') if chars.next_if_eq(&'"').is_some() => cell.push('"'),
                    Some('"') => break,
                    Some(c) => {
                        line += usize::from(c == '\n');
                        cell.push(c);
                    }
                    None => return Err(start),
                }
            }
            while between != ' ' && chars.next_if_eq(&' ').is_some() {}
        } else {
            while let Some(c) = chars.next_if(|c| *c != between && !['\n', '\r'].contains(c)) {
                if c == '"' {
                    return Err(line);
                }
                cell.push(c);
            }
        }
        let empty = row.is_empty() && cell.is_empty() && !quoted;
        match chars.next() {
            Some(c) if c == between => {
                row.push(cell);
                // A separator at the very end stands before one more empty cell.
                if chars.peek().is_none() {
                    row.push(String::new());
                }
                continue;
            }
            Some('\r') => _ = chars.next_if_eq(&'\n'),
            Some('\n') | None => {}
            Some(_) => return Err(line),
        }
        line += 1;
        if !empty {
            row.push(cell);
            rows.push(std::mem::take(&mut row));
        }
    }
    if !row.is_empty() {
        rows.push(row);
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::special_on_windows;

    #[test]
    fn names_that_are_not_files_on_windows() {
        let special = [
            "CON",
            "data/nul",
            r"data\aux.txt",
            "Com1",
            "lpt9.log.txt",
            "con .txt",
            "a/prn/b",
            "notes.txt:hidden",
            "a.txt::$DATA",
            "COM¹",
            r"C:\x\nul",
            r"\\?\C:\x\con",
            "c:x:y",
            "CONOUT$",
        ];
        for p in special {
            assert!(special_on_windows(p), "{p}");
        }
        let normal = [
            "data/notes.db",
            r"C:\Users\me\console.txt",
            r"\\?\C:\data\a.txt",
            "com",
            "com10",
            "computer",
            "null",
            "auxiliary/a.txt",
            "..",
            ".",
            "",
            "D:data",
            "naïve.txt",
            "c",
        ];
        for p in normal {
            assert!(!special_on_windows(p), "{p}");
        }
    }
}
