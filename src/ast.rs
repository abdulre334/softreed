//! The syntax tree, exactly as written.
use crate::diag::Span;
use std::rc::Rc;

#[derive(Clone, Debug)]
pub struct Ident {
    pub name: String,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub enum TypeExpr {
    /// `Name[A, B]` or `module.Name[A, B]`
    Named(Option<Ident>, Ident, Vec<TypeExpr>),
    Fn(Vec<TypeExpr>, Box<TypeExpr>, Span),
    Unit(Span),
}

impl TypeExpr {
    pub fn span(&self) -> Span {
        match self {
            TypeExpr::Named(_, n, _) => n.span,
            TypeExpr::Fn(_, _, s) | TypeExpr::Unit(s) => *s,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

#[derive(Clone, Debug)]
pub enum StrPart {
    Lit(String),
    Expr(Expr),
}

#[derive(Clone, Debug)]
pub struct Arg {
    pub mutable: bool,
    pub expr: Expr,
}

#[derive(Clone, Debug)]
pub enum Cond {
    Expr(Expr),
    Let(Pattern, Expr),
}

#[derive(Clone, Debug)]
pub enum ExprKind {
    Int(i64),
    Float(f64),
    Bool(bool),
    Str(Vec<StrPart>),
    Unit,
    /// A variable, function, module or type name.
    Name(String),
    Field(Box<Expr>, Ident),
    Call(Box<Expr>, Vec<Arg>),
    Index(Box<Expr>, Box<Expr>),
    List(Vec<Expr>),
    Map(Vec<(Expr, Expr)>),
    /// `some(x)`, `none`, `ok(x)`, `err(x)`
    Wrap(&'static str, Option<Box<Expr>>),
    Struct(Option<Ident>, Ident, Vec<(Ident, Expr)>),
    Neg(Box<Expr>),
    Not(Box<Expr>),
    Binary(BinOp, Box<Expr>, Box<Expr>, Span),
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    /// `a ?? b`
    Coalesce(Box<Expr>, Box<Expr>),
    /// `a?`
    Try(Box<Expr>),
    If(Box<Cond>, Block, Option<Box<Expr>>),
    Match(Box<Expr>, Vec<Arm>),
    Block(Block),
    Lambda(Rc<Lambda>),
    Return(Option<Box<Expr>>),
    Break,
    Continue,
}

#[derive(Clone, Debug)]
pub struct Arm {
    pub pattern: Pattern,
    pub guard: Option<Expr>,
    pub body: Expr,
}

#[derive(Clone, Debug)]
pub struct Lambda {
    pub params: Vec<(Ident, Option<TypeExpr>)>,
    pub ret: Option<TypeExpr>,
    pub body: Block,
}

#[derive(Clone, Debug)]
pub enum PatKind {
    Wild,
    /// `a | b`
    Or(Vec<Pattern>),
    Bind(String),
    Int(i64),
    Float(f64),
    Str(String),
    Bool(bool),
    Wrap(&'static str, Vec<Pattern>),
    Variant(Option<Ident>, Ident, Ident, Vec<Pattern>),
}

#[derive(Clone, Debug)]
pub struct Pattern {
    pub kind: PatKind,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct Block {
    pub stmts: Vec<Stmt>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub enum Stmt {
    Let {
        name: Ident,
        mutable: bool,
        ty: Option<TypeExpr>,
        value: Expr,
    },
    /// `_ = value`
    Discard(Expr),
    Assign {
        target: Expr,
        op: Option<BinOp>,
        value: Expr,
        span: Span,
    },
    While(Cond, Block),
    For {
        vars: Vec<Ident>,
        iter: Iter,
        body: Block,
    },
    Expr(Expr),
}

#[derive(Clone, Debug)]
pub enum Iter {
    Range(Expr, Expr),
    Expr(Expr),
}

#[derive(Clone, Debug)]
pub struct TypeParam {
    pub name: Ident,
    pub bounds: Vec<Ident>,
}

#[derive(Clone, Debug)]
pub struct Param {
    pub name: Ident,
    pub mutable: bool,
    /// `None` only for `self`.
    pub ty: Option<TypeExpr>,
}

#[derive(Clone, Debug)]
pub struct FnDecl {
    pub name: Ident,
    pub public: bool,
    pub tparams: Vec<TypeParam>,
    pub wheres: Vec<TypeParam>,
    pub params: Vec<Param>,
    pub ret: Option<TypeExpr>,
    /// `None` for `native fn` and for functions a trait only asks for.
    pub body: Option<Block>,
}

#[derive(Clone, Debug)]
pub struct FieldDecl {
    pub name: Ident,
    pub public: bool,
    pub ty: TypeExpr,
}

#[derive(Clone, Debug)]
pub struct TypeDecl {
    pub name: Ident,
    pub public: bool,
    pub tparams: Vec<TypeParam>,
    pub fields: Vec<FieldDecl>,
    /// `Some` for enums.
    pub variants: Option<Vec<(Ident, Vec<TypeExpr>)>>,
    pub methods: Vec<Rc<FnDecl>>,
}

#[derive(Clone, Debug)]
pub struct TraitDecl {
    pub name: Ident,
    pub public: bool,
    pub methods: Vec<Rc<FnDecl>>,
}

/// `impl Trait for Type { ... }`
#[derive(Clone, Debug)]
pub struct ImplDecl {
    pub tparams: Vec<TypeParam>,
    pub of: Ident,
    pub target: TypeExpr,
    pub methods: Vec<Rc<FnDecl>>,
}

#[derive(Clone, Debug)]
pub struct ConstDecl {
    pub name: Ident,
    pub public: bool,
    pub ty: Option<TypeExpr>,
    pub value: Expr,
}

#[derive(Clone, Debug, Default)]
pub struct Module {
    pub imports: Vec<Vec<Ident>>,
    pub types: Vec<Rc<TypeDecl>>,
    pub fns: Vec<Rc<FnDecl>>,
    pub traits: Vec<Rc<TraitDecl>>,
    pub impls: Vec<Rc<ImplDecl>>,
    pub consts: Vec<Rc<ConstDecl>>,
    pub tests: Vec<(String, Block)>,
    /// Statements outside any function: a script.
    pub script: Vec<Stmt>,
}
