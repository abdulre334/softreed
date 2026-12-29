//! Stops a program between two statements and shows its values: in the terminal
//! (`reed run --break=LINE`), or to an editor through a [`Remote`].
use crate::codegen::Op;
use crate::diag::{Sources, Span};
use crate::hir::TypeInfo;
use crate::natives::Program;
use crate::value::Value;
use std::io::{BufRead, Write};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    /// To the next breakpoint
    Run,
    /// To the next statement
    Step,
    /// To the next statement of this function or of its callers
    Over(usize),
}

/// Somebody outside of this process who watches the program. Tasks and requests run on
/// other threads and share it.
pub trait Remote: Send + Sync {
    /// Is there anything to look for? Asked before every statement, so it must be quick.
    fn busy(&self) -> bool;
    fn wants(&self, file: usize, line: usize) -> bool;
    /// Talks until the program may go on. `None` ends it.
    fn stopped(&self, thread: usize, why: &str, at: &Stopped, types: &[TypeInfo]) -> Option<Mode>;
}

#[derive(Clone)]
pub struct Debugger {
    /// (file number, line)
    points: Vec<(usize, usize)>,
    mode: Mode,
    last: String,
    remote: Option<Arc<dyn Remote>>,
    thread: usize,
}

/// One place where the program can stop.
pub struct Stopped {
    pub span: Span,
    /// (function, line), innermost first
    pub trace: Vec<(String, Span)>,
    /// The values of each of them that have one already.
    pub locals: Vec<Vec<(String, Value)>>,
}

/// As a program would write it: text in quotes.
pub fn written(v: &Value, types: &[TypeInfo]) -> String {
    let s = Value::list(vec![v.clone()]).show(types);
    s[1..s.len() - 1].to_string()
}

impl Debugger {
    /// Each point is `LINE` or `FILE:LINE`. Without any, it stops at the first statement.
    pub fn new(program: &Program, points: &[String]) -> Result<Debugger, String> {
        let mut lines: Vec<(usize, usize)> = vec![];
        for f in &program.code.funcs {
            for (op, span) in f.code.iter().zip(&f.spans) {
                if *op == Op::Pause {
                    lines.push((span.file as usize, program.src.line_col(*span).0));
                }
            }
        }
        let mut found = vec![];
        for p in points {
            let (file, line) = p.rsplit_once(':').unwrap_or(("", p));
            let line: usize = line.parse().map_err(|_| format!("`{p}` is not a line; write --break=12 or --break=main.reed:12"))?;
            let fits = |i: usize| {
                let name = program.src.files[i].name.replace('\\', "/");
                // File 0 is the core library, file 1 the program itself.
                if file.is_empty() {
                    i == 1
                } else {
                    name == file || name.ends_with(&format!("/{file}"))
                }
            };
            let at = lines.iter().filter(|l| fits(l.0) && l.1 >= line).min_by_key(|l| l.1);
            found.push(*at.ok_or(format!("there is no statement at `{p}`"))?);
        }
        Ok(Debugger {
            mode: if points.is_empty() { Mode::Step } else { Mode::Run },
            points: found,
            last: "s".into(),
            remote: None,
            thread: 1,
        })
    }

    pub fn remote(remote: Arc<dyn Remote>, first: Mode) -> Debugger {
        Debugger { mode: first, points: vec![], last: String::new(), remote: Some(remote), thread: 1 }
    }

    /// The same watcher for another thread. The terminal can only follow one.
    pub fn child(&self) -> Option<Debugger> {
        static NEXT: AtomicUsize = AtomicUsize::new(2);
        let mut d = Debugger::remote(self.remote.clone()?, Mode::Run);
        d.thread = NEXT.fetch_add(1, Ordering::Relaxed);
        Some(d)
    }

    pub fn is_remote(&self) -> bool {
        self.remote.is_some()
    }

    pub fn wants(&self, src: &Sources, span: Span, depth: usize) -> bool {
        if let (Mode::Run, Some(r)) = (self.mode, &self.remote) {
            return r.busy() && r.wants(span.file as usize, src.line_col(span).0);
        }
        match self.mode {
            Mode::Step => true,
            Mode::Over(d) if depth <= d => true,
            _ => {
                let line = src.line_col(span).0;
                self.points.contains(&(span.file as usize, line)) || self.remote.as_ref().is_some_and(|r| r.wants(span.file as usize, line))
            }
        }
    }

    /// Talks to the person. `false` ends the program.
    pub fn talk(&mut self, src: &Sources, types: &[TypeInfo], why: &str, s: &Stopped) -> bool {
        if let Some(r) = &self.remote {
            let why = if !why.is_empty() {
                why
            } else if self.mode == Mode::Run {
                "breakpoint"
            } else {
                "step"
            };
            let Some(mode) = r.stopped(self.thread, why, s, types) else { return false };
            self.mode = mode;
            return true;
        }
        let none = vec![];
        let locals = s.locals.first().unwrap_or(&none);
        let (line, _) = src.line_col(s.span);
        let text = src.files[s.span.file as usize].text.lines().nth(line - 1).unwrap_or("").trim_end();
        eprintln!("{}\n{line:>5} | {text}", src.location(s.span));
        loop {
            eprint!("(debug) ");
            std::io::stderr().flush().ok();
            let mut answer = String::new();
            if !matches!(std::io::stdin().lock().read_line(&mut answer), Ok(n) if n > 0) {
                return false;
            }
            let answer = answer.trim();
            let answer = if answer.is_empty() { self.last.clone() } else { answer.to_string() };
            self.last.clone_from(&answer);
            match answer.as_str() {
                "c" | "continue" => self.mode = Mode::Run,
                "s" | "step" => self.mode = Mode::Step,
                "n" | "next" => self.mode = Mode::Over(s.trace.len()),
                "o" | "out" => self.mode = Mode::Over(s.trace.len().saturating_sub(1)),
                "v" | "values" => {
                    for (n, v) in locals {
                        eprintln!("  {n} = {}", written(v, types));
                    }
                    if locals.is_empty() {
                        eprintln!("  (no values here yet)");
                    }
                    continue;
                }
                "w" | "where" => {
                    for (n, at) in &s.trace {
                        eprintln!("  at {} in {n}", src.location(*at));
                    }
                    continue;
                }
                "q" | "quit" => return false,
                name => {
                    match locals.iter().find(|l| l.0 == name) {
                        Some((n, v)) => eprintln!("  {n} = {}", written(v, types)),
                        None => eprintln!(
                            "  v values, w where, s step, n next (over calls), o out, c continue, q quit,\n  or the name of a value; Enter repeats"
                        ),
                    }
                    continue;
                }
            }
            return true;
        }
    }
}
