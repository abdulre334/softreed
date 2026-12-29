//! `reed dap`: lets an editor follow a running program (Debug Adapter Protocol).
//!
//! The editor talks to this process; the program runs in another one, `reed run
//! --debug-connect`, so that its input and output stay its own and it can always be ended.
//! That one connects back over 127.0.0.1 and must know a secret word first. Between the two,
//! every message is one line of JSON.
use crate::lsp;
use serde_json::{json, Value as J};
use softreed::debug::{written, Mode, Remote, Stopped};
use softreed::hir::TypeInfo;
use softreed::natives::Program;
use softreed::value::Value;
use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

/// `port:word`, for the program that is to connect.
const ENV: &str = "REED_DEBUG";
/// What an editor gets at most for one value.
const MAX_TEXT: usize = 2000;
const MAX_ITEMS: usize = 1000;

fn clean<T>(r: Result<T, std::sync::PoisonError<T>>) -> T {
    r.unwrap_or_else(|e| e.into_inner())
}

// ---- in the program ----

type Points = BTreeSet<(usize, usize)>;

struct Link {
    out: Mutex<TcpStream>,
    /// Held by the thread that is stopped; others wait here for their turn.
    turn: Mutex<Receiver<J>>,
    points: RwLock<Points>,
    /// Stop at the next statement, whatever it is.
    pause: AtomicBool,
    any: AtomicBool,
    program: Arc<Program>,
    /// Where each source file is, if it is one.
    files: Vec<Option<PathBuf>>,
}

/// Connects to the adapter that started this program. Returns the watcher and how to begin.
pub fn connect(program: &Arc<Program>) -> Result<(Arc<dyn Remote>, Mode), String> {
    let text = std::env::var(ENV).map_err(|_| "--debug-connect is only for `reed dap`".to_string())?;
    let (port, word) = text.split_once(':').ok_or("damaged debug address")?;
    let port: u16 = port.parse().map_err(|_| "damaged debug address")?;
    let s = TcpStream::connect(("127.0.0.1", port)).map_err(|e| format!("the editor cannot be reached: {e}"))?;
    let mut input = BufReader::new(s.try_clone().map_err(|e| e.to_string())?);
    let files = program.src.files.iter().map(|f| real(Path::new(&f.name))).collect();
    let (tell, hear) = channel();
    let link = Arc::new(Link {
        out: Mutex::new(s),
        turn: Mutex::new(hear),
        points: RwLock::default(),
        pause: AtomicBool::new(false),
        any: AtomicBool::new(false),
        program: program.clone(),
        files,
    });
    link.send(&json!({"type": "hello", "word": word}));
    // Breakpoints come before the start.
    let entry = loop {
        let m = read_line(&mut input).ok_or("the editor ended the connection")?;
        match m["do"].as_str() {
            Some("start") => break m["entry"] == true,
            _ => link.settle(&m),
        }
    };
    let own = link.clone();
    std::thread::spawn(move || {
        while let Some(m) = read_line(&mut input) {
            match m["do"].as_str() {
                Some("points" | "pause") => own.settle(&m),
                _ => _ = tell.send(m),
            }
        }
        // Nobody is there who could let it go on.
        std::process::exit(1);
    });
    Ok((link, if entry { Mode::Step } else { Mode::Run }))
}

/// Tells the adapter how the program ended.
pub fn ended(code: i32) {
    if let Some((port, word)) = std::env::var(ENV).ok().and_then(|t| t.split_once(':').map(|(p, w)| (p.to_string(), w.to_string()))) {
        if let Ok(mut s) = TcpStream::connect(("127.0.0.1", port.parse().unwrap_or(0))) {
            writeln!(s, "{}", json!({"type": "ended", "word": word, "code": code})).ok();
        }
    }
}

fn read_line(r: &mut impl BufRead) -> Option<J> {
    let mut line = String::new();
    // A foreign program that connects must not fill the memory.
    match r.take(4 << 20).read_line(&mut line) {
        Ok(n) if n > 0 => serde_json::from_str(&line).ok(),
        _ => None,
    }
}

