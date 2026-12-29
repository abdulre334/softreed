//! Runs a program inside a page. Knows nothing about JavaScript: text comes in, text goes
//! out, so all of it is tested without a browser. The page side is `web/runtime.js`.
use crate::codegen::Code;
use crate::diag::Sources;
use crate::driver::{compile, render_trap, Root, Unit};
use crate::hir::TypeInfo;
use crate::natives::{Host, Perms};
use crate::value::{Obj, Value};
use crate::vm::{Ready, Trap, Vm};
use std::collections::BTreeMap;

const MAX_NODES: usize = 50_000;
const MAX_DEPTH: usize = 100;

pub struct Session {
    src: Sources,
    code: Code,
    host: Host,
    app: Option<[Value; 4]>,
    handlers: Vec<Handler>,
    ready: Option<Ready>,
    /// Jobs the page is busy with, by number.
    waiting: BTreeMap<u64, Waiting>,
    last_job: u64,
}

enum Waiting {
    /// A timer: sends this message.
    Message(Value),
    /// A request: makes the message from the status and the text; status 0 means no answer.
    Answer(Value),
    /// The same, and before it messages from the parts of the text.
    Stream(Value, Value),
}

/// What the page reports.
pub enum Event<'a> {
    Handler(usize, &'a str),
    Path(&'a str),
    /// A job is done: number, status, text.
    Done(u64, i64, &'a str),
    /// A piece of an answer that is still coming: number, text.
    Part(u64, &'a str),
}

enum Handler {
    /// Sends this message.
    Message(Value),
    /// Makes the message from the text of a field.
    Text(Value),
    /// Makes the message from the state of a checkbox.
    Bool(Value),
    /// Makes the message from a key and whether it went down: `1ArrowLeft`, `0ArrowLeft`.
    Key(Value),
    /// Makes the message from a place on a drawing and whether it is the first: `12 40 1`.
    Point(Value),
    /// Makes the message from a chosen file: `1name`, a line break, the text; or `0name` and what is wrong.
    File(Value),
}

/// Splits `5:hello2:hi` into its parts; lengths are in bytes.
pub fn split_parts(mut data: &[u8]) -> Option<Vec<String>> {
    let mut out = vec![];
    while !data.is_empty() {
        let colon = data.iter().position(|b| *b == b':')?;
        let len: usize = std::str::from_utf8(&data[..colon]).ok()?.parse().ok()?;
        let end = colon.checked_add(1)?.checked_add(len)?;
        out.push(String::from_utf8(data.get(colon + 1..end)?.to_vec()).ok()?);
        data = &data[end..];
    }
    Some(out)
}

pub fn json_text(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if (c as u32) < 32 => *out += &format!("\\u{:04x}", c as u32),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// One answer to the page, as JSON.
struct Reply(String);

impl Reply {
    fn new() -> Reply {
        Reply("{".into())
    }
    fn raw(&mut self, key: &str, json: &str) {
        if self.0.len() > 1 {
            self.0.push(',');
        }
        json_text(key, &mut self.0);
        self.0.push(':');
        self.0 += json;
    }
    fn text(&mut self, key: &str, value: &str) {
        let mut t = String::new();
        json_text(value, &mut t);
        self.raw(key, &t);
    }
    fn done(mut self) -> String {
        self.0.push('}');
        self.0
    }
}

pub struct Start<'a> {
    pub name: &'a str,
    pub text: &'a str,
    pub modules: &'a [(String, String)],
    pub stdin: &'a str,
    pub storage: Vec<(String, String)>,
    pub clock_ms: f64,
    /// Start of the random numbers
    pub seed: u64,
    /// The part of the address behind `#`
    pub path: &'a str,
}

/// Compiles and runs a program. The session is kept only if it opened an app.
pub fn start(s: Start) -> (Option<Session>, String) {
    let mut src = Sources::default();
    let module = s.name.trim_end_matches(&format!(".{}", crate::EXT)).to_string();
    let unit = Unit { name: s.name, module: &module, text: s.text, root: Root::Memory(s.modules), mode: Default::default() };
    let mut reply = Reply::new();
    let (code, warnings) = match compile(&mut src, &unit) {
        Ok(x) => x,
        Err(ds) => {
            let text: Vec<String> = ds.iter().map(|d| src.render(d)).collect();
            reply.text("problem", &text.join("\n"));
            return (None, reply.done());
        }
    };
    if !warnings.is_empty() {
        let text: Vec<String> = warnings.iter().map(|d| src.render(d)).collect();
        reply.text("warnings", &text.join("\n"));
    }
    let Some(entry) = code.entry else {
        reply.text("problem", "there is no `fn main()` and there are no statements to run\n");
        return (None, reply.done());
    };
    let mut host = Host::new(Perms::default(), vec![], false);
    host.browser = true;
    host.lines = Some(s.stdin.lines().map(String::from).collect());
    host.storage = s.storage.into_iter().collect();
    host.clock_ms = s.clock_ms;
    host.begin_ms = s.clock_ms;
    host.random = s.seed;
    let mut session = Session { src, code, host, app: None, handlers: vec![], ready: None, waiting: BTreeMap::new(), last_job: 0 };
    let mut vm = Vm::new(&session.code, &mut session.host);
    let result = vm.init().and_then(|()| vm.call(entry));
    session.ready = Some(vm.ready());
    session.app = session.host.app.take();
    let mut jobs = String::new();
    let result = match result {
        Ok(v) if v.tag() == 1 => Err(format!("error: {}\n", error_text(&v, &session.code.types))),
        Ok(_) if session.app.is_some() => session.begin(s.path, &mut jobs),
        Ok(_) => Ok(None),
        Err(Trap::Exit(c)) => Err(format!("the program ended with exit code {c}\n")),
        Err(Trap::Panic(m, t)) => Err(render_trap(&session.src, &m, &t)),
    };
    let running = matches!(result, Ok(Some(_)));
    if !jobs.is_empty() {
        reply.raw("jobs", &format!("[{jobs}]"));
    }
    session.finish(&mut reply, result);
    (running.then_some(session), reply.done())
}

fn error_text(v: &Value, types: &[TypeInfo]) -> String {
    match v {
        Value::Obj(o) => match &o.fields[0] {
            Value::Obj(e) => e.fields[0].show(types),
            e => e.show(types),
        },
        v => v.show(types),
    }
}

impl Session {
    /// Something happened on the page. `None`: the app stopped and the session must be dropped.
    pub fn event(&mut self, event: Event, clock_ms: f64) -> (bool, String) {
        self.host.clock_ms = clock_ms;
        let mut reply = Reply::new();
        let mut jobs = String::new();
        let result = self.handle(event, &mut jobs);
        let running = result.is_ok();
        if !jobs.is_empty() {
            reply.raw("jobs", &format!("[{jobs}]"));
        }
        self.finish(&mut reply, result);
        (running, reply.done())
    }

    /// Takes the first step; an app with addresses also hears where it was opened.
    fn begin(&mut self, path: &str, jobs: &mut String) -> Result<Option<String>, String> {
        let Some([first, ..]) = self.app.clone() else { return Ok(None) };
        self.step(first, jobs)?;
        if let Some(m) = self.path_message(path)? {
            return self.update(m, jobs);
        }
        self.render()
    }

    fn path_message(&mut self, path: &str) -> Result<Option<Value>, String> {
        match self.app.clone() {
            Some([_, _, _, Value::Obj(on_path)]) => self.call(&on_path.fields[0], vec![Value::str(path)]).map(Some),
            _ => Ok(None),
        }
    }

    fn handle(&mut self, event: Event, jobs: &mut String) -> Result<Option<String>, String> {
        let message = match event {
            Event::Handler(i, value) => match self.handlers.get(i) {
                // The page can only name handlers it was given.
                None => return Err("internal error: unknown event".into()),
                Some(Handler::Message(m)) => m.clone(),
                Some(Handler::Text(f)) => {
                    let f = f.clone();
                    self.call(&f, vec![Value::str(value)])?
                }
                Some(Handler::Bool(f)) => {
                    let f = f.clone();
                    self.call(&f, vec![Value::Bool(value == "true")])?
                }
                Some(Handler::Key(f)) => {
                    let f = f.clone();
                    let name = value.strip_prefix(['0', '1']).ok_or("internal error: not a key")?;
                    self.call(&f, vec![Value::str(name), Value::Bool(value.starts_with('1'))])?
                }
                Some(Handler::File(f)) => {
                    let f = f.clone();
                    let (name, text) = value.split_once('\n').ok_or("internal error: not a file")?;
                    let good = name.starts_with('1');
                    self.call(&f, vec![Value::str(name.get(1..).unwrap_or("")), Value::Bool(good), Value::str(text)])?
                }
                Some(Handler::Point(f)) => {
                    let f = f.clone();
                    let n: Vec<i64> = value.split(' ').filter_map(|n| n.parse().ok()).collect();
                    let [x, y, first] = n.as_slice() else { return Err("internal error: not a place".into()) };
                    self.call(&f, vec![Value::Int(*x), Value::Int(*y), Value::Bool(*first == 1)])?
                }
            },
            Event::Path(p) => match self.path_message(p)? {
                Some(m) => m,
                None => return Ok(None),
            },
            Event::Part(id, text) => match self.waiting.get(&id) {
                Some(Waiting::Stream(f, _)) => {
                    let f = f.clone();
                    self.call(&f, vec![Value::str(text)])?
                }
                _ => return Ok(None),
            },
            Event::Done(id, status, text) => match self.waiting.remove(&id) {
                None => return Ok(None),
                Some(Waiting::Message(m)) => m,
                Some(Waiting::Answer(f) | Waiting::Stream(_, f)) => self.call(&f, vec![Value::Int(status), Value::str(text)])?,
            },
        };
        self.update(message, jobs)
    }

    fn update(&mut self, message: Value, jobs: &mut String) -> Result<Option<String>, String> {
        let Some([state, _, update, _]) = self.app.clone() else { return Err("internal error: no app".into()) };
        let step = self.call(&update, vec![state, message])?;
        self.step(step, jobs)?;
        self.render()
    }

    /// Keeps the new state and writes the jobs of a `web.Step` for the page.
    fn step(&mut self, step: Value, out: &mut String) -> Result<(), String> {
        let wrong = || "internal error: this is not a step".to_string();
        let Value::Obj(o) = &step else { return Err(wrong()) };
        let [state, Value::List(jobs)] = o.fields.as_slice() else { return Err(wrong()) };
        if let Some(app) = &mut self.app {
            app[0] = state.clone();
        }
        for j in jobs.iter() {
            let mut r = Reply::new();
            let (tag, fields) = match j {
                Value::Obj(j) => (j.tag, j.fields.as_slice()),
                j => (j.tag(), [].as_slice()),
            };
            let waiting = match (tag, fields) {
                (0, [Value::Str(method), Value::Str(url), Value::List(headers), Value::Str(body), f]) => {
                    r.text("do", "fetch");
                    r.text("method", method);
                    r.text("url", url);
                    r.text("body", body);
                    let mut h = Reply::new();
                    for pair in headers.chunks(2) {
                        if let [Value::Str(k), Value::Str(v)] = pair {
                            h.text(k, v);
                        }
                    }
                    r.raw("headers", &h.done());
                    Some(Waiting::Answer(f.clone()))
                }
                (1, [Value::Int(ms), m]) => {
                    r.text("do", "wait");
                    r.raw("ms", &ms.clamp(&0, &2_000_000_000).to_string());
                    Some(Waiting::Message(m.clone()))
                }
                (2, [Value::Str(path)]) => {
                    r.text("do", "go");
                    r.text("path", path);
                    None
                }
                (3, []) => {
                    r.text("do", "back");
                    None
                }
                (4, [Value::Str(text), f]) => {
                    r.text("do", "copy");
                    r.text("text", text);
                    Some(Waiting::Answer(f.clone()))
                }
                (5, [Value::Str(url), Value::Str(body), part, end]) => {
                    r.text("do", "stream");
                    r.text("url", url);
                    r.text("body", body);
                    Some(Waiting::Stream(part.clone(), end.clone()))
                }
                (6, [Value::Str(name), Value::Str(text)]) => {
                    r.text("do", "save");
                    r.text("name", name);
                    r.text("text", text);
                    None
                }
                (7, [Value::Str(name), f]) => {
                    r.text("do", "ask");
                    r.text("name", name);
                    Some(Waiting::Answer(f.clone()))
                }
                _ => return Err(wrong()),
            };
            if let Some(w) = waiting {
                self.last_job += 1;
                r.raw("id", &self.last_job.to_string());
                self.waiting.insert(self.last_job, w);
            }
            if !out.is_empty() {
                out.push(',');
            }
            *out += &r.done();
        }
        Ok(())
    }

    fn call(&mut self, f: &Value, args: Vec<Value>) -> Result<Value, String> {
        let Some(ready) = self.ready.take() else { return Err("internal error: the program is not running".into()) };
        let mut vm = Vm::with(&self.code, &mut self.host, ready);
        let result = vm.call_value(f, args);
        self.ready = Some(vm.ready());
        match result {
            Ok(v) => Ok(v),
            Err(Trap::Exit(c)) => Err(format!("the program ended with exit code {c}\n")),
            Err(Trap::Panic(m, t)) => Err(render_trap(&self.src, &m, &t)),
        }
    }

    fn render(&mut self) -> Result<Option<String>, String> {
        let Some([state, view, ..]) = self.app.clone() else { return Ok(None) };
        let tree = self.call(&view, vec![state])?;
        self.handlers.clear();
        let mut out = String::new();
        let mut left = MAX_NODES;
        node(&tree, &mut self.handlers, &mut out, &mut left, 0)?;
        Ok(Some(out))
    }

    fn finish(&mut self, reply: &mut Reply, result: Result<Option<String>, String>) {
        let out = String::from_utf8_lossy(&std::mem::take(&mut self.host.out)).into_owned();
        if !out.is_empty() {
            reply.text("out", &out);
        }
        let saved = std::mem::take(&mut self.host.saved);
        if !saved.is_empty() {
            let mut pairs = Reply::new();
            for k in saved {
                pairs.text(&k, self.host.storage.get(&k).map_or("", |s| s));
            }
            reply.raw("save", &pairs.done());
        }
        match result {
            Ok(Some(tree)) => reply.raw("tree", &tree),
            Ok(None) => {}
            Err(e) => reply.text("problem", &e),
        }
    }
}

/// `web.Node` (see `lib/std/web.reed`) as JSON. A text is a string, an element
/// `{"t": tag, "a": {name: value}, "on": {event: handler}, "c": [children]}`.
fn node(v: &Value, handlers: &mut Vec<Handler>, out: &mut String, left: &mut usize, depth: usize) -> Result<(), String> {
    let wrong = || "internal error: this is not a screen".to_string();
    if depth > MAX_DEPTH {
        return Err(format!("the screen is nested more than {MAX_DEPTH} levels deep\n"));
    }
    if *left == 0 {
        return Err(format!("the screen has more than {MAX_NODES} parts; show fewer at a time\n"));
    }
    *left -= 1;
    let Value::Obj(o) = v else { return Err(wrong()) };
    let [Value::Str(tag), Value::Str(text), Value::List(attrs), Value::List(children)] = o.fields.as_slice() else { return Err(wrong()) };
    if tag.is_empty() {
        json_text(text, out);
        return Ok(());
    }
    *out += "{\"t\":";
    json_text(tag, out);
    let (mut set, mut on, mut class) = (Reply::new(), Reply::new(), String::new());
    for a in attrs.iter() {
        let Value::Obj(a) = a else { return Err(wrong()) };
        let Obj { tag, fields, .. } = &**a;
        let (event, handler) = match (tag, fields.as_slice()) {
            (0, [Value::Str(k), Value::Str(v)]) if k.as_str() == "class" => {
                class = if class.is_empty() { v.to_string() } else { format!("{class} {v}") };
                continue;
            }
            (0, [Value::Str(k), Value::Str(v)]) => {
                set.text(k, v);
                continue;
            }
            (1, [m]) => ("click", Handler::Message(m.clone())),
            (2, [f]) => ("input", Handler::Text(f.clone())),
            (3, [f]) => ("toggle", Handler::Bool(f.clone())),
            (4, [m]) => ("submit", Handler::Message(m.clone())),
            (5, [f]) => ("key", Handler::Key(f.clone())),
            (6, [f]) => ("point", Handler::Point(f.clone())),
            (7, [f]) => ("file", Handler::File(f.clone())),
            _ => return Err(wrong()),
        };
        on.raw(event, &handlers.len().to_string());
        handlers.push(handler);
    }
    if !class.is_empty() {
        set.text("class", &class);
    }
    *out += &format!(",\"a\":{},\"on\":{},\"c\":[", set.done(), on.done());
    for (i, c) in children.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        node(c, handlers, out, left, depth + 1)?;
    }
    *out += "]}";
    Ok(())
}
