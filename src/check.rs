//! Names, types and rules. Turns the syntax tree into HIR or reports errors.
//!
//! Inference is local to one function: signatures are always written out, there is
//! no overloading and there are no implicit conversions, so checking stays close to
//! linear and an error points at the line that caused it.
use crate::ast::{self, BinOp, Block, Cond, Expr, ExprKind, Ident, Iter, PatKind, Pattern, Stmt, StrPart, TypeExpr};
use crate::diag::{Diag, Span};
use crate::exhaustive;
use crate::hir::*;
use crate::types::*;
use std::collections::HashMap;
use std::rc::Rc;

pub struct LoadedModule {
    pub name: String,
    pub ast: ast::Module,
    /// (name used in code, module index)
    pub imports: Vec<(String, u32)>,
    /// Part of the language itself: may declare `native fn`.
    pub trusted: bool,
}

fn local_names(cx: &FnCtx) -> Vec<String> {
    cx.locals.iter().map(|l| if l.captured || l.span.is_some() { l.name.clone() } else { String::new() }).collect()
}

struct Local {
    name: String,
    ty: Ty,
    mutable: bool,
    captured: bool,
    used: bool,
    span: Option<Span>,
}

struct FnCtx {
    locals: Vec<Local>,
    scopes: Vec<Vec<u32>>,
    ret: Ty,
    captures: Vec<(u32, u32)>,
    /// One entry per open loop: was `break` seen?
    loops: Vec<bool>,
    script: bool,
}

struct ConstInfo {
    module: u32,
    decl: Rc<ast::ConstDecl>,
    ty: Option<Ty>,
}

#[derive(Default)]
struct Names {
    types: HashMap<String, TypeId>,
    fns: HashMap<String, FnId>,
    consts: HashMap<String, u32>,
    traits: HashMap<String, u32>,
}

/// What an editor wants to know about a program.
#[derive(Default)]
pub struct Index {
    /// (where a name is used, where it is defined, its declaration in words)
    pub uses: Vec<(Span, Span, String)>,
    /// (expression, its type in words, the type's number)
    pub exprs: Vec<(Span, String, Option<TypeId>)>,
    /// For each type: (field or method, declaration in words)
    pub members: Vec<Vec<(String, String)>>,
    /// For each module: its public functions, constants and types
    pub modules: Vec<(String, Vec<(String, String)>)>,
}

/// What the surrounding code does with a value.
#[derive(Clone, Copy)]
enum Want<'a> {
    Any,
    Ty(&'a Ty),
    /// Statement position: the value is thrown away.
    Stmt,
}

struct Checker<'a> {
    mods: &'a [LoadedModule],
    names: Vec<Names>,
    types: Vec<TypeDef>,
    tparams: Vec<TParam>,
    fns: Vec<FnSig>,
    consts: Vec<ConstInfo>,
    lambdas: Vec<HFn>,
    diags: Vec<Diag>,
    infer: Infer,
    pending: Vec<Pending>,
    /// Calls of `json.to` whose type is not known yet: (type, place in `shapes`, where)
    decodes: Vec<(Ty, usize, Span)>,
    shapes: Vec<Shape>,
    ctx: Vec<FnCtx>,
    /// Type parameters visible here.
    scope: Vec<(String, u32)>,
    wheres: Vec<(u32, Bound)>,
    m: u32,
    repl: bool,
    debug: bool,
    traits: Vec<TraitDef>,
    impls: Vec<ImplDef>,
    /// For each trait function used through a type parameter: (trait, name)
    dispatch: Vec<(u32, String)>,
    /// What `Self` means here.
    self_ty: Option<Ty>,
    /// `Some` when an editor asks.
    index: Option<Index>,
    seen: Vec<(Span, Ty)>,
}

pub struct Checked {
    pub index: Option<Index>,
    pub program: Option<Program>,
    pub diags: Vec<Diag>,
}

type Typed = (H, Ty);

fn unit(span: Span) -> H {
    H { kind: HK::Lit(Lit::Unit), span }
}
fn bad(span: Span) -> Typed {
    (unit(span), Ty::Error)
}

/// What a method is called here, for people who know its name from another language.
fn other_language(name: &str, t: &TypeDef) -> Option<String> {
    crate::habits::member(name, &t.name, |m| t.methods.contains_key(m)).map(String::from)
}

pub fn suggest<'x>(name: &str, options: impl Iterator<Item = &'x str>) -> Option<String> {
    fn distance(a: &str, b: &str) -> usize {
        let b: Vec<char> = b.chars().collect();
        let mut row: Vec<usize> = (0..=b.len()).collect();
        for (i, c) in a.chars().enumerate() {
            let mut diag = std::mem::replace(&mut row[0], i + 1);
            for j in 0..b.len() {
                let cost = diag + usize::from(c != b[j]);
                diag = row[j + 1];
                row[j + 1] = cost.min(diag + 1).min(row[j] + 1);
            }
        }
        row[b.len()]
    }
    let limit = ((name.len() + 1) / 3).max(1);
    if name.len() > 40 {
        return None;
    }
    options
        .filter(|o| o.len() <= 40)
        .map(|o| (distance(name, o), o))
        .filter(|(d, _)| *d <= limit)
        .min()
        .map(|(_, o)| format!("did you mean `{o}`?"))
}

/// Ways to compile besides the usual one.
#[derive(Clone, Copy, Debug, Default)]
pub struct Mode {
    pub repl: bool,
    /// For editors: remember what every name and expression is.
    pub index: bool,
    /// Stop points between statements, for the debugger.
    pub debug: bool,
}

pub fn check(mods: &[LoadedModule], entry: u32, mode: Mode) -> Checked {
    let mut c = Checker {
        mods,
        names: mods.iter().map(|_| Names::default()).collect(),
        types: vec![],
        tparams: vec![],
        fns: vec![],
        consts: vec![],
        lambdas: vec![],
        diags: vec![],
        infer: Infer::default(),
        pending: vec![],
        decodes: vec![],
        shapes: vec![],
        ctx: vec![],
        scope: vec![],
        wheres: vec![],
        m: 0,
        repl: mode.repl,
        debug: mode.debug,
        traits: vec![],
        impls: vec![],
        dispatch: vec![],
        self_ty: None,
        index: mode.index.then(Index::default),
        seen: vec![],
    };
    let program = c.program(entry);
    let index = c.finish_index();
    let failed = c.diags.iter().any(|d| !d.warning);
    let mut diags = c.diags;
    if failed {
        diags.retain(|d| !d.warning); // Mistakes first; warnings can wait.
    }
    diags.sort_by_key(|d| (d.span.file, d.span.start));
    Checked { index, program: if failed { None } else { Some(program) }, diags }
}