fn real(p: &Path) -> Option<PathBuf> {
    dunce_like(&p.canonicalize().ok()?)
}

/// Without the `\\?\` that Windows puts in front, which editors do not expect.
fn dunce_like(p: &Path) -> Option<PathBuf> {
    let s = p.to_str()?;
    Some(PathBuf::from(s.strip_prefix(r"\\?\UNC\").map_or_else(|| s.trim_start_matches(r"\\?\").to_string(), |r| format!(r"\\{r}"))))
}

impl Link {
    fn send(&self, m: &J) {
        // If this fails, the reader thread ends the program.
        writeln!(clean(self.out.lock()), "{m}").ok();
    }

    /// Messages that need no stopped program.
    fn settle(&self, m: &J) {
        if m["do"] == "pause" {
            self.pause.store(true, Ordering::Relaxed);
            self.any.store(true, Ordering::Relaxed);
            return;
        }
        let file = m["file"].as_str().and_then(|f| real(Path::new(f)));
        let at = self.files.iter().position(|f| f.is_some() && *f == file);
        let mut points = clean(self.points.write());
        let mut lines = vec![];
        if let Some(at) = at {
            points.retain(|p| p.0 != at);
            let good = self.program.lines(at);
            for l in m["lines"].as_array().into_iter().flatten() {
                // On the line itself, or the next one with a statement.
                let line = good.range(l.as_u64().unwrap_or(0) as usize..).next().copied();
                if let Some(l) = line {
                    points.insert((at, l));
                }
                lines.push(json!(line));
            }
        }
        self.any.store(!points.is_empty() || self.pause.load(Ordering::Relaxed), Ordering::Relaxed);
        drop(points);
        self.send(&json!({"type": "points", "id": m["id"], "lines": lines}));
    }
}

/// One line in the list of an editor. Values with something inside get a number to open them.
fn item(name: &str, v: &Value, types: &[TypeInfo], open: &mut Vec<Value>) -> J {
    let text = written(v, types);
    let short: String = text.chars().take(MAX_TEXT).collect();
    let text = if short.len() < text.len() { short + "..." } else { text };
    let inside = !children(v, types, 1).is_empty();
    if inside {
        open.push(v.clone());
    }
    json!({"name": name, "value": text, "ref": if inside { open.len() } else { 0 }})
}

fn children(v: &Value, types: &[TypeInfo], most: usize) -> Vec<(String, Value)> {
    let numbered = |(i, v): (usize, &Value)| (format!("[{i}]"), v.clone());
    match v {
        Value::List(l) => l.iter().enumerate().take(most).map(numbered).collect(),
        Value::Set(s) => s.iter().enumerate().take(most).map(numbered).collect(),
        Value::Map(m) => m.iter().take(most).map(|(k, v)| (format!("[{}]", written(k, types)), v.clone())).collect(),
        Value::Obj(o) => {
            let fields = types.get(o.ty as usize).filter(|t| !t.is_enum).map(|t| &t.fields);
            let name = |i: usize| fields.and_then(|f| f.get(i)).cloned().unwrap_or(format!("[{i}]"));
            o.fields.iter().enumerate().map(|(i, v)| (name(i), v.clone())).collect()
        }
        _ => vec![],
    }
}

/// `name`, `name.field`, `name[3]` and longer paths. Never runs code of the program.
fn look(text: &str, locals: &[(String, Value)], types: &[TypeInfo]) -> Option<Value> {
    let text = text.trim();
    let end = text.find(['.', '[']).unwrap_or(text.len());
    let mut v = locals.iter().find(|l| l.0 == text[..end])?.1.clone();
    let mut rest = &text[end..];
    while !rest.is_empty() {
        let name = if let Some(r) = rest.strip_prefix('.') {
            let end = r.find(['.', '[']).unwrap_or(r.len());
            rest = &r[end..];
            r[..end].to_string()
        } else {
            let end = rest.find(']')? + 1;
            let part = rest.get(..end)?;
            rest = &rest[end..];
            part.to_string()
        };
        v = children(&v, types, usize::MAX).into_iter().find(|c| c.0 == name)?.1;
    }
    Some(v)
}

impl Remote for Link {
    fn busy(&self) -> bool {
        self.any.load(Ordering::Relaxed)
    }
    fn wants(&self, file: usize, line: usize) -> bool {
        self.pause.load(Ordering::Relaxed) || clean(self.points.read()).contains(&(file, line))
    }
    fn stopped(&self, thread: usize, why: &str, at: &Stopped, types: &[TypeInfo]) -> Option<Mode> {
        let turn = clean(self.turn.lock());
        // Questions about an earlier stop have no answer any more.
        while turn.try_recv().is_ok() {}
        let paused = self.pause.swap(false, Ordering::Relaxed);
        self.any.store(!clean(self.points.read()).is_empty(), Ordering::Relaxed);
        let (reason, text) = match why {
            "breakpoint" if paused => ("pause", ""),
            "breakpoint" | "step" => (why, ""),
            m => ("exception", m),
        };
        let frame = |(name, span): &(String, softreed::diag::Span)| {
            let (line, column) = self.program.src.line_col(*span);
            let file = &self.files[span.file as usize];
            json!({"name": name, "file": file.as_ref().map(|f| f.to_string_lossy()), "shown": self.program.src.files[span.file as usize].name, "line": line, "column": column})
        };
        let frames: Vec<J> = at.trace.iter().take(MAX_ITEMS).map(frame).collect();
        self.send(&json!({"type": "stopped", "thread": thread, "reason": reason, "text": text, "frames": frames}));
        let mut open: Vec<Value> = vec![];
        let none = vec![];
        loop {
            let m = turn.recv().ok()?;
            let locals = at.locals.get(m["frame"].as_u64().unwrap_or(0) as usize).unwrap_or(&none);
            let items: Vec<J> = match m["do"].as_str()? {
                "go" => {
                    return Some(match m["how"].as_str()? {
                        "step" => Mode::Step,
                        "over" => Mode::Over(at.trace.len()),
                        "out" => Mode::Over(at.trace.len().saturating_sub(1)),
                        _ => Mode::Run,
                    })
                }
                "locals" => locals.iter().map(|(n, v)| item(n, v, types, &mut open)).collect(),
                "open" => {
                    let at = (m["ref"].as_u64().unwrap_or(0) as usize).wrapping_sub(1);
                    let v = open.get(at).cloned().unwrap_or(Value::Unit);
                    children(&v, types, MAX_ITEMS).iter().map(|(n, v)| item(n, v, types, &mut open)).collect()
                }
                "look" => {
                    let name = m["text"].as_str().unwrap_or("");
                    look(name, locals, types).iter().map(|v| item(name, v, types, &mut open)).collect()
                }
                _ => vec![],
            };
            self.send(&json!({"type": "items", "id": m["id"], "items": items}));
        }
    }
}

// ---- between the editor and the program ----

enum From {
    Editor(J),
    EditorGone,
    /// The program is there, and this is how to talk to it.
    Program(TcpStream),
    Message(J),
    Output(&'static str, String),
    Ended(i32),
    /// One of the two outputs is closed.
    Quiet,
}

struct Adapter<W: Write> {
    out: W,
    seq: u64,
    tell: Sender<From>,
    word: String,
    port: u16,
    /// Lines and columns may start at 0 in some editors.
    first_line: i64,
    first_column: i64,
    terminal: bool,
    launch: J,
    program: Option<TcpStream>,
    child: Option<std::process::Child>,
    frames: Vec<J>,
    thread: u64,
    threads: BTreeSet<u64>,
    /// Requests of the editor that the program must answer: our number -> the request.
    waiting: Vec<(u64, J)>,
    /// Outputs that may still hold text, and how the program ended.
    pipes: usize,
    code: Option<i32>,
    done: bool,
}

pub fn run(input: impl Read + Send + 'static, out: impl Write) -> i32 {
    let (tell, hear) = channel();
    let Ok(listener) = TcpListener::bind(("127.0.0.1", 0)) else { return 1 };
    let port = listener.local_addr().map_or(0, |a| a.port());
    let Ok(word) = secret() else { return 1 };
    let (own, expect) = (tell.clone(), word.clone());
    std::thread::spawn(move || accept(&listener, &expect, &own));
    let own = tell.clone();
    std::thread::spawn(move || {
        let mut input = BufReader::new(input);
        while let Some(m) = lsp::read(&mut input) {
            if own.send(From::Editor(m)).is_err() {
                return;
            }
        }
        own.send(From::EditorGone).ok();
    });
    let mut a = Adapter {
        out,
        seq: 0,
        tell,
        word,
        port,
        first_line: 1,
        first_column: 1,
        terminal: false,
        launch: J::Null,
        program: None,
        child: None,
        frames: vec![],
        thread: 1,
        threads: BTreeSet::from([1]),
        waiting: vec![],
        pipes: 0,
        code: None,
        done: false,
    };
    while let Ok(m) = hear.recv() {
        let go_on = match m {
            From::Editor(m) => a.request(&m),
            From::EditorGone => false,
            From::Program(s) => {
                a.program = Some(s);
                a.event("initialized", json!({}));
                true
            }
            From::Message(m) => a.from_program(&m),
            From::Output(kind, text) => {
                a.event("output", json!({"category": kind, "output": text}));
                true
            }
            From::Ended(code) => {
                a.code = a.code.or(Some(code));
                a.finish_quiet();
                true
            }
            From::Quiet => {
                a.pipes -= 1;
                a.finish_quiet();
                true
            }
        };
        if !go_on {
            break;
        }
    }
    // Closing the connection ends the program too, also in a terminal.
    if let Some(c) = &mut a.child {
        c.kill().ok();
        c.wait().ok();
    }
    0
}

fn secret() -> Result<String, ()> {
    let mut b = [0u8; 24];
    getrandom::fill(&mut b).map_err(|_| ())?;
    Ok(b.iter().map(|b| format!("{b:02x}")).collect())
}

/// Takes connections until the right program came, and later its last message.
fn accept(listener: &TcpListener, word: &str, tell: &Sender<From>) {
    for s in listener.incoming().filter_map(Result::ok) {
        let (word, tell) = (word.to_string(), tell.clone());
        std::thread::spawn(move || {
            s.set_read_timeout(Some(Duration::from_secs(5))).ok();
            let Ok(own) = s.try_clone() else { return };
            let mut r = BufReader::new(own);
            let Some(m) = read_line(&mut r).filter(|m| m["word"] == word.as_str()) else { return };
            if m["type"] == "ended" {
                tell.send(From::Ended(m["code"].as_i64().unwrap_or(0) as i32)).ok();
                return;
            }
            s.set_read_timeout(None).ok();
            if tell.send(From::Program(s)).is_err() {
                return;
            }
            while let Some(m) = read_line(&mut r) {
                if tell.send(From::Message(m)).is_err() {
                    return;
                }
            }
            // If it ended by itself, `ended` was faster or comes now; this is for a crash.
            std::thread::sleep(Duration::from_millis(500));
            tell.send(From::Ended(1)).ok();
        });
    }
}

impl<W: Write> Adapter<W> {
    fn write(&mut self, mut m: J) {
        self.seq += 1;
        m["seq"] = json!(self.seq);
        lsp::write(&mut self.out, &m);
    }
    fn event(&mut self, name: &str, body: J) {
        self.write(json!({"type": "event", "event": name, "body": body}));
    }
    fn answer(&mut self, to: &J, body: J) {
        self.write(json!({"type": "response", "request_seq": to["seq"], "command": to["command"], "success": true, "body": body}));
    }
    fn refuse(&mut self, to: &J, why: &str) {
        let body = json!({"error": {"id": 1, "format": why.replace(['{', '}'], ""), "showUser": true}});
        self.write(
            json!({"type": "response", "request_seq": to["seq"], "command": to["command"], "success": false, "message": why, "body": body}),
        );
    }
    fn tell_program(&mut self, m: &J) {
        if let Some(p) = &mut self.program {
            writeln!(p, "{m}").ok();
        }
    }
    /// The program answers later; `from_program` finds the request again.
    fn ask_program(&mut self, request: &J, mut m: J) {
        if self.program.is_none() {
            return self.refuse(request, "the program is not running");
        }
        self.seq += 1;
        m["id"] = json!(self.seq);
        self.waiting.push((self.seq, request.clone()));
        self.tell_program(&m);
    }
    /// The last lines of the program come before its end.
    fn finish_quiet(&mut self) {
        if let (Some(code), 0) = (self.code, self.pipes) {
            self.finish(code);
        }
    }
    fn finish(&mut self, code: i32) {
        if !std::mem::replace(&mut self.done, true) {
            self.event("exited", json!({"exitCode": code}));
            self.event("terminated", json!({}));
        }
    }

    fn request(&mut self, m: &J) -> bool {
        if m["type"] == "response" {
            if m["command"] == "runInTerminal" && m["success"] == false {
                self.event("output", json!({"category": "stderr", "output": "the terminal could not be opened\n"}));
                self.finish(1);
            }
            return true;
        }
        let a = &m["arguments"];
        match m["command"].as_str().unwrap_or("") {
            "initialize" => {
                self.first_line = i64::from(a["linesStartAt1"] != false);
                self.first_column = i64::from(a["columnsStartAt1"] != false);
                self.terminal = a["supportsRunInTerminalRequest"] == true;
                self.answer(m, json!({"supportsConfigurationDoneRequest": true, "supportsEvaluateForHovers": true, "supportsTerminateRequest": true}));
            }
            "launch" => match self.start(a) {
                Ok(()) => self.answer(m, json!({})),
                Err(e) => self.refuse(m, &e),
            },
            "setBreakpoints" => {
                let lines: Vec<i64> =
                    a["breakpoints"].as_array().into_iter().flatten().map(|b| b["line"].as_i64().unwrap_or(0) + 1 - self.first_line).collect();
                self.ask_program(m, json!({"do": "points", "file": a["source"]["path"], "lines": lines}));
            }
            "setExceptionBreakpoints" => self.answer(m, json!({})),
            "configurationDone" => {
                let entry = self.launch["stopOnEntry"] == true;
                self.tell_program(&json!({"do": "start", "entry": entry}));
                self.answer(m, json!({}));
            }
            "threads" => {
                let name = |t: &u64| if *t == 1 { "main".to_string() } else { format!("task or request {t}") };
                let all: Vec<J> = self.threads.iter().map(|t| json!({"id": t, "name": name(t)})).collect();
                self.answer(m, json!({"threads": all}));
            }
            "stackTrace" => {
                let (line, column) = (1 - self.first_line, 1 - self.first_column);
                let from = a["startFrame"].as_u64().unwrap_or(0) as usize;
                let most = a["levels"].as_u64().filter(|n| *n > 0).unwrap_or(1000) as usize;
                let own = a["threadId"].as_u64() == Some(self.thread);
                let frame = |(i, f): (usize, &J)| {
                    let name = f["shown"].as_str().unwrap_or("").rsplit(['/', '\\']).next().unwrap_or("").to_string();
                    let source = f["file"].as_str().map(|p| json!({"name": name, "path": p}));
                    json!({"id": i + 1, "name": f["name"], "source": source, "line": f["line"].as_i64().unwrap_or(1) - line, "column": f["column"].as_i64().unwrap_or(1) - column})
                };
                let frames: Vec<J> = self.frames.iter().enumerate().skip(from).take(if own { most } else { 0 }).map(frame).collect();
                self.answer(m, json!({"stackFrames": frames, "totalFrames": if own { self.frames.len() } else { 0 }}));
            }
            // Numbers up to 1,000,000 are frames, higher ones are values that can be opened.
            "scopes" => self.answer(m, json!({"scopes": [{"name": "Values", "presentationHint": "locals", "variablesReference": a["frameId"], "expensive": false}]})),
            "variables" => match a["variablesReference"].as_u64().unwrap_or(0) {
                n if n > VALUES => self.ask_program(m, json!({"do": "open", "ref": n - VALUES})),
                n => self.ask_program(m, json!({"do": "locals", "frame": n.saturating_sub(1)})),
            },
            "evaluate" => {
                let frame = a["frameId"].as_u64().unwrap_or(1).saturating_sub(1);
                self.ask_program(m, json!({"do": "look", "text": a["expression"], "frame": frame}));
            }
            c @ ("continue" | "next" | "stepIn" | "stepOut") => {
                let how = [("continue", "run"), ("next", "over"), ("stepIn", "step"), ("stepOut", "out")];
                let how = how.iter().find(|h| h.0 == c).map_or("run", |h| h.1);
                self.frames.clear();
                self.tell_program(&json!({"do": "go", "how": how}));
                self.answer(m, json!({"allThreadsContinued": false}));
            }
            "pause" => {
                self.tell_program(&json!({"do": "pause"}));
                self.answer(m, json!({}));
            }
            "terminate" | "disconnect" => {
                if let Some(p) = self.program.take() {
                    p.shutdown(std::net::Shutdown::Both).ok();
                }
                if let Some(c) = &mut self.child {
                    c.kill().ok();
                }
                self.answer(m, json!({}));
                if m["command"] == "disconnect" {
                    return false;
                }
                self.finish(1);
            }
            c => {
                let why = format!("`{c}` is not supported");
                self.refuse(m, &why);
            }
        }
        true
    }

    /// {program?, cwd?, args?, permissions?, stopOnEntry?, console?}
    fn start(&mut self, a: &J) -> Result<(), String> {
        self.launch = a.clone();
        let list = |j: &J| j.as_array().into_iter().flatten().filter_map(|v| v.as_str().map(String::from)).collect::<Vec<_>>();
        let cwd = a["cwd"].as_str().map_or_else(|| std::env::current_dir().unwrap_or_default(), PathBuf::from);
        let file = a["program"].as_str().filter(|p| !p.is_empty());
        let permissions = list(&a["permissions"]);
        if let Some(p) = permissions.iter().find(|p| !p.starts_with("--allow-")) {
            return Err(format!("`{p}` is not a permission; write for example --allow-read=data"));
        }
        let reed = std::env::current_exe().map_err(|e| e.to_string())?;
        // Mistakes in the program show here, not after a wait for it.
        let mut check = Command::new(&reed);
        check.arg("check").args(file.map(PathBuf::from).or_else(|| Some(cwd.join("src").join("main.reed")))).current_dir(&cwd);
        let o = check.stdin(Stdio::null()).output().map_err(|e| format!("cannot start reed: {e}"))?;
        if !o.status.success() {
            self.event("output", json!({"category": "stderr", "output": String::from_utf8_lossy(&o.stderr)}));
            return Err("the program has errors; the debug console shows them".into());
        }
        let mut args = vec!["run".to_string(), "--debug-connect".into()];
        args.extend(permissions);
        args.extend(file.map(String::from));
        args.extend(list(&a["args"]));
        let connect = format!("{}:{}", self.port, self.word);
        if self.terminal && a["console"] != "internalConsole" {
            let all: Vec<String> = [vec![reed.to_string_lossy().into_owned()], args].concat();
            self.write(json!({"type": "request", "command": "runInTerminal", "arguments": {"kind": "integrated", "title": "SoftReed", "cwd": cwd, "args": all, "env": {ENV: connect}}}));
            return Ok(());
        }
        let mut child = Command::new(reed);
        child.args(args).current_dir(cwd).env(ENV, connect).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = child.spawn().map_err(|e| format!("cannot start reed: {e}"))?;
        let pipes: [(&'static str, Option<Box<dyn Read + Send>>); 2] =
            [("stdout", child.stdout.take().map(|p| Box::new(p) as _)), ("stderr", child.stderr.take().map(|p| Box::new(p) as _))];
        for (kind, pipe) in pipes {
            let (tell, Some(pipe)) = (self.tell.clone(), pipe) else { continue };
            self.pipes += 1;
            std::thread::spawn(move || {
                let mut r = BufReader::new(pipe);
                let mut line = vec![];
                while matches!(r.read_until(b'\n', &mut line), Ok(n) if n > 0) {
                    tell.send(From::Output(kind, String::from_utf8_lossy(&line).into_owned())).ok();
                    line.clear();
                }
                tell.send(From::Quiet).ok();
            });
        }
        self.child = Some(child);
        Ok(())
    }

    fn from_program(&mut self, m: &J) -> bool {
        match m["type"].as_str() {
            Some("stopped") => {
                self.frames = m["frames"].as_array().cloned().unwrap_or_default();
                self.thread = m["thread"].as_u64().unwrap_or(1);
                self.threads.insert(self.thread);
                let reason =
                    if m["reason"] == "step" && self.launch["stopOnEntry"].take() == true { json!("entry") } else { m["reason"].clone() };
                self.event("stopped", json!({"reason": reason, "threadId": self.thread, "text": m["text"], "description": m["text"], "allThreadsStopped": false}));
            }
            Some("points" | "items") => {
                let Some(i) = self.waiting.iter().position(|w| Some(w.0) == m["id"].as_u64()) else { return true };
                let (_, to) = self.waiting.swap_remove(i);
                if m["type"] == "points" {
                    let shift = 1 - self.first_line;
                    let asked = to["arguments"]["breakpoints"].as_array().map_or(0, Vec::len);
                    let points: Vec<J> = (0..asked)
                        .map(|i| match m["lines"][i].as_i64() {
                            Some(l) => json!({"verified": true, "line": l - shift}),
                            None => json!({"verified": false, "message": "the running program has no statement here"}),
                        })
                        .collect();
                    self.answer(&to, json!({"breakpoints": points}));
                    return true;
                }
                let number = |i: &J| i["ref"].as_u64().filter(|r| *r > 0).map_or(0, |r| r + VALUES);
                let items = m["items"].as_array().cloned().unwrap_or_default();
                if to["command"] == "evaluate" {
                    match items.first() {
                        Some(i) => self.answer(&to, json!({"result": i["value"], "variablesReference": number(i)})),
                        None => self.refuse(&to, "only names of values, with .field or [number]"),
                    }
                } else {
                    let all: Vec<J> =
                        items.iter().map(|i| json!({"name": i["name"], "value": i["value"], "variablesReference": number(i)})).collect();
                    self.answer(&to, json!({"variables": all}));
                }
            }
            _ => {}
        }
        true
    }
}

const VALUES: u64 = 1_000_000;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_into_values() {
        let v = Value::list(vec![Value::Int(1), Value::list(vec![Value::str("a.b"), Value::Int(3)])]);
        let locals = [("x".to_string(), v)];
        let show = |t: &str| look(t, &locals, &[]).map(|v| written(&v, &[]));
        assert_eq!(show(" x[1][0] ").as_deref(), Some("\"a.b\""));
        assert_eq!(show("x").as_deref(), Some("[1, [\"a.b\", 3]]"));
        for bad in ["y", "x[2]", "x[", "x.", "x.a", "x[1", "", "x[1]]", "[", ".", "x[é]"] {
            assert_eq!(show(bad), None, "{bad}");
        }
    }
}
