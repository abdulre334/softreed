//! Tokens -> syntax tree. Hand-written recursive descent; stops at the first syntax error.
use crate::ast::*;
use crate::diag::{Diag, Span};
use crate::habits;
use crate::lexer::{Part, Tok, Token};
use std::rc::Rc;

type R<T> = Result<T, Diag>;

/// Limits keep hostile input from exhausting the stack of any later stage.
const MAX_DEPTH: usize = 250;
const MAX_CHAIN: usize = 1000;

pub struct Parser {
    toks: Vec<Token>,
    at: usize,
    depth: usize,
    errors: Vec<Diag>,
    /// `false` inside a trait, where a function may be only announced.
    wants_body: bool,
}

const MAX_ERRORS: usize = 20;

/// Reports several mistakes at once: after one, reading goes on with the next statement.
pub fn parse(tokens: Vec<Token>) -> Result<Module, Vec<Diag>> {
    let (m, errors) = parse_partly(tokens);
    if errors.is_empty() {
        Ok(m)
    } else {
        Err(errors)
    }
}

/// Everything that could be read, for editors.
pub fn parse_partly(tokens: Vec<Token>) -> (Module, Vec<Diag>) {
    let mut p = Parser { toks: tokens, at: 0, depth: 0, errors: vec![], wants_body: true };
    let m = p.module();
    (m, p.errors)
}

fn bin_op(t: &Tok) -> Option<(BinOp, u8)> {
    use BinOp::*;
    let Tok::P(p) = t else { return None };
    Some(match *p {
        "==" => (Eq, 1),
        "!=" => (Ne, 1),
        "<" => (Lt, 1),
        "<=" => (Le, 1),
        ">" => (Gt, 1),
        ">=" => (Ge, 1),
        "+" => (Add, 2),
        "-" => (Sub, 2),
        "*" => (Mul, 3),
        "/" => (Div, 3),
        "%" => (Rem, 3),
        _ => return None,
    })
}

fn describe(t: &Tok) -> String {
    match t {
        Tok::Int(_) | Tok::Float(_) => "a number".into(),
        Tok::Str(_) => "a string".into(),
        Tok::Ident(s) | Tok::Type(s) => format!("`{s}`"),
        Tok::Kw(k) => format!("the word `{k}`"),
        Tok::P(p) => format!("`{p}`"),
        Tok::Newline => "the end of the line".into(),
        Tok::Eof => "the end of the file".into(),
    }
}

