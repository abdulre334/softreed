//! The virtual machine. Reed calls use heap frames, never the native stack, so deep
//! recursion in a program ends with a clear error instead of a crash.
use crate::ast::BinOp;
use crate::codegen::{Code, Op, Path, Step};
use crate::debug::{Debugger, Stopped};
use crate::diag::Span;
use crate::hir::{Each, Lit};
use crate::natives::{self, Host};
use crate::value::{Obj, Value};
use std::cmp::Ordering;
use std::mem::ManuallyDrop;
use std::rc::Rc;

pub const MAX_FRAMES: usize = 100_000;

#[derive(Debug)]
pub enum Trap {
    /// A bug in the program: message and calls, innermost first.
    Panic(String, Vec<(String, Span)>),
    Exit(i32),
}

/// What an instruction or native function may stop with.
pub enum Stop {
    Panic(String),
    Exit(i32),
}
impl From<String> for Stop {
    fn from(s: String) -> Stop {
        Stop::Panic(s)
    }
}
impl From<&str> for Stop {
    fn from(s: &str) -> Stop {
        Stop::Panic(s.into())
    }
}

#[derive(Clone, Copy)]
struct Frame {
    func: u32,
    ip: u32,
    base: u32,
    /// Called through a function value, which sits just below the arguments.
    by_value: bool,
}

/// Literals and constants, computed once.
#[derive(Clone)]
pub struct Ready(Rc<Vec<Value>>, Vec<Value>);

pub struct Vm<'a> {
    pub code: &'a Code,
    pub host: &'a mut Host,
    stack: Vec<Value>,
    frames: Vec<Frame>,
    /// The literals of the program, made once for each VM: threads share no values.
    consts: Rc<Vec<Value>>,
    globals: Vec<Value>,
}

const TOO_LONG: &str = "this text would be larger than 1 GB";
const OVERFLOW: &str = "the result does not fit in an Int (64-bit)";

fn arith_i(op: BinOp, a: i64, b: i64) -> Result<i64, Stop> {
    let r = match op {
        BinOp::Add => a.checked_add(b),
        BinOp::Sub => a.checked_sub(b),
        BinOp::Mul => a.checked_mul(b),
        _ if b == 0 => return Err("division by zero".into()),
        BinOp::Div => a.checked_div(b),
        _ => Some(a.wrapping_rem(b)),
    };
    r.ok_or_else(|| OVERFLOW.into())
}

#[inline(always)]
fn compare_i(op: BinOp, a: i64, b: i64) -> bool {
    match op {
        BinOp::Eq => a == b,
        BinOp::Ne => a != b,
        BinOp::Lt => a < b,
        BinOp::Le => a <= b,
        BinOp::Gt => a > b,
        _ => a >= b,
    }
}

fn compare(op: BinOp, o: Ordering) -> bool {
    match op {
        BinOp::Eq => o.is_eq(),
        BinOp::Ne => o.is_ne(),
        BinOp::Lt => o.is_lt(),
        BinOp::Le => o.is_le(),
        BinOp::Gt => o.is_gt(),
        _ => o.is_ge(),
    }
}

#[cold]
fn out_of_range(i: i64, len: usize) -> Stop {
    format!("index {i} is out of range for a list of {len} item(s)").into()
}

fn list_get(l: &Value, i: &Value) -> Result<Value, Stop> {
    let (Value::List(l), Value::Int(i)) = (l, i) else { return Err(internal()) };
    usize::try_from(*i).ok().and_then(|n| l.get(n)).map(Value::dup).ok_or_else(|| out_of_range(*i, l.len()))
}

/// The checker rules these out; reported instead of trusted.
#[cold]
fn internal() -> Stop {
    "internal error: wrong value type (please report this as a bug in the language)".into()
}

