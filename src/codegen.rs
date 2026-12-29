//! HIR -> bytecode for a stack machine.
//!
//! A frame is `[locals..., temporaries...]`. An expression leaves exactly one value on
//! the stack. `depth` tracks the temporaries so that `break` can drop the ones in between.
use crate::ast::BinOp;
use crate::diag::Span;
use crate::hir::*;
use crate::natives;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    Const(u32),
    Int(i32),
    Unit,
    Load(u32),
    Store(u32),
    /// Move a local out, leaving `()`.
    TakeLocal(u32),
    Pop,
    Swap,
    Global(u32),
    Closure(u32),
    Call(u32),
    Native(u16, u8, bool),
    CallValue(u8),
    /// (row of the dispatch table, number of arguments)
    CallTrait(u32, u8),
    Ret,
    Pause,
    Make(u32),
    List(u32),
    Map(u32),
    Interp(u32),
    Concat,
    Field(u32),
    LoadField(u32, u32),
    IndexList,
    IndexMap,
    /// `list[i]` where the list is a local: avoids touching its reference count.
    IndexLocal(u32),
    TakePath(u32),
    LoadPath(u32),
    StorePath(u32),
    /// `list[i] = v` where the list and the index are locals.
    StoreItem(u32, u32),
    /// `x += y` for two Int locals, and for a local and a small number.
    AddLocals(u32, u32),
    AddLocalConst(u32, i32),
    Jump(u32),
    JumpIfFalse(u32),
    JumpIfTrue(u32),
    JumpIfTagNot(u32, u32),
    /// `??`: unwrap and jump, or drop and fall through.
    Unwrap(u32),
    Try,
    Not,
    NegI,
    NegF,
    ArithI(BinOp),
    ArithF(BinOp),
    AddI,
    SubI,
    AddConstI(i32),
    LtI,
    CmpI(BinOp),
    CmpF(BinOp),
    Cmp(BinOp),
    /// Compare two Ints, jump if the answer is false.
    JumpUnlessI(BinOp, u32),
    /// The same for two locals, and for a local and a small number.
    JumpUnlessLocals(BinOp, u16, u16, u32),
    JumpUnlessSmall(BinOp, u16, i16, u32),
    /// Map, Set or Str on top -> a list to walk through.
    Iterate(Each),
    /// (first state slot, exit)
    RangeNext(u32, u32),
    EachNext(u32, u32, u8),
}

#[derive(Clone, Copy, Debug)]
pub enum Step {
    Field(u32),
    /// Index held in this local.
    List(u32),
    Map(u32),
}

#[derive(Clone, Debug)]
pub struct Path {
    pub slot: u32,
    pub steps: Vec<Step>,
}

#[derive(Debug, Default)]
pub struct Func {
    pub name: String,
    pub core: bool,
    pub nparams: u32,
    pub nslots: u32,
    pub mut_params: Vec<u32>,
    pub captures: Vec<(u32, u32)>,
    /// Names of the locals, for the debugger.
    pub names: Vec<String>,
    pub code: Vec<Op>,
    pub spans: Vec<Span>,
}

pub struct Code {
    pub funcs: Vec<Func>,
    pub consts: Vec<Lit>,
    pub makes: Vec<(u32, u32, u32)>,
    pub paths: Vec<Path>,
    pub types: Vec<TypeInfo>,
    /// What the calls of `json.to` expect.
    pub shapes: std::sync::Arc<Vec<Shape>>,
    /// For each trait function: which function to call for which type.
    pub dispatch: Vec<Vec<(u32, u32)>>,
    /// Functions that compute the `const` items, in order.
    pub globals: Vec<u32>,
    pub entry: Option<u32>,
    pub tests: Vec<(String, u32)>,
    /// For the REPL: where each top-level statement of the entry starts.
    pub entry_marks: Vec<u32>,
}

struct Loop {
    depth: u32,
    /// `continue` target, or patches if it comes later.
    start: u32,
    breaks: Vec<usize>,
}

