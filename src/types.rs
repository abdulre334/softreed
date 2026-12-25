//! Types, type declarations and unification.
use crate::ast;
use crate::diag::Span;
use std::collections::HashMap;
use std::rc::Rc;

pub type TypeId = u32;
pub type FnId = u32;

#[derive(Clone, Debug, PartialEq)]
pub enum Ty {
    Named(TypeId, Vec<Ty>),
    Fn(Vec<Ty>, Box<Ty>),
    Unit,
    /// Type of code that never finishes normally: `return`, `break`, `panic(...)`.
    Never,
    /// Already reported; matches anything so one mistake gives one error.
    Error,
    Param(u32),
    Var(u32),
}

/// The order in which `lib/core.reed` declares its types.
pub mod ids {
    pub const INT: u32 = 0;
    pub const FLOAT: u32 = 1;
    pub const BOOL: u32 = 2;
    pub const STR: u32 = 3;
    pub const LIST: u32 = 4;
    pub const MAP: u32 = 5;
    pub const SET: u32 = 6;
    pub const OPTION: u32 = 7;
    pub const RESULT: u32 = 8;
    pub const ERROR: u32 = 9;
    pub const CORE_NAMES: [&str; 10] = ["Int", "Float", "Bool", "Str", "List", "Map", "Set", "Option", "Result", "Error"];
}

