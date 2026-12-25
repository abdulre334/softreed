//! `reed lint`: things that compile but are probably a mistake or a risk. The checker's own
//! warnings (never used, never reached) come first; these need a look at the meaning.
//! A comment `// lint: ok` on the same line, best with a reason, silences a line.
use crate::ast::*;
use crate::diag::{Diag, Span};

/// Calls `f` for every expression, also inside functions, tests and nested blocks.
fn each<'a>(m: &'a Module, f: &mut dyn FnMut(&'a Expr)) {
    fn block<'a>(b: &'a Block, f: &mut dyn FnMut(&'a Expr)) {
        b.stmts.iter().for_each(|s| stmt(s, f));
    }
    fn cond<'a>(c: &'a Cond, f: &mut dyn FnMut(&'a Expr)) {
        match c {
            Cond::Expr(e) | Cond::Let(_, e) => expr(e, f),
        }
    }
    fn stmt<'a>(s: &'a Stmt, f: &mut dyn FnMut(&'a Expr)) {
        match s {
            Stmt::Let { value, .. } | Stmt::Discard(value) | Stmt::Expr(value) => expr(value, f),
            Stmt::Assign { target, value, .. } => {
                expr(target, f);
                expr(value, f);
            }
            Stmt::While(c, b) => {
                cond(c, f);
                block(b, f);
            }
            Stmt::For { iter, body, .. } => {
                match iter {
                    Iter::Range(a, b) => {
                        expr(a, f);
                        expr(b, f);
                    }
                    Iter::Expr(e) => expr(e, f),
                }
                block(body, f);
            }
        }
    }
    fn expr<'a>(e: &'a Expr, f: &mut dyn FnMut(&'a Expr)) {
        f(e);
        match &e.kind {
            ExprKind::Str(parts) => parts.iter().for_each(|p| {
                if let StrPart::Expr(e) = p {
                    expr(e, f);
                }
            }),
            ExprKind::Field(a, _) | ExprKind::Neg(a) | ExprKind::Not(a) | ExprKind::Try(a) => expr(a, f),
            ExprKind::Call(a, args) => {
                expr(a, f);
                args.iter().for_each(|a| expr(&a.expr, f));
            }
            ExprKind::Index(a, b) | ExprKind::And(a, b) | ExprKind::Or(a, b) | ExprKind::Coalesce(a, b) | ExprKind::Binary(_, a, b, _) => {
                expr(a, f);
                expr(b, f);
            }
            ExprKind::List(v) => v.iter().for_each(|e| expr(e, f)),
            ExprKind::Map(v) => v.iter().for_each(|(k, v)| {
                expr(k, f);
                expr(v, f);
            }),
            ExprKind::Wrap(_, Some(a)) | ExprKind::Return(Some(a)) => expr(a, f),
            ExprKind::Struct(_, _, v) => v.iter().for_each(|(_, e)| expr(e, f)),
            ExprKind::If(c, a, b) => {
                cond(c, f);
                block(a, f);
                b.iter().for_each(|e| expr(e, f));
            }
            ExprKind::Match(a, arms) => {
                expr(a, f);
                for a in arms {
                    a.guard.iter().for_each(|e| expr(e, f));
                    expr(&a.body, f);
                }
            }
            ExprKind::Block(b) => block(b, f),
            ExprKind::Lambda(l) => block(&l.body, f),
            _ => {}
        }
    }
    m.consts.iter().for_each(|c| expr(&c.value, f));
    let methods = m.types.iter().flat_map(|t| &t.methods).chain(m.impls.iter().flat_map(|i| &i.methods));
    for d in m.fns.iter().chain(methods).chain(m.traits.iter().flat_map(|t| &t.methods)) {
        d.body.iter().for_each(|b| block(b, f));
    }
    m.tests.iter().for_each(|t| block(&t.1, f));
    m.script.iter().for_each(|s| stmt(s, f));
}

/// `a.b.c` for simple chains of names.
fn chain(e: &Expr) -> String {
    match &e.kind {
        ExprKind::Name(n) => n.clone(),
        ExprKind::Field(a, f) => format!("{}.{}", chain(a), f.name),
        ExprKind::Try(a) => chain(a),
        _ => String::new(),
    }
}

/// Text made by putting values into it, or by adding texts.
fn built(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Str(parts) => parts.iter().any(|p| matches!(p, StrPart::Expr(_))),
        ExprKind::Binary(BinOp::Add, a, b, _) => built(a) || built(b) || !literal(a) || !literal(b),
        _ => false,
    }
}