struct Gen<'a> {
    code: &'a mut Code,
    natives: &'a [Option<u16>],
    lambda_base: u32,
    f: Func,
    depth: u32,
    loops: Vec<Loop>,
    span: Span,
    marks: Option<Vec<u32>>,
    steady: bool,
}

pub fn generate(p: Program) -> Code {
    let mut code = Code {
        funcs: vec![],
        consts: vec![],
        makes: vec![],
        paths: vec![],
        types: p.types,
        shapes: std::sync::Arc::new(p.shapes),
        dispatch: p.dispatch,
        globals: vec![],
        entry: None,
        tests: vec![],
        entry_marks: vec![],
    };
    let ids: Vec<Option<u16>> = p
        .fns
        .iter()
        .map(|f| match f {
            HFnKind::Native(n) => Some(natives::find(n).unwrap_or_else(|| panic!("native function `{n}` has no implementation"))),
            HFnKind::Reed(_) | HFnKind::Abstract => None,
        })
        .collect();
    let lambda_base = p.fns.len() as u32;
    let gen = |f: HFn, marks: bool, code: &mut Code| {
        let mut g = Gen {
            f: Func {
                name: f.name,
                core: f.core,
                nparams: f.nparams,
                nslots: f.nlocals,
                mut_params: f.mut_params,
                captures: f.captures,
                names: f.names,
                ..Func::default()
            },
            code,
            natives: &ids,
            lambda_base,
            depth: 0,
            loops: vec![],
            span: f.body.span,
            marks: marks.then(Vec::new),
            steady: false,
        };
        g.expr(&f.body);
        g.span = f.body.span;
        g.emit(Op::Ret);
        let (func, m) = (g.f, g.marks);
        code.funcs.push(func);
        (code.funcs.len() as u32 - 1, m.unwrap_or_default())
    };
    for (i, f) in p.fns.into_iter().enumerate() {
        match f {
            HFnKind::Reed(f) => {
                gen(f, false, &mut code);
            }
            // Never called: the dispatch table leads to an impl.
            HFnKind::Abstract => {
                code.funcs.push(Func { code: vec![Op::Unit, Op::Ret], spans: vec![Span::default(); 2], ..Func::default() })
            }
            HFnKind::Native(name) => {
                // A small wrapper, used when a native function is passed as a value.
                let argc = natives::arity(ids[i].unwrap_or(0));
                let mut ops: Vec<Op> = (0..u32::from(argc)).map(Op::Load).collect();
                ops.push(Op::Native(ids[i].unwrap_or(0), argc, false));
                ops.push(Op::Ret);
                let spans = vec![Span::default(); ops.len()];
                code.funcs.push(Func { name, core: true, nparams: argc.into(), nslots: argc.into(), code: ops, spans, ..Func::default() });
            }
        }
    }
    for f in p.lambdas {
        gen(f, false, &mut code);
    }
    for f in p.consts {
        let i = gen(f, false, &mut code).0;
        code.globals.push(i);
    }
    for (n, f) in p.tests {
        let i = gen(f, false, &mut code).0;
        code.tests.push((n, i));
    }
    if let Some(f) = p.entry {
        let (i, marks) = gen(f, true, &mut code);
        code.entry = Some(i);
        code.entry_marks = marks;
    }
    code
}

/// Cannot change a variable.
fn simple(h: &H) -> bool {
    match &h.kind {
        HK::Lit(_) | HK::Local(_) | HK::Const(_) => true,
        HK::Field(a, _) | HK::Neg(_, a) | HK::Not(a) => simple(a),
        HK::Bin(_, _, a, b) | HK::Index { base: a, index: b, .. } => simple(a) && simple(b),
        _ => false,
    }
}