impl Parser {
    fn peek(&self) -> &Tok {
        &self.toks[self.at].tok
    }
    fn peek_n(&self, n: usize) -> &Tok {
        &self.toks[(self.at + n).min(self.toks.len() - 1)].tok
    }
    fn span(&self) -> Span {
        self.toks[self.at].span
    }
    fn prev(&self) -> Span {
        self.toks[self.at.saturating_sub(1)].span
    }
    fn next(&mut self) -> Token {
        let t = self.toks[self.at].clone();
        if self.at + 1 < self.toks.len() {
            self.at += 1;
        }
        t
    }
    fn is(&self, p: &str) -> bool {
        matches!(self.peek(), Tok::P(q) if *q == p)
    }
    fn is_kw(&self, k: &str) -> bool {
        matches!(self.peek(), Tok::Kw(q) if *q == k)
    }
    fn eat(&mut self, p: &str) -> bool {
        let yes = self.is(p);
        if yes {
            self.next();
        }
        yes
    }
    fn eat_kw(&mut self, k: &str) -> bool {
        let yes = self.is_kw(k);
        if yes {
            self.next();
        }
        yes
    }
    fn unexpected(&self, want: &str) -> Diag {
        let d = Diag::error(self.span(), format!("expected {want}, found {}", describe(self.peek())));
        let back = |n: usize| self.at.checked_sub(n).and_then(|i| self.toks.get(i)).map(|t| &t.tok);
        match habits::syntax(back(2), back(1), self.peek()) {
            Some(h) => d.hint(h),
            None => d,
        }
    }
    fn expect(&mut self, p: &str) -> R<Span> {
        if self.is(p) {
            Ok(self.next().span)
        } else {
            Err(self.unexpected(&format!("`{p}`")))
        }
    }
    fn skip_lines(&mut self) {
        while matches!(self.peek(), Tok::Newline) {
            self.next();
        }
    }
    /// Names are looked for one after the other, so a machine-made list must not be endless.
    fn not_too_many(&mut self, n: usize, what: &str) -> R<()> {
        if n <= 10_000 {
            return Ok(());
        }
        Err(Diag::error(self.span(), format!("{what} more than 10,000 parts"))
            .hint("large data belongs into a list, or into a file that the program reads"))
    }
    fn end_of_stmt(&mut self) -> R<()> {
        match self.peek() {
            Tok::Newline => {
                self.next();
                Ok(())
            }
            Tok::P("}") | Tok::Eof => Ok(()),
            _ => Err(self.unexpected("the end of the line")),
        }
    }
    fn ident(&mut self, what: &str) -> R<Ident> {
        match self.peek().clone() {
            Tok::Ident(name) => Ok(Ident { name, span: self.next().span }),
            Tok::Type(n) => Err(Diag::error(self.span(), format!("{what} must start with a lowercase letter, found `{n}`"))
                .hint("only types and enum variants start with a capital letter")),
            Tok::Kw(k) => {
                let d = Diag::error(self.span(), format!("`{k}` is a reserved word and cannot be used as {what}"));
                Err(if *k == *"some" { d.hint("to ask whether one of them fits, use `.any(fn(x) { ... })`") } else { d })
            }
            _ => Err(self.unexpected(what)),
        }
    }
    fn type_ident(&mut self, what: &str) -> R<Ident> {
        match self.peek().clone() {
            Tok::Type(name) => Ok(Ident { name, span: self.next().span }),
            Tok::Ident(n) => {
                let d = Diag::error(self.span(), format!("{what} must start with a capital letter, found `{n}`"));
                let right = match n.as_str() {
                    "int" | "integer" | "number" | "long" => "Int",
                    "float" | "double" => "Float",
                    "string" | "str" | "text" => "Str",
                    "bool" | "boolean" => "Bool",
                    "list" | "array" => "List[Int]",
                    "map" | "dict" | "object" => "Map[Str, Int]",
                    _ => return Err(d),
                };
                Err(d.hint(format!("write `{right}`")))
            }
            _ => Err(self.unexpected(what)),
        }
    }
    fn deeper<T>(&mut self, f: impl FnOnce(&mut Self) -> R<T>) -> R<T> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(Diag::error(self.span(), "this code is nested too deeply"));
        }
        let r = f(self);
        self.depth -= 1;
        r
    }
    /// `item, item, item close` - a trailing comma is fine.
    fn list<T>(&mut self, close: &str, mut f: impl FnMut(&mut Self) -> R<T>) -> R<Vec<T>> {
        let mut out = vec![];
        self.skip_lines();
        while !self.eat(close) {
            out.push(f(self)?);
            self.skip_lines();
            if !self.eat(",") {
                self.expect(close)?;
                break;
            }
            self.skip_lines();
        }
        Ok(out)
    }

    /// Keeps the mistake and moves behind the statement that began at token `start`.
    /// The lexer made sure that brackets match, so counting them finds its end.
    fn recover(&mut self, d: Diag, start: usize, depth: usize) {
        if self.errors.len() < MAX_ERRORS {
            self.errors.push(d);
        }
        self.depth = depth;
        let stop = self.at;
        self.at = start;
        let mut open = 0;
        loop {
            match self.peek() {
                Tok::Eof => return,
                Tok::P("(" | "[" | "{") => open += 1,
                Tok::P("}") if open == 0 => return,
                Tok::P(")" | "]" | "}") => open -= 1,
                Tok::Newline if open == 0 && self.at >= stop => {
                    self.next();
                    return;
                }
                _ => {}
            }
            self.next();
        }
    }

    // ---- top level ----

    fn module(&mut self) -> Module {
        let mut m = Module::default();
        loop {
            let start = self.at;
            match self.item(&mut m) {
                Ok(true) => {}
                Ok(false) => return m,
                Err(d) => {
                    self.recover(d, start, 0);
                    if self.is("}") {
                        self.next(); // cannot happen: the lexer matched the brackets
                    }
                }
            }
        }
    }

    /// `false` at the end of the file.
    fn item(&mut self, m: &mut Module) -> R<bool> {
        {
            self.skip_lines();
            let public = self.eat_kw("pub");
            match self.peek().clone() {
                Tok::Eof if !public => return Ok(false),
                Tok::Kw("import") if !public => {
                    self.next();
                    let mut path = vec![self.ident("a module name")?];
                    while self.eat(".") {
                        path.push(self.ident("a module name")?);
                    }
                    self.end_of_stmt()?;
                    m.imports.push(path);
                }
                Tok::Kw("fn") if matches!(self.peek_n(1), Tok::Ident(_) | Tok::Type(_)) => m.fns.push(self.fn_decl(public, false)?),
                Tok::Kw("native") => {
                    self.next();
                    m.fns.push(self.fn_decl(public, true)?)
                }
                Tok::Ident(w) if w == "trait" && matches!(self.peek_n(1), Tok::Type(_)) => m.traits.push(self.trait_decl(public)?),
                Tok::Ident(w)
                    if w == "impl"
                        && !public
                        && (matches!(self.peek_n(1), Tok::Type(_))
                            || matches!((self.peek_n(1), self.peek_n(2)), (Tok::P("["), Tok::Type(_)))
                            || matches!((self.peek_n(1), self.peek_n(2), self.peek_n(3)), (Tok::Ident(_), Tok::P("."), Tok::Type(_)))) =>
                {
                    m.impls.push(self.impl_decl()?)
                }
                Tok::Kw("struct") => m.types.push(self.type_decl(public, false)?),
                Tok::Kw("enum") => m.types.push(self.type_decl(public, true)?),
                Tok::Kw("const") => {
                    self.next();
                    let name = self.ident("a constant name")?;
                    let ty = if self.eat(":") { Some(self.ty()?) } else { None };
                    self.expect("=")?;
                    let value = self.expr()?;
                    self.end_of_stmt()?;
                    m.consts.push(Rc::new(ConstDecl { name, public, ty, value }));
                }
                Tok::Kw("test") if !public => {
                    self.next();
                    let sp = self.span();
                    let name = match self.next().tok {
                        Tok::Str(p) => match p.as_slice() {
                            [Part::Lit(s)] => s.clone(),
                            _ => return Err(Diag::error(sp, "a test name must be plain text")),
                        },
                        _ => return Err(Diag::error(sp, "expected a test name, like: test \"adds numbers\" { ... }")),
                    };
                    let b = self.block()?;
                    m.tests.push((name, b));
                }
                _ if public => return Err(self.unexpected("`fn`, `struct`, `enum` or `const` after `pub`")),
                _ => {
                    m.script.push(self.stmt()?);
                    self.not_too_many(m.script.len(), "this program has")?;
                }
            }
        }
        Ok(true)
    }

    fn tparams(&mut self) -> R<Vec<TypeParam>> {
        if !self.eat("[") {
            return Ok(vec![]);
        }
        self.list("]", |p| p.tparam())
    }
    fn tparam(&mut self) -> R<TypeParam> {
        let name = self.type_ident("a type parameter")?;
        let mut bounds = vec![];
        if self.eat(":") {
            bounds.push(self.trait_name()?);
            while self.eat("+") {
                bounds.push(self.trait_name()?);
            }
        }
        Ok(TypeParam { name, bounds })
    }

    /// `Name` or `module.Name`, kept as one name.
    fn trait_name(&mut self) -> R<Ident> {
        if matches!((self.peek(), self.peek_n(1)), (Tok::Ident(_), Tok::P("."))) {
            let m = self.ident("a module name")?;
            self.next();
            let t = self.type_ident("a trait")?;
            return Ok(Ident { name: format!("{}.{}", m.name, t.name), span: m.span.to(t.span) });
        }
        self.type_ident("a trait")
    }

    fn trait_decl(&mut self, public: bool) -> R<Rc<TraitDecl>> {
        self.next();
        let name = self.type_ident("a trait name")?;
        self.expect("{")?;
        let mut methods = vec![];
        loop {
            self.skip_lines();
            if self.eat("}") {
                return Ok(Rc::new(TraitDecl { name, public, methods }));
            }
            self.wants_body = false;
            let f = self.fn_decl(true, false);
            self.wants_body = true;
            methods.push(f?);
        }
    }

    fn impl_decl(&mut self) -> R<Rc<ImplDecl>> {
        self.next();
        let tparams = self.tparams()?;
        let of = self.trait_name()?;
        if !self.eat_kw("for") {
            return Err(self
                .unexpected("`for`")
                .hint("write `impl Trait for Type { ... }`; methods of your own type go inside its `struct` or `enum`"));
        }
        let target = self.ty()?;
        self.expect("{")?;
        let mut methods = vec![];
        loop {
            self.skip_lines();
            if self.eat("}") {
                return Ok(Rc::new(ImplDecl { tparams, of, target, methods }));
            }
            let _ = self.eat_kw("pub");
            methods.push(self.fn_decl(true, false)?);
        }
    }

    fn fn_decl(&mut self, public: bool, native: bool) -> R<Rc<FnDecl>> {
        if !self.eat_kw("fn") {
            return Err(self.unexpected("`fn`"));
        }
        let name = self.ident("a function name")?;
        let tparams = self.tparams()?;
        self.expect("(")?;
        let params = self.list(")", |p| {
            let mutable = p.eat_kw("mut");
            if p.is_kw("self") {
                let span = p.next().span;
                return Ok(Param { name: Ident { name: "self".into(), span }, mutable, ty: None });
            }
            let name = p.ident("a parameter name")?;
            if !p.is(":") {
                return Err(Diag::error(name.span, format!("parameter `{}` needs a type", name.name))
                    .hint(format!("for example `{}: Int`; function signatures are always explicit", name.name)));
            }
            p.next();
            let ty = Some(p.ty()?);
            if p.is("=") {
                return Err(Diag::error(p.span(), "parameters have no default values")
                    .hint("write a second function, or take a struct and give a function that makes the usual one"));
            }
            Ok(Param { name, mutable, ty })
        })?;
        let ret = if self.eat("->") { Some(self.ty()?) } else { None };
        let mut wheres = vec![];
        if self.eat_kw("where") {
            wheres.push(self.tparam()?);
            while self.eat(",") {
                wheres.push(self.tparam()?);
            }
        }
        let body = if native || !self.wants_body && !self.is("{") {
            self.end_of_stmt()?;
            None
        } else {
            Some(self.block()?)
        };
        Ok(Rc::new(FnDecl { name, public, tparams, wheres, params, ret, body }))
    }

    fn type_decl(&mut self, public: bool, is_enum: bool) -> R<Rc<TypeDecl>> {
        self.next();
        let name = self.type_ident("a type name")?;
        let tparams = self.tparams()?;
        self.expect("{")?;
        let (mut fields, mut variants, mut methods) = (vec![], vec![], vec![]);
        loop {
            self.skip_lines();
            if self.eat("}") {
                break;
            }
            let public = self.eat_kw("pub");
            if self.is_kw("fn") || self.is_kw("native") {
                let native = self.eat_kw("native");
                methods.push(self.fn_decl(public, native)?);
                continue;
            }
            if is_enum {
                let v = self.type_ident("a variant name")?;
                let tys = if self.eat("(") { self.list(")", |p| p.ty())? } else { vec![] };
                variants.push((v, tys));
            } else {
                let name = self.ident("a field name")?;
                self.expect(":")?;
                fields.push(FieldDecl { name, public, ty: self.ty()? });
            }
            if !self.eat(",") {
                self.end_of_stmt().map_err(|d| d.hint("put each on a line of its own, or a `,` between them"))?;
            }
            self.not_too_many(fields.len().max(variants.len()), "this type has")?;
        }
        Ok(Rc::new(TypeDecl { name, public, tparams, fields, variants: is_enum.then_some(variants), methods }))
    }

    fn ty(&mut self) -> R<TypeExpr> {
        self.deeper(|p| {
            let sp = p.span();
            let mut t = if p.eat("(") {
                if p.eat(")") {
                    TypeExpr::Unit(sp)
                } else {
                    let inner = p.ty()?;
                    p.expect(")").map_err(|d| d.hint("tuples are not supported, use a struct"))?;
                    inner
                }
            } else if p.eat_kw("fn") {
                p.expect("(")?;
                let args = p.list(")", |p| p.ty())?;
                let ret = if p.eat("->") { p.ty()? } else { TypeExpr::Unit(sp) };
                return Ok(TypeExpr::Fn(args, Box::new(ret), sp));
            } else {
                let module = match p.peek() {
                    Tok::Ident(_) if matches!(p.peek_n(1), Tok::P(".")) => {
                        let m = p.ident("a module name")?;
                        p.next();
                        Some(m)
                    }
                    _ => None,
                };
                if matches!(p.peek(), Tok::Ident(w) if w == "void") {
                    return Err(
                        Diag::error(p.span(), "there is no type `void`").hint("leave `-> ...` out if a function gives nothing back")
                    );
                }
                let name = p.type_ident("a type name")?;
                let args = if p.eat("[") { p.list("]", |p| p.ty())? } else { vec![] };
                TypeExpr::Named(module, name, args)
            };
            if p.is("?") {
                let span = p.next().span;
                t = TypeExpr::Named(None, Ident { name: "Option".into(), span }, vec![t]);
                if p.is("?") {
                    return Err(Diag::error(p.span(), "`??` on a type is not allowed; one `?` is enough"));
                }
            }
            Ok(t)
        })
    }

    // ---- statements ----

    fn block(&mut self) -> R<Block> {
        self.deeper(|p| {
            let start = p.expect("{")?;
            let mut stmts = vec![];
            p.skip_lines();
            while !p.eat("}") {
                let (start, depth) = (p.at, p.depth);
                match p.stmt() {
                    Ok(s) => stmts.push(s),
                    Err(d) => p.recover(d, start, depth),
                }
                p.not_too_many(stmts.len(), "this block has")?;
                p.skip_lines();
                if matches!(p.peek(), Tok::Eof) {
                    break;
                }
            }
            Ok(Block { stmts, span: start.to(p.prev()) })
        })
    }

    fn cond(&mut self) -> R<Cond> {
        if self.eat_kw("let") {
            let pat = self.alternatives()?;
            self.expect("=")?;
            return Ok(Cond::Let(pat, self.expr()?));
        }
        let e = self.expr()?;
        if self.is("=") {
            return Err(Diag::error(self.span(), "`=` assigns; use `==` to compare"));
        }
        Ok(Cond::Expr(e))
    }

    fn stmt(&mut self) -> R<Stmt> {
        let s = match self.peek() {
            Tok::Kw(k @ ("let" | "var")) => {
                let mutable = *k == "var";
                self.next();
                if self.is_kw("mut") {
                    return Err(
                        Diag::error(self.span(), "`mut` is not used here").hint("write `var name = ...` for a variable that changes")
                    );
                }
                let name = self.ident("a variable name")?;
                let ty = if self.eat(":") { Some(self.ty()?) } else { None };
                self.expect("=").map_err(|d| if d.hint.is_some() { d } else { d.hint("every variable needs a starting value") })?;
                Stmt::Let { name, mutable, ty, value: self.expr()? }
            }
            Tok::Ident(n) if n == "_" && matches!(self.peek_n(1), Tok::P("=")) => {
                self.next();
                self.next();
                Stmt::Discard(self.expr()?)
            }
            Tok::Kw("while") => {
                self.next();
                let c = self.cond()?;
                Stmt::While(c, self.block()?)
            }
            Tok::Kw("for") => {
                self.next();
                let mut vars = vec![self.ident("a variable name")?];
                if self.eat(",") {
                    vars.push(self.ident("a variable name")?);
                }
                if !self.eat_kw("in") {
                    return Err(self.unexpected("`in`"));
                }
                let first = self.expr()?;
                let iter = if self.eat("..") { Iter::Range(first, self.expr()?) } else { Iter::Expr(first) };
                Stmt::For { vars, iter, body: self.block()? }
            }
            Tok::Kw(k @ ("struct" | "enum" | "const" | "import" | "test")) => {
                return Err(Diag::error(self.span(), format!("`{k}` is only allowed at the top level of a file")))
            }
            Tok::Kw("fn") if matches!(self.peek_n(1), Tok::Ident(_)) => {
                return Err(Diag::error(self.span(), "named functions are only allowed at the top level of a file")
                    .hint("inside a function write `let name = fn(x: Int) { ... }`"))
            }
            _ => self.expr_stmt()?,
        };
        self.end_of_stmt()?;
        Ok(s)
    }

    fn expr_stmt(&mut self) -> R<Stmt> {
        let e = self.expr()?;
        let op = match self.peek() {
            Tok::P("=") => None,
            Tok::P("+=") => Some(BinOp::Add),
            Tok::P("-=") => Some(BinOp::Sub),
            Tok::P("*=") => Some(BinOp::Mul),
            Tok::P("/=") => Some(BinOp::Div),
            Tok::P("%=") => Some(BinOp::Rem),
            _ => return Ok(Stmt::Expr(e)),
        };
        let span = self.next().span;
        Ok(Stmt::Assign { target: e, op, value: self.expr()?, span })
    }

    // ---- patterns ----

    fn alternatives(&mut self) -> R<Pattern> {
        let first = self.pattern()?;
        if !self.is("|") {
            return Ok(first);
        }
        let start = first.span;
        let mut all = vec![first];
        while self.eat("|") {
            all.push(self.pattern()?);
        }
        Ok(Pattern { kind: PatKind::Or(all), span: start.to(self.prev()) })
    }

    fn pattern(&mut self) -> R<Pattern> {
        self.deeper(|p| {
            let start = p.span();
            let neg = p.eat("-");
            let kind = match p.next().tok {
                Tok::Int(n) => PatKind::Int(p.int(n, neg, start)?),
                Tok::Float(f) => PatKind::Float(if neg { -f } else { f }),
                _ if neg => return Err(Diag::error(start, "expected a number after `-`")),
                Tok::Ident(n) if n == "_" => PatKind::Wild,
                Tok::Ident(n) if p.is(".") => {
                    p.next();
                    let t = p.type_ident("a type name")?;
                    p.variant_pattern(Some(Ident { name: n, span: start }), t)?
                }
                Tok::Ident(n) => PatKind::Bind(n),
                Tok::Type(n) => p.variant_pattern(None, Ident { name: n, span: start })?,
                Tok::Kw("true") => PatKind::Bool(true),
                Tok::Kw("false") => PatKind::Bool(false),
                Tok::Kw("none") => PatKind::Wrap("none", vec![]),
                Tok::Kw(k @ ("some" | "ok" | "err")) => {
                    p.expect("(")?;
                    let mut v = p.list(")", |p| p.alternatives())?;
                    if k == "ok" && v.is_empty() {
                        v.push(Pattern { kind: PatKind::Wild, span: start });
                    }
                    if v.len() != 1 {
                        return Err(Diag::error(start.to(p.prev()), format!("`{k}(...)` holds exactly one value")));
                    }
                    PatKind::Wrap(k, v)
                }
                Tok::Str(parts) => match parts.as_slice() {
                    [Part::Lit(s)] => PatKind::Str(s.clone()),
                    _ => return Err(Diag::error(start, "a pattern cannot contain `{...}` parts")),
                },
                _ => {
                    p.at -= 1;
                    return Err(p.unexpected("a pattern"));
                }
            };
            Ok(Pattern { kind, span: start.to(p.prev()) })
        })
    }

    fn variant_pattern(&mut self, module: Option<Ident>, ty: Ident) -> R<PatKind> {
        if !self.is(".") {
            return Err(Diag::error(ty.span, format!("expected a variant, like `{}.Name`", ty.name)));
        }
        self.next();
        let v = self.type_ident("a variant name")?;
        let subs = if self.eat("(") { self.list(")", |p| p.alternatives())? } else { vec![] };
        Ok(PatKind::Variant(module, ty, v, subs))
    }

    // ---- expressions, loosest first: ?? or and not == < + * unary postfix ----

    pub fn expr(&mut self) -> R<Expr> {
        self.deeper(|p| {
            let l = p.or()?;
            if p.eat("??") {
                p.fallback(l)
            } else {
                Ok(l)
            }
        })
    }

    /// What follows `??`. `a ?? b >= c` could mean two things, and people expect the other one.
    fn fallback(&mut self, l: Expr) -> R<Expr> {
        self.deeper(|p| {
            let mut r = if p.is_kw("not") { p.not()? } else { p.binary(2)? };
            // From the right: `a ?? (b ?? c)`.
            if p.eat("??") {
                r = p.fallback(r)?;
            }
            if bin_op(p.peek()).is_some() || p.is_kw("and") || p.is_kw("or") {
                let sign = describe(p.peek());
                return Err(Diag::error(p.span(), format!("it is not clear what belongs to `??` before {sign}"))
                    .hint("add parentheses: `(value ?? fallback) >= 2` or `value ?? (a >= 2)`"));
            }
            let span = l.span.to(r.span);
            Ok(Expr { kind: ExprKind::Coalesce(Box::new(l), Box::new(r)), span })
        })
    }

    fn chain(&self, n: &mut usize) -> R<()> {
        *n += 1;
        if *n > MAX_CHAIN {
            return Err(Diag::error(self.span(), "this expression is too long").hint("split it with `let`"));
        }
        Ok(())
    }

    fn or(&mut self) -> R<Expr> {
        let mut l = self.and()?;
        let mut n = 0;
        while self.eat_kw("or") {
            self.chain(&mut n)?;
            let r = self.and()?;
            let span = l.span.to(r.span);
            l = Expr { kind: ExprKind::Or(Box::new(l), Box::new(r)), span };
        }
        Ok(l)
    }
    fn and(&mut self) -> R<Expr> {
        let mut l = self.not()?;
        let mut n = 0;
        while self.eat_kw("and") {
            self.chain(&mut n)?;
            let r = self.not()?;
            let span = l.span.to(r.span);
            l = Expr { kind: ExprKind::And(Box::new(l), Box::new(r)), span };
        }
        Ok(l)
    }
    fn not(&mut self) -> R<Expr> {
        let start = self.span();
        if self.eat_kw("not") {
            let e = self.deeper(|p| p.not())?;
            let span = start.to(e.span);
            return Ok(Expr { kind: ExprKind::Not(Box::new(e)), span });
        }
        self.binary(1)
    }
    fn binary(&mut self, min: u8) -> R<Expr> {
        let mut l = self.unary()?;
        let mut n = 0;
        while let Some((op, prec)) = bin_op(self.peek()) {
            if prec < min {
                break;
            }
            self.chain(&mut n)?;
            let op_span = self.next().span;
            let r = self.binary(prec + 1)?;
            let span = l.span.to(r.span);
            l = Expr { kind: ExprKind::Binary(op, Box::new(l), Box::new(r), op_span), span };
            if prec == 1 && bin_op(self.peek()).is_some_and(|(_, p)| p == 1) {
                return Err(Diag::error(self.span(), "comparisons cannot be chained").hint("write `a < b and b < c`"));
            }
        }
        Ok(l)
    }

    /// Int literals are unsigned until the sign is known, so the smallest Int can be written.
    fn int(&self, n: u64, neg: bool, span: Span) -> R<i64> {
        let v = if neg { 0i64.checked_sub_unsigned(n) } else { i64::try_from(n).ok() };
        v.ok_or_else(|| Diag::error(span, "this number is too large for Int (64-bit)"))
    }

    fn unary(&mut self) -> R<Expr> {
        let start = self.span();
        if self.eat("-") {
            if matches!(self.peek(), Tok::Int(_) | Tok::Float(_)) && matches!(self.peek_n(1), Tok::P(".")) {
                let end = self.toks.get(self.at + 2).map_or(self.span(), |t| t.span);
                let number = if let Tok::Int(n) = self.peek() { n.to_string() } else { "1.5".into() };
                let name = if let Some(Tok::Ident(n)) = self.toks.get(self.at + 2).map(|t| &t.tok) { n.as_str() } else { "abs" };
                return Err(Diag::error(start.to(end), "it is not clear whether `-` belongs to the number or to the result")
                    .hint(format!("write `(-{number}).{name}()` or `-({number}.{name}())`")));
            }
            if let Tok::Int(n) = *self.peek() {
                if !matches!(self.peek_n(1), Tok::P("." | "?" | "[")) {
                    let span = start.to(self.next().span);
                    return Ok(Expr { kind: ExprKind::Int(self.int(n, true, span)?), span });
                }
            }
            let e = self.deeper(|p| p.unary())?;
            let span = start.to(e.span);
            return Ok(Expr { kind: ExprKind::Neg(Box::new(e)), span });
        }
        self.postfix()
    }

    fn postfix(&mut self) -> R<Expr> {
        let mut e = self.primary()?;
        let mut n = 0;
        loop {
            let start = e.span;
            let kind = if self.eat("(") {
                let args = self.list(")", |p| {
                    let arg = Arg { mutable: p.eat_kw("mut"), expr: p.expr()? };
                    if matches!(arg.expr.kind, ExprKind::Name(_)) && (p.is(":") || p.is("=")) {
                        return Err(Diag::error(p.span(), "arguments have no names")
                            .hint("give the values in the order of the parameters; for many of them use a struct"));
                    }
                    Ok(arg)
                })?;
                ExprKind::Call(Box::new(e), args)
            } else if self.eat("[") {
                let i = self.expr()?;
                if self.is(":") || self.is("..") {
                    return Err(
                        Diag::error(self.span(), "a part of a list or text is not written like this").hint("use `.slice(from, to)`")
                    );
                }
                self.expect("]")?;
                ExprKind::Index(Box::new(e), Box::new(i))
            } else if self.eat("?") {
                ExprKind::Try(Box::new(e))
            } else if self.is(".") {
                self.next();
                match self.peek().clone() {
                    Tok::Type(name) => {
                        let id = Ident { name, span: self.next().span };
                        match (&e.kind, self.is("{")) {
                            (ExprKind::Name(m), true) if m.starts_with(|c: char| !c.is_ascii_uppercase()) => {
                                let module = Ident { name: m.clone(), span: e.span };
                                self.struct_lit(Some(module), id)?
                            }
                            _ => ExprKind::Field(Box::new(e), id),
                        }
                    }
                    // Words like `match` are fine as member names only if they are not reserved.
                    _ => ExprKind::Field(Box::new(e), self.ident("a field or method name")?),
                }
            } else {
                return Ok(e);
            };
            self.chain(&mut n)?;
            e = Expr { kind, span: start.to(self.prev()) };
        }
    }

    fn struct_lit(&mut self, module: Option<Ident>, name: Ident) -> R<ExprKind> {
        self.expect("{")?;
        let mut fields = vec![];
        self.skip_lines();
        while !self.eat("}") {
            if self.is("..") {
                return Err(Diag::error(self.span(), "a struct cannot be filled from another one like this")
                    .hint("copy it and change what differs: `var p = old`, then `p.x = 1`"));
            }
            let f = self.ident("a field name")?;
            if self.is(",") || self.is("}") {
                return Err(Diag::error(f.span, format!("the field `{}` needs a value", f.name)).hint(format!("write `{0}: {0}`", f.name)));
            }
            self.expect(":")?;
            fields.push((f, self.expr()?));
            if !self.eat(",") {
                self.end_of_stmt()?;
            }
            self.skip_lines();
        }
        Ok(ExprKind::Struct(module, name, fields))
    }

    fn primary(&mut self) -> R<Expr> {
        let t = self.next();
        let start = t.span;
        let kind = match t.tok {
            Tok::Int(n) => ExprKind::Int(self.int(n, false, start)?),
            Tok::Float(f) => ExprKind::Float(f),
            Tok::Str(parts) => {
                let mut out = vec![];
                for p in parts {
                    out.push(match p {
                        Part::Lit(s) => StrPart::Lit(s),
                        Part::Expr(toks) => {
                            let mut sub = Parser { toks, at: 0, depth: self.depth + 1, errors: vec![], wants_body: true };
                            let e = sub.expr()?;
                            sub.skip_lines();
                            if !matches!(sub.peek(), Tok::Eof) {
                                return Err(sub.unexpected("`}`"));
                            }
                            StrPart::Expr(e)
                        }
                    });
                }
                ExprKind::Str(out)
            }
            Tok::Ident(n) => ExprKind::Name(n),
            Tok::Type(name) if self.is("{") => self.struct_lit(None, Ident { name, span: start })?,
            Tok::Type(n) => ExprKind::Name(n),
            Tok::Kw("self") => ExprKind::Name("self".into()),
            Tok::Kw("true") => ExprKind::Bool(true),
            Tok::Kw("false") => ExprKind::Bool(false),
            Tok::Kw("none") => ExprKind::Wrap("none", None),
            Tok::Kw(k @ ("some" | "ok" | "err")) => {
                self.expect("(")?;
                let mut v = self.list(")", |p| p.expr())?;
                if v.len() > 1 || (v.is_empty() && k != "ok") {
                    return Err(Diag::error(start.to(self.prev()), format!("`{k}(...)` holds exactly one value")));
                }
                let e = v.pop().unwrap_or(Expr { kind: ExprKind::Unit, span: start });
                ExprKind::Wrap(k, Some(Box::new(e)))
            }
            Tok::Kw("if") => self.deeper(|p| p.if_expr())?,
            Tok::Kw("match") => self.match_expr()?,
            Tok::Kw("fn") => {
                self.expect("(")?;
                let params = self.list(")", |p| {
                    let n = p.ident("a parameter name")?;
                    let t = if p.eat(":") { Some(p.ty()?) } else { None };
                    Ok((n, t))
                })?;
                let ret = if self.eat("->") { Some(self.ty()?) } else { None };
                ExprKind::Lambda(Rc::new(Lambda { params, ret, body: self.block()? }))
            }
            Tok::Kw("return") => {
                let v = match self.peek() {
                    Tok::Newline | Tok::Eof | Tok::P("}" | ")" | "]" | ",") => None,
                    _ => Some(Box::new(self.expr()?)),
                };
                ExprKind::Return(v)
            }
            Tok::Kw("break") => ExprKind::Break,
            Tok::Kw("continue") => ExprKind::Continue,
            Tok::P("(") => {
                self.skip_lines();
                if self.eat(")") {
                    ExprKind::Unit
                } else {
                    let e = self.expr()?;
                    self.skip_lines();
                    if self.is(",") {
                        return Err(Diag::error(self.span(), "tuples are not supported").hint("use a struct with named fields"));
                    }
                    self.expect(")")?;
                    e.kind
                }
            }
            Tok::P("[") => self.list_or_map()?,
            Tok::P("{") => {
                self.at -= 1;
                ExprKind::Block(self.block()?)
            }
            _ => {
                self.at -= usize::from(self.at + 1 < self.toks.len());
                return Err(self.unexpected("a value"));
            }
        };
        Ok(Expr { kind, span: start.to(self.prev()) })
    }

    fn list_or_map(&mut self) -> R<ExprKind> {
        if self.eat(":") {
            self.expect("]")?;
            return Ok(ExprKind::Map(vec![]));
        }
        let mut map = false;
        let items = self.list("]", |p| {
            let k = p.expr()?;
            let v = if p.eat(":") { Some(p.expr()?) } else { None };
            map |= v.is_some();
            Ok((k, v))
        })?;
        if !map {
            return Ok(ExprKind::List(items.into_iter().map(|(k, _)| k).collect()));
        }
        let mut out = vec![];
        for (k, v) in items {
            let Some(v) = v else { return Err(Diag::error(k.span, "this map entry needs a value: `key: value`")) };
            out.push((k, v));
        }
        Ok(ExprKind::Map(out))
    }

    fn if_expr(&mut self) -> R<ExprKind> {
        let c = self.cond()?;
        let then = self.block()?;
        // `else` may start the next line.
        let mut n = 0;
        while matches!(self.peek_n(n), Tok::Newline) {
            n += 1;
        }
        let els = if matches!(self.peek_n(n), Tok::Kw("else")) {
            self.skip_lines();
            self.next();
            let start = self.span();
            let kind = if self.eat_kw("if") { self.deeper(|p| p.if_expr())? } else { ExprKind::Block(self.block()?) };
            Some(Box::new(Expr { kind, span: start.to(self.prev()) }))
        } else {
            None
        };
        Ok(ExprKind::If(Box::new(c), then, els))
    }

    fn match_expr(&mut self) -> R<ExprKind> {
        let subject = self.expr()?;
        self.expect("{")?;
        let mut arms = vec![];
        self.skip_lines();
        while !self.eat("}") {
            let pat = self.alternatives()?;
            let guard = if self.eat_kw("if") { Some(self.expr()?) } else { None };
            self.expect("=>")?;
            let start = self.span();
            // An arm may also be an assignment: `some(x) => total += x`
            let body = match self.expr_stmt()? {
                Stmt::Expr(e) => e,
                s => {
                    let span = start.to(self.prev());
                    Expr { kind: ExprKind::Block(Block { stmts: vec![s], span }), span }
                }
            };
            arms.push(Arm { pattern: pat, guard, body });
            if !self.eat(",") {
                self.end_of_stmt()?;
            }
            self.skip_lines();
        }
        Ok(ExprKind::Match(Box::new(subject), arms))
    }
}
