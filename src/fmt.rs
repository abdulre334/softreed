//! `reed fmt`: fixes indentation and spacing, keeps your line breaks and comments.
//! Works on tokens and then checks that the tokens did not change, so it cannot alter a program.
use crate::diag::Diag;
use crate::lexer::{lex, Tok, Token};
use crate::parser;

struct Item<'a> {
    text: &'a str,
    /// `None` for a comment.
    tok: Option<Tok>,
    start: usize,
    end: usize,
}

fn items(src: &str) -> Result<(Vec<Item<'_>>, Vec<Token>), Diag> {
    let lexed = lex(src, 0)?;
    let mut v: Vec<Item> = vec![];
    for t in &lexed.tokens {
        if !matches!(t.tok, Tok::Newline | Tok::Eof) {
            let (start, end) = (t.span.start as usize, t.span.end as usize);
            v.push(Item { text: &src[start..end], tok: Some(t.tok.clone()), start, end });
        }
    }
    for c in &lexed.comments {
        let (start, end) = (c.start as usize, c.end as usize);
        // Comments inside `{...}` of a string are part of that string token.
        if !v.iter().any(|i| i.start <= start && end <= i.end) {
            v.push(Item { text: src[start..end].trim_end(), tok: None, start, end });
        }
    }
    v.sort_by_key(|i| i.start);
    Ok((v, lexed.tokens))
}

fn is_p(t: &Option<Tok>, ps: &[&str]) -> bool {
    matches!(t, Some(Tok::P(p)) if ps.contains(p))
}

/// `-` right after one of these is a sign, not a subtraction.
fn before_sign(prev: Option<&Item>) -> bool {
    match prev.map(|i| &i.tok) {
        None | Some(None) => true,
        Some(Some(Tok::P(p))) => !matches!(*p, ")" | "]" | "}" | "?"),
        Some(Some(Tok::Kw(k))) => !matches!(*k, "self" | "true" | "false" | "none"),
        _ => false,
    }
}

fn space(before: Option<&Item>, a: &Item, b: &Item) -> bool {
    if b.tok.is_none() {
        return true;
    }
    if is_p(&a.tok, &["{"]) && is_p(&b.tok, &["}"]) {
        return false;
    }
    if is_p(&a.tok, &["(", "[", ".", ".."]) || is_p(&b.tok, &[")", "]", ",", ":", "?", ".", ".."]) {
        return false;
    }
    if is_p(&a.tok, &["-"]) && before_sign(before) {
        return false;
    }
    if is_p(&b.tok, &["(", "["]) {
        return match &a.tok {
            Some(Tok::P(p)) => !matches!(*p, ")" | "]" | "?"),
            Some(Tok::Kw(k)) => !matches!(*k, "fn" | "self" | "some" | "ok" | "err"),
            _ => false,
        };
    }
    true
}

pub fn format(src: &str) -> Result<String, Diag> {
    let (its, tokens) = items(src)?;
    parser::parse(tokens.clone()).map_err(|mut d| d.remove(0))?;
    let mut out = String::with_capacity(src.len());
    // For each open bracket: the indentation of the line that opened it.
    let mut open: Vec<usize> = vec![];
    let mut indent = 0;
    for (i, it) in its.iter().enumerate() {
        let prev = i.checked_sub(1).map(|j| &its[j]);
        let breaks = prev.map_or(0, |p| src[p.end..it.start].matches('\n').count());
        let first = prev.is_none();
        let closes = is_p(&it.tok, &[")", "]", "}"]);
        if breaks > 0 || first {
            if !first {
                let opened = prev.is_some_and(|p| is_p(&p.tok, &["(", "[", "{"]));
                out += if breaks > 1 && !opened && !closes { "\n\n" } else { "\n" };
            }
            let inner = open.last().map_or(0, |o| o + 1);
            let code_before = its[..i].iter().rev().find(|p| p.tok.is_some());
            let grouped = |t: &Option<Tok>| is_p(t, &["(", "[", "{", ",", "=>"]) || matches!(t, Some(Tok::Kw("else")));
            let goes_on = code_before.is_some_and(|p| {
                matches!(p.tok, Some(Tok::P(q)) if !matches!(q, ")" | "]" | "}" | "?" | "...")) && !grouped(&p.tok)
                    || matches!(p.tok, Some(Tok::Kw("and" | "or" | "not")))
            });
            let continues = it.tok.is_some() && (goes_on || is_p(&it.tok, &["."]));
            indent = if closes { open.last().copied().unwrap_or(0) } else { inner + usize::from(continues) };
            out += &"    ".repeat(indent);
        } else if let Some(p) = prev {
            let before = i.checked_sub(2).map(|j| &its[j]);
            if space(before, p, it) {
                out.push(' ');
            }
        }
        if is_p(&it.tok, &["(", "[", "{"]) {
            open.push(indent);
        } else if closes {
            open.pop();
        }
        out += it.text;
    }
    if !out.is_empty() {
        out.push('\n');
    }
    let (after, new_tokens) = items(&out)?;
    let same = its.len() == after.len()
        && its.iter().zip(&after).all(|(a, b)| a.text == b.text)
        && tokens.iter().zip(&new_tokens).all(|(a, b)| std::mem::discriminant(&a.tok) == std::mem::discriminant(&b.tok))
        && tokens.len() == new_tokens.len();
    if same {
        Ok(out)
    } else {
        let at = tokens.first().map(|t| t.span).unwrap_or_default();
        Err(Diag::error(at, "internal error: formatting would change this program, so nothing was written"))
    }
}