impl Checker<'_> {
    fn report(&mut self, d: Diag) {
        // One mistake can surface in several ways; the first report at a place is enough.
        if !self.diags.iter().any(|e| e.span == d.span && e.warning == d.warning) {
            self.diags.push(d);
        }
    }
    fn fail(&mut self, d: Diag) -> Typed {
        let s = d.span;
        self.report(d);
        bad(s)
    }

    fn show(&self, t: &Ty) -> String {
        match self.infer.head(t) {
            Ty::Unit => "()".into(),
            Ty::Never => "Never".into(),
            Ty::Error | Ty::Var(_) => "_".into(),
            Ty::Param(p) => self.tparams[p as usize].name.clone(),
            Ty::Fn(a, r) => {
                let args = a.iter().map(|t| self.show(t)).collect::<Vec<_>>().join(", ");
                let ret = if self.infer.head(&r) == Ty::Unit { String::new() } else { format!(" -> {}", self.show(&r)) };
                format!("fn({args}){ret}")
            }
            Ty::Named(ids::OPTION, a) => format!("{}?", self.show(&a[0])),
            Ty::Named(ids::RESULT, a) if self.infer.head(&a[1]) == Ty::ERR => format!("Result[{}]", self.show(&a[0])),
            Ty::Named(i, a) if a.is_empty() => self.types[i as usize].name.clone(),
            Ty::Named(i, a) => {
                let args = a.iter().map(|t| self.show(t)).collect::<Vec<_>>().join(", ");
                format!("{}[{args}]", self.types[i as usize].name)
            }
        }
    }

    fn mismatch(&mut self, want: &Ty, got: &Ty, span: Span) {
        let (w, g) = (self.infer.head(want), self.infer.head(got));
        let mut d = Diag::error(span, format!("expected {}, found {}", self.show(want), self.show(got)));
        let hint = match (w.id(), g.id()) {
            (Some(ids::FLOAT), Some(ids::INT)) => Some("numbers are never converted silently; write `2.0` or use `.to_float()`"),
            (Some(ids::INT), Some(ids::FLOAT)) => {
                Some("numbers are never converted silently; make both Float (`3.0`, `n.to_float()`), or round with `.round().to_int()`")
            }
            (Some(ids::STR), _) if g != Ty::Unit => Some("turn a value into text with \"{value}\""),
            (Some(ids::INT | ids::FLOAT), Some(ids::STR)) => Some("read a number from text with `.to_int()` or `.to_float()`"),
            (Some(ids::BOOL), Some(ids::INT)) => Some("a number is not a condition; compare it, like `n != 0`"),
            (Some(ids::BOOL), Some(ids::STR)) => Some("a text is not a condition; compare it, like `s != \"\"`"),
            (Some(ids::OPTION), Some(ids::RESULT)) => Some("`.to_option()` drops the error on purpose"),
            (Some(ids::OPTION), _) => Some("wrap the value: `some(value)`"),
            (Some(ids::RESULT), _) => Some("wrap the value: `ok(value)`"),
            (_, Some(ids::OPTION)) => Some("this may be `none`; use `value ?? fallback`, `match`, or `if let some(x) = value`"),
            (_, Some(ids::RESULT)) => Some("this may have failed; use `value?` to pass the error on, or `match`"),
            _ => None,
        };
        if let Some(h) = hint {
            d = d.hint(h);
        }
        self.report(d);
    }

    fn expect_ty(&mut self, want: &Ty, got: &Ty, span: Span) -> bool {
        if self.infer.head(got) == Ty::Never || self.infer.unify(want, got) {
            return true;
        }
        self.mismatch(want, got, span);
        false
    }

    // ---- declarations ----

    fn program(&mut self, entry: u32) -> Program {
        // 1. Type names, so that types can refer to each other.
        let mut decls = vec![];
        for (mi, m) in self.mods.iter().enumerate() {
            for d in &m.ast.types {
                let id = self.types.len() as u32;
                if mi > 0 && self.names[0].types.contains_key(&d.name.name) {
                    self.report(Diag::error(d.name.span, format!("`{}` is a built-in type", d.name.name)));
                }
                if self.names[mi].types.insert(d.name.name.clone(), id).is_some() {
                    self.report(Diag::error(d.name.span, format!("type `{}` is defined twice", d.name.name)));
                }
                self.types.push(TypeDef {
                    name: d.name.name.clone(),
                    module: mi as u32,
                    public: d.public,
                    params: vec![],
                    fields: vec![],
                    variants: None,
                    methods: HashMap::new(),
                });
                decls.push((id, mi as u32, d.clone()));
            }
        }
        debug_assert!(ids::CORE_NAMES.iter().zip(&self.types).all(|(n, t)| **n == t.name));
        for (mi, m) in self.mods.iter().enumerate() {
            for d in &m.ast.traits {
                let n = &d.name;
                if ["Eq", "Ord", "Key", "Self"].contains(&n.name.as_str())
                    || self.names[mi].types.contains_key(&n.name)
                    || self.names[0].types.contains_key(&n.name)
                {
                    self.report(Diag::error(n.span, format!("the name `{}` is already in use", n.name)));
                }
                let id = self.traits.len() as u32;
                if self.names[mi].traits.insert(n.name.clone(), id).is_some() {
                    self.report(Diag::error(n.span, format!("trait `{}` is defined twice", n.name)));
                }
                let self_param = self.tparams.len() as u32;
                self.tparams.push(TParam { name: "Self".into(), bounds: vec![Bound::Trait(id)] });
                self.traits.push(TraitDef { name: n.name.clone(), module: mi as u32, public: d.public, self_param, methods: vec![] });
            }
        }
        let mut scopes = vec![];
        for (id, mi, d) in &decls {
            self.m = *mi;
            self.scope.clear();
            let ps = self.declare_tparams(&d.tparams);
            self.types[*id as usize].params = ps;
            scopes.push(self.scope.clone());
        }
        // 2. Fields, variants, signatures.
        for ((id, mi, d), scope) in decls.iter().zip(&scopes) {
            self.m = *mi;
            self.scope = scope.clone();
            let mut fields: Vec<Field> = vec![];
            for f in &d.fields {
                if fields.iter().any(|g| g.name == f.name.name) {
                    self.report(Diag::error(f.name.span, format!("field `{}` is defined twice", f.name.name)));
                }
                fields.push(Field { name: f.name.name.clone(), public: f.public, ty: self.ty(&f.ty) });
            }
            let mut variants: Vec<(String, Vec<Ty>)> = vec![];
            for (n, tys) in d.variants.iter().flatten() {
                if variants.iter().any(|v| v.0 == n.name) {
                    self.report(Diag::error(n.span, format!("variant `{}` is defined twice", n.name)));
                }
                let tys = tys.iter().map(|t| self.ty(t)).collect();
                variants.push((n.name.clone(), tys));
            }
            let t = &mut self.types[*id as usize];
            t.fields = fields;
            t.variants = d.variants.is_some().then_some(variants);
            for f in &d.methods {
                self.scope = scope.clone();
                let fid = self.signature(f, *mi, Some(*id));
                if self.types[*id as usize].methods.insert(f.name.name.clone(), fid).is_some() {
                    self.report(Diag::error(f.name.span, format!("method `{}` is defined twice", f.name.name)));
                }
                if self.types[*id as usize].fields.iter().any(|x| x.name == f.name.name) {
                    self.report(Diag::error(f.name.span, format!("`{}` is already a field of `{}`", f.name.name, d.name.name)));
                }
            }
        }
        // A value of a struct that holds itself could never be made.
        for (id, _, d) in &decls {
            let (mut todo, mut seen) = (vec![*id], std::collections::HashSet::new());
            while let Some(t) = todo.pop() {
                let inner = self.types[t as usize].fields.iter().filter_map(|f| if let Ty::Named(i, _) = f.ty { Some(i) } else { None });
                let inner: Vec<_> = inner.filter(|i| seen.insert(*i)).collect();
                todo.extend(inner);
            }
            if seen.contains(id) {
                let n = &d.name.name;
                self.report(
                    Diag::error(d.name.span, format!("a value of `{n}` would need another `{n}` inside, without end"))
                        .hint(format!("make it optional, `{n}?`, or keep a `List[{n}]`")),
                );
            }
        }
        self.trait_signatures();
        for (mi, m) in self.mods.iter().enumerate() {
            self.m = mi as u32;
            for f in &m.ast.fns {
                self.scope.clear();
                let fid = self.signature(f, mi as u32, None);
                self.new_name(mi, &f.name);
                self.names[mi].fns.insert(f.name.name.clone(), fid);
            }
            for d in &m.ast.consts {
                self.new_name(mi, &d.name);
                self.names[mi].consts.insert(d.name.name.clone(), self.consts.len() as u32);
                self.consts.push(ConstInfo { module: mi as u32, decl: d.clone(), ty: None });
            }
        }
        self.impl_signatures();
        // 3. Bodies.
        let mut consts = vec![];
        for i in 0..self.consts.len() {
            consts.push(self.const_body(i));
        }
        let mut fns = vec![];
        for i in 0..self.fns.len() {
            fns.push(self.fn_body(i));
        }
        self.scope.clear();
        self.wheres.clear();
        let mut tests = vec![];
        let mods = self.mods;
        for (mi, m) in mods.iter().enumerate() {
            self.m = mi as u32;
            for (name, b) in &m.ast.tests {
                let f = self.script(b, format!("test \"{name}\""));
                if mi as u32 == entry {
                    tests.push((name.clone(), f));
                }
            }
            if mi as u32 != entry {
                if let Some(s) = m.ast.script.first() {
                    let span = stmt_span(s);
                    self.report(
                        Diag::error(span, "an imported module cannot run statements at the top level")
                            .hint("put this in a function, or use `const` for a fixed value"),
                    );
                }
            }
        }
        self.m = entry;
        let em = &mods[entry as usize];
        let main = self.names[entry as usize].fns.get("main").copied();
        let entry_fn = if let Some(main) = main {
            let sig = &self.fns[main as usize];
            let (span, ret) = (sig.decl.name.span, sig.ret.clone());
            if !sig.params.is_empty() || !sig.tparams.is_empty() {
                self.report(
                    Diag::error(span, "`main` takes no parameters").hint("read the command line with `env.args()` from `import std.env`"),
                );
            } else if ret != Ty::Unit && ret != Ty::result(Ty::Unit, Ty::ERR) {
                self.report(Diag::error(span, "`main` must return nothing or `Result[()]`"));
            }
            if let Some(s) = em.ast.script.first() {
                self.report(
                    Diag::error(stmt_span(s), "this file has a `main` function, so it cannot also have statements outside functions")
                        .hint("move this into `main`"),
                );
            }
            let body = H { kind: HK::Call(main, vec![]), span };
            Some(HFn { name: "main".into(), core: true, nparams: 0, mut_params: vec![], captures: vec![], nlocals: 0, names: vec![], body })
        } else if em.ast.script.is_empty() && !self.repl {
            None
        } else {
            let b = Block { stmts: em.ast.script.clone(), span: em.ast.script.first().map_or(Span::default(), stmt_span) };
            Some(self.script(&b, "the script".into()))
        };
        let types = self
            .types
            .iter()
            .map(|t| TypeInfo {
                name: t.name.clone(),
                is_enum: t.variants.is_some(),
                fields: t.fields.iter().map(|f| f.name.clone()).collect(),
                variants: t.variants.iter().flatten().map(|v| v.0.clone()).collect(),
                native: self.mods[t.module as usize].trusted && ["Bytes", "Channel", "Shared"].contains(&t.name.as_str()),
            })
            .collect();
        let dispatch = std::mem::take(&mut self.dispatch)
            .iter()
            .map(|(t, name)| {
                let default = self.traits[*t as usize].methods.iter().find(|m| m.0 == *name).map_or(0, |m| m.1);
                self.impls.iter().filter(|i| i.of == *t).map(|i| (i.target, i.methods.get(name).copied().unwrap_or(default))).collect()
            })
            .collect();
        let shapes = std::mem::take(&mut self.shapes);
        Program { fns, lambdas: std::mem::take(&mut self.lambdas), consts, types, shapes, dispatch, entry: entry_fn, tests }
    }

    fn new_name(&mut self, mi: usize, n: &Ident) {
        if self.names[mi].fns.contains_key(&n.name) || self.names[mi].consts.contains_key(&n.name) {
            self.report(Diag::error(n.span, format!("`{}` is defined twice", n.name)));
        } else if mi > 0 && self.names[0].fns.contains_key(&n.name) {
            self.report(Diag::error(n.span, format!("`{}` is a built-in function", n.name)).hint("choose another name"));
        } else if self.mods[mi].imports.iter().any(|(a, _)| *a == n.name) {
            self.report(Diag::error(n.span, format!("`{}` is already the name of an imported module", n.name)));
        }
    }

    fn declare_tparams(&mut self, ps: &[ast::TypeParam]) -> Vec<u32> {
        let mut out = vec![];
        for p in ps {
            if self.scope.iter().any(|(n, _)| *n == p.name.name) {
                self.report(Diag::error(p.name.span, format!("type parameter `{}` is already in use", p.name.name)));
            }
            let bounds = self.bounds(&p.bounds);
            let id = self.tparams.len() as u32;
            self.tparams.push(TParam { name: p.name.name.clone(), bounds });
            self.scope.push((p.name.name.clone(), id));
            out.push(id);
        }
        out
    }

    fn bounds(&mut self, bs: &[Ident]) -> Vec<Bound> {
        let mut out = vec![];
        for b in bs {
            match Bound::parse(&b.name) {
                Some(b) => out.push(b),
                None => out.extend(self.find_trait(b).map(Bound::Trait)),
            }
        }
        out
    }

    fn find_trait(&mut self, n: &Ident) -> Option<u32> {
        let (m, name) = match n.name.split_once('.') {
            None => (self.m, n.name.as_str()),
            Some((alias, t)) => match self.module_alias(alias) {
                Some(m) => (m, t),
                None => {
                    self.unknown_module(&Ident { name: alias.into(), span: n.span });
                    return None;
                }
            },
        };
        let found = self.names[m as usize].traits.get(name).or_else(|| self.names[0].traits.get(name)).copied();
        match found {
            Some(t) if self.traits[t as usize].public || self.traits[t as usize].module == self.m => Some(t),
            Some(_) => {
                self.report(Diag::error(n.span, format!("trait `{}` is private to its module", n.name)).hint("mark it `pub` there"));
                None
            }
            None => {
                self.report(
                    Diag::error(n.span, format!("unknown trait `{}`", n.name))
                        .hint("built in are `Eq`, `Ord` and `Key`; define your own with `trait Name { ... }`"),
                );
                None
            }
        }
    }

    fn trait_signatures(&mut self) {
        let mods = self.mods;
        let mut t = 0;
        for (mi, m) in mods.iter().enumerate() {
            self.m = mi as u32;
            for d in &m.ast.traits {
                let me = self.traits[t].self_param;
                for f in &d.methods {
                    self.scope = vec![("Self".into(), me)];
                    self.self_ty = Some(Ty::Param(me));
                    let id = self.signature(f, mi as u32, None);
                    self.self_ty = None;
                    if !self.fns[id as usize].has_self {
                        self.report(Diag::error(f.name.span, "a function of a trait must start with `self` or `mut self`"));
                        continue;
                    }
                    self.fns[id as usize].full = format!("{}.{}", d.name.name, f.name.name);
                    self.fns[id as usize].impl_self = Some(Ty::Param(me));
                    self.fns[id as usize].tparams.insert(0, me);
                    if self.traits[t].methods.iter().any(|x| x.0 == f.name.name) {
                        self.report(Diag::error(f.name.span, format!("`{}` is defined twice", f.name.name)));
                    }
                    self.traits[t].methods.push((f.name.name.clone(), id));
                }
                t += 1;
            }
        }
    }

    fn impl_signatures(&mut self) {
        let mods = self.mods;
        for (mi, m) in mods.iter().enumerate() {
            self.m = mi as u32;
            for d in &m.ast.impls {
                self.scope.clear();
                let params = self.declare_tparams(&d.tparams);
                let Some(of) = self.find_trait(&d.of) else { continue };
                let target = self.ty(&d.target);
                let at = d.target.span();
                let Ty::Named(id, args) = &target else {
                    if target != Ty::Error {
                        self.report(Diag::error(at, "a trait can only be given to a struct, an enum or a built-in type"));
                    }
                    continue;
                };
                // Each parameter exactly once, so that one impl covers the whole type.
                let mut order = vec![];
                for a in args {
                    match a {
                        Ty::Param(p) if params.contains(p) && !order.contains(p) => order.push(*p),
                        _ => {}
                    }
                }
                if order.len() != args.len() || order.len() != params.len() {
                    self.report(Diag::error(at, "an impl must cover the whole type").hint("write it like `impl[T] Trait for List[T]`"));
                    continue;
                }
                let (tm, ty_m) = (self.traits[of as usize].module, self.types[*id as usize].module);
                if tm != mi as u32 && ty_m != mi as u32 {
                    self.report(Diag::error(d.of.span, "an impl belongs in the module of the trait or of the type"));
                }
                if self.impls.iter().any(|i| i.of == of && i.target == *id) {
                    let (a, b) = (self.traits[of as usize].name.clone(), self.types[*id as usize].name.clone());
                    self.report(Diag::error(d.of.span, format!("`{a}` is already implemented for {b}")));
                    continue;
                }
                let scope = self.scope.clone();
                let mut methods = HashMap::new();
                for f in &d.methods {
                    self.scope = scope.clone();
                    self.self_ty = Some(target.clone());
                    let fid = self.signature(f, mi as u32, None);
                    self.self_ty = None;
                    let own = std::mem::take(&mut self.fns[fid as usize].tparams);
                    self.fns[fid as usize].full = format!("{}.{}", self.types[*id as usize].name, f.name.name);
                    self.fns[fid as usize].impl_self = Some(target.clone());
                    self.matches_trait(of, fid, &own, &target, f);
                    self.fns[fid as usize].tparams = params.iter().copied().chain(own).collect();
                    if methods.insert(f.name.name.clone(), fid).is_some() {
                        self.report(Diag::error(f.name.span, format!("method `{}` is defined twice", f.name.name)));
                    }
                }
                let missing: Vec<String> = self.traits[of as usize]
                    .methods
                    .iter()
                    .filter(|(n, f)| !methods.contains_key(n) && self.fns[*f as usize].decl.body.is_none())
                    .map(|(n, _)| format!("`{n}`"))
                    .collect();
                if !missing.is_empty() {
                    let (a, b) = (self.traits[of as usize].name.clone(), self.show(&target));
                    self.report(Diag::error(at, format!("{b} is missing {} of `{a}`", missing.join(", "))));
                }
                self.impls.push(ImplDef { of, target: *id, params: order, methods });
            }
        }
    }

    /// An impl function must look exactly as the trait announces it.
    fn matches_trait(&mut self, of: u32, fid: FnId, own: &[u32], target: &Ty, f: &ast::FnDecl) {
        let t = &self.traits[of as usize];
        let (tn, sp) = (t.name.clone(), t.self_param);
        let Some(want) = t.methods.iter().find(|m| m.0 == f.name.name).map(|m| m.1) else {
            self.report(Diag::error(f.name.span, format!("trait `{tn}` has no function `{}`", f.name.name)));
            return;
        };
        let (w, g) = (&self.fns[want as usize], &self.fns[fid as usize]);
        let mut map = vec![(sp, target.clone())];
        map.extend(w.tparams[1..].iter().copied().zip(own.iter().map(|p| Ty::Param(*p))));
        let same = w.tparams.len() - 1 == own.len()
            && w.params.len() == g.params.len()
            && w.params.iter().zip(&g.params).all(|(a, b)| a.2 == b.2 && a.1.subst(&map) == b.1)
            && w.ret.subst(&map) == g.ret
            && w.wheres.is_empty()
            && g.wheres.is_empty()
            && w.tparams[1..].iter().zip(own).all(|(a, b)| self.tparams[*a as usize].bounds == self.tparams[*b as usize].bounds);
        if !same {
            let ps: Vec<String> = w
                .params
                .iter()
                .map(|p| {
                    let m = if p.2 { "mut " } else { "" };
                    if p.0 == "self" {
                        format!("{m}self")
                    } else {
                        format!("{m}{}: {}", p.0, self.show(&p.1.subst(&map)))
                    }
                })
                .collect();
            let r = w.ret.subst(&map);
            let ret = if r == Ty::Unit { String::new() } else { format!(" -> {}", self.show(&r)) };
            let hint = format!("trait `{tn}` announces `fn {}({}){ret}`", w.name, ps.join(", "));
            self.report(Diag::error(f.name.span, format!("`{}` does not match its trait", f.name.name)).hint(hint));
        }
    }

    fn signature(&mut self, f: &Rc<ast::FnDecl>, module: u32, owner: Option<TypeId>) -> FnId {
        let tparams = self.declare_tparams(&f.tparams);
        let mut wheres = vec![];
        for w in &f.wheres {
            let bs = self.bounds(&w.bounds);
            match self.scope.iter().find(|(n, _)| *n == w.name.name).map(|x| x.1) {
                Some(p) => wheres.extend(bs.into_iter().map(|b| (p, b))),
                None => self.report(Diag::error(w.name.span, format!("unknown type parameter `{}`", w.name.name))),
            }
        }
        let mut params: Vec<(String, Ty, bool)> = vec![];
        let mut has_self = false;
        for (i, p) in f.params.iter().enumerate() {
            let ty = match (&p.ty, owner) {
                (Some(t), _) => self.ty(t),
                (None, Some(o)) if i == 0 => {
                    has_self = true;
                    Ty::Named(o, self.types[o as usize].params.iter().map(|p| Ty::Param(*p)).collect())
                }
                (None, Some(_)) => {
                    self.report(Diag::error(p.name.span, "`self` must be the first parameter"));
                    Ty::Error
                }
                (None, None) if i == 0 && self.self_ty.is_some() => {
                    has_self = true;
                    self.self_ty.clone().unwrap_or(Ty::Error)
                }
                (None, None) => {
                    self.report(Diag::error(p.name.span, "`self` is only allowed in functions inside a struct or enum"));
                    Ty::Error
                }
            };
            if params.iter().any(|q| q.0 == p.name.name) {
                self.report(Diag::error(p.name.span, format!("parameter `{}` is used twice", p.name.name)));
            }
            params.push((p.name.name.clone(), ty, p.mutable));
        }
        if f.params.len() > 100 {
            self.report(Diag::error(f.name.span, "a function can have at most 100 parameters"));
        }
        if f.body.is_none() && self.self_ty.is_none() && !self.mods[module as usize].trusted {
            self.report(Diag::error(f.name.span, "`native fn` is reserved for the standard library"));
        }
        let ret = f.ret.as_ref().map_or(Ty::Unit, |t| self.ty(t));
        let full = match owner {
            Some(o) => format!("{}.{}", self.types[o as usize].name, f.name.name),
            None => f.name.name.clone(),
        };
        self.fns.push(FnSig {
            name: f.name.name.clone(),
            full,
            module,
            public: f.public,
            owner,
            has_self,
            tparams,
            wheres,
            params,
            ret,
            decl: f.clone(),
            scope: self.scope.clone(),
            impl_self: None,
        });
        self.fns.len() as u32 - 1
    }

    fn module_alias(&self, name: &str) -> Option<u32> {
        self.mods[self.m as usize].imports.iter().find(|(a, _)| a == name).map(|x| x.1)
    }

    /// The declaration of a type, for editors.
    fn type_decl(&self, id: TypeId) -> Option<Rc<ast::TypeDecl>> {
        let t = self.types.get(id as usize)?;
        self.mods[t.module as usize].ast.types.iter().find(|d| d.name.name == t.name).cloned()
    }

    fn type_use(&mut self, id: TypeId, at: Span) {
        if self.index.is_some() {
            if let Some(d) = self.type_decl(id) {
                let kind = if d.variants.is_some() { "enum" } else { "struct" };
                self.use_of(at, d.name.span, format!("{kind} {}", d.name.name));
            }
        }
    }

    fn field_use(&mut self, id: TypeId, name: &str, at: Span) {
        if self.index.is_some() {
            let words = self.types[id as usize].fields.iter().find(|f| f.name == name).map(|f| format!("{name}: {}", self.show(&f.ty)));
            if let (Some(d), Some(w)) = (self.type_decl(id), words) {
                if let Some(f) = d.fields.iter().find(|f| f.name.name == name) {
                    self.use_of(at, f.name.span, w);
                }
            }
        }
    }

    fn find_type(&mut self, module: Option<&Ident>, name: &Ident) -> Option<TypeId> {
        if let Some(m) = module {
            let Some(mi) = self.module_alias(&m.name) else {
                self.unknown_module(m);
                return None;
            };
            return match self.names[mi as usize].types.get(&name.name) {
                Some(t) if self.types[*t as usize].public => {
                    let t = *t;
                    self.type_use(t, name.span);
                    Some(t)
                }
                Some(_) => {
                    self.report(
                        Diag::error(name.span, format!("`{}` is private to module `{}`", name.name, m.name)).hint("mark it `pub` there"),
                    );
                    None
                }
                None => {
                    self.report(Diag::error(name.span, format!("module `{}` has no type `{}`", m.name, name.name)));
                    None
                }
            };
        }
        let found = self.names[self.m as usize].types.get(&name.name).or_else(|| self.names[0].types.get(&name.name));
        if let Some(t) = found.copied() {
            self.type_use(t, name.span);
            return Some(t);
        }
        let known = self.names[self.m as usize].types.keys().chain(self.names[0].types.keys());
        let hint = match name.name.as_str() {
            "String" | "Text" => Some("text has the type `Str`".into()),
            "Integer" | "Number" | "I64" => Some("whole numbers have the type `Int`".into()),
            "Double" => Some("decimal numbers have the type `Float`".into()),
            "Boolean" => Some("the type is `Bool`".into()),
            "Array" | "Vec" => Some("use `List[T]`".into()),
            "Dict" | "HashMap" => Some("use `Map[K, V]`".into()),
            "Void" | "Unit" => Some("the empty type is written `()`".into()),
            n => suggest(n, known.map(|s| s.as_str())),
        };
        let mut d = Diag::error(name.span, format!("unknown type `{}`", name.name));
        d.hint = hint;
        self.report(d);
        None
    }

    fn unknown_module(&mut self, m: &Ident) {
        let full = format!("std.{}", m.name);
        let std = crate::driver::STD.iter().any(|s| s.0 == full);
        let mut d = Diag::error(m.span, format!("unknown module `{}`", m.name));
        if std {
            d = d.hint(format!("add `import std.{}` at the top", m.name));
        }
        self.report(d);
    }

    fn ty(&mut self, t: &TypeExpr) -> Ty {
        match t {
            TypeExpr::Unit(_) => Ty::Unit,
            TypeExpr::Fn(a, r, _) => Ty::Fn(a.iter().map(|t| self.ty(t)).collect(), Box::new(self.ty(r))),
            TypeExpr::Named(m, n, args) => {
                if m.is_none() {
                    if let Some((_, p)) = self.scope.iter().find(|(s, _)| *s == n.name) {
                        let p = *p;
                        if !args.is_empty() {
                            self.report(Diag::error(n.span, format!("type parameter `{}` takes no arguments", n.name)));
                        }
                        return Ty::Param(p);
                    }
                    if let ("Self", Some(t)) = (n.name.as_str(), &self.self_ty) {
                        return t.clone();
                    }
                    if n.name == "Never" && self.mods[self.m as usize].trusted {
                        return Ty::Never;
                    }
                }
                let Some(id) = self.find_type(m.as_ref(), n) else { return Ty::Error };
                let mut a: Vec<Ty> = args.iter().map(|t| self.ty(t)).collect();
                if id == ids::RESULT && a.len() == 1 {
                    a.push(Ty::ERR);
                }
                let want = self.types[id as usize].params.clone();
                if a.len() != want.len() {
                    self.report(Diag::error(n.span, format!("`{}` needs {} type argument(s), found {}", n.name, want.len(), a.len())));
                    return Ty::Error;
                }
                for (p, t) in want.iter().zip(&a) {
                    for b in self.tparams[*p as usize].bounds.clone() {
                        self.pending.push(Pending { ty: t.clone(), bound: Some(b), span: n.span, what: String::new() });
                    }
                }
                Ty::Named(id, a)
            }
        }
    }

    // ---- for editors ----

    fn use_of(&mut self, at: Span, def: Span, words: String) {
        if let Some(i) = &mut self.index {
            i.uses.push((at, def, words));
        }
    }

    fn fn_words(&self, f: FnId) -> String {
        let s = &self.fns[f as usize];
        let ps: Vec<String> = s
            .params
            .iter()
            .map(|p| {
                let m = if p.2 { "mut " } else { "" };
                if p.0 == "self" {
                    format!("{m}self")
                } else {
                    format!("{m}{}: {}", p.0, self.show(&p.1))
                }
            })
            .collect();
        let ret = if s.ret == Ty::Unit { String::new() } else { format!(" -> {}", self.show(&s.ret)) };
        format!("fn {}({}){ret}", s.full, ps.join(", "))
    }

    fn finish_index(&mut self) -> Option<Index> {
        let mut out = self.index.take()?;
        for (span, t) in std::mem::take(&mut self.seen) {
            let t = self.infer.full(&t);
            out.exprs.push((span, self.show(&t), t.id()));
        }
        for (id, t) in self.types.iter().enumerate() {
            let mut m: Vec<(String, String)> =
                t.fields.iter().map(|f| (f.name.clone(), format!("{}: {}", f.name, self.show(&f.ty)))).collect();
            m.extend(t.methods.iter().map(|(n, f)| (n.clone(), self.fn_words(*f))));
            m.extend(t.variants.iter().flatten().map(|v| (v.0.clone(), format!("{}.{}", t.name, v.0))));
            for i in self.impls.iter().filter(|i| i.target == id as u32) {
                m.extend(self.traits[i.of as usize].methods.iter().map(|(n, f)| (n.clone(), self.fn_words(*f))));
            }
            m.sort();
            out.members.push(m);
        }
        for (mi, m) in self.mods.iter().enumerate() {
            let names = &self.names[mi];
            let fns = names.fns.iter().filter(|f| mi == 1 || self.fns[*f.1 as usize].public);
            let mut v: Vec<(String, String)> = fns.map(|(n, f)| (n.clone(), self.fn_words(*f))).collect();
            let consts = names.consts.iter().filter(|c| mi == 1 || self.consts[*c.1 as usize].decl.public);
            v.extend(consts.map(|(n, _)| (n.clone(), format!("const {n}"))));
            let types = names.types.iter().filter(|t| mi == 1 || self.types[*t.1 as usize].public);
            v.extend(types.map(|(n, _)| (n.clone(), format!("type {n}"))));
            v.sort();
            out.modules.push((m.name.clone(), v));
        }
        Some(out)
    }

    // ---- bounds ----

    fn satisfies(&self, t: &Ty, b: Bound, seen: &mut Vec<TypeId>) -> bool {
        match self.infer.head(t) {
            Ty::Error | Ty::Never | Ty::Var(_) => true,
            Ty::Unit => matches!(b, Bound::Eq | Bound::Key),
            Ty::Fn(..) => false,
            Ty::Param(p) => {
                self.tparams[p as usize].bounds.iter().any(|x| x.implies(b)) || self.wheres.iter().any(|(q, x)| *q == p && x.implies(b))
            }
            Ty::Named(i, a) if matches!(b, Bound::Trait(_)) => {
                let Bound::Trait(t) = b else { return false };
                self.impls.iter().find(|d| d.of == t && d.target == i).is_some_and(|d| {
                    d.params.iter().zip(&a).all(|(p, t)| self.tparams[*p as usize].bounds.iter().all(|b| self.satisfies(t, *b, seen)))
                })
            }
            Ty::Named(ids::INT | ids::STR, _) => true,
            Ty::Named(ids::BOOL, _) => b != Bound::Ord,
            Ty::Named(ids::FLOAT, _) => b != Bound::Key,
            Ty::Named(_, _) if b == Bound::Ord => false,
            Ty::Named(ids::LIST | ids::SET | ids::MAP, a) => a.iter().all(|t| self.satisfies(t, b, seen)),
            Ty::Named(i, a) => {
                if seen.contains(&i) {
                    return a.iter().all(|t| self.satisfies(t, b, seen));
                }
                seen.push(i);
                let d = &self.types[i as usize];
                let map: Vec<(u32, Ty)> = d.params.iter().copied().zip(a).collect();
                let payload = d.fields.iter().map(|f| &f.ty).chain(d.variants.iter().flatten().flat_map(|v| &v.1));
                let ok = payload.into_iter().all(|t| self.satisfies(&t.subst(&map), b, seen));
                seen.pop();
                ok
            }
        }
    }

    fn settle(&mut self) {
        for p in std::mem::take(&mut self.pending) {
            match p.bound {
                None => {
                    if Infer::has_vars(&self.infer.full(&p.ty)) {
                        self.report(
                            Diag::error(p.span, format!("cannot work out the type of {}", p.what))
                                .hint("write the type, for example `let items: List[Int] = []`"),
                        );
                    }
                }
                Some(b) if !self.satisfies(&p.ty, b, &mut vec![]) => {
                    let t = self.show(&p.ty);
                    if let Bound::Trait(tr) = b {
                        let n = self.traits[tr as usize].name.clone();
                        let hint = match self.infer.head(&p.ty) {
                            Ty::Param(_) => format!("add the bound: `[{t}: {n}]`"),
                            Ty::Named(..) => format!("write `impl {n} for {t} {{ ... }}`"),
                            _ => "only structs, enums and built-in types can have traits".into(),
                        };
                        self.report(Diag::error(p.span, format!("{t} does not implement `{n}`")).hint(hint));
                        continue;
                    }
                    let (what, why) = match b {
                        Bound::Trait(_) => ("", ""),
                        Bound::Eq => ("compared with `==`", "functions cannot be compared"),
                        Bound::Ord => ("ordered", "only Int, Float and Str have an order"),
                        Bound::Key => ("used as a Map key or Set item", "Float and functions cannot be keys, alone or inside another type"),
                    };
                    let mut d = Diag::error(p.span, format!("values of type {t} cannot be {what}")).hint(why);
                    if let Ty::Param(_) = self.infer.head(&p.ty) {
                        d = d.hint(format!("add the bound: `[{t}: {b:?}]`"));
                    }
                    self.report(d);
                }
                _ => {}
            }
        }
        for (ty, slot, span) in std::mem::take(&mut self.decodes) {
            let ty = self.infer.full(&ty);
            if matches!(ty, Ty::Error | Ty::Never) {
                continue;
            }
            // The first entry of each call is reserved, so the program can name it already.
            let mut known = vec![(ty.clone(), slot as u32)];
            let made = self.shape(&ty, &mut known).map(|s| self.shapes[slot] = s);
            if let Err((why, hint)) = made {
                self.report(Diag::error(span, why).hint(hint));
            }
        }
    }

    /// The number of the shape of a type, for the inside of another one.
    fn shape_of(&mut self, ty: &Ty, known: &mut Vec<(Ty, u32)>) -> Result<u32, (String, String)> {
        if let Some((_, i)) = known.iter().find(|(t, _)| t == ty) {
            return Ok(*i);
        }
        if known.len() >= 1000 {
            return Err(("the type to read is too large".into(), "read parts of it with `.at(name)`".into()));
        }
        let i = self.shapes.len() as u32;
        self.shapes.push(Shape::Unit);
        known.push((ty.clone(), i));
        self.shapes[i as usize] = self.shape(ty, known)?;
        Ok(i)
    }

    fn shape(&mut self, ty: &Ty, known: &mut Vec<(Ty, u32)>) -> Result<Shape, (String, String)> {
        let cannot = |s: &Self, why: &str| Err((format!("{} cannot be read from JSON", s.show(ty)), why.to_string()));
        let (id, args) = match ty {
            Ty::Unit => return Ok(Shape::Unit),
            Ty::Named(id, args) => (*id, args),
            Ty::Param(_) => return cannot(self, "`json.to` needs a real type here, not a type parameter; call it where the type is known"),
            Ty::Fn(..) => return cannot(self, "JSON holds data, not functions"),
            _ => {
                return Err((
                    "cannot work out which type to read".into(),
                    "write the type, for example `let notes: List[Note] = json.to(j)?`".into(),
                ))
            }
        };
        let d = &self.types[id as usize];
        let trusted = self.mods[d.module as usize].trusted;
        match id {
            ids::INT => return Ok(Shape::Int),
            ids::FLOAT => return Ok(Shape::Float),
            ids::BOOL => return Ok(Shape::Bool),
            ids::STR => return Ok(Shape::Str),
            ids::LIST => return Ok(Shape::List(self.shape_of(&args[0], known)?)),
            ids::SET => return Ok(Shape::Set(self.shape_of(&args[0], known)?)),
            ids::OPTION => return Ok(Shape::Option(self.shape_of(&args[0], known)?)),
            ids::MAP => {
                let numbers = match args[0].id() {
                    Some(ids::STR) => false,
                    Some(ids::INT) => true,
                    _ => return cannot(self, "names in JSON are text, so only maps with Str or Int as keys can be read"),
                };
                return Ok(Shape::Map(numbers, self.shape_of(&args[1], known)?));
            }
            _ if trusted && d.name == "Json" => return Ok(Shape::Json),
            _ if trusted => return cannot(self, "use a struct, an enum, or a built-in type like List and Map"),
            _ => {}
        }
        // Reading must not get around a module that makes its values itself.
        if d.module != self.m && d.fields.iter().any(|f| !f.public) {
            return cannot(self, "it has private fields; let the module that defines it read it");
        }
        let map: Vec<(u32, Ty)> = d.params.iter().copied().zip(args.iter().cloned()).collect();
        if let Some(variants) = &d.variants {
            let variants: Vec<(String, Vec<Ty>)> =
                variants.iter().map(|(n, p)| (n.clone(), p.iter().map(|t| t.subst(&map)).collect())).collect();
            let mut out = vec![];
            for (name, payload) in variants {
                let inside = payload.iter().map(|t| self.shape_of(t, known)).collect::<Result<_, _>>()?;
                out.push((name, inside));
            }
            return Ok(Shape::Enum(id, out));
        }
        let fields: Vec<(String, Ty)> = d.fields.iter().map(|f| (f.name.clone(), f.ty.subst(&map))).collect();
        let mut out = vec![];
        for (name, t) in fields {
            out.push((name, self.shape_of(&t, known)?));
        }
        Ok(Shape::Struct(id, out))
    }

    fn is_json_to(&self, f: FnId) -> bool {
        let f = &self.fns[f as usize];
        f.name == "to" && self.mods[f.module as usize].name == "std.json"
    }

    // ---- bodies ----

    fn open(&mut self, ret: Ty, script: bool) {
        self.ctx.push(FnCtx { locals: vec![], scopes: vec![vec![]], ret, captures: vec![], loops: vec![], script });
    }
    fn close(&mut self) -> FnCtx {
        self.pop_scope();
        self.ctx.pop().expect("open context")
    }
    fn cx(&mut self) -> &mut FnCtx {
        self.ctx.last_mut().expect("open context")
    }

    fn const_body(&mut self, i: usize) -> HFn {
        let (m, decl) = (self.consts[i].module, self.consts[i].decl.clone());
        self.m = m;
        self.scope.clear();
        self.wheres.clear();
        self.open(Ty::Unit, false);
        fn fixed(e: &Expr) -> Option<Span> {
            use ExprKind::*;
            match &e.kind {
                Int(_) | Float(_) | Bool(_) | Unit | Name(_) => None,
                Field(b, _) | Neg(b) | Not(b) => fixed(b),
                Wrap(_, e) => e.as_deref().and_then(fixed),
                Str(p) => p.iter().find_map(|p| if let StrPart::Expr(e) = p { fixed(e) } else { None }),
                List(v) => v.iter().find_map(fixed),
                Map(v) => v.iter().find_map(|(k, v)| fixed(k).or_else(|| fixed(v))),
                Struct(_, _, f) => f.iter().find_map(|(_, e)| fixed(e)),
                Binary(_, a, b, _) | And(a, b) | Or(a, b) => fixed(a).or_else(|| fixed(b)),
                _ => Some(e.span),
            }
        }
        let ty = decl.ty.as_ref().map(|t| self.ty(t));
        let (h, t) = match fixed(&decl.value) {
            Some(s) => self.fail(
                Diag::error(s, "a `const` must be a fixed value")
                    .hint("literals, operators, lists, maps, structs and earlier constants are allowed"),
            ),
            None => match &ty {
                Some(t) => (self.coerce(&decl.value, t), t.clone()),
                None => self.expr(&decl.value, Want::Any),
            },
        };
        self.pending.push(Pending { ty: t.clone(), bound: None, span: decl.name.span, what: format!("`{}`", decl.name.name) });
        self.settle();
        self.close();
        self.consts[i].ty = Some(self.infer.full(&t));
        HFn {
            name: format!("const {}", decl.name.name),
            core: false,
            nparams: 0,
            mut_params: vec![],
            captures: vec![],
            nlocals: 0,
            names: vec![],
            body: h,
        }
    }

    fn fn_body(&mut self, i: usize) -> HFnKind {
        let s = &self.fns[i];
        let decl = s.decl.clone();
        self.m = s.module;
        let trusted = self.mods[s.module as usize].trusted;
        let full = s.full.clone();
        let Some(body) = &decl.body else {
            if s.impl_self.is_some() {
                self.settle();
                return HFnKind::Abstract;
            }
            let name = if s.module == 0 || s.owner.is_some() { full } else { format!("{}.{full}", self.mods[s.module as usize].name) };
            self.settle();
            return HFnKind::Native(name);
        };
        self.scope = s.scope.clone();
        self.wheres = s.wheres.clone();
        let (params, ret) = (s.params.clone(), s.ret.clone());
        self.self_ty = s.impl_self.clone();
        self.open(ret.clone(), false);
        for ((name, ty, mutable), p) in params.iter().zip(&decl.params) {
            self.declare(&Ident { name: name.clone(), span: p.name.span }, ty.clone(), *mutable);
            self.cx().locals.last_mut().expect("just declared").used = true;
        }
        let body = self.body(body, &ret);
        self.settle();
        self.self_ty = None;
        let cx = self.close();
        HFnKind::Reed(HFn {
            name: full,
            core: trusted,
            nparams: params.len() as u32,
            mut_params: params.iter().enumerate().filter(|(_, p)| p.2).map(|(i, _)| i as u32).collect(),
            captures: vec![],
            nlocals: cx.locals.len() as u32,
            names: local_names(&cx),
            body,
        })
    }

    fn body(&mut self, b: &Block, ret: &Ty) -> H {
        if self.infer.head(ret) == Ty::Unit {
            return self.block(b, Want::Stmt).0;
        }
        let (h, got) = self.block(b, Want::Ty(ret));
        if self.infer.head(&got) == Ty::Unit
            && !matches!(self.infer.head(ret), Ty::Var(_) | Ty::Error)
            && !b.stmts.last().is_some_and(|s| matches!(s, Stmt::Expr(_)))
        {
            let end = Span { start: b.span.end.saturating_sub(1), ..b.span };
            let t = self.show(ret);
            let mut d = Diag::error(end, format!("this function must end with a value of type {t}"));
            d.hint = Some(if *ret == Ty::result(Ty::Unit, Ty::ERR) {
                "finish with `ok()`".into()
            } else {
                "the last line of a function is its result".to_string()
            });
            self.report(d);
        } else {
            self.expect_ty(ret, &got, tail_span(b));
        }
        h
    }

    /// Top-level statements and tests: may use `?`, which stops the script with the error.
    fn script(&mut self, b: &Block, name: String) -> HFn {
        self.scope.clear();
        self.wheres.clear();
        self.open(Ty::result(Ty::Unit, Ty::ERR), true);
        let (h, _) = self.block_inner(b, Want::Stmt);
        self.settle();
        let cx = self.close();
        let done = H { kind: HK::Make(ids::RESULT, 0, vec![unit(b.span)]), span: b.span };
        let body = H { kind: HK::Block(vec![h, done]), span: b.span };
        HFn {
            name,
            core: false,
            nparams: 0,
            mut_params: vec![],
            captures: vec![],
            nlocals: cx.locals.len() as u32,
            names: local_names(&cx),
            body,
        }
    }

    fn pop_scope(&mut self) {
        let repl = self.repl;
        let cx = self.cx();
        let mut unused = vec![];
        for id in cx.scopes.pop().unwrap_or_default() {
            let l = &cx.locals[id as usize];
            if let (false, Some(span), false) = (l.used || repl, l.span, l.name.starts_with('_')) {
                unused.push(Diag::warn(span, format!("`{}` is never used", l.name)).hint("remove it, or start the name with `_`"));
            }
        }
        for d in unused {
            self.report(d);
        }
    }

    fn declare(&mut self, name: &Ident, ty: Ty, mutable: bool) -> u32 {
        let repl_top = self.repl && self.ctx.len() == 1 && self.ctx[0].script && self.ctx[0].scopes.len() == 1;
        let cx = self.cx();
        let twice = cx.scopes.last().is_some_and(|s| s.iter().any(|i| cx.locals[*i as usize].name == name.name));
        let id = cx.locals.len() as u32;
        let keep = !matches!(name.name.as_str(), "_");
        cx.locals.push(Local { name: name.name.clone(), ty, mutable, captured: false, used: false, span: Some(name.span) });
        if keep {
            if let Some(s) = cx.scopes.last_mut() {
                s.push(id);
            }
        }
        if twice && keep && !repl_top {
            self.report(
                Diag::error(name.span, format!("`{}` already exists here", name.name))
                    .hint("choose another name, or make it a `var` and assign to it"),
            );
        }
        id
    }

    /// Finds a variable; one from an outer function is copied into the closure.
    fn lookup(&mut self, name: &str) -> Option<u32> {
        let find = |cx: &FnCtx| cx.scopes.iter().rev().find_map(|s| s.iter().rev().find(|i| cx.locals[**i as usize].name == name).copied());
        let (level, mut id) = self.ctx.iter().enumerate().rev().find_map(|(l, cx)| find(cx).map(|i| (l, i)))?;
        self.ctx[level].locals[id as usize].used = true;
        for l in level + 1..self.ctx.len() {
            let ty = self.ctx[l - 1].locals[id as usize].ty.clone();
            let cx = &mut self.ctx[l];
            let inner = cx.locals.len() as u32;
            cx.locals.push(Local { name: name.into(), ty, mutable: false, captured: true, used: true, span: None });
            cx.scopes[0].push(inner);
            cx.captures.push((id, inner));
            id = inner;
        }
        Some(id)
    }

    fn block(&mut self, b: &Block, want: Want) -> Typed {
        self.cx().scopes.push(vec![]);
        let r = self.block_inner(b, want);
        self.pop_scope();
        r
    }

    fn block_inner(&mut self, b: &Block, want: Want) -> Typed {
        let mut out = vec![];
        let mut never = false;
        let mut ty = Ty::Unit;
        for (i, s) in b.stmts.iter().enumerate() {
            if never {
                self.report(Diag::warn(stmt_span(s), "this code can never run"));
                ty = Ty::Never;
            }
            let last = i + 1 == b.stmts.len();
            if self.debug && !self.mods[self.m as usize].trusted {
                out.push(H { kind: HK::Pause, span: stmt_span(s) });
            }
            let (h, t) = match s {
                Stmt::Expr(e) if last => self.expr(e, want),
                s => self.stmt(s),
            };
            never = self.infer.head(&t) == Ty::Never;
            out.push(h);
            if last {
                ty = if ty == Ty::Never { Ty::Never } else { t };
            }
        }
        if out.is_empty() {
            return (unit(b.span), Ty::Unit);
        }
        (H { kind: HK::Block(out), span: b.span }, ty)
    }

    fn stmt(&mut self, s: &Stmt) -> Typed {
        match s {
            Stmt::Expr(e) => self.expr(e, Want::Stmt),
            Stmt::Discard(e) => {
                let (h, t) = self.expr(e, Want::Any);
                let span = h.span;
                let ty = if self.infer.head(&t) == Ty::Never { Ty::Never } else { Ty::Unit };
                (H { kind: HK::Block(vec![h, unit(span)]), span }, ty)
            }
            Stmt::Let { name, mutable, ty, value } => {
                let (h, t) = match ty {
                    Some(t) => {
                        let t = self.ty(t);
                        (self.coerce(value, &t), t)
                    }
                    None => self.expr(value, Want::Any),
                };
                if self.infer.too_big(&t, &mut 5_000) {
                    return self.fail(
                        Diag::error(name.span, "the type of this value is too large")
                            .hint("use a struct without type parameters for part of it"),
                    );
                }
                if matches!(self.infer.head(&t), Ty::Unit) && ty.is_none() {
                    self.report(Diag::error(value.span, "this gives no value, so it cannot be stored"));
                }
                self.pending.push(Pending { ty: t.clone(), bound: None, span: name.span, what: format!("`{}`", name.name) });
                if name.name == "_" {
                    self.report(Diag::error(name.span, "`let _` is not needed").hint("write `_ = value` to ignore a value"));
                }
                // `let x = return` declares nothing that can be reached.
                let never = self.infer.head(&t) == Ty::Never;
                let id = self.declare(name, if never { Ty::Error } else { t }, *mutable);
                (H { kind: HK::Let(id, Box::new(h)), span: name.span }, if never { Ty::Never } else { Ty::Unit })
            }
            Stmt::Assign { target, op, value, span } => {
                let (p, pt) = self.expr(target, Want::Any);
                self.require_place(&p, "assign to");
                let whole = target.span.to(value.span);
                let kind = match op {
                    None => HK::Assign(Box::new(p), Box::new(self.coerce(value, &pt))),
                    Some(op) => {
                        let (v, vt) = self.expr(value, Want::Ty(&pt));
                        match self.arith(*op, &pt, &vt, target.span, *span, value.span) {
                            Ok(num) => HK::AssignOp(*op, num, Box::new(p), Box::new(v)),
                            Err(()) => HK::Lit(Lit::Unit),
                        }
                    }
                };
                (H { kind, span: whole }, Ty::Unit)
            }
            Stmt::While(c, b) => {
                let forever = matches!(c, Cond::Expr(Expr { kind: ExprKind::Bool(true), .. }));
                self.cx().scopes.push(vec![]);
                let c = self.cond(c);
                self.cx().loops.push(false);
                let (h, _) = self.block(b, Want::Stmt);
                let broke = self.cx().loops.pop() == Some(true);
                self.pop_scope();
                let ty = if forever && !broke { Ty::Never } else { Ty::Unit };
                (H { kind: HK::While(Box::new(c), Box::new(h)), span: b.span }, ty)
            }
            Stmt::For { vars, iter, body } => self.for_loop(vars, iter, body),
        }
    }

    fn for_loop(&mut self, vars: &[Ident], iter: &Iter, body: &Block) -> Typed {
        self.cx().scopes.push(vec![]);
        enum Src {
            Range(H, H),
            Each(Each, H),
        }
        let (src, tys) = match iter {
            Iter::Range(a, b) => {
                let a = self.coerce(a, &Ty::INT);
                let b = self.coerce(b, &Ty::INT);
                if vars.len() == 2 {
                    self.report(Diag::error(vars[1].span, "a range gives one value at a time"));
                }
                (Src::Range(a, b), vec![Ty::INT])
            }
            Iter::Expr(e) => {
                let (h, t) = self.expr(e, Want::Any);
                let two = vars.len() == 2;
                let (each, tys) = match self.infer.head(&t) {
                    Ty::Named(ids::LIST, a) if two => (Each::List, vec![Ty::INT, a[0].clone()]),
                    Ty::Named(ids::LIST, a) => (Each::List, a),
                    Ty::Named(ids::MAP, a) => {
                        if !two {
                            self.report(
                                Diag::error(vars[0].span, "looping over a Map gives a key and a value")
                                    .hint("write `for key, value in map`, or loop over `map.keys()`"),
                            );
                        }
                        (Each::Map, a)
                    }
                    Ty::Named(ids::SET, a) if !two => (Each::Set, a),
                    Ty::Named(ids::STR, _) if !two => (Each::Str, vec![Ty::STR]),
                    Ty::Error => (Each::List, vec![Ty::Error; 2]),
                    Ty::Named(ids::INT, _) => {
                        self.report(Diag::error(e.span, "cannot loop over an Int").hint("write a range: `for i in 0..n`"));
                        (Each::List, vec![Ty::Error; 2])
                    }
                    t => {
                        let s = self.show(&t);
                        self.report(Diag::error(e.span, format!("cannot loop over {s} with {} variable(s)", vars.len())));
                        (Each::List, vec![Ty::Error; 2])
                    }
                };
                (Src::Each(each, h), tys)
            }
        };
        let ids: Vec<u32> =
            vars.iter().zip(tys.iter().chain(std::iter::repeat(&Ty::Error))).map(|(v, t)| self.declare(v, t.clone(), false)).collect();
        self.cx().loops.push(false);
        let (h, _) = self.block(body, Want::Stmt);
        self.cx().loops.pop();
        self.pop_scope();
        let b = Box::new(h);
        let kind = match src {
            Src::Range(x, y) => HK::ForRange(ids[0], Box::new(x), Box::new(y), b),
            Src::Each(kind, i) => HK::ForEach { kind, vars: ids, iter: Box::new(i), body: b },
        };
        (H { kind, span: body.span }, Ty::Unit)
    }

    fn cond(&mut self, c: &Cond) -> HCond {
        match c {
            Cond::Expr(e) => HCond::Expr(self.coerce(e, &Ty::BOOL)),
            Cond::Let(p, e) => {
                let (h, t) = self.expr(e, Want::Any);
                let p = self.pattern(p, &t);
                HCond::Let(p, h)
            }
        }
    }

    fn pattern(&mut self, p: &Pattern, ty: &Ty) -> HPat {
        let lit = |c: &mut Self, t: Ty, l: Lit| {
            c.expect_ty(ty, &t, p.span);
            HPat::Lit(l)
        };
        match &p.kind {
            PatKind::Wild => HPat::Wild,
            PatKind::Or(all) => {
                let before = self.cx().locals.len();
                let out = all.iter().map(|p| self.pattern(p, ty)).collect();
                if self.cx().locals.len() > before {
                    self.report(
                        Diag::error(p.span, "a pattern with `|` cannot give names to values").hint("use `_`, or write separate cases"),
                    );
                }
                HPat::Or(out)
            }
            PatKind::Bind(n) => HPat::Bind(self.declare(&Ident { name: n.clone(), span: p.span }, ty.clone(), false)),
            PatKind::Int(n) => lit(self, Ty::INT, Lit::Int(*n)),
            PatKind::Float(f) => lit(self, Ty::FLOAT, Lit::Float(*f)),
            PatKind::Str(s) => lit(self, Ty::STR, Lit::Str(s.clone())),
            PatKind::Bool(b) => lit(self, Ty::BOOL, Lit::Bool(*b)),
            PatKind::Wrap(k, subs) => {
                let (id, tag) = wrap_tag(k);
                // `ok` for something that may only be missing, or `some` for something that may fail.
                let hint = match (id, self.infer.head(ty)) {
                    (ids::RESULT, Ty::Named(ids::OPTION, _)) => {
                        "this may be missing, it does not carry an error: use `some(...)` and `none`"
                    }
                    (ids::OPTION, Ty::Named(ids::RESULT, _)) => "this may fail: use `ok(...)` and `err(...)`",
                    _ => return self.variant_pat(id, tag, subs, ty, p.span),
                };
                let shown = self.show(ty);
                self.report(Diag::error(p.span, format!("`{k}` does not fit {shown}")).hint(hint));
                // The names exist all the same, so that they are not reported as well.
                subs.iter().for_each(|s| drop(self.pattern(s, &Ty::Error)));
                HPat::Wild
            }
            PatKind::Variant(m, t, v, subs) => {
                let Some(id) = self.find_type(m.as_ref(), t) else { return HPat::Wild };
                match self.variant_tag(id, v) {
                    Some(tag) => self.variant_pat(id, tag, subs, ty, p.span),
                    None => HPat::Wild,
                }
            }
        }
    }

    fn variant_tag(&mut self, id: TypeId, v: &Ident) -> Option<u32> {
        let d = &self.types[id as usize];
        let vs = d.variants.as_ref();
        if let Some(i) = vs.and_then(|vs| vs.iter().position(|x| x.0 == v.name)) {
            if self.index.is_some() {
                if let Some(d) = self.type_decl(id) {
                    if let Some((n, _)) = d.variants.iter().flatten().find(|x| x.0.name == v.name) {
                        self.use_of(v.span, n.span, format!("{}.{}", d.name.name, v.name));
                    }
                }
            }
            return Some(i as u32);
        }
        let mut diag = Diag::error(v.span, format!("`{}` has no variant `{}`", d.name, v.name));
        diag.hint = suggest(&v.name, vs.into_iter().flatten().map(|x| x.0.as_str()));
        self.report(diag);
        None
    }

    fn variant_pat(&mut self, id: TypeId, tag: u32, subs: &[Pattern], ty: &Ty, span: Span) -> HPat {
        let args: Vec<Ty> = self.types[id as usize].params.clone().iter().map(|_| self.infer.fresh()).collect();
        let d = &self.types[id as usize];
        let map: Vec<(u32, Ty)> = d.params.iter().copied().zip(args.iter().cloned()).collect();
        let (name, payload) = d.variants.as_ref().map(|v| v[tag as usize].clone()).unwrap_or_default();
        self.expect_ty(ty, &Ty::Named(id, args), span);
        if payload.len() != subs.len() {
            self.report(Diag::error(span, format!("`{name}` holds {} value(s), but the pattern has {}", payload.len(), subs.len())));
            return HPat::Wild;
        }
        HPat::Variant(id, tag, subs.iter().zip(&payload).map(|(p, t)| self.pattern(p, &t.subst(&map))).collect())
    }

    // ---- expressions ----

    fn coerce(&mut self, e: &Expr, ty: &Ty) -> H {
        let (h, t) = self.expr(e, Want::Ty(ty));
        self.expect_ty(ty, &t, e.span);
        h
    }

    fn expr(&mut self, e: &Expr, want: Want) -> Typed {
        let r = self.expr_inner(e, want);
        if self.index.is_some() {
            self.seen.push((e.span, r.1.clone()));
        }
        r
    }

    fn expr_inner(&mut self, e: &Expr, want: Want) -> Typed {
        let (h, t) = match (&e.kind, want) {
            (ExprKind::If(c, a, b), _) => return self.if_expr(c, a, b.as_deref(), want, e.span),
            (ExprKind::Match(s, arms), _) => return self.match_expr(s, arms, want, e.span),
            (ExprKind::Block(b), _) => return self.block(b, want),
            (_, Want::Stmt) => self.value(e, None),
            (_, Want::Any) => return self.value(e, None),
            (_, Want::Ty(t)) => return self.value(e, Some(t)),
        };
        // A value in statement position.
        if self.index.is_some() {
            self.seen.push((e.span, t.clone()));
        }
        match self.infer.head(&t) {
            Ty::Unit | Ty::Never | Ty::Error => return (h, t),
            Ty::Named(ids::RESULT, _) => {
                self.report(
                    Diag::error(e.span, "this can fail, but the error is ignored")
                        .hint("add `?` to pass the error on, handle it with `match`, or write `_ = ...` to ignore it on purpose"),
                );
            }
            _ if !matches!(h.kind, HK::Call(..) | HK::CallTrait(..) | HK::CallValue(..) | HK::Try(_)) => {
                self.report(Diag::error(e.span, "this value is never used").hint("store it with `let`, or remove it"));
            }
            _ => {}
        }
        let span = h.span;
        (H { kind: HK::Block(vec![h, unit(span)]), span }, Ty::Unit)
    }

    fn join(&mut self, a: Ty, b: Ty, span: Span) -> Ty {
        if self.infer.head(&a) == Ty::Never {
            return b;
        }
        self.expect_ty(&a, &b, span);
        a
    }

    fn if_expr(&mut self, c: &Cond, a: &Block, b: Option<&Expr>, want: Want, span: Span) -> Typed {
        self.cx().scopes.push(vec![]);
        let c = self.cond(c);
        let (ah, at) = self.block(a, if b.is_none() { Want::Stmt } else { want });
        self.pop_scope();
        let (bh, ty) = match b {
            None => {
                if let Want::Ty(t) = want {
                    if !matches!(self.infer.head(t), Ty::Unit | Ty::Error | Ty::Var(_)) {
                        let t = self.show(t);
                        return self.fail(Diag::error(span, format!("this `if` must give a value of type {t}, so it needs an `else`")));
                    }
                }
                (None, Ty::Unit)
            }
            Some(b) => {
                let (bh, bt) = self.expr(b, want);
                let at_span = b.span;
                (Some(Box::new(bh)), self.join(at, bt, at_span))
            }
        };
        (H { kind: HK::If(Box::new(c), Box::new(ah), bh), span }, ty)
    }

    fn match_expr(&mut self, s: &Expr, arms: &[ast::Arm], want: Want, span: Span) -> Typed {
        let (sh, st) = self.expr(s, Want::Any);
        let mut out: Vec<HArm> = vec![];
        let mut ty = Ty::Never;
        for arm in arms {
            self.cx().scopes.push(vec![]);
            let pattern = self.pattern(&arm.pattern, &st);
            let guard = arm.guard.as_ref().map(|g| self.coerce(g, &Ty::BOOL));
            let (body, t) = self.expr(&arm.body, want);
            self.pop_scope();
            ty = self.join(ty, t, arm.body.span);
            out.push(HArm { pattern, guard, body });
        }
        let st = self.infer.full(&st);
        if st == Ty::Error
            || self.diags.iter().any(|d| !d.warning && d.span.file == span.file && d.span.start >= span.start && d.span.end <= span.end)
        {
            return (H { kind: HK::Match(Box::new(sh), out), span }, ty);
        }
        let mut warns = vec![];
        let mut rows: Vec<Vec<&HPat>> = vec![];
        {
            let head = |t: &Ty| self.infer.head(t);
            let gap = |rows: &[Vec<&HPat>]| exhaustive::missing(&self.types, &head, rows, std::slice::from_ref(&st), &mut 20_000);
            for (h, arm) in out.iter().zip(arms) {
                if !rows.is_empty() && gap(&rows).is_none() {
                    warns.push(Diag::warn(arm.pattern.span, "this case can never be reached"));
                }
                // A case with a condition may not apply, so it covers nothing for sure.
                if h.guard.is_none() {
                    rows.push(vec![&h.pattern]);
                }
            }
            if let Some(w) = gap(&rows) {
                let what = w.join("");
                let msg = if what == "_" {
                    "this `match` does not cover every value".into()
                } else {
                    format!("this `match` does not cover `{what}`")
                };
                warns.push(Diag::error(s.span, msg).hint("add the missing case, or `_ => ...` for everything else"));
            }
        }
        for w in warns {
            self.report(w);
        }
        (H { kind: HK::Match(Box::new(sh), out), span }, ty)
    }

    fn value(&mut self, e: &Expr, want: Option<&Ty>) -> Typed {
        let span = e.span;
        let mk = |kind| H { kind, span };
        match &e.kind {
            ExprKind::Int(n) => (mk(HK::Lit(Lit::Int(*n))), Ty::INT),
            ExprKind::Float(f) => (mk(HK::Lit(Lit::Float(*f))), Ty::FLOAT),
            ExprKind::Bool(b) => (mk(HK::Lit(Lit::Bool(*b))), Ty::BOOL),
            ExprKind::Unit => (mk(HK::Lit(Lit::Unit)), Ty::Unit),
            ExprKind::Str(parts) => {
                if let [StrPart::Lit(s)] = parts.as_slice() {
                    return (mk(HK::Lit(Lit::Str(s.clone()))), Ty::STR);
                }
                let mut out = vec![];
                for p in parts {
                    out.push(match p {
                        StrPart::Lit(s) if s.is_empty() => continue,
                        StrPart::Lit(s) => mk(HK::Lit(Lit::Str(s.clone()))),
                        StrPart::Expr(e) => self.expr(e, Want::Any).0,
                    });
                }
                (mk(HK::Interp(out)), Ty::STR)
            }
            ExprKind::Name(n) => self.name(n, span),
            ExprKind::Field(b, f) => self.field(b, f, span),
            ExprKind::Call(f, args) => self.call(f, args, span),
            ExprKind::Index(b, i) => {
                let (bh, bt) = self.expr(b, Want::Any);
                let (map, key, val) = match self.infer.head(&bt) {
                    Ty::Named(ids::LIST, a) => (false, Ty::INT, a[0].clone()),
                    Ty::Named(ids::MAP, a) => (true, a[0].clone(), a[1].clone()),
                    Ty::Error => (false, Ty::Error, Ty::Error),
                    t => {
                        let s = self.show(&t);
                        let mut d = Diag::error(b.span, format!("{s} cannot be indexed with `[...]`"));
                        if t == Ty::STR {
                            d = d.hint("text has no fast index because characters vary in size; use `.slice(from, to)` or `.chars()`");
                        }
                        return self.fail(d);
                    }
                };
                let ih = self.coerce(i, &key);
                (mk(HK::Index { base: Box::new(bh), index: Box::new(ih), map }), val)
            }
            ExprKind::List(items) => {
                let t = match want.map(|w| self.infer.head(w)) {
                    Some(Ty::Named(ids::LIST, a)) => a[0].clone(),
                    _ => self.infer.fresh(),
                };
                let hs = items.iter().map(|i| self.coerce(i, &t)).collect();
                (mk(HK::List(hs)), Ty::list(t))
            }
            ExprKind::Map(items) => {
                let (k, v) = match want.map(|w| self.infer.head(w)) {
                    Some(Ty::Named(ids::MAP, a)) => (a[0].clone(), a[1].clone()),
                    _ => (self.infer.fresh(), self.infer.fresh()),
                };
                let hs = items.iter().map(|(a, b)| (self.coerce(a, &k), self.coerce(b, &v))).collect();
                self.pending.push(Pending { ty: k.clone(), bound: Some(Bound::Key), span, what: String::new() });
                (mk(HK::Map(hs)), Ty::Named(ids::MAP, vec![k, v]))
            }
            ExprKind::Wrap(k, inner) => {
                let (id, tag) = wrap_tag(k);
                let inside = match want.map(|w| self.infer.head(w)) {
                    Some(Ty::Named(i, a)) if i == id => a,
                    _ if id == ids::OPTION => vec![self.infer.fresh()],
                    _ => vec![self.infer.fresh(), self.infer.fresh()],
                };
                let hs = inner.iter().map(|e| self.coerce(e, &inside[if *k == "err" { 1 } else { 0 }])).collect();
                (mk(HK::Make(id, tag, hs)), Ty::Named(id, inside))
            }
            ExprKind::Struct(m, n, fields) => self.struct_lit(m.as_ref(), n, fields, span),
            ExprKind::Neg(x) => {
                let (h, t) = self.expr(x, Want::Any);
                let num = match self.infer.head(&t) {
                    Ty::Named(ids::INT, _) | Ty::Error => Num::Int,
                    Ty::Named(ids::FLOAT, _) => Num::Float,
                    _ => {
                        let s = self.show(&t);
                        return self.fail(Diag::error(span, format!("`-` needs a number, found {s}")));
                    }
                };
                (mk(HK::Neg(num, Box::new(h))), t)
            }
            ExprKind::Not(x) => (mk(HK::Not(Box::new(self.coerce(x, &Ty::BOOL)))), Ty::BOOL),
            ExprKind::And(a, b) => (mk(HK::And(Box::new(self.coerce(a, &Ty::BOOL)), Box::new(self.coerce(b, &Ty::BOOL)))), Ty::BOOL),
            ExprKind::Or(a, b) => (mk(HK::Or(Box::new(self.coerce(a, &Ty::BOOL)), Box::new(self.coerce(b, &Ty::BOOL)))), Ty::BOOL),
            ExprKind::Binary(op, a, b, os) => self.binary(*op, a, b, *os, span),
            ExprKind::Coalesce(a, b) => {
                let (ah, at) = self.expr(a, Want::Any);
                let t = self.infer.fresh();
                if !matches!(self.infer.head(&at), Ty::Named(ids::OPTION, _) | Ty::Error | Ty::Var(_)) {
                    let s = self.show(&at);
                    let mut d = Diag::error(a.span, format!("`??` needs an optional value on its left, found {s}"));
                    if at.id() == Some(ids::RESULT) {
                        d = d.hint("a failed Result carries an error; use `match`, or `.to_option() ?? ...` to drop it on purpose");
                    } else if at.id() == Some(ids::BOOL) {
                        d = d.hint("add parentheses around the part that may be `none`: `x == (value ?? fallback)`");
                    } else if matches!(ah.kind, HK::Index { .. }) {
                        d = d.hint("`map[key]` stops the program if the key is missing; `map.get(key) ?? fallback` does not");
                    } else {
                        d = d.hint("this always has a value; leave `??` out");
                    }
                    return self.fail(d);
                }
                self.expect_ty(&Ty::option(t.clone()), &at, a.span);
                let bh = self.coerce(b, &t);
                (mk(HK::Coalesce(Box::new(ah), Box::new(bh))), t)
            }
            ExprKind::Try(x) => self.try_expr(x, span),
            ExprKind::Lambda(l) => self.lambda(l, want, span),
            ExprKind::Return(v) => {
                let ret = self.cx().ret.clone();
                let script = self.cx().script;
                let h = match v {
                    Some(_) if script => return self.fail(Diag::error(span, "`return` with a value is only allowed in a function")),
                    None if script => Some(H { kind: HK::Make(ids::RESULT, 0, vec![unit(span)]), span }),
                    Some(v) => Some(self.coerce(v, &ret)),
                    None => {
                        if !self.infer.unify(&ret, &Ty::Unit) {
                            let s = self.show(&ret);
                            self.report(Diag::error(span, format!("this function returns {s}, so `return` needs a value")));
                        }
                        None
                    }
                };
                (mk(HK::Return(h.map(Box::new))), Ty::Never)
            }
            ExprKind::Break | ExprKind::Continue => {
                let brk = matches!(e.kind, ExprKind::Break);
                match self.cx().loops.last_mut() {
                    Some(l) => *l |= brk,
                    None => return self.fail(Diag::error(span, "this is only allowed inside a loop")),
                }
                (mk(if brk { HK::Break } else { HK::Continue }), Ty::Never)
            }
            ExprKind::If(..) | ExprKind::Match(..) | ExprKind::Block(_) => self.expr(e, want.map_or(Want::Any, Want::Ty)),
        }
    }

    fn name(&mut self, n: &str, span: Span) -> Typed {
        if let Some(id) = self.lookup(n) {
            let ty = self.cx().locals[id as usize].ty.clone();
            if self.index.is_some() {
                let place = |l: &Local| l.span.filter(|_| l.name == n);
                let def =
                    self.ctx.iter().rev().find_map(|c| c.scopes.iter().rev().flatten().rev().find_map(|i| place(&c.locals[*i as usize])));
                let words = format!("{n}: {}", self.show(&ty));
                self.use_of(span, def.unwrap_or(span), words);
            }
            return (H { kind: HK::Local(id), span }, ty);
        }
        for m in [self.m, 0] {
            if let Some(c) = self.names[m as usize].consts.get(n).copied() {
                return self.const_ref(c, span);
            }
            if let Some(f) = self.names[m as usize].fns.get(n).copied() {
                return self.fn_value(f, span);
            }
        }
        let d = Diag::error(span, format!("unknown name `{n}`"));
        if self.module_alias(n).is_some() {
            return self
                .fail(Diag::error(span, format!("`{n}` is a module, not a value")).hint(format!("use something inside it: `{n}.name`")));
        }
        if n.starts_with(|c: char| c.is_ascii_uppercase()) {
            if self.names[self.m as usize].types.contains_key(n) || self.names[0].types.contains_key(n) {
                return self.fail(
                    Diag::error(span, format!("`{n}` is a type, not a value"))
                        .hint(format!("create one with `{n} {{ field: value }}` or `{n}.Variant`")),
                );
            }
            let h = match n {
                "None" => Some("write `none`"),
                "True" => Some("write `true`"),
                "False" => Some("write `false`"),
                _ => None,
            };
            let variant = |t: &&TypeDef| (t.module == self.m || t.module == 0) && t.variants.iter().flatten().any(|v| v.0 == n);
            let own = self.types.iter().find(variant).map(|t| format!("write `{}.{n}`", t.name));
            return self.fail(Diag { hint: h.map(String::from).or(own), ..d });
        }
        let hint = match n {
            _ if crate::habits::name(n).is_some() => crate::habits::name(n).map(String::from),
            _ if self.script_var(n) => {
                Some("functions and tests cannot see variables of the script; pass it as a parameter, or make it a `const`".into())
            }
            _ => {
                let locals = self.ctx.iter().flat_map(|c| c.scopes.iter().flatten().map(|i| c.locals[*i as usize].name.as_str()));
                let tops = [self.m, 0].into_iter().flat_map(|m| {
                    let t = &self.names[m as usize];
                    t.fns.keys().chain(t.consts.keys()).map(|s| s.as_str())
                });
                suggest(n, locals.chain(tops))
            }
        };
        self.fail(Diag { hint, ..d })
    }

    fn script_var(&self, n: &str) -> bool {
        self.mods[self.m as usize].ast.script.iter().any(|s| matches!(s, Stmt::Let { name, .. } if name.name == n))
    }

    fn const_ref(&mut self, c: u32, span: Span) -> Typed {
        match self.consts[c as usize].ty.clone() {
            Some(t) => {
                if self.index.is_some() {
                    let d = self.consts[c as usize].decl.name.clone();
                    let words = format!("const {}: {}", d.name, self.show(&t));
                    self.use_of(span, d.span, words);
                }
                (H { kind: HK::Const(c), span }, t)
            }
            None => self.fail(Diag::error(span, "this constant is used before it is defined")),
        }
    }

    fn fn_value(&mut self, f: FnId, span: Span) -> Typed {
        let s = &self.fns[f as usize];
        if s.params.iter().any(|p| p.2) {
            let n = s.name.clone();
            return self.fail(Diag::error(span, format!("`{n}` has a `mut` parameter, so it can only be called directly")));
        }
        if self.is_json_to(f) {
            return self.fail(Diag::error(span, "`json.to` can only be called directly").hint("write `fn(j) { json.to(j) }`"));
        }
        if self.index.is_some() {
            let words = self.fn_words(f);
            self.use_of(span, self.fns[f as usize].decl.name.span, words);
        }
        let (map, params, ret) = self.instantiate(f, None, span);
        let params = params.into_iter().map(|p| p.subst(&map)).collect();
        (H { kind: HK::FnRef(f), span }, Ty::Fn(params, Box::new(ret.subst(&map))))
    }

    /// Fresh types for the function's type parameters, plus its bounds to check later.
    fn instantiate(&mut self, f: FnId, recv: Option<&Ty>, span: Span) -> (Vec<(u32, Ty)>, Vec<Ty>, Ty) {
        let s = &self.fns[f as usize];
        let mut ps = s.owner.map_or(vec![], |o| self.types[o as usize].params.clone());
        let given: Vec<Ty> = match recv {
            Some(Ty::Named(_, a)) if s.owner.is_some() => a.clone(),
            _ => vec![],
        };
        ps.extend(&s.tparams);
        let mut wants = s.wheres.clone();
        let params = s.params.iter().map(|p| p.1.clone()).collect();
        let ret = s.ret.clone();
        let map: Vec<(u32, Ty)> =
            ps.iter().enumerate().map(|(i, p)| (*p, given.get(i).cloned().unwrap_or_else(|| self.infer.fresh()))).collect();
        for p in &ps {
            wants.extend(self.tparams[*p as usize].bounds.iter().map(|b| (*p, *b)));
        }
        for (p, b) in wants {
            let ty = Ty::Param(p).subst(&map);
            self.pending.push(Pending { ty, bound: Some(b), span, what: String::new() });
        }
        (map, params, ret)
    }

    /// Does `e` name a type (`Shape` or `module.Shape`)?
    fn type_path(&mut self, e: &Expr) -> Option<Option<TypeId>> {
        let upper = |s: &str| s.starts_with(|c: char| c.is_ascii_uppercase());
        match &e.kind {
            ExprKind::Name(n) if upper(n) => Some(self.find_type(None, &Ident { name: n.clone(), span: e.span })),
            ExprKind::Field(b, f) if upper(&f.name) => match &b.kind {
                ExprKind::Name(m) if !upper(m) => Some(self.find_type(Some(&Ident { name: m.clone(), span: b.span }), f)),
                _ => None,
            },
            _ => None,
        }
    }

    fn as_module(&mut self, e: &Expr) -> Option<u32> {
        let ExprKind::Name(n) = &e.kind else { return None };
        if self.ctx.iter().any(|c| c.scopes.iter().flatten().any(|i| c.locals[*i as usize].name == *n)) {
            return None;
        }
        self.module_alias(n)
    }

    /// A function or constant inside another module.
    fn module_member(&mut self, m: u32, name: &Ident) -> Result<Result<FnId, u32>, Typed> {
        let mod_name = self.mods[m as usize].name.clone();
        let names = &self.names[m as usize];
        let (found, public) = match (names.fns.get(&name.name), names.consts.get(&name.name)) {
            (Some(f), _) => (Ok(*f), self.fns[*f as usize].public),
            (_, Some(c)) => (Err(*c), self.consts[*c as usize].decl.public),
            _ => {
                let mut d = Diag::error(name.span, format!("module `{mod_name}` has no `{}`", name.name));
                d.hint = suggest(&name.name, names.fns.keys().chain(names.consts.keys()).map(|s| s.as_str()));
                return Err(self.fail(d));
            }
        };
        if !public {
            return Err(
                self.fail(Diag::error(name.span, format!("`{}` is private to module `{mod_name}`", name.name)).hint("mark it `pub` there"))
            );
        }
        Ok(found)
    }

    fn field(&mut self, b: &Expr, f: &Ident, span: Span) -> Typed {
        if let Some(m) = self.as_module(b) {
            return match self.module_member(m, f) {
                Ok(Ok(id)) => self.fn_value(id, span),
                Ok(Err(c)) => self.const_ref(c, span),
                Err(t) => t,
            };
        }
        if let Some(t) = self.type_path(b) {
            let Some(id) = t else { return bad(span) };
            if f.name.starts_with(|c: char| c.is_ascii_uppercase()) {
                return self.variant(id, f, None, span);
            }
            return match self.static_fn(id, f) {
                Ok(fid) => self.fn_value(fid, span),
                Err(t) => t,
            };
        }
        let (bh, bt) = self.expr(b, Want::Any);
        match self.infer.head(&bt) {
            Ty::Error => bad(span),
            Ty::Named(id, args) => {
                let d = &self.types[id as usize];
                if let Some(i) = d.fields.iter().position(|x| x.name == f.name) {
                    let fd = &d.fields[i];
                    let map: Vec<(u32, Ty)> = d.params.iter().copied().zip(args).collect();
                    let ty = fd.ty.subst(&map);
                    if !fd.public && d.module != self.m {
                        let t = d.name.clone();
                        self.report(
                            Diag::error(f.span, format!("field `{}` of `{t}` is private", f.name)).hint("mark it `pub` in the struct"),
                        );
                    }
                    self.field_use(id, &f.name, f.span);
                    return (H { kind: HK::Field(Box::new(bh), i as u32), span }, ty);
                }
                if d.methods.contains_key(&f.name) {
                    return self.fail(
                        Diag::error(f.span, format!("`{}` is a method; call it with `()`", f.name)).hint(format!("write `.{}()`", f.name)),
                    );
                }
                let mut e = Diag::error(f.span, format!("{} has no field `{}`", self.show(&bt), f.name));
                let d = &self.types[id as usize];
                e.hint = other_language(&f.name, d)
                    .or_else(|| suggest(&f.name, d.fields.iter().map(|x| x.name.as_str()).chain(d.methods.keys().map(|s| s.as_str()))));
                self.fail(e)
            }
            t => self.no_members(&t, b.span),
        }
    }

    fn no_members(&mut self, t: &Ty, span: Span) -> Typed {
        if let Ty::Var(_) = t {
            return self.fail(Diag::error(span, "the type of this value is not known yet here").hint("write its type where it is created"));
        }
        let s = self.show(t);
        self.fail(Diag::error(span, format!("values of type {s} have no fields or methods")))
    }

    fn static_fn(&mut self, id: TypeId, f: &Ident) -> Result<FnId, Typed> {
        let d = &self.types[id as usize];
        let tn = d.name.clone();
        let Some(fid) = d.methods.get(&f.name).copied() else {
            let mut e = Diag::error(f.span, format!("`{tn}` has no function `{}`", f.name));
            e.hint = suggest(&f.name, d.methods.keys().map(|s| s.as_str()));
            return Err(self.fail(e));
        };
        let s = &self.fns[fid as usize];
        if s.has_self {
            return Err(self.fail(Diag::error(f.span, format!("`{}` needs a value: call it as `value.{}(...)`", f.name, f.name))));
        }
        self.visible(fid, f)?;
        Ok(fid)
    }

    fn visible(&mut self, f: FnId, at: &Ident) -> Result<(), Typed> {
        let s = &self.fns[f as usize];
        if s.public || s.module == self.m {
            return Ok(());
        }
        let n = s.full.clone();
        Err(self.fail(Diag::error(at.span, format!("`{n}` is private")).hint("mark it `pub` where it is defined")))
    }

    fn variant(&mut self, id: TypeId, v: &Ident, args: Option<&[ast::Arg]>, span: Span) -> Typed {
        let Some(tag) = self.variant_tag(id, v) else { return bad(span) };
        let tys: Vec<Ty> = self.types[id as usize].params.clone().iter().map(|_| self.infer.fresh()).collect();
        let d = &self.types[id as usize];
        let map: Vec<(u32, Ty)> = d.params.iter().copied().zip(tys.iter().cloned()).collect();
        let payload = d.variants.as_ref().map(|vs| vs[tag as usize].1.clone()).unwrap_or_default();
        if args.is_none() && !payload.is_empty() {
            return self.variant_fn(id, tag, tys, payload.iter().map(|t| t.subst(&map)).collect(), span);
        }
        let n = args.map_or(0, |a| a.len());
        if n != payload.len() || (args.is_some() && payload.is_empty()) {
            let msg = match payload.len() {
                0 => format!("`{}` holds no values; write it without `()`", v.name),
                k => format!("`{}` holds {k} value(s), found {n}", v.name),
            };
            return self.fail(Diag::error(span, msg));
        }
        let hs = args.unwrap_or(&[]).iter().zip(&payload).map(|(a, t)| self.plain_arg(a, &t.subst(&map))).collect();
        (H { kind: HK::Make(id, tag, hs), span }, Ty::Named(id, tys))
    }

    /// `Msg.Typed` without arguments is the function that makes one, like `fn(x) { Msg.Typed(x) }`.
    fn variant_fn(&mut self, id: TypeId, tag: u32, tys: Vec<Ty>, params: Vec<Ty>, span: Span) -> Typed {
        let n = params.len() as u32;
        let vals = (0..n).map(|i| H { kind: HK::Local(i), span }).collect();
        let body = H { kind: HK::Make(id, tag, vals), span };
        let name =
            format!("{}.{}", self.types[id as usize].name, self.types[id as usize].variants.as_ref().map_or("", |v| &v[tag as usize].0));
        self.lambdas.push(HFn { name, core: true, nparams: n, mut_params: vec![], captures: vec![], nlocals: n, names: vec![], body });
        let l = self.lambdas.len() as u32 - 1;
        (H { kind: HK::Lambda(l), span }, Ty::Fn(params, Box::new(Ty::Named(id, tys))))
    }

    fn plain_arg(&mut self, a: &ast::Arg, t: &Ty) -> H {
        if a.mutable {
            self.report(Diag::error(a.expr.span, "this parameter is not `mut`, so remove `mut` here"));
        }
        self.coerce(&a.expr, t)
    }

    fn struct_lit(&mut self, m: Option<&Ident>, n: &Ident, fields: &[(Ident, Expr)], span: Span) -> Typed {
        let Some(id) = self.find_type(m, n) else { return bad(span) };
        let d = &self.types[id as usize];
        if d.variants.is_some() || id < ids::OPTION {
            let msg = if d.variants.is_some() { "is an enum; choose a variant" } else { "cannot be created like this" };
            return self.fail(Diag::error(n.span, format!("`{}` {msg}", n.name)));
        }
        let private = d.module != self.m && d.fields.iter().any(|f| !f.public);
        let decls: Vec<(String, Ty)> = d.fields.iter().map(|f| (f.name.clone(), f.ty.clone())).collect();
        if private {
            return self.fail(
                Diag::error(n.span, format!("`{}` has private fields, so only its own module can create it", n.name))
                    .hint("call a function of that module instead"),
            );
        }
        let args: Vec<Ty> = self.types[id as usize].params.clone().iter().map(|_| self.infer.fresh()).collect();
        let map: Vec<(u32, Ty)> = self.types[id as usize].params.iter().copied().zip(args.iter().cloned()).collect();
        let mut slots: Vec<Option<H>> = decls.iter().map(|_| None).collect();
        let mut lets = vec![];
        for (f, e) in fields {
            let Some(i) = decls.iter().position(|d| d.0 == f.name) else {
                let mut d = Diag::error(f.span, format!("`{}` has no field `{}`", n.name, f.name));
                d.hint = suggest(&f.name, decls.iter().map(|d| d.0.as_str()));
                self.report(d);
                continue;
            };
            self.field_use(id, &f.name, f.span);
            let h = self.coerce(e, &decls[i].1.subst(&map));
            if slots[i].is_some() {
                self.report(Diag::error(f.span, format!("field `{}` is set twice", f.name)));
            }
            // Values are computed in the order written, whatever the field order is.
            let tmp = self.cx().locals.len() as u32;
            self.cx().locals.push(Local { name: String::new(), ty: Ty::Error, mutable: false, captured: false, used: true, span: None });
            let hs = h.span;
            lets.push(H { kind: HK::Let(tmp, Box::new(h)), span: hs });
            slots[i] = Some(H { kind: HK::Local(tmp), span: hs });
        }
        let missing: Vec<&str> = slots.iter().zip(&decls).filter(|(s, _)| s.is_none()).map(|(_, d)| d.0.as_str()).collect();
        if !missing.is_empty() {
            return self.fail(Diag::error(n.span, format!("`{}` is missing: {}", n.name, missing.join(", "))));
        }
        let in_order = fields.iter().map(|(f, _)| decls.iter().position(|d| d.0 == f.name)).eq((0..decls.len()).map(Some));
        let kind = if in_order {
            let vals = lets.into_iter().filter_map(|l| if let HK::Let(_, h) = l.kind { Some(*h) } else { None }).collect();
            HK::Make(id, 0, vals)
        } else {
            lets.push(H { kind: HK::Make(id, 0, slots.into_iter().flatten().collect()), span });
            HK::Block(lets)
        };
        (H { kind, span }, Ty::Named(id, args))
    }

    fn call(&mut self, callee: &Expr, args: &[ast::Arg], span: Span) -> Typed {
        match &callee.kind {
            ExprKind::Name(n) => {
                let local = self.ctx.iter().any(|c| c.scopes.iter().flatten().any(|i| c.locals[*i as usize].name == *n));
                if !local {
                    let f = [self.m, 0].iter().find_map(|m| self.names[*m as usize].fns.get(n).copied());
                    if let Some(f) = f {
                        return self.call_fn(f, None, args, callee.span, span);
                    }
                }
            }
            ExprKind::Field(b, f) => {
                if let Some(m) = self.as_module(b) {
                    match self.module_member(m, f) {
                        Ok(Ok(id)) => return self.call_fn(id, None, args, f.span, span),
                        Ok(Err(_)) => {}
                        Err(t) => return t,
                    }
                } else if let Some(t) = self.type_path(b) {
                    let Some(id) = t else { return bad(span) };
                    if f.name.starts_with(|c: char| c.is_ascii_uppercase()) {
                        return self.variant(id, f, Some(args), span);
                    }
                    return match self.static_fn(id, f) {
                        Ok(fid) => self.call_fn(fid, None, args, f.span, span),
                        Err(t) => t,
                    };
                } else {
                    let recv = self.expr(b, Want::Any);
                    let head = self.infer.head(&recv.1);
                    if let Ty::Param(p) = head {
                        if let Some((t, fid)) = self.bound_method(p, &f.name) {
                            return self.call_trait(t, fid, (recv.0, head), args, f, span);
                        }
                    }
                    let Ty::Named(id, _) = head else {
                        return if head == Ty::Error { bad(span) } else { self.no_members(&head, b.span) };
                    };
                    let d = &self.types[id as usize];
                    if let Some(fid) = d.methods.get(&f.name).copied() {
                        if let Err(t) = self.visible(fid, f) {
                            return t;
                        }
                        if !self.fns[fid as usize].has_self {
                            let t = self.types[id as usize].name.clone();
                            return self
                                .fail(Diag::error(f.span, format!("`{}` belongs to the type: call it as `{t}.{}(...)`", f.name, f.name)));
                        }
                        return self.call_fn(fid, Some((recv.0, head)), args, f.span, span);
                    }
                    if !d.fields.iter().any(|x| x.name == f.name) {
                        let found: Vec<FnId> = (self.impls.iter().filter(|i| i.target == id))
                            .filter_map(|i| {
                                let default = self.traits[i.of as usize].methods.iter().find(|m| m.0 == f.name)?;
                                Some(i.methods.get(&f.name).copied().unwrap_or(default.1))
                            })
                            .collect();
                        match found.as_slice() {
                            [] => {}
                            [fid] => return self.call_fn(*fid, Some((recv.0, head)), args, f.span, span),
                            _ => {
                                return self.fail(
                                    Diag::error(f.span, format!("several traits of this type have a function `{}`", f.name))
                                        .hint("rename one of them"),
                                )
                            }
                        }
                        let tn = self.show(&head);
                        let mut e = Diag::error(f.span, format!("{tn} has no method `{}`", f.name));
                        let known = d.methods.keys().map(|s| s.as_str());
                        // The value inside may well have it.
                        let inside = match &head {
                            Ty::Named(ids::OPTION | ids::RESULT, a) => a.first().map(|t| self.infer.head(t)),
                            _ => None,
                        };
                        let has = matches!(&inside, Some(Ty::Named(i, _)) if self.types[*i as usize].methods.contains_key(&f.name));
                        e.hint = if has && id == ids::OPTION {
                            Some("this may be `none`; use `value ?? fallback`, `match`, or `if let some(x) = value`".into())
                        } else if has {
                            Some("this may be an error; use `match`, or `?` to pass the error on".into())
                        } else {
                            other_language(&f.name, d).or_else(|| suggest(&f.name, known))
                        };
                        return self.fail(e);
                    }
                }
            }
            _ => {}
        }
        let (fh, ft) = self.expr(callee, Want::Any);
        let (ps, ret) = match self.infer.head(&ft) {
            Ty::Fn(p, r) => (p, *r),
            Ty::Error => return bad(span),
            Ty::Var(_) => return self.no_members(&ft, callee.span),
            t => {
                let s = self.show(&t);
                return self.fail(Diag::error(callee.span, format!("{s} is not a function")));
            }
        };
        if ps.len() != args.len() {
            return self.fail(Diag::error(span, format!("this function takes {} argument(s), found {}", ps.len(), args.len())));
        }
        let hs = args.iter().zip(&ps).map(|(a, t)| self.plain_arg(a, t)).collect();
        (H { kind: HK::CallValue(Box::new(fh), hs), span }, ret)
    }

    /// Finds a trait function through the bounds of a type parameter.
    fn bound_method(&self, p: u32, name: &str) -> Option<(u32, FnId)> {
        let bounds = self.tparams[p as usize].bounds.iter().chain(self.wheres.iter().filter(|w| w.0 == p).map(|w| &w.1));
        bounds.into_iter().find_map(|b| match b {
            Bound::Trait(t) => self.traits[*t as usize].methods.iter().find(|m| m.0 == name).map(|m| (*t, m.1)),
            _ => None,
        })
    }

    fn call_trait(&mut self, t: u32, fid: FnId, recv: (H, Ty), args: &[ast::Arg], f: &Ident, span: Span) -> Typed {
        let key = (t, f.name.clone());
        let d = self.dispatch.iter().position(|x| *x == key).unwrap_or_else(|| {
            self.dispatch.push(key);
            self.dispatch.len() - 1
        });
        let (h, ty) = self.call_fn(fid, Some(recv), args, f.span, span);
        match h.kind {
            HK::Call(_, args) => (H { kind: HK::CallTrait(d as u32, args), span }, ty),
            _ => (h, ty),
        }
    }

    fn call_fn(&mut self, f: FnId, recv: Option<(H, Ty)>, args: &[ast::Arg], at: Span, span: Span) -> Typed {
        if self.index.is_some() {
            let words = self.fn_words(f);
            self.use_of(at, self.fns[f as usize].decl.name.span, words);
        }
        let (map, params, ret) = self.instantiate(f, recv.as_ref().map(|r| &r.1), at);
        let skip = usize::from(recv.is_some());
        let s = &self.fns[f as usize];
        let muts: Vec<bool> = s.params.iter().map(|p| p.2).collect();
        if params.len() - skip != args.len() {
            let sig = s.params[skip..].iter().map(|p| format!("{}: {}", p.0, self.show(&p.1))).collect::<Vec<_>>().join(", ");
            let msg = format!("`{}` takes {} argument(s), found {}", s.name, params.len() - skip, args.len());
            return self.fail(Diag::error(span, msg).hint(format!("it is declared as `{}({sig})`", s.name)));
        }
        let mut out: Vec<(bool, H)> = vec![];
        if let Some((h, t)) = recv {
            // Functions of an impl find their type parameters through `self`.
            if self.fns[f as usize].owner.is_none() {
                self.infer.unify(&params[0].subst(&map), &t);
            }
            if muts[0] {
                let what = format!("call `{}` on", self.fns[f as usize].name);
                self.require_place(&h, &what);
            }
            out.push((muts[0], h));
        }
        for (i, a) in args.iter().enumerate() {
            let t = params[i + skip].subst(&map);
            if !muts[i + skip] {
                out.push((false, self.plain_arg(a, &t)));
                continue;
            }
            let h = self.coerce(&a.expr, &t);
            if !a.mutable {
                self.report(
                    Diag::error(a.expr.span, "this function changes its argument")
                        .hint("show that at the call: write `mut` before the argument"),
                );
            } else {
                self.require_place(&h, "pass as `mut`");
            }
            out.push((true, h));
        }
        let mut roots = vec![];
        for (m, h) in &out {
            if let (true, Some(r)) = (*m, root(h)) {
                if roots.contains(&r) {
                    self.report(Diag::error(h.span, "the same variable is passed as `mut` twice in one call"));
                    break;
                }
                roots.push(r);
            }
        }
        let ty = ret.subst(&map);
        if self.infer.too_big(&ty, &mut 5_000) {
            return self.fail(
                Diag::error(span, "the type of this value is too large").hint("use a struct without type parameters for part of it"),
            );
        }
        if self.is_json_to(f) {
            let wanted = map.last().map_or(Ty::Error, |m| m.1.clone());
            out.push((false, H { kind: HK::Lit(Lit::Int(self.shapes.len() as i64)), span }));
            self.decodes.push((wanted, self.shapes.len(), at));
            self.shapes.push(Shape::Unit);
        }
        (H { kind: HK::Call(f, out), span }, ty)
    }

    /// `h` must be a variable that may change, or a field / item of one.
    fn require_place(&mut self, h: &H, action: &str) {
        let Some(r) = root(h) else {
            if !matches!(h.kind, HK::Lit(Lit::Unit)) {
                let hint = if matches!(h.kind, HK::Const(_)) { "constants never change" } else { "store the value in a `var` first" };
                self.report(Diag::error(h.span, format!("cannot {action} this")).hint(hint));
            }
            return;
        };
        let l = &self.cx().locals[r as usize];
        if l.mutable {
            return;
        }
        let n = l.name.clone();
        let (captured, declared) = (l.captured, l.span);
        let hint = if captured {
            "a function value works on its own copy of outer variables; return the new value instead".to_string()
        } else if n == "self" {
            "declare the method with `mut self`".into()
        } else if self.fn_param(r) {
            format!("parameters do not change; copy it: `var copy = {n}`, or declare `mut {n}`")
        } else if declared.is_some() {
            format!("declare it with `var {n} = ...`")
        } else {
            String::new()
        };
        self.report(Diag::error(h.span, format!("cannot {action} `{n}`: it does not change")).hint(hint));
    }

    fn fn_param(&self, id: u32) -> bool {
        self.ctx.last().is_some_and(|c| !c.script && c.scopes[0].contains(&id))
    }

    /// `Ok(None)` means joining text; `Err` means already reported.
    fn arith(&mut self, op: BinOp, l: &Ty, r: &Ty, l_span: Span, op_span: Span, r_span: Span) -> Result<Option<Num>, ()> {
        let (lh, rh) = (self.infer.head(l), self.infer.head(r));
        if lh == Ty::Error || rh == Ty::Error {
            return Err(());
        }
        let text = lh == Ty::STR || rh == Ty::STR;
        if text && op == BinOp::Add && lh != rh && !matches!((&lh, &rh), (Ty::Var(_), _) | (_, Ty::Var(_))) {
            let (a, b) = (self.show(&lh), self.show(&rh));
            self.report(Diag::error(op_span, format!("cannot add {a} and {b}")).hint("build text with \"{name}: {value}\""));
            return Err(());
        }
        if let (Some(ids::OPTION | ids::RESULT), Some(ids::INT | ids::FLOAT | ids::STR)) = (lh.id(), rh.id()) {
            // The left side is the odd one out, not the number.
            self.mismatch(&rh, &lh, l_span);
            return Err(());
        }
        if !self.expect_ty(l, r, r_span) {
            return Err(());
        }
        match self.infer.head(l) {
            Ty::Named(ids::INT, _) => Ok(Some(Num::Int)),
            Ty::Named(ids::FLOAT, _) => Ok(Some(Num::Float)),
            Ty::Named(ids::STR, _) if op == BinOp::Add => Ok(None),
            Ty::Error => Err(()),
            t => {
                let s = self.show(&t);
                let sym = op_sym(op);
                let mut d = Diag::error(op_span, format!("`{sym}` does not work on {s}"));
                if t.id() == Some(ids::LIST) && op == BinOp::Add {
                    d = d.hint("use `a.concat(b)`, or `.push(item)`");
                } else if let Ty::Var(_) = t {
                    d = d.hint("the type is not known here; write it where the value is created");
                } else if t == Ty::STR && op == BinOp::Mul {
                    d = d.hint("use `text.repeat(n)`");
                }
                self.report(d);
                Err(())
            }
        }
    }

    fn binary(&mut self, op: BinOp, a: &Expr, b: &Expr, op_span: Span, span: Span) -> Typed {
        let (ah, at) = self.expr(a, Want::Any);
        let (bh, bt) = self.expr(b, Want::Ty(&at));
        let mk = |kind| H { kind, span };
        let (l, r) = (Box::new(ah), Box::new(bh));
        if matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem) {
            return match self.arith(op, &at, &bt, a.span, op_span, b.span) {
                Ok(Some(n)) => (mk(HK::Bin(op, n, l, r)), at),
                Ok(None) => (mk(HK::Concat(l, r)), Ty::STR),
                Err(()) => bad(span),
            };
        }
        if !self.expect_ty(&at, &bt, b.span) {
            return (unit(span), Ty::BOOL);
        }
        let num = match self.infer.head(&at) {
            Ty::Named(ids::INT, _) => Num::Int,
            Ty::Named(ids::FLOAT, _) => Num::Float,
            _ => Num::Any,
        };
        let bound = if matches!(op, BinOp::Eq | BinOp::Ne) { Bound::Eq } else { Bound::Ord };
        self.pending.push(Pending { ty: at, bound: Some(bound), span: op_span, what: String::new() });
        (mk(HK::Bin(op, num, l, r)), Ty::BOOL)
    }

    fn try_expr(&mut self, x: &Expr, span: Span) -> Typed {
        let (h, t) = self.expr(x, Want::Any);
        let ret = self.cx().ret.clone();
        let (value, need) = match self.infer.head(&t) {
            Ty::Named(ids::OPTION, a) => (a[0].clone(), Ty::option(self.infer.fresh())),
            Ty::Named(ids::RESULT, a) => (a[0].clone(), Ty::result(self.infer.fresh(), a[1].clone())),
            Ty::Error => return bad(span),
            t => {
                let s = self.show(&t);
                return self.fail(Diag::error(span, format!("`?` works on optional values and Results, not on {s}")));
            }
        };
        if !self.infer.unify(&ret, &need) {
            let (r, n) = (self.show(&ret), self.show(&need));
            let script = self.cx().script;
            let mut d = Diag::error(span, format!("`?` would return {n} here, but this function returns {r}"));
            d.hint = Some(match (script, t.id()) {
                (true, _) => "handle the value with `match`, `??` or `.or_fail(\"message\")?`".into(),
                (_, Some(ids::OPTION)) if ret.id() == Some(ids::RESULT) => {
                    "turn `none` into an error: `value.or_fail(\"message\")?`".into()
                }
                _ if self.infer.head(&ret) == Ty::Unit => "let the function return `Result[()]` and end it with `ok()`".into(),
                _ => "handle it with `match`, or change the return type".into(),
            });
            self.report(d);
        }
        (H { kind: HK::Try(Box::new(h)), span }, value)
    }

    fn lambda(&mut self, l: &ast::Lambda, want: Option<&Ty>, span: Span) -> Typed {
        let (wp, wr) = match want.map(|w| self.infer.head(w)) {
            Some(Ty::Fn(p, r)) if p.len() == l.params.len() => (p.into_iter().map(Some).collect(), Some(*r)),
            _ => (vec![None; l.params.len()], None),
        };
        let mut tys = vec![];
        for ((_, t), w) in l.params.iter().zip(wp) {
            tys.push(match (t, w) {
                (Some(t), _) => self.ty(t),
                (None, Some(w)) => w,
                (None, None) => self.infer.fresh(),
            });
        }
        let ret = match (&l.ret, wr) {
            (Some(t), _) => self.ty(t),
            (None, Some(r)) => r,
            (None, None) => self.infer.fresh(),
        };
        self.open(ret.clone(), false);
        for ((n, _), t) in l.params.iter().zip(&tys) {
            self.declare(n, t.clone(), false);
            self.cx().locals.last_mut().expect("just declared").used = true;
            self.pending.push(Pending { ty: t.clone(), bound: None, span: n.span, what: format!("parameter `{}`", n.name) });
        }
        let body = self.body(&l.body, &ret);
        // A body that never returns a value gives the function no result.
        if matches!(ret, Ty::Var(_)) && self.infer.head(&ret) == ret {
            self.infer.unify(&ret, &Ty::Unit);
        }
        let cx = self.close();
        let id = self.lambdas.len() as u32;
        self.lambdas.push(HFn {
            name: "fn(...)".into(),
            core: self.mods[self.m as usize].trusted,
            nparams: tys.len() as u32,
            mut_params: vec![],
            nlocals: cx.locals.len() as u32,
            names: local_names(&cx),
            captures: cx.captures,
            body,
        });
        (H { kind: HK::Lambda(id), span }, Ty::Fn(tys, Box::new(ret)))
    }
}