fn literal(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Str(p) => p.iter().all(|p| matches!(p, StrPart::Lit(_))),
        ExprKind::Binary(BinOp::Add, a, b, _) => literal(a) && literal(b),
        _ => false,
    }
}

fn text_of(e: &Expr) -> Option<&str> {
    match &e.kind {
        ExprKind::Str(p) => match &p[..] {
            [StrPart::Lit(s)] => Some(s),
            _ => None,
        },
        _ => None,
    }
}

fn is_secret_name(n: &str) -> bool {
    let n = n.to_ascii_lowercase();
    ["password", "passwd", "secret", "api_key", "apikey", "access_token", "private_key"].iter().any(|w| n.ends_with(w))
}

/// Texts that begin like the keys of well-known services.
fn is_key(s: &str) -> bool {
    let known = ["sk-", "sk_live_", "gsk_", "ghp_", "gho_", "github_pat_", "AKIA", "AIza", "xoxb-", "xoxp-"];
    s.contains("-----BEGIN ") && s.contains("PRIVATE KEY") || known.iter().any(|k| s.starts_with(k)) && s.len() >= 20 && !s.contains(' ')
}

fn same(a: &Expr, b: &Expr) -> bool {
    let c = chain(a);
    !c.is_empty() && c == chain(b)
}