impl<'a> Vm<'a> {
    pub fn new(code: &'a Code, host: &'a mut Host) -> Vm<'a> {
        let consts = code
            .consts
            .iter()
            .map(|l| match l {
                Lit::Unit => Value::Unit,
                Lit::Bool(b) => Value::Bool(*b),
                Lit::Int(n) => Value::Int(*n),
                Lit::Float(f) => Value::Float(*f),
                Lit::Str(s) => Value::str(s.clone()),
            })
            .collect();
        host.shapes = code.shapes.clone();
        Vm { code, host, stack: vec![], frames: vec![], consts: Rc::new(consts), globals: vec![] }
    }

    /// Goes on with the literals and constants of an earlier VM of the same program.
    pub fn with(code: &'a Code, host: &'a mut Host, ready: Ready) -> Vm<'a> {
        Vm { code, host, stack: vec![], frames: vec![], consts: ready.0, globals: ready.1 }
    }
    pub fn ready(self) -> Ready {
        Ready(self.consts, self.globals)
    }

    /// Computes the constants. Call once before anything else.
    pub fn init(&mut self) -> Result<(), Trap> {
        for f in &self.code.globals {
            let v = self.call(*f)?;
            self.globals.push(v);
        }
        Ok(())
    }

    pub fn call(&mut self, func: u32) -> Result<Value, Trap> {
        self.resume(func, 0, vec![]).map(|r| r.0)
    }

    /// Calls a function value, for example one that a page kept from an earlier call.
    pub fn call_value(&mut self, f: &Value, mut args: Vec<Value>) -> Result<Value, Trap> {
        let Value::Fn(f) = f else { return Err(Trap::Panic("internal error: not a function".into(), vec![])) };
        let func = &self.code.funcs[f.ty as usize];
        args.resize(func.nslots as usize, Value::Unit);
        for ((_, inner), v) in func.captures.iter().zip(&f.fields) {
            args[*inner as usize] = v.clone();
        }
        self.resume(f.ty, 0, args).map(|r| r.0)
    }

    /// Runs `func` from instruction `ip` with the given locals; also returns the locals.
    /// Only the REPL starts anywhere but at 0.
    pub fn resume(&mut self, func: u32, ip: u32, mut locals: Vec<Value>) -> Result<(Value, Vec<Value>), Trap> {
        self.stack.clear();
        self.frames.clear();
        locals.resize(self.code.funcs[func as usize].nslots as usize, Value::Unit);
        let n = locals.len();
        self.stack = locals;
        self.frames.push(Frame { func, ip, base: 0, by_value: false });
        match self.run() {
            Ok(v) => {
                self.stack.truncate(n);
                Ok((v, std::mem::take(&mut self.stack)))
            }
            Err(mut stop) => {
                if let (Stop::Panic(m), Some(true)) = (&stop, self.host.debugger.as_ref().map(Debugger::is_remote)) {
                    // Everything is still there to look at. A task that was told to stop made no mistake.
                    if m != crate::task::STOPPED {
                        let m = m.clone();
                        if let Err(s) = self.pause(Some(&m)) {
                            stop = s;
                        }
                    }
                }
                let trace = self.trace();
                self.stack.clear();
                self.frames.clear();
                Err(match stop {
                    Stop::Exit(c) => Trap::Exit(c),
                    Stop::Panic(m) => Trap::Panic(m, trace),
                })
            }
        }
    }

    fn trace(&mut self) -> Vec<(String, Span)> {
        let mut out = std::mem::take(&mut self.host.deeper);
        for f in self.frames.iter().rev() {
            let func = &self.code.funcs[f.func as usize];
            // The library is not where the mistake is; show the caller.
            if !func.core {
                out.push((func.name.clone(), func.spans[(f.ip as usize).saturating_sub(1)]));
            }
        }
        out
    }

    /// The debugger may stop here, or must, with a message about a mistake.
    #[cold]
    fn pause(&mut self, problem: Option<&str>) -> Result<(), Stop> {
        let (Some(program), Some(mut d)) = (self.host.program.clone(), self.host.debugger.take()) else { return Ok(()) };
        let shown: Vec<Frame> = self.frames.iter().rev().filter(|f| !self.code.funcs[f.func as usize].core).copied().collect();
        let place = |f: &Frame| {
            let func = &self.code.funcs[f.func as usize];
            (func.name.clone(), func.spans[(f.ip as usize).saturating_sub(1)])
        };
        let mut go_on = true;
        // A step ends at the statement itself, also when that is inside of library code.
        let here = self.frames.last().map(place);
        if let (Some((_, span)), false) = (here, shown.is_empty()) {
            if problem.is_some() || d.wants(&program.src, span, shown.len()) {
                self.host.flush().ok();
                let values = |f: &Frame| {
                    let mut out: Vec<(String, Value)> = vec![];
                    for (i, name) in self.code.funcs[f.func as usize].names.iter().enumerate() {
                        // `()` is what a variable holds before its line has run.
                        match self.stack.get(f.base as usize + i) {
                            Some(v) if !name.is_empty() && !matches!(v, Value::Unit) => {
                                out.retain(|l| l.0 != *name);
                                out.push((name.clone(), v.clone()));
                            }
                            _ => {}
                        }
                    }
                    out
                };
                let at = Stopped { span, trace: shown.iter().map(place).collect(), locals: shown.iter().map(values).collect() };
                go_on = d.talk(&program.src, &self.code.types, problem.unwrap_or(""), &at);
            }
        }
        self.host.debugger = Some(d);
        if go_on {
            Ok(())
        } else {
            Err(Stop::Exit(1))
        }
    }

    fn pop(&mut self) -> Value {
        self.stack.pop().unwrap_or(Value::Unit)
    }

    /// Reads an Int or Bool off the stack without the cost of dropping a general value.
    #[inline(always)]
    fn pop_int(&mut self) -> Option<i64> {
        let v = ManuallyDrop::new(self.stack.pop());
        match &*v {
            Some(Value::Int(n)) => Some(*n),
            _ => None,
        }
    }
    #[inline(always)]
    fn pop_float(&mut self) -> Option<f64> {
        let v = ManuallyDrop::new(self.stack.pop());
        match &*v {
            Some(Value::Float(n)) => Some(*n),
            _ => None,
        }
    }
    #[inline(always)]
    fn pop_bool(&mut self) -> Option<bool> {
        let v = ManuallyDrop::new(self.stack.pop());
        match &*v {
            Some(Value::Bool(n)) => Some(*n),
            _ => None,
        }
    }
    #[inline(always)]
    fn shrink(&mut self, to: usize) {
        while self.stack.len() > to {
            self.pop().free();
        }
    }

    fn pop2(&mut self) -> (Value, Value) {
        let b = self.pop();
        (self.pop(), b)
    }

    fn burn(&mut self) -> Result<(), Stop> {
        self.host.fuel -= 1;
        // Rarely, because the clock and other threads are slow to ask.
        if self.host.fuel & 0xFFF == 0 {
            self.look_up()?;
        }
        self.memory()
    }

    /// After everything that can take much memory at once.
    #[inline(always)]
    fn memory(&mut self) -> Result<(), Stop> {
        if crate::memory::used() >= self.host.mark {
            return self.host.measure();
        }
        Ok(())
    }

    #[cold]
    fn look_up(&self) -> Result<(), Stop> {
        if self.host.fuel == 0 {
            return Err("the program ran out of its allowed steps".into());
        }
        if self.host.cancel.as_ref().is_some_and(|c| c.wanted()) {
            return Err(crate::task::STOPPED.into());
        }
        Ok(())
    }

    fn enter(&mut self, func: u32, by_value: bool) -> Result<(), Stop> {
        self.burn()?;
        if self.frames.len() >= MAX_FRAMES {
            return Err(format!("too many nested calls ({MAX_FRAMES}); is this recursion missing its end?").into());
        }
        let f = &self.code.funcs[func as usize];
        let base = self.stack.len() - f.nparams as usize;
        self.stack.resize(base + f.nslots as usize, Value::Unit);
        self.frames.push(Frame { func, ip: 0, base: base as u32, by_value });
        Ok(())
    }

    /// Runs `f` on the place a path points at. `create` allows a new key in the last map.
    /// The root is moved out meanwhile, so that the indexes can be read from the stack.
    #[inline(always)]
    fn at_place<T>(stack: &mut [Value], base: usize, p: &Path, create: bool, f: impl FnOnce(&mut Value) -> T) -> Result<T, Stop> {
        let mut root = std::mem::replace(&mut stack[base + p.slot as usize], Value::Unit);
        let r = Self::walk(stack, base, p, create, &mut root).map(f);
        stack[base + p.slot as usize].set(root);
        r
    }

    fn walk<'v>(stack: &[Value], base: usize, p: &Path, create: bool, root: &'v mut Value) -> Result<&'v mut Value, Stop> {
        let mut at = root;
        for (i, step) in p.steps.iter().enumerate() {
            at = match (step, at) {
                (Step::Field(f), Value::Obj(o)) => &mut Rc::make_mut(o).fields[*f as usize],
                (Step::List(t), Value::List(l)) => {
                    let Value::Int(k) = stack[base + *t as usize] else { return Err(internal()) };
                    let len = l.len();
                    match usize::try_from(k) {
                        Ok(k) if k < len => &mut Rc::make_mut(l)[k],
                        _ => return Err(out_of_range(k, len)),
                    }
                }
                (Step::Map(t), Value::Map(m)) => {
                    let key = &stack[base + *t as usize];
                    let new = !m.contains_key(key);
                    if new && !(create && i + 1 == p.steps.len()) {
                        return Err("this key is not in the map".into());
                    }
                    let m = Rc::make_mut(m);
                    if new {
                        m.insert(key.clone(), Value::Unit);
                    }
                    m.get_mut(key).ok_or_else(internal)?
                }
                _ => return Err(internal()),
            };
        }
        Ok(at)
    }

    fn run(&mut self) -> Result<Value, Stop> {
        let code = self.code;
        let bottom = self.frames.len();
        let mut fr = *self.frames.last().expect("a frame to run");
        let mut ops: &[Op] = &code.funcs[fr.func as usize].code;
        let mut base = fr.base as usize;
        let mut ip = fr.ip as usize;

        // Keep the instruction pointer in a local; write it back where a trace may be needed.
        macro_rules! save {
            () => {
                self.frames.last_mut().expect("a frame").ip = ip as u32
            };
        }
        macro_rules! check {
            ($e:expr) => {
                match $e {
                    Ok(v) => v,
                    Err(s) => {
                        save!();
                        return Err(s.into());
                    }
                }
            };
        }
        macro_rules! load_frame {
            () => {{
                fr = *self.frames.last().expect("a frame");
                ops = &code.funcs[fr.func as usize].code;
                base = fr.base as usize;
                ip = fr.ip as usize;
            }};
        }
        macro_rules! ints {
            () => {{
                let (Some(b), Some(a)) = (self.pop_int(), self.pop_int()) else { return Err(internal()) };
                (a, b)
            }};
        }
        macro_rules! ret {
            () => {{
                let v = self.pop();
                let f = &code.funcs[self.frames.last().expect("a frame").func as usize];
                if self.frames.len() == bottom {
                    return Ok(v);
                }
                if f.mut_params.is_empty() {
                    self.shrink(base - usize::from(fr.by_value));
                    self.stack.push(v);
                } else {
                    let back: Vec<Value> =
                        f.mut_params.iter().map(|p| std::mem::replace(&mut self.stack[base + *p as usize], Value::Unit)).collect();
                    self.stack.truncate(base);
                    self.stack.push(v);
                    self.stack.extend(back);
                }
                self.frames.pop();
                load_frame!();
            }};
        }

        loop {
            let op = ops[ip];
            ip += 1;
            match op {
                Op::Const(i) => self.stack.push(self.consts[i as usize].clone()),
                Op::Int(n) => self.stack.push(Value::Int(i64::from(n))),
                Op::Unit => self.stack.push(Value::Unit),
                Op::Load(i) => {
                    let v = self.stack[base + i as usize].dup();
                    self.stack.push(v);
                }
                Op::Store(i) => {
                    let v = self.pop();
                    self.stack[base + i as usize].set(v);
                }
                Op::TakeLocal(i) => {
                    let v = std::mem::replace(&mut self.stack[base + i as usize], Value::Unit);
                    self.stack.push(v);
                }
                Op::Pop => self.pop().free(),
                Op::Swap => {
                    let n = self.stack.len();
                    self.stack.swap(n - 1, n - 2);
                }
                Op::Global(i) => self.stack.push(self.globals[i as usize].clone()),
                Op::Closure(f) => {
                    let fields =
                        code.funcs[f as usize].captures.iter().map(|(outer, _)| self.stack[base + *outer as usize].clone()).collect();
                    self.stack.push(Value::Fn(Rc::new(Obj { ty: f, tag: 0, fields })));
                }
                Op::Call(f) => {
                    save!();
                    self.enter(f, false)?;
                    load_frame!();
                }
                Op::CallValue(argc) => {
                    save!();
                    let at = self.stack.len() - 1 - argc as usize;
                    let Value::Fn(f) = self.stack[at].clone() else { return Err(internal()) };
                    self.enter(f.ty, true)?;
                    load_frame!();
                    for ((_, inner), v) in code.funcs[f.ty as usize].captures.iter().zip(&f.fields) {
                        self.stack[base + *inner as usize] = v.clone();
                    }
                }
                Op::Pause => {
                    save!();
                    self.pause(None)?;
                }
                Op::CallTrait(row, argc) => {
                    save!();
                    let v = &self.stack[self.stack.len() - argc as usize];
                    let row = &code.dispatch[row as usize];
                    let f = match v {
                        Value::Native(_) => {
                            row.iter().find(|d| code.types[d.0 as usize].native && code.types[d.0 as usize].name == v.native_name())
                        }
                        v => row.iter().find(|d| Some(d.0) == v.type_number()),
                    };
                    let Some((_, f)) = f else { return Err(internal()) };
                    self.enter(*f, false)?;
                    load_frame!();
                }
                Op::Native(id, argc, any_mut) => {
                    let at = self.stack.len() - argc as usize;
                    let r = natives::get(id).1(self.host, &code.types, &mut self.stack[at..]);
                    check!(self.memory());
                    let v = check!(r);
                    if any_mut {
                        // Natives change only their first argument.
                        self.stack.truncate(at + 1);
                        self.stack.push(v);
                        self.stack.swap(at, at + 1);
                    } else {
                        self.stack.truncate(at);
                        self.stack.push(v);
                    }
                }
                Op::Ret => ret!(),
                Op::Make(i) => {
                    let (ty, tag, n) = code.makes[i as usize];
                    let fields = self.stack.split_off(self.stack.len() - n as usize);
                    self.stack.push(Value::make(ty, tag, fields));
                }
                Op::List(n) => {
                    let v = self.stack.split_off(self.stack.len() - n as usize);
                    self.stack.push(Value::list(v));
                }
                Op::Map(n) => {
                    let v = self.stack.split_off(self.stack.len() - 2 * n as usize);
                    let mut it = v.into_iter();
                    let mut m = std::collections::BTreeMap::new();
                    while let (Some(k), Some(v)) = (it.next(), it.next()) {
                        m.insert(k, v);
                    }
                    self.stack.push(Value::Map(Rc::new(m)));
                }
                Op::Interp(n) => {
                    let v = self.stack.split_off(self.stack.len() - n as usize);
                    let mut s = String::new();
                    for x in &v {
                        match x {
                            Value::Str(t) => s += t,
                            x => s += &x.show(&code.types),
                        }
                    }
                    check!(self.memory());
                    if s.len() > natives::MAX_LEN {
                        check!(Err(TOO_LONG));
                    }
                    self.stack.push(Value::str(s));
                }
                Op::Concat => {
                    let (Value::Str(mut a), Value::Str(b)) = self.pop2() else { return Err(internal()) };
                    if a.len() + b.len() > natives::MAX_LEN {
                        check!(Err(TOO_LONG));
                    }
                    if a.len() + b.len() > 1 << 20 && a.len() + b.len() > crate::memory::room() {
                        crate::memory::refuse();
                        check!(self.memory());
                    }
                    Rc::make_mut(&mut a).push_str(&b);
                    check!(self.memory());
                    self.stack.push(Value::Str(a));
                }
                Op::Field(i) => {
                    let Value::Obj(o) = self.pop() else { return Err(internal()) };
                    self.stack.push(o.fields[i as usize].clone());
                }
                Op::LoadField(s, i) => {
                    let Value::Obj(o) = &self.stack[base + s as usize] else { return Err(internal()) };
                    let v = o.fields[i as usize].dup();
                    self.stack.push(v);
                }
                Op::IndexList => {
                    let (l, i) = self.pop2();
                    let v = check!(list_get(&l, &i));
                    self.stack.push(v);
                }
                Op::IndexLocal(s) => {
                    let i = self.pop();
                    let v = check!(list_get(&self.stack[base + s as usize], &i));
                    self.stack.push(v);
                }
                Op::IndexMap => {
                    let (m, k) = self.pop2();
                    let Value::Map(m) = m else { return Err(internal()) };
                    let v = check!(m.get(&k).cloned().ok_or_else(|| format!("key {} is not in the map", quote(&k, code))));
                    self.stack.push(v);
                }
                Op::LoadPath(p) => {
                    let v = check!(Self::at_place(&mut self.stack, base, &code.paths[p as usize], false, |v| v.dup()));
                    self.stack.push(v);
                }
                Op::TakePath(p) => {
                    let v = check!(Self::at_place(&mut self.stack, base, &code.paths[p as usize], false, |v| std::mem::replace(
                        v,
                        Value::Unit
                    )));
                    self.stack.push(v);
                }
                Op::StorePath(p) => {
                    let v = self.pop();
                    check!(Self::at_place(&mut self.stack, base, &code.paths[p as usize], true, |place| place.set(v)));
                }
                Op::StoreItem(s, i) => {
                    let v = self.pop();
                    let Value::Int(k) = self.stack[base + i as usize] else { return Err(internal()) };
                    let Value::List(l) = &mut self.stack[base + s as usize] else { return Err(internal()) };
                    let len = l.len();
                    match usize::try_from(k) {
                        Ok(k) if k < len => Rc::make_mut(l)[k].set(v),
                        _ => check!(Err(out_of_range(k, len))),
                    }
                }
                Op::AddLocals(to, from) => {
                    let Value::Int(b) = self.stack[base + from as usize] else { return Err(internal()) };
                    let Value::Int(a) = &mut self.stack[base + to as usize] else { return Err(internal()) };
                    *a = check!(a.checked_add(b).ok_or(OVERFLOW));
                }
                Op::AddLocalConst(to, k) => {
                    let Value::Int(a) = &mut self.stack[base + to as usize] else { return Err(internal()) };
                    *a = check!(a.checked_add(i64::from(k)).ok_or(OVERFLOW));
                }
                Op::Jump(t) => {
                    ip = t as usize;
                    check!(self.burn());
                }
                Op::JumpIfFalse(t) => {
                    if self.pop_bool() == Some(false) {
                        ip = t as usize;
                    }
                }
                Op::JumpIfTrue(t) => {
                    if self.pop_bool() == Some(true) {
                        ip = t as usize;
                    }
                }
                Op::JumpIfTagNot(tag, t) => {
                    if self.pop().tag() != tag {
                        ip = t as usize;
                    }
                }
                Op::Unwrap(t) => {
                    if let Value::Obj(o) = self.pop() {
                        self.stack.push(o.fields[0].clone());
                        ip = t as usize;
                    }
                }
                Op::Try => match self.pop() {
                    Value::Obj(o) if o.tag == 0 => self.stack.push(o.fields[0].clone()),
                    v => {
                        self.stack.push(v);
                        ret!();
                    }
                },
                Op::Not => {
                    let Value::Bool(b) = self.pop() else { return Err(internal()) };
                    self.stack.push(Value::Bool(!b));
                }
                Op::NegI => {
                    let Value::Int(n) = self.pop() else { return Err(internal()) };
                    let r = check!(n.checked_neg().ok_or(OVERFLOW));
                    self.stack.push(Value::Int(r));
                }
                Op::NegF => {
                    let Value::Float(n) = self.pop() else { return Err(internal()) };
                    self.stack.push(Value::Float(-n));
                }
                Op::AddI => {
                    let (a, b) = ints!();
                    let r = check!(a.checked_add(b).ok_or(OVERFLOW));
                    self.stack.push(Value::Int(r));
                }
                Op::SubI => {
                    let (a, b) = ints!();
                    let r = check!(a.checked_sub(b).ok_or(OVERFLOW));
                    self.stack.push(Value::Int(r));
                }
                Op::AddConstI(k) => {
                    let Some(Value::Int(n)) = self.stack.last_mut() else { return Err(internal()) };
                    *n = check!(n.checked_add(i64::from(k)).ok_or(OVERFLOW));
                }
                Op::ArithI(op) => {
                    let (a, b) = ints!();
                    let r = check!(arith_i(op, a, b));
                    self.stack.push(Value::Int(r));
                }
                Op::ArithF(op) => {
                    let (Some(b), Some(a)) = (self.pop_float(), self.pop_float()) else { return Err(internal()) };
                    self.stack.push(Value::Float(match op {
                        BinOp::Add => a + b,
                        BinOp::Sub => a - b,
                        BinOp::Mul => a * b,
                        BinOp::Div => a / b,
                        _ => a % b,
                    }));
                }
                Op::LtI => {
                    let (a, b) = ints!();
                    self.stack.push(Value::Bool(a < b));
                }
                Op::CmpI(op) => {
                    let (a, b) = ints!();
                    self.stack.push(Value::Bool(compare_i(op, a, b)));
                }
                Op::JumpUnlessLocals(op, a, b, t) => {
                    let (Value::Int(a), Value::Int(b)) = (&self.stack[base + a as usize], &self.stack[base + b as usize]) else {
                        return Err(internal());
                    };
                    if !compare_i(op, *a, *b) {
                        ip = t as usize;
                    }
                }
                Op::JumpUnlessSmall(op, a, k, t) => {
                    let Value::Int(a) = self.stack[base + a as usize] else { return Err(internal()) };
                    if !compare_i(op, a, i64::from(k)) {
                        ip = t as usize;
                    }
                }
                Op::JumpUnlessI(op, t) => {
                    let (a, b) = ints!();
                    if !compare_i(op, a, b) {
                        ip = t as usize;
                    }
                }
                Op::CmpF(op) => {
                    let (Some(b), Some(a)) = (self.pop_float(), self.pop_float()) else { return Err(internal()) };
                    self.stack.push(Value::Bool(match op {
                        BinOp::Eq => a == b,
                        BinOp::Ne => a != b,
                        BinOp::Lt => a < b,
                        BinOp::Le => a <= b,
                        BinOp::Gt => a > b,
                        _ => a >= b,
                    }));
                }
                Op::Cmp(op) => {
                    let (a, b) = self.pop2();
                    self.stack.push(Value::Bool(match op {
                        BinOp::Eq => a.equals(&b),
                        BinOp::Ne => !a.equals(&b),
                        _ => compare(op, a.cmp(&b)),
                    }));
                }
                Op::Iterate(kind) => {
                    if let Some(Value::Str(s)) = self.stack.last() {
                        check!(natives::fits(|| s.chars().count()));
                    }
                    let v = match (kind, self.pop()) {
                        (Each::Map, Value::Map(m)) => m.iter().flat_map(|(k, v)| [k.clone(), v.clone()]).collect(),
                        (Each::Set, Value::Set(s)) => s.iter().cloned().collect(),
                        (Each::Str, Value::Str(s)) => s.chars().map(Value::str).collect(),
                        _ => return Err(internal()),
                    };
                    self.stack.push(Value::list(v));
                }
                Op::RangeNext(s, t) => {
                    let s = base + s as usize;
                    let (Value::Int(i), Value::Int(end)) = (&self.stack[s], &self.stack[s + 1]) else { return Err(internal()) };
                    let (i, end) = (*i, *end);
                    if i < end {
                        self.stack[s].set(Value::Int(i + 1));
                        self.stack.push(Value::Int(i));
                    } else {
                        ip = t as usize;
                    }
                }
                Op::EachNext(s, t, mode) => {
                    let s = base + s as usize;
                    let (Value::List(l), Value::Int(i)) = (&self.stack[s], &self.stack[s + 1]) else { return Err(internal()) };
                    let i = *i;
                    let Some(v) = l.get(i as usize).cloned() else {
                        ip = t as usize;
                        continue;
                    };
                    match mode {
                        0 => self.stack.push(v),
                        1 => {
                            self.stack.push(Value::Int(i));
                            self.stack.push(v);
                        }
                        _ => {
                            let second = l.get(i as usize + 1).cloned().unwrap_or(Value::Unit);
                            self.stack.push(v);
                            self.stack.push(second);
                        }
                    }
                    self.stack[s + 1] = Value::Int(i + if mode == 2 { 2 } else { 1 });
                }
            }
        }
    }
}

fn quote(v: &Value, code: &Code) -> String {
    match v {
        Value::Str(s) => format!("{s:?}"),
        v => v.show(&code.types),
    }
}