impl Gen<'_> {
    fn emit(&mut self, op: Op) -> usize {
        let change: i32 = match op {
            Op::Const(_)
            | Op::Int(_)
            | Op::Unit
            | Op::Load(_)
            | Op::TakeLocal(_)
            | Op::Global(_)
            | Op::Closure(_)
            | Op::LoadField(..)
            | Op::TakePath(_)
            | Op::LoadPath(_) => 1,
            Op::Store(_)
            | Op::Pop
            | Op::Concat
            | Op::IndexList
            | Op::IndexMap
            | Op::StorePath(_)
            | Op::StoreItem(..)
            | Op::JumpIfFalse(_)
            | Op::JumpIfTrue(_) => -1,
            Op::JumpIfTagNot(..) | Op::Unwrap(_) => -1,
            Op::ArithI(_) | Op::ArithF(_) | Op::AddI | Op::SubI | Op::LtI | Op::CmpI(_) | Op::CmpF(_) | Op::Cmp(_) => -1,
            Op::JumpUnlessI(..) => -2,
            Op::Make(i) => 1 - self.code.makes[i as usize].2 as i32,
            Op::List(n) | Op::Interp(n) => 1 - n as i32,
            Op::Map(n) => 1 - 2 * n as i32,
            Op::CallValue(n) => -i32::from(n),
            // The caller of `emit` accounts for these.
            Op::Call(_) | Op::CallTrait(..) | Op::Native(..) | Op::EachNext(..) | Op::RangeNext(..) => 0,
            _ => 0,
        };
        self.depth = self.depth.wrapping_add_signed(change);
        self.f.code.push(op);
        self.f.spans.push(self.span);
        self.f.code.len() - 1
    }
    fn here(&self) -> u32 {
        self.f.code.len() as u32
    }
    fn patch(&mut self, at: usize) {
        let to = self.here();
        match &mut self.f.code[at] {
            Op::Jump(t) | Op::JumpIfFalse(t) | Op::JumpIfTrue(t) | Op::Unwrap(t) => *t = to,
            Op::JumpIfTagNot(_, t) | Op::RangeNext(_, t) | Op::EachNext(_, t, _) | Op::JumpUnlessI(_, t) => *t = to,
            Op::JumpUnlessLocals(_, _, _, t) | Op::JumpUnlessSmall(_, _, _, t) => *t = to,
            op => unreachable!("not a jump: {op:?}"),
        }
    }
    fn slot(&mut self) -> u32 {
        self.f.nslots += 1;
        self.f.nslots - 1
    }
    fn constant(&mut self, l: &Lit) {
        let v = match l {
            Lit::Unit => {
                self.emit(Op::Unit);
                return;
            }
            Lit::Bool(_) | Lit::Float(_) | Lit::Str(_) => l.clone(),
            Lit::Int(n) => match i32::try_from(*n) {
                Ok(n) => {
                    self.emit(Op::Int(n));
                    return;
                }
                Err(_) => l.clone(),
            },
        };
        self.code.consts.push(v);
        let i = self.code.consts.len() as u32 - 1;
        self.emit(Op::Const(i));
    }

    /// Is this only a statement, i.e. compiled without leaving a value?
    fn stmt(&mut self, h: &H) {
        let d0 = self.depth;
        self.span = h.span;
        match &h.kind {
            HK::Lit(Lit::Unit) => {}
            HK::Pause => _ = self.emit(Op::Pause),
            HK::Block(hs) => hs.iter().for_each(|h| self.stmt(h)),
            HK::Let(id, v) => {
                self.expr(v);
                self.span = h.span;
                self.emit(Op::Store(*id));
            }
            HK::Assign(p, v) => {
                if let HK::Local(id) = p.kind {
                    self.expr(v);
                    self.emit(Op::Store(id));
                } else {
                    let path = self.path(p, simple(v));
                    self.expr(v);
                    self.span = h.span;
                    self.store_path(path);
                }
            }
            HK::AssignOp(op, num, p, v) => self.assign_op(*op, *num, p, v, h.span),
            HK::If(c, a, b) => {
                let no = self.cond(c);
                self.stmt(a);
                match b {
                    Some(b) => {
                        let end = self.emit(Op::Jump(0));
                        no.into_iter().for_each(|j| self.patch(j));
                        self.stmt(b);
                        self.patch(end);
                    }
                    None => no.into_iter().for_each(|j| self.patch(j)),
                }
            }
            HK::Match(s, arms) => self.matching(s, arms, false),
            HK::While(c, b) => {
                let start = self.here();
                self.loops.push(Loop { depth: self.depth, start, breaks: vec![] });
                let no = self.cond(c);
                self.stmt(b);
                self.emit(Op::Jump(start));
                no.into_iter().for_each(|j| self.patch(j));
                self.end_loop();
            }
            HK::ForRange(var, a, b, body) => {
                let state = self.slot();
                let end = self.slot();
                self.expr(a);
                self.expr(b);
                self.emit(Op::Store(end));
                self.emit(Op::Store(state));
                let start = self.here();
                self.loops.push(Loop { depth: self.depth, start, breaks: vec![] });
                let exit = self.emit(Op::RangeNext(state, 0));
                self.depth += 1;
                self.emit(Op::Store(*var));
                self.stmt(body);
                self.emit(Op::Jump(start));
                self.patch(exit);
                self.end_loop();
            }
            HK::ForEach { kind, vars, iter, body } => {
                let list = self.slot();
                let at = self.slot();
                self.expr(iter);
                if *kind != Each::List {
                    self.emit(Op::Iterate(*kind));
                }
                self.emit(Op::Store(list));
                self.constant(&Lit::Int(0));
                self.emit(Op::Store(at));
                let start = self.here();
                self.loops.push(Loop { depth: self.depth, start, breaks: vec![] });
                let mode = match (kind, vars.len()) {
                    (Each::Map, _) => 2,
                    (_, 2) => 1,
                    _ => 0,
                };
                let exit = self.emit(Op::EachNext(list, 0, mode));
                self.depth += vars.len() as u32;
                for v in vars.iter().rev() {
                    self.emit(Op::Store(*v));
                }
                self.stmt(body);
                self.emit(Op::Jump(start));
                self.patch(exit);
                self.end_loop();
                // Let go of the list, so that changing it later does not copy it.
                self.emit(Op::Unit);
                self.emit(Op::Store(list));
            }
            HK::Break | HK::Continue => {
                let (depth, start) = self.loops.last().map(|l| (l.depth, l.start)).expect("checked: inside a loop");
                for _ in depth..self.depth {
                    self.emit(Op::Pop);
                }
                let j = self.emit(Op::Jump(start));
                if let (HK::Break, Some(l)) = (&h.kind, self.loops.last_mut()) {
                    l.breaks.push(j);
                }
            }
            HK::Return(v) => {
                match v {
                    Some(v) => self.expr(v),
                    None => _ = self.emit(Op::Unit),
                }
                self.span = h.span;
                self.emit(Op::Ret);
            }
            _ => {
                self.expr(h);
                self.emit(Op::Pop);
            }
        }
        self.depth = d0;
    }

    fn end_loop(&mut self) {
        for j in self.loops.pop().map(|l| l.breaks).unwrap_or_default() {
            self.patch(j);
        }
    }

    /// Emits the test; returns the jumps taken when it fails.
    fn cond(&mut self, c: &HCond) -> Vec<usize> {
        match c {
            HCond::Expr(H { kind: HK::Bin(op, Num::Int, a, b), span }) => {
                if let HK::Local(x) = a.kind {
                    let x = u16::try_from(x).ok();
                    let fused = match b.kind {
                        HK::Local(y) => x.zip(u16::try_from(y).ok()).map(|(x, y)| Op::JumpUnlessLocals(*op, x, y, 0)),
                        HK::Lit(Lit::Int(k)) => x.zip(i16::try_from(k).ok()).map(|(x, k)| Op::JumpUnlessSmall(*op, x, k, 0)),
                        _ => None,
                    };
                    if let Some(op) = fused {
                        self.span = *span;
                        return vec![self.emit(op)];
                    }
                }
                self.expr(a);
                self.expr(b);
                self.span = *span;
                vec![self.emit(Op::JumpUnlessI(*op, 0))]
            }
            HCond::Expr(H { kind: HK::Not(e), .. }) => {
                self.expr(e);
                vec![self.emit(Op::JumpIfTrue(0))]
            }
            HCond::Expr(e) => {
                self.expr(e);
                vec![self.emit(Op::JumpIfFalse(0))]
            }
            HCond::Let(p, e) => {
                let s = self.slot();
                self.expr(e);
                self.emit(Op::Store(s));
                let mut no = vec![];
                self.pattern(p, s, &mut no);
                self.drop_slot(p, s);
                no
            }
        }
    }

    /// Only a matched value with contents is worth letting go of early.
    fn drop_slot(&mut self, p: &HPat, slot: u32) {
        if let HPat::Variant(_, _, ps) = p {
            if !ps.is_empty() {
                self.emit(Op::Unit);
                self.emit(Op::Store(slot));
            }
        }
    }

    fn pattern(&mut self, p: &HPat, slot: u32, no: &mut Vec<usize>) {
        match p {
            HPat::Wild => {}
            HPat::Or(all) => {
                let Some((last, rest)) = all.split_last() else { return };
                let mut yes = vec![];
                for p in rest {
                    let mut next = vec![];
                    self.pattern(p, slot, &mut next);
                    yes.push(self.emit(Op::Jump(0)));
                    next.into_iter().for_each(|j| self.patch(j));
                }
                self.pattern(last, slot, no);
                yes.into_iter().for_each(|j| self.patch(j));
            }
            HPat::Bind(id) => {
                self.emit(Op::Load(slot));
                self.emit(Op::Store(*id));
            }
            HPat::Lit(l) => {
                self.emit(Op::Load(slot));
                self.constant(l);
                self.emit(Op::Cmp(BinOp::Eq));
                no.push(self.emit(Op::JumpIfFalse(0)));
            }
            HPat::Variant(_, tag, ps) => {
                self.emit(Op::Load(slot));
                no.push(self.emit(Op::JumpIfTagNot(*tag, 0)));
                for (i, p) in ps.iter().enumerate() {
                    match p {
                        HPat::Wild => {}
                        HPat::Bind(id) => {
                            self.emit(Op::LoadField(slot, i as u32));
                            self.emit(Op::Store(*id));
                        }
                        p => {
                            let s = self.slot();
                            self.emit(Op::LoadField(slot, i as u32));
                            self.emit(Op::Store(s));
                            self.pattern(p, s, no);
                        }
                    }
                }
            }
        }
    }

    fn matching(&mut self, s: &H, arms: &[HArm], value: bool) {
        let slot = self.slot();
        self.expr(s);
        self.emit(Op::Store(slot));
        let d0 = self.depth;
        let mut ends = vec![];
        for (i, HArm { pattern: p, guard, body }) in arms.iter().enumerate() {
            self.depth = d0;
            self.span = body.span;
            let mut no = vec![];
            self.pattern(p, slot, &mut no);
            if let Some(g) = guard {
                self.expr(g);
                no.push(self.emit(Op::JumpIfFalse(0)));
            }
            self.drop_slot(p, slot);
            if value {
                self.expr(body);
            } else {
                self.stmt(body);
            }
            if i + 1 < arms.len() {
                ends.push(self.emit(Op::Jump(0)));
            }
            // The checker proved that some arm matches, so the last failure is never taken.
            no.into_iter().for_each(|j| self.patch(j));
        }
        ends.into_iter().for_each(|j| self.patch(j));
        self.depth = d0 + u32::from(value);
    }

    /// Evaluates the indexes of a place into hidden locals and returns the path.
    /// `steady`: nothing that runs before the path is used can change a local, so an index
    /// that is a local can be read where it is.
    fn path(&mut self, h: &H, steady: bool) -> u32 {
        self.steady = steady;
        fn walk(g: &mut Gen, h: &H, steps: &mut Vec<Step>) -> u32 {
            match &h.kind {
                HK::Local(i) => *i,
                HK::Field(b, f) => {
                    let s = walk(g, b, steps);
                    steps.push(Step::Field(*f));
                    s
                }
                HK::Index { base, index, map } => {
                    let s = walk(g, base, steps);
                    let t = match index.kind {
                        HK::Local(i) if g.steady => i,
                        _ => {
                            let t = g.slot();
                            g.expr(index);
                            g.emit(Op::Store(t));
                            t
                        }
                    };
                    steps.push(if *map { Step::Map(t) } else { Step::List(t) });
                    s
                }
                k => unreachable!("checked: not a place: {k:?}"),
            }
        }
        let mut steps = vec![];
        let slot = walk(self, h, &mut steps);
        self.code.paths.push(Path { slot, steps });
        self.code.paths.len() as u32 - 1
    }

    fn store_path(&mut self, path: u32) {
        let p = &self.code.paths[path as usize];
        self.emit(match p.steps[..] {
            [Step::List(index)] => Op::StoreItem(p.slot, index),
            _ => Op::StorePath(path),
        });
    }

    fn assign_op(&mut self, op: BinOp, num: Option<Num>, p: &H, v: &H, span: Span) {
        if let (HK::Local(id), Some(n)) = (&p.kind, num) {
            // The common `i += 1`.
            if let (Num::Int, BinOp::Add | BinOp::Sub, HK::Lit(Lit::Int(k))) = (n, op, &v.kind) {
                if let Ok(k) = i32::try_from(if op == BinOp::Add { *k } else { k.wrapping_neg() }) {
                    self.span = span;
                    self.emit(Op::AddLocalConst(*id, k));
                    return;
                }
            }
            if let (Num::Int, BinOp::Add, HK::Local(from)) = (n, op, &v.kind) {
                self.span = span;
                self.emit(Op::AddLocals(*id, *from));
                return;
            }
        }
        if let (HK::Local(id), Some(n), true) = (&p.kind, num, simple(v)) {
            self.emit(Op::Load(*id));
            self.expr(v);
            self.span = span;
            self.arith(op, n);
            self.emit(Op::Store(*id));
            return;
        }
        let path = match p.kind {
            HK::Local(_) => None,
            _ => Some(self.path(p, simple(v))),
        };
        // The right side first, then read-change-write, so `x += f(x)` sees the old x.
        self.expr(v);
        self.span = span;
        match (&p.kind, path, num) {
            (HK::Local(i), _, Some(_)) => _ = self.emit(Op::Load(*i)),
            // Text: take it out, so that it can grow in place.
            (HK::Local(i), _, None) => _ = self.emit(Op::TakeLocal(*i)),
            (_, Some(path), Some(_)) => _ = self.emit(Op::LoadPath(path)),
            (_, Some(path), None) => _ = self.emit(Op::TakePath(path)),
            _ => unreachable!("checked: a place"),
        }
        self.emit(Op::Swap);
        match num {
            Some(n) => self.arith(op, n),
            None => _ = self.emit(Op::Concat),
        }
        match (&p.kind, path) {
            (HK::Local(i), _) => _ = self.emit(Op::Store(*i)),
            (_, Some(path)) => self.store_path(path),
            _ => {}
        }
    }

    fn arith(&mut self, op: BinOp, n: Num) {
        use BinOp::*;
        self.emit(match (n, op) {
            (Num::Int, Add) => Op::AddI,
            (Num::Int, Sub) => Op::SubI,
            (Num::Int, Mul | Div | Rem) => Op::ArithI(op),
            (Num::Float, Add | Sub | Mul | Div | Rem) => Op::ArithF(op),
            (Num::Int, Lt) => Op::LtI,
            (Num::Int, _) => Op::CmpI(op),
            (Num::Float, _) => Op::CmpF(op),
            (Num::Any, _) => Op::Cmp(op),
        });
    }

    fn args(&mut self, hs: &[(bool, H)]) -> Vec<Option<(u32, Option<u32>)>> {
        if !hs.iter().any(|h| h.0) {
            hs.iter().for_each(|(_, h)| self.expr(h));
            return vec![];
        }
        // With `mut` arguments: indexes and plain values first, then move the places in.
        // So `xs.push(xs.len())` reads `xs` before `push` borrows it.
        let last_plain = hs.iter().skip(1).all(|h| !h.0) && hs.len() <= 2;
        let mut places = vec![];
        let mut temps = vec![];
        for (m, h) in hs {
            if *m {
                places.push(Some(match h.kind {
                    HK::Local(i) => (i, None),
                    _ => (0, Some(self.path(h, false))),
                }));
                temps.push(0);
            } else {
                self.expr(h);
                let t = if last_plain { 0 } else { self.slot() };
                if !last_plain {
                    self.emit(Op::Store(t));
                }
                places.push(None);
                temps.push(t);
            }
        }
        let take = |g: &mut Self, p: (u32, Option<u32>)| {
            g.emit(match p {
                (_, Some(path)) => Op::TakePath(path),
                (slot, None) => Op::TakeLocal(slot),
            });
        };
        if last_plain {
            // [value] -> [place, value]
            if let Some(p) = places[0] {
                take(self, p);
            }
            if hs.len() == 2 {
                self.emit(Op::Swap);
            }
            return places;
        }
        for (p, t) in places.iter().zip(temps) {
            match p {
                Some(p) => take(self, *p),
                None => _ = self.emit(Op::TakeLocal(t)),
            }
        }
        places
    }

    fn expr(&mut self, h: &H) {
        self.span = h.span;
        let d0 = self.depth;
        match &h.kind {
            HK::Lit(l) => self.constant(l),
            HK::Local(i) => _ = self.emit(Op::Load(*i)),
            HK::Const(i) => _ = self.emit(Op::Global(*i)),
            HK::FnRef(f) => _ = self.emit(Op::Closure(*f)),
            HK::Lambda(l) => _ = self.emit(Op::Closure(self.lambda_base + l)),
            HK::Call(_, args) | HK::CallTrait(_, args) => {
                let places = self.args(args);
                self.span = h.span;
                let any_mut = places.iter().any(|p| p.is_some());
                self.emit(match h.kind {
                    HK::CallTrait(d, _) => Op::CallTrait(d, args.len() as u8),
                    HK::Call(f, _) => match self.natives[f as usize] {
                        Some(id) => Op::Native(id, args.len() as u8, any_mut),
                        None => Op::Call(f),
                    },
                    _ => unreachable!("matched above"),
                });
                // Results: the value, then the changed `mut` arguments in order.
                let back: Vec<_> = places.into_iter().flatten().collect();
                self.depth = d0 + 1 + back.len() as u32;
                for p in back.into_iter().rev() {
                    self.emit(match p {
                        (_, Some(path)) => Op::StorePath(path),
                        (slot, None) => Op::Store(slot),
                    });
                }
            }
            HK::CallValue(f, args) => {
                self.expr(f);
                args.iter().for_each(|a| self.expr(a));
                self.span = h.span;
                self.emit(Op::CallValue(args.len() as u8));
            }
            HK::Interp(ps) => {
                ps.iter().for_each(|p| self.expr(p));
                self.emit(Op::Interp(ps.len() as u32));
            }
            HK::Concat(a, b) => {
                self.expr(a);
                self.expr(b);
                self.emit(Op::Concat);
            }
            HK::List(v) => {
                v.iter().for_each(|p| self.expr(p));
                self.emit(Op::List(v.len() as u32));
            }
            HK::Map(v) => {
                for (k, v) in v {
                    self.expr(k);
                    self.expr(v);
                }
                self.emit(Op::Map(v.len() as u32));
            }
            HK::Make(ty, tag, v) => {
                v.iter().for_each(|p| self.expr(p));
                self.code.makes.push((*ty, *tag, v.len() as u32));
                let i = self.code.makes.len() as u32 - 1;
                self.emit(Op::Make(i));
            }
            HK::Field(b, f) => {
                if let HK::Local(i) = b.kind {
                    self.emit(Op::LoadField(i, *f));
                } else {
                    self.expr(b);
                    self.emit(Op::Field(*f));
                }
            }
            HK::Index { base, index, map } => {
                if let (HK::Local(i), false) = (&base.kind, map) {
                    self.expr(index);
                    self.span = h.span;
                    self.emit(Op::IndexLocal(*i));
                } else {
                    self.expr(base);
                    self.expr(index);
                    self.span = h.span;
                    self.emit(if *map { Op::IndexMap } else { Op::IndexList });
                }
            }
            HK::Neg(n, e) => {
                self.expr(e);
                self.span = h.span;
                self.emit(if *n == Num::Float { Op::NegF } else { Op::NegI });
            }
            HK::Not(e) => {
                self.expr(e);
                self.emit(Op::Not);
            }
            HK::Bin(op, n, a, b) => {
                self.expr(a);
                if let (Num::Int, BinOp::Add | BinOp::Sub, HK::Lit(Lit::Int(k))) = (n, op, &b.kind) {
                    if let Ok(k) = i32::try_from(if *op == BinOp::Add { *k } else { k.wrapping_neg() }) {
                        self.span = h.span;
                        self.emit(Op::AddConstI(k));
                        return;
                    }
                }
                self.expr(b);
                self.span = h.span;
                self.arith(*op, *n);
            }
            HK::And(a, b) | HK::Or(a, b) => {
                let and = matches!(h.kind, HK::And(..));
                self.expr(a);
                let skip = self.emit(if and { Op::JumpIfFalse(0) } else { Op::JumpIfTrue(0) });
                self.expr(b);
                let end = self.emit(Op::Jump(0));
                self.patch(skip);
                self.depth = d0;
                self.constant(&Lit::Bool(!and));
                self.patch(end);
            }
            HK::Coalesce(a, b) => {
                self.expr(a);
                let end = self.emit(Op::Unwrap(0));
                self.expr(b);
                self.patch(end);
            }
            HK::Try(e) => {
                self.expr(e);
                self.span = h.span;
                self.emit(Op::Try);
            }
            HK::If(c, a, Some(b)) => {
                let no = self.cond(c);
                self.expr(a);
                let end = self.emit(Op::Jump(0));
                no.into_iter().for_each(|j| self.patch(j));
                self.depth = d0;
                self.expr(b);
                self.patch(end);
            }
            HK::Match(s, arms) => self.matching(s, arms, true),
            HK::Block(hs) => {
                let top = self.marks.as_ref().is_some_and(|m| m.is_empty());
                let (last, init) = hs.split_last().expect("blocks are never empty");
                for s in init {
                    // The entry body is [script block, result]; mark the script's statements.
                    if let (true, HK::Block(stmts)) = (top, &s.kind) {
                        for s in stmts {
                            let at = self.here();
                            self.marks.get_or_insert_with(Vec::new).push(at);
                            self.stmt(s);
                        }
                        let at = self.here();
                        self.marks.get_or_insert_with(Vec::new).push(at);
                    } else {
                        self.stmt(s);
                    }
                }
                self.expr(last);
            }
            // Statements used as a value give `()`; after `return` or `break` it is never reached.
            _ => {
                self.stmt(h);
                self.emit(Op::Unit);
            }
        }
        self.depth = d0 + 1;
    }
}