impl Ty {
    pub const INT: Ty = Ty::Named(ids::INT, vec![]);
    pub const FLOAT: Ty = Ty::Named(ids::FLOAT, vec![]);
    pub const BOOL: Ty = Ty::Named(ids::BOOL, vec![]);
    pub const STR: Ty = Ty::Named(ids::STR, vec![]);
    pub const ERR: Ty = Ty::Named(ids::ERROR, vec![]);
    pub fn list(t: Ty) -> Ty {
        Ty::Named(ids::LIST, vec![t])
    }
    pub fn option(t: Ty) -> Ty {
        Ty::Named(ids::OPTION, vec![t])
    }
    pub fn result(t: Ty, e: Ty) -> Ty {
        Ty::Named(ids::RESULT, vec![t, e])
    }
    pub fn id(&self) -> Option<TypeId> {
        match self {
            Ty::Named(i, _) => Some(*i),
            _ => None,
        }
    }
    pub fn subst(&self, map: &[(u32, Ty)]) -> Ty {
        match self {
            Ty::Param(p) => map.iter().find(|(q, _)| q == p).map_or_else(|| self.clone(), |(_, t)| t.clone()),
            Ty::Named(i, a) => Ty::Named(*i, a.iter().map(|t| t.subst(map)).collect()),
            Ty::Fn(a, r) => Ty::Fn(a.iter().map(|t| t.subst(map)).collect(), Box::new(r.subst(map))),
            t => t.clone(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bound {
    /// `==` works
    Eq,
    /// `<` works and lists can be sorted
    Ord,
    /// can be a Map key or Set item
    Key,
    /// has an `impl` of this trait
    Trait(u32),
}

impl Bound {
    pub fn parse(s: &str) -> Option<Bound> {
        Some(match s {
            "Eq" => Bound::Eq,
            "Ord" => Bound::Ord,
            "Key" => Bound::Key,
            _ => return None,
        })
    }
    pub fn implies(self, other: Bound) -> bool {
        self == other || other == Bound::Eq && matches!(self, Bound::Ord | Bound::Key)
    }
}

pub struct Field {
    pub name: String,
    pub public: bool,
    pub ty: Ty,
}

pub struct TypeDef {
    pub name: String,
    pub module: u32,
    pub public: bool,
    pub params: Vec<u32>,
    pub fields: Vec<Field>,
    pub variants: Option<Vec<(String, Vec<Ty>)>>,
    pub methods: HashMap<String, FnId>,
}

pub struct TraitDef {
    pub name: String,
    pub module: u32,
    pub public: bool,
    /// The type parameter that stands for the type behind `self`.
    pub self_param: u32,
    pub methods: Vec<(String, FnId)>,
}

pub struct ImplDef {
    pub of: u32,
    pub target: TypeId,
    /// Type parameters of the impl, in the order of the type's own.
    pub params: Vec<u32>,
    pub methods: HashMap<String, FnId>,
}

pub struct TParam {
    pub name: String,
    pub bounds: Vec<Bound>,
}

pub struct FnSig {
    pub name: String,
    /// Name shown in traces, e.g. `List.push`
    pub full: String,
    pub module: u32,
    pub public: bool,
    pub owner: Option<TypeId>,
    pub has_self: bool,
    pub tparams: Vec<u32>,
    pub wheres: Vec<(u32, Bound)>,
    pub params: Vec<(String, Ty, bool)>,
    pub ret: Ty,
    pub decl: Rc<ast::FnDecl>,
    pub scope: Vec<(String, u32)>,
    /// The type an `impl` is for.
    pub impl_self: Option<Ty>,
}

#[derive(Default)]
pub struct Infer {
    vars: Vec<Option<Ty>>,
}

impl Infer {
    pub fn fresh(&mut self) -> Ty {
        self.vars.push(None);
        Ty::Var(self.vars.len() as u32 - 1)
    }
    /// Follows solved variables at the top only.
    pub fn head(&self, t: &Ty) -> Ty {
        let mut t = t;
        while let Ty::Var(v) = t {
            match &self.vars[*v as usize] {
                Some(u) => t = u,
                None => break,
            }
        }
        t.clone()
    }
    pub fn full(&self, t: &Ty) -> Ty {
        match self.head(t) {
            Ty::Named(i, a) => Ty::Named(i, a.iter().map(|t| self.full(t)).collect()),
            Ty::Fn(a, r) => Ty::Fn(a.iter().map(|t| self.full(t)).collect(), Box::new(self.full(&r))),
            t => t,
        }
    }
    /// Counts nodes, giving up at `limit`. Types can double in size with every line
    /// (`Pair[T, T]` of a `Pair` of ...), so something has to stop them.
    pub fn too_big(&self, t: &Ty, limit: &mut usize) -> bool {
        if *limit == 0 {
            return true;
        }
        *limit -= 1;
        match self.head(t) {
            Ty::Named(_, a) => a.iter().any(|t| self.too_big(t, limit)),
            Ty::Fn(a, r) => a.iter().any(|t| self.too_big(t, limit)) || self.too_big(&r, limit),
            _ => false,
        }
    }
    pub fn has_vars(t: &Ty) -> bool {
        match t {
            Ty::Var(_) => true,
            Ty::Named(_, a) => a.iter().any(Self::has_vars),
            Ty::Fn(a, r) => a.iter().any(Self::has_vars) || Self::has_vars(r),
            _ => false,
        }
    }
    fn occurs(&self, v: u32, t: &Ty) -> bool {
        match self.head(t) {
            Ty::Var(u) => u == v,
            Ty::Named(_, a) => a.iter().any(|t| self.occurs(v, t)),
            Ty::Fn(a, r) => a.iter().any(|t| self.occurs(v, t)) || self.occurs(v, &r),
            _ => false,
        }
    }
    pub fn unify(&mut self, a: &Ty, b: &Ty) -> bool {
        let (a, b) = (self.head(a), self.head(b));
        match (&a, &b) {
            (Ty::Error, _) | (_, Ty::Error) => true,
            (Ty::Var(x), Ty::Var(y)) if x == y => true,
            (Ty::Var(v), t) | (t, Ty::Var(v)) => {
                if self.occurs(*v, t) {
                    return false;
                }
                self.vars[*v as usize] = Some(t.clone());
                true
            }
            (Ty::Named(i, x), Ty::Named(j, y)) => i == j && x.len() == y.len() && x.iter().zip(y).all(|(a, b)| self.unify(a, b)),
            (Ty::Fn(x, r), Ty::Fn(y, s)) => x.len() == y.len() && x.iter().zip(y).all(|(a, b)| self.unify(a, b)) && self.unify(r, s),
            _ => a == b,
        }
    }
}

/// Deferred until the function body is fully inferred.
pub struct Pending {
    pub ty: Ty,
    pub bound: Option<Bound>,
    pub span: Span,
    pub what: String,
}
