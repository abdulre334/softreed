//! Runs a program inside a page. Knows nothing about JavaScript: text comes in, text goes
//! out, so all of it is tested without a browser. The page side is `web/runtime.js`.
use crate::codegen::Code;
use crate::diag::Sources;
use crate::driver::{compile, render_trap, Root, Unit};
use crate::hir::TypeInfo;
use crate::natives::{Host, Perms};
use crate::value::{Obj, Value};
use crate::vm::{Trap, Vm};

const MAX_NODES: usize = 50_000;
const MAX_DEPTH: usize = 100;

pub struct Session {
    src: Sources,
    code: Code,
    host: Host,
    app: Option<[Value; 3]>,
    handlers: Vec<Handler>,
}

enum Handler {
    /// Sends this message.
    Message(Value),
    /// Makes the message from the text of a field.
    Text(Value),
    /// Makes the message from the state of a checkbox.
    Bool(Value),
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
}

/// Compiles and runs a program. The session is kept only if it opened an app.
pub fn start(s: Start) -> (Option<Session>, String) {
    let mut src = Sources::default();
    let module = s.name.trim_end_matches(&format!(".{}", crate::EXT)).to_string();
    let unit = Unit { name: s.name, module: &module, text: s.text, root: Root::Memory(s.modules), repl: false };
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
    let mut session = Session { src, code, host, app: None, handlers: vec![] };
    let mut vm = Vm::new(&session.code, &mut session.host);
    let result = vm.init().and_then(|()| vm.call(entry));
    session.app = session.host.app.take();
    let result = match result {
        Ok(v) if v.tag() == 1 => Err(format!("error: {}\n", error_text(&v, &session.code.types))),
        Ok(_) if session.app.is_some() => session.render(),
        Ok(_) => Ok(None),
        Err(Trap::Exit(c)) => Err(format!("the program ended with exit code {c}\n")),
        Err(Trap::Panic(m, t)) => Err(render_trap(&session.src, &m, &t)),
    };
    let running = matches!(result, Ok(Some(_)));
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
    pub fn event(&mut self, handler: usize, value: &str, clock_ms: f64) -> (bool, String) {
        self.host.clock_ms = clock_ms;
        let mut reply = Reply::new();
        let result = self.handle(handler, value);
        let running = result.is_ok();
        self.finish(&mut reply, result);
        (running, reply.done())
    }

    fn handle(&mut self, handler: usize, value: &str) -> Result<Option<String>, String> {
        let (f, arg) = match self.handlers.get(handler) {
            // The page can only name handlers it was given.
            None => return Err("internal error: unknown event".into()),
            Some(Handler::Message(m)) => (None, m.clone()),
            Some(Handler::Text(f)) => (Some(f.clone()), Value::str(value)),
            Some(Handler::Bool(f)) => (Some(f.clone()), Value::Bool(value == "true")),
        };
        let Some([state, _, update]) = self.app.clone() else { return Err("internal error: no app".into()) };
        let message = match f {
            Some(f) => self.call(&f, vec![arg])?,
            None => arg,
        };
        let state = self.call(&update, vec![state, message])?;
        if let Some(app) = &mut self.app {
            app[0] = state;
        }
        self.render()
    }

    fn call(&mut self, f: &Value, args: Vec<Value>) -> Result<Value, String> {
        let mut vm = Vm::new(&self.code, &mut self.host);
        match vm.init().and_then(|()| vm.call_value(f, args)) {
            Ok(v) => Ok(v),
            Err(Trap::Exit(c)) => Err(format!("the program ended with exit code {c}\n")),
            Err(Trap::Panic(m, t)) => Err(render_trap(&self.src, &m, &t)),
        }
    }

    fn render(&mut self) -> Result<Option<String>, String> {
        let Some([state, view, _]) = self.app.clone() else { return Ok(None) };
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
    let (mut set, mut on) = (Reply::new(), Reply::new());
    for a in attrs.iter() {
        let Value::Obj(a) = a else { return Err(wrong()) };
        let Obj { tag, fields, .. } = &**a;
        let (event, handler) = match (tag, fields.as_slice()) {
            (0, [Value::Str(k), Value::Str(v)]) => {
                set.text(k, v);
                continue;
            }
            (1, [m]) => ("click", Handler::Message(m.clone())),
            (2, [f]) => ("input", Handler::Text(f.clone())),
            (3, [f]) => ("toggle", Handler::Bool(f.clone())),
            (4, [m]) => ("submit", Handler::Message(m.clone())),
            _ => return Err(wrong()),
        };
        on.raw(event, &handlers.len().to_string());
        handlers.push(handler);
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
