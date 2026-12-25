//! The checked program: names resolved, operators chosen, types erased.
//! This is the stable seam between the front end and any back end.
use crate::ast::BinOp;
use crate::diag::Span;
use crate::types::{FnId, TypeId};

#[derive(Clone, Debug, PartialEq)]
pub enum Lit {
    Unit,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Num {
    Int,
    Float,
    /// Structural comparison, for every other type.
    Any,
}

#[derive(Debug)]
pub struct H {
    pub kind: HK,
    pub span: Span,
}

#[derive(Debug)]
pub enum HCond {
    Expr(H),
    Let(HPat, H),
}

#[derive(Debug)]
pub enum HK {
    Lit(Lit),
    Local(u32),
    Const(u32),
    FnRef(FnId),
    /// The flags mark `mut` arguments; those are always places.
    Call(FnId, Vec<(bool, H)>),
    CallValue(Box<H>, Vec<H>),
    /// Here the debugger may stop.
    Pause,
    /// A trait function on a type parameter: the value decides at run time.
    CallTrait(u32, Vec<(bool, H)>),
    Interp(Vec<H>),
    Concat(Box<H>, Box<H>),
    List(Vec<H>),
    Map(Vec<(H, H)>),
    /// A struct (tag 0) or enum variant.
    Make(TypeId, u32, Vec<H>),
    Field(Box<H>, u32),
    Index {
        base: Box<H>,
        index: Box<H>,
        map: bool,
    },
    Neg(Num, Box<H>),
    Not(Box<H>),
    Bin(BinOp, Num, Box<H>, Box<H>),
    And(Box<H>, Box<H>),
    Or(Box<H>, Box<H>),
    Coalesce(Box<H>, Box<H>),
    Try(Box<H>),
    If(Box<HCond>, Box<H>, Option<Box<H>>),
    Match(Box<H>, Vec<HArm>),
    /// All but the last are statements.
    Block(Vec<H>),
    Let(u32, Box<H>),
    Assign(Box<H>, Box<H>),
    AssignOp(BinOp, Option<Num>, Box<H>, Box<H>),
    While(Box<HCond>, Box<H>),
    ForRange(u32, Box<H>, Box<H>, Box<H>),
    ForEach {
        kind: Each,
        vars: Vec<u32>,
        iter: Box<H>,
        body: Box<H>,
    },
    Lambda(u32),
    Return(Option<Box<H>>),
    Break,
    Continue,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Each {
    List,
    Map,
    Set,
    Str,
}

#[derive(Clone, Debug)]
pub enum HPat {
    Wild,
    Bind(u32),
    Lit(Lit),
    Variant(TypeId, u32, Vec<HPat>),
    Or(Vec<HPat>),
}

#[derive(Debug)]
pub struct HArm {
    pub pattern: HPat,
    pub guard: Option<H>,
    pub body: H,
}

#[derive(Debug)]
pub struct HFn {
    pub name: String,
    pub core: bool,
    pub nparams: u32,
    pub mut_params: Vec<u32>,
    /// (local in the enclosing function, local in this one)
    pub captures: Vec<(u32, u32)>,
    pub nlocals: u32,
    /// For the debugger; empty for hidden ones.
    pub names: Vec<String>,
    pub body: H,
}

pub struct TypeInfo {
    pub name: String,
    pub is_enum: bool,
    pub fields: Vec<String>,
    pub variants: Vec<String>,
    /// Its values are made in Rust and do not carry a type number (`Bytes`, `Channel`, `Shared`).
    pub native: bool,
}

/// What `json.to` expects at one place, worked out by the checker. Numbers point into `Program::shapes`.
#[derive(Clone, Debug)]
pub enum Shape {
    Unit,
    Int,
    Float,
    Bool,
    Str,
    /// `Json` itself: taken as it is.
    Json,
    List(u32),
    Set(u32),
    /// Are the keys numbers? Then the values.
    Map(bool, u32),
    Option(u32),
    Struct(TypeId, Vec<(String, u32)>),
    Enum(TypeId, Vec<(String, Vec<u32>)>),
}

pub enum HFnKind {
    Reed(HFn),
    Native(String),
    /// Announced by a trait, without a body.
    Abstract,
}

pub struct Program {
    pub fns: Vec<HFnKind>,
    pub lambdas: Vec<HFn>,
    pub consts: Vec<HFn>,
    pub types: Vec<TypeInfo>,
    pub shapes: Vec<Shape>,
    /// For each trait function: which function to call for which type.
    pub dispatch: Vec<Vec<(TypeId, FnId)>>,
    pub entry: Option<HFn>,
    pub tests: Vec<(String, HFn)>,
}