pub fn lint(m: &Module, text: &str) -> Vec<Diag> {
    let mut out: Vec<Diag> = vec![];
    let mut say = |at: Span, what: &str, hint: &str| out.push(Diag::warn(at, what).hint(hint));
    let secret = |name: &str, v: &Expr| is_secret_name(name) && text_of(v).is_some_and(|s| s.len() >= 8 && !s.contains(' '));
    const KEEP: &str = "read it with `env.get` or `env.load`; what is in the source, everybody with the source or the page can read";
    let mut in_tests: Vec<Span> = m.tests.iter().map(|t| t.1.span).collect();
    in_tests.sort_by_key(|s| s.start);
    let test = |s: Span| in_tests.iter().any(|t| t.start <= s.start && s.end <= t.end);
    for c in &m.consts {
        if secret(&c.name.name, &c.value) {
            say(c.value.span, "this looks like a secret in the source", KEEP);
        }
    }
    // In a page both sides belong to the visitor.
    let page = m.imports.iter().any(|i| i.last().is_some_and(|l| l.name == "web"));
    let uses_sql = m.imports.iter().any(|i| i.last().is_some_and(|l| l.name == "sqlite"));
    each(m, &mut |e| {
        let inner = match &e.kind {
            ExprKind::Block(b) | ExprKind::If(_, b, _) => Some(b),
            ExprKind::Lambda(l) => Some(&l.body),
            _ => None,
        };
        for s in inner.into_iter().filter(|b| !test(b.span)).flat_map(|b| &b.stmts) {
            if let Stmt::Let { name, value, .. } = s {
                if secret(&name.name, value) {
                    say(value.span, "this looks like a secret in the source", KEEP);
                }
            }
        }
        match &e.kind {
            ExprKind::Str(_) if text_of(e).is_some_and(is_key) && !test(e.span) => say(e.span, "this looks like a key of a service", KEEP),
            ExprKind::Struct(_, _, fields) if !test(e.span) => {
                for (f, v) in fields {
                    if secret(&f.name, v) {
                        say(v.span, "this looks like a secret in the source", KEEP);
                    }
                }
            }
            ExprKind::Call(f, args) => {
                let name = chain(f);
                let last = if let ExprKind::Field(_, n) = &f.kind { n.name.as_str() } else { "" };
                let arg = |i: usize| args.get(i).map(|a| &a.expr);
                if uses_sql && ["execute", "query", "first", "script"].contains(&last) && arg(0).is_some_and(built) {
                    say(
                        e.span,
                        "SQL is put together from values; text from outside could change what it does (SQL injection)",
                        "write `?` in the SQL and give the values in the list: db.query(\"... WHERE name = ?\", [sqlite.text(name)])",
                    );
                }
                let raw = |e: &Expr| match &e.kind {
                    ExprKind::Str(p) => p.iter().any(|p| {
                        matches!(p, StrPart::Expr(x) if !matches!(&x.kind, ExprKind::Call(f, _) if chain(f) == "server.escape")
                        && !matches!(x.kind, ExprKind::Int(_)))
                    }),
                    _ => false,
                };
                if name == "server.html" && arg(0).is_some_and(raw) {
                    say(
                        e.span,
                        "HTML is put together from values; text from outside could bring its own scripts",
                        "put values through `server.escape(...)`",
                    );
                }
                if last == "with_cookie" && arg(3).is_some_and(|a| matches!(a.kind, ExprKind::Bool(false))) && !test(e.span) {
                    say(
                        e.span,
                        "this cookie also travels over plain HTTP",
                        "use `true`, or a setting that is only off on your own computer",
                    );
                }
            }
            ExprKind::Binary(BinOp::Eq | BinOp::Ne, a, b, _) => {
                if matches!(a.kind, ExprKind::Bool(_)) || matches!(b.kind, ExprKind::Bool(_)) {
                    say(e.span, "comparing with `true` or `false` is not needed", "write `x` or `not x`");
                } else if same(a, b) {
                    say(e.span, "both sides are the same", "is one of them meant to be something else?");
                } else if !page && !test(e.span) {
                    let secret = |e: &Expr| {
                        let c = chain(e).to_ascii_lowercase();
                        ["password", "token", "signature", "secret"].iter().any(|w| c.ends_with(w))
                    };
                    if secret(a) && !literal(b) && !matches!(b.kind, ExprKind::Wrap(..))
                        || secret(b) && !literal(a) && !matches!(a.kind, ExprKind::Wrap(..))
                    {
                        say(
                            e.span,
                            "`==` shows through its time where two secrets differ",
                            "use `crypto.same(a, b)`, and `crypto.verify_password` for passwords",
                        );
                    }
                }
            }
            ExprKind::If(c, yes, Some(no)) => {
                let only = |b: &Block| match &b.stmts[..] {
                    [Stmt::Expr(Expr { kind: ExprKind::Bool(v), .. })] => Some(*v),
                    _ => None,
                };
                let no = if let ExprKind::Block(b) = &no.kind { only(b) } else { None };
                if let (Cond::Expr(_), Some(y), Some(n)) = (&**c, only(yes), no) {
                    if y != n {
                        say(
                            e.span,
                            "this `if` only repeats its condition",
                            if y { "use the condition itself" } else { "use `not` and the condition" },
                        );
                    }
                }
            }
            _ => {}
        }
    });
    // Functions keep their statements in a block that is not an expression.
    for d in m.fns.iter().chain(m.types.iter().flat_map(|t| &t.methods)) {
        for s in d.body.iter().flat_map(|b| &b.stmts) {
            if let Stmt::Let { name, value, .. } = s {
                if secret(&name.name, value) {
                    say(value.span, "this looks like a secret in the source", KEEP);
                }
            }
        }
    }
    for s in &m.script {
        if let Stmt::Let { name, value, .. } = s {
            if secret(&name.name, value) {
                say(value.span, "this looks like a secret in the source", KEEP);
            }
        }
    }
    // Private functions and imports that nothing mentions.
    let mut names: Vec<String> = vec![];
    each(m, &mut |e| match &e.kind {
        ExprKind::Name(n) => names.push(n.clone()),
        ExprKind::Struct(Some(m), ..) => names.push(m.name.clone()),
        _ => {}
    });
    let words: Vec<&str> = text.split(|c: char| !(c.is_alphanumeric() || c == '_')).collect();
    for f in m.fns.iter().filter(|f| !f.public && f.name.name != "main" && !f.name.name.starts_with('_') && f.body.is_some()) {
        if !names.contains(&f.name.name) {
            say(f.name.span, &format!("`{}` is never used", f.name.name), "remove it, mark it `pub`, or start its name with `_`");
        }
    }
    for i in &m.imports {
        let Some(last) = i.last() else { continue };
        // Once in the import itself.
        if words.iter().filter(|w| **w == last.name).count() <= i.iter().filter(|p| p.name == last.name).count() {
            say(last.span, &format!("`{}` is imported but never used", last.name), "remove the import");
        }
    }
    out.retain(|d| {
        let from = text[..d.span.start as usize].rfind('\n').map_or(0, |i| i + 1);
        let line = text[from..].lines().next().unwrap_or("");
        !line.contains("// lint: ok")
    });
    out.sort_by_key(|d| d.span.start);
    out.dedup_by(|a, b| a.span == b.span && a.msg == b.msg);
    out
}
