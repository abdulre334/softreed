//! `reed doc`: Markdown from the `///` comments and declarations of a module.
use softreed::ast::{FnDecl, Module};
use softreed::diag::{Diag, Span};
use softreed::{lexer, parser};

struct Doc<'a> {
    text: &'a str,
    comments: Vec<Span>,
}

impl Doc<'_> {
    fn line_start(&self, at: usize) -> usize {
        self.text[..at].rfind('\n').map_or(0, |i| i + 1)
    }
    /// The `///` lines directly above the line of `span`, joined.
    fn above(&self, span: Span) -> String {
        let mut lines = vec![];
        let mut at = self.line_start(span.start as usize);
        while at > 0 {
            let start = self.line_start(at - 1);
            let Some(c) = self.comments.iter().find(|c| c.start as usize >= start && (c.start as usize) < at) else { break };
            let Some(t) = self.text[c.start as usize..c.end as usize].strip_prefix("///") else { break };
            lines.push(t.trim().to_string());
            at = start;
        }
        lines.reverse();
        lines.join(" ")
    }
    /// The declaration as written, on one line, without `pub` and `native`.
    fn head(&self, f: &FnDecl) -> String {
        let start = self.line_start(f.name.span.start as usize);
        let mut depth = 0;
        let rest = &self.text[f.name.span.start as usize..];
        let end = rest.char_indices().find(|(_, c)| {
            match c {
                '(' | '[' => depth += 1,
                ')' | ']' => depth -= 1,
                _ => {}
            }
            depth == 0 && matches!(c, '{' | '\n' | '\r')
        });
        let end = f.name.span.start as usize + end.map_or(rest.len(), |e| e.0);
        let words: Vec<&str> = self.text[start..end].split_whitespace().skip_while(|w| ["pub", "native"].contains(w)).collect();
        words.join(" ").replace("( ", "(").replace(" )", ")").replace(",)", ")")
    }
    fn line(&self, text: &str, span: Span) -> String {
        match self.above(span) {
            d if d.is_empty() => format!("{text}\n"),
            d => format!("{text}   // {d}\n"),
        }
    }
    fn fns<'f>(&self, fs: impl Iterator<Item = &'f std::rc::Rc<FnDecl>>) -> String {
        fs.map(|f| self.line(&self.head(f), f.name.span)).collect()
    }
}

fn block(out: &mut String, lines: &str) {
    if !lines.is_empty() {
        *out += &format!("```text\n{lines}```\n\n");
    }
}

/// `name` is how the module is imported; `level` is the depth of its heading.
pub fn module(name: &str, text: &str, level: usize) -> Result<String, Vec<Diag>> {
    let lexed = lexer::lex(text, 0).map_err(|d| vec![d])?;
    let comments = lexed.comments;
    let m: Module = parser::parse(lexed.tokens)?;
    let d = Doc { text, comments };
    let h = "#".repeat(level);
    let mut out = format!("{h} {name}\n\n");
    // The `//` lines at the very top introduce the module.
    let intro: Vec<&str> = text.lines().map_while(|l| l.strip_prefix("//")).filter(|l| !l.starts_with('/')).map(str::trim).collect();
    if !intro.is_empty() {
        out += &format!("{}\n\n", intro.join("\n"));
    }
    let consts: String = m.consts.iter().filter(|c| c.public).map(|c| d.line(&format!("const {}", c.name.name), c.name.span)).collect();
    block(&mut out, &consts);
    block(&mut out, &d.fns(m.fns.iter().filter(|f| f.public)));
    for t in m.types.iter().filter(|t| t.public) {
        let params = if t.tparams.is_empty() {
            String::new()
        } else {
            let bounds = |p: &softreed::ast::TypeParam| match p.bounds.as_slice() {
                [] => p.name.name.clone(),
                b => format!("{}: {}", p.name.name, b.iter().map(|b| b.name.as_str()).collect::<Vec<_>>().join(" + ")),
            };
            format!("[{}]", t.tparams.iter().map(bounds).collect::<Vec<_>>().join(", "))
        };
        out += &format!("{h}# {}{params}\n\n", t.name.name);
        let about = d.above(t.name.span);
        if !about.is_empty() {
            out += &format!("{about}\n\n");
        }
        let slice = |a: Span| text[d.line_start(a.start as usize)..].lines().next().unwrap_or("").trim().trim_end_matches(',').to_string();
        let mut lines: String = t.variants.iter().flatten().map(|v| d.line(&slice(v.0.span), v.0.span)).collect();
        for f in t.fields.iter().filter(|f| f.public) {
            lines += &d.line(slice(f.name.span).trim_start_matches("pub "), f.name.span);
        }
        lines += &d.fns(t.methods.iter().filter(|f| f.public));
        block(&mut out, &lines);
    }
    for t in m.traits.iter().filter(|t| t.public) {
        out += &format!("{h}# trait {}\n\n", t.name.name);
        let about = d.above(t.name.span);
        if !about.is_empty() {
            out += &format!("{about}\n\n");
        }
        block(&mut out, &d.fns(t.methods.iter()));
    }
    Ok(out)
}

const INTRO: &str = "# Standard library

Made from the declarations in [`lib/`](../lib) with `reed doc --std`; do not edit it by hand. A function with a wrong argument, such as a negative count, stops the program. A function that can fail for outside reasons returns a `Result`.

";

/// The whole standard library.
pub fn standard() -> String {
    let mut out = INTRO.to_string();
    let core = module("Always available", softreed::driver::CORE, 2);
    out += &core.unwrap_or_default().replace(
        "Built into every program. The first ten types must stay in this order (see types.rs).",
        "Types and functions that need no import.",
    );
    for (name, text) in softreed::driver::STD {
        out += &module(name, text, 2).unwrap_or_default();
    }
    out.trim_end().to_string() + "\n"
}
