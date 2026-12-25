//! The interactive prompt. All accepted input is kept as one growing script; each new
//! line compiles that script again but runs only the new statements.
use crate::ast::Stmt;
use crate::check::Mode;
use crate::codegen::Code;
use crate::diag::Sources;
use crate::driver::{compile, parse, render_trap, Root, Unit};
use crate::natives::{Host, Perms};
use crate::value::{Obj, Value};
use crate::vm::{Trap, Vm};
use std::collections::HashMap;
use std::io::{BufRead, IsTerminal, Write};
use std::rc::Rc;

#[derive(Default)]
pub struct Session {
    text: String,
    done: usize,
    locals: Vec<Value>,
    last: Option<Keys>,
}

/// Names that stay the same when the program grows, unlike the numbers in `Code`.
struct Keys {
    funcs: Vec<String>,
    types: Vec<String>,
}

impl Keys {
    fn new(code: &Code, src: &Sources) -> Keys {
        let file = |f: u32| src.files.get(f as usize).map_or("", |f| f.name.as_str());
        Keys {
            funcs: code
                .funcs
                .iter()
                .map(|f| {
                    let s = f.spans.last().copied().unwrap_or_default();
                    format!("{}:{}:{}", file(s.file), s.start, f.name)
                })
                .collect(),
            types: code
                .types
                .iter()
                .enumerate()
                .map(|(i, t)| {
                    // Two modules may use the same type name; their order never changes.
                    let n = code.types[..i].iter().filter(|u| u.name == t.name).count();
                    format!("{}:{n}", t.name)
                })
                .collect(),
        }
    }
}

/// Renumbers functions and types inside a saved value.
fn renumber(v: &Value, funcs: &[u32], types: &[u32]) -> Value {
    let all = |v: &[Value]| v.iter().map(|x| renumber(x, funcs, types)).collect::<Vec<_>>();
    match v {
        Value::Tag(t, g) => Value::Tag(types[*t as usize], *g),
        Value::Obj(o) => Value::Obj(Rc::new(Obj { ty: types[o.ty as usize], tag: o.tag, fields: all(&o.fields) })),
        Value::Fn(o) => Value::Fn(Rc::new(Obj { ty: funcs[o.ty as usize], tag: 0, fields: all(&o.fields) })),
        Value::List(l) => Value::list(all(l)),
        Value::Set(s) => Value::Set(Rc::new(s.iter().map(|x| renumber(x, funcs, types)).collect())),
        Value::Map(m) => Value::Map(Rc::new(m.iter().map(|(k, v)| (renumber(k, funcs, types), renumber(v, funcs, types))).collect())),
        v => v.clone(),
    }
}

pub enum Reply {
    Done,
    /// The input ends inside a bracket: read another line.
    More,
    Error(String),
    Exit(i32),
}

impl Session {
    pub fn eval(&mut self, input: &str, host: &mut Host) -> Reply {
        let mut own = Sources::default();
        let ast = match parse(&mut own, "input", input) {
            Ok(a) => a,
            Err(d) if d[0].msg.starts_with("this `") && d[0].msg.ends_with("is never closed") => return Reply::More,
            Err(d) => return Reply::Error(d.iter().map(|d| own.render(d)).collect()),
        };
        if ast.fns.iter().any(|f| f.name.name == "main") {
            return Reply::Error("error: `main` has no meaning here; just call your functions\n".into());
        }
        // Show the value of a final expression.
        let mut tries = vec![];
        if let Some(Stmt::Expr(e)) = ast.script.last() {
            let (a, b) = (e.span.start as usize, e.span.end as usize);
            tries.push(format!("{}repl_show({}){}", &input[..a], &input[a..b], &input[b..]));
        }
        tries.push(input.to_string());
        let mut error = String::new();
        for text in tries {
            let all = format!("{}{text}\n", self.text);
            let mut src = Sources::default();
            let unit = Unit { name: "input", module: "input", text: &all, root: Root::None, mode: Mode { repl: true, ..Mode::default() } };
            let code = match compile(&mut src, &unit) {
                Ok((c, _)) => c,
                Err(ds) => {
                    error = ds.iter().map(|d| src.render(d)).collect();
                    continue;
                }
            };
            return self.run(all, &src, &code, host);
        }
        Reply::Error(error)
    }

    fn run(&mut self, all: String, src: &Sources, code: &Code, host: &mut Host) -> Reply {
        let keys = Keys::new(code, src);
        if let Some(old) = &self.last {
            let index = |old: &[String], new: &[String]| -> Vec<u32> {
                let at: HashMap<&str, u32> = new.iter().enumerate().map(|(i, k)| (k.as_str(), i as u32)).collect();
                old.iter().map(|k| at.get(k.as_str()).copied().unwrap_or(0)).collect()
            };
            let (f, t) = (index(&old.funcs, &keys.funcs), index(&old.types, &keys.types));
            for v in &mut self.locals {
                *v = renumber(v, &f, &t);
            }
        }
        self.last = Some(keys);
        let start = code.entry_marks.get(self.done).copied().unwrap_or(0);
        let entry = code.entry.expect("the prompt always has an entry");
        let mut vm = Vm::new(code, host);
        match vm.init().and_then(|()| vm.resume(entry, start, self.locals.clone())) {
            Ok((v, locals)) => {
                self.locals = locals;
                self.done = code.entry_marks.len().saturating_sub(1);
                self.text = all;
                if v.tag() == 1 {
                    return Reply::Error(format!("stopped by `?`: {}\n", v.show(&code.types)));
                }
                Reply::Done
            }
            Err(Trap::Exit(c)) => Reply::Exit(c),
            Err(Trap::Panic(m, t)) => {
                // Nothing of this input is kept, so the variables are as before.
                self.last = Some(Keys::new(code, src));
                Reply::Error(render_trap(src, &m, &t))
            }
        }
    }
}

pub fn run() -> i32 {
    let mut host = Host::new(Perms::default(), vec![], true);
    let tty = std::io::stdin().is_terminal();
    if tty {
        println!("{} {} - type an expression, or :help", crate::LANG, env!("CARGO_PKG_VERSION"));
    }
    let mut session = Session::default();
    let mut pending = String::new();
    loop {
        if tty {
            print!("{}", if pending.is_empty() { "> " } else { ". " });
            let _ = std::io::stdout().flush();
        }
        let mut line = String::new();
        match std::io::stdin().lock().read_line(&mut line) {
            Ok(0) => return 0,
            Err(e) => {
                eprintln!("error: cannot read input: {e}");
                return 1;
            }
            Ok(_) => {}
        }
        match line.trim() {
            ":quit" | ":q" => return 0,
            ":reset" => {
                session = Session::default();
                pending.clear();
                continue;
            }
            ":help" => {
                println!("Type code to run it; the value is shown.\n  :reset  forget everything\n  :quit   leave (or Ctrl+Z, Enter on Windows; Ctrl+D elsewhere)\nAn empty line gives up on an unfinished input.");
                continue;
            }
            "" if pending.is_empty() => continue,
            _ => {}
        }
        let give_up = line.trim().is_empty();
        pending += &line;
        let r = session.eval(pending.trim_end(), &mut host);
        let _ = host.flush();
        match r {
            Reply::More if give_up => println!("(input dropped: a bracket was never closed)"),
            Reply::More => continue,
            Reply::Done => {}
            Reply::Error(e) => eprint!("{e}"),
            Reply::Exit(c) => return c,
        }
        pending.clear();
    }
}
