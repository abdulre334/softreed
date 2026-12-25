//! `reed run --break=LINE`: stops a program between two statements and shows its values.
use crate::codegen::Op;
use crate::diag::{Sources, Span};
use crate::natives::Program;
use std::io::{BufRead, Write};

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    /// To the next breakpoint
    Run,
    /// To the next statement
    Step,
    /// To the next statement of this function or of its callers
    Over(usize),
}

pub struct Debugger {
    /// (file number, line)
    points: Vec<(usize, usize)>,
    mode: Mode,
    last: String,
}

/// One place where the program can stop.
pub struct Stopped {
    pub span: Span,
    /// (function, line), innermost first
    pub trace: Vec<(String, Span)>,
    pub locals: Vec<(String, String)>,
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
        Ok(Debugger { mode: if points.is_empty() { Mode::Step } else { Mode::Run }, points: found, last: "s".into() })
    }

    pub fn wants(&self, src: &Sources, span: Span, depth: usize) -> bool {
        match self.mode {
            Mode::Step => true,
            Mode::Over(d) if depth <= d => true,
            _ => {
                let line = src.line_col(span).0;
                self.points.contains(&(span.file as usize, line))
            }
        }
    }

    /// Talks to the person. `false` ends the program.
    pub fn talk(&mut self, src: &Sources, s: &Stopped) -> bool {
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
                    for (n, v) in &s.locals {
                        eprintln!("  {n} = {v}");
                    }
                    if s.locals.is_empty() {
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
                    match s.locals.iter().find(|l| l.0 == name) {
                        Some((n, v)) => eprintln!("  {n} = {v}"),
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