fn root(h: &H) -> Option<u32> {
    match &h.kind {
        HK::Local(i) => Some(*i),
        HK::Field(b, _) | HK::Index { base: b, .. } => root(b),
        _ => None,
    }
}

fn wrap_tag(k: &str) -> (TypeId, u32) {
    match k {
        "some" => (ids::OPTION, 0),
        "none" => (ids::OPTION, 1),
        "ok" => (ids::RESULT, 0),
        _ => (ids::RESULT, 1),
    }
}

fn op_sym(op: BinOp) -> &'static str {
    match op {
        BinOp::Add => "+",
        BinOp::Sub => "-",
        BinOp::Mul => "*",
        BinOp::Div => "/",
        BinOp::Rem => "%",
        BinOp::Eq => "==",
        BinOp::Ne => "!=",
        BinOp::Lt => "<",
        BinOp::Le => "<=",
        BinOp::Gt => ">",
        BinOp::Ge => ">=",
    }
}

fn stmt_span(s: &Stmt) -> Span {
    match s {
        Stmt::Let { name, .. } => name.span,
        Stmt::Discard(e) | Stmt::Expr(e) => e.span,
        Stmt::Assign { target, value, .. } => target.span.to(value.span),
        Stmt::While(_, b) | Stmt::For { body: b, .. } => b.span,
    }
}

fn tail_span(b: &Block) -> Span {
    b.stmts.last().map_or(b.span, stmt_span)
}
