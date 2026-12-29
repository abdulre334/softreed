//! Source text -> tokens. Newlines are tokens only where they end a statement.
use crate::diag::{Diag, Span};

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Int(u64),
    Float(f64),
    Str(Vec<Part>),
    /// Starts with a lowercase letter or `_`.
    Ident(String),
    /// Starts with an uppercase letter.
    Type(String),
    Kw(&'static str),
    P(&'static str),
    Newline,
    Eof,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    Lit(String),
    Expr(Vec<Token>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    pub tok: Tok,
    pub span: Span,
}

pub struct Lexed {
    pub tokens: Vec<Token>,
    pub comments: Vec<Span>,
}

pub const KEYWORDS: &[&str] = &[
    "and", "break", "const", "continue", "else", "enum", "err", "false", "fn", "for", "if", "import", "in", "let", "match", "mut",
    "native", "none", "not", "ok", "or", "pub", "return", "self", "some", "struct", "test", "true", "var", "where", "while",
];

// Longest first.
const PUNCT: &[&str] = &[
    "...", "->", "=>", "==", "!=", "<=", ">=", "+=", "-=", "*=", "/=", "%=", "??", "..", "(", ")", "[", "]", "{", "}", ",", ":", ".", "?",
    "+", "-", "*", "/", "%", "<", ">", "=", "|",
];

/// After one of these a line break never ends the statement.
fn continues(t: &Tok) -> bool {
    match t {
        Tok::P(p) => !matches!(*p, ")" | "]" | "}" | "?" | "..."),
        Tok::Kw(k) => matches!(*k, "and" | "or" | "not" | "in" | "else"),
        Tok::Newline => true,
        _ => false,
    }
}

const MAX_NEST: usize = 200;

struct Lexer<'a> {
    src: &'a str,
    pos: usize,
    file: u32,
    comments: Vec<Span>,
    depth: usize,
}

pub fn lex(src: &str, file: u32) -> Result<Lexed, Diag> {
    let mut lx = Lexer { src, pos: 0, file, comments: vec![], depth: 0 };
    if src.len() > (u32::MAX / 2) as usize {
        return Err(Diag::error(lx.span(0), "this file is too large"));
    }
    if src.starts_with('\u{feff}') {
        lx.pos = 3; // Windows editors may add a byte-order mark.
    }
    if src[lx.pos..].starts_with("#!") {
        lx.line_comment();
    }
    // Letters that turn the direction of the text around can make a program look different from
    // what it does (CVE-2021-42574). Editors do not show them, so they are not accepted anywhere.
    if let Some((at, c)) = src.char_indices().find(|(_, c)| matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')) {
        lx.pos = at + c.len_utf8();
        let code = format!("{:x}", c as u32);
        return Err(Diag::error(lx.span(at), format!("an invisible sign (U+{}) turns the text around here", code.to_uppercase()))
            .hint(format!("remove it, because the code could look different from what it does; in a string, write \\u{{{code}}}")));
    }
    let tokens = lx.run(false)?;
    Ok(Lexed { tokens, comments: lx.comments })
}

impl Lexer<'_> {
    fn span(&self, start: usize) -> Span {
        Span { file: self.file, start: start as u32, end: self.pos as u32 }
    }
    fn peek(&self) -> Option<char> {
        self.src[self.pos..].chars().next()
    }
    fn starts(&self, s: &str) -> bool {
        self.src[self.pos..].starts_with(s)
    }
    fn line_comment(&mut self) {
        let start = self.pos;
        self.pos += self.src[self.pos..].find('\n').unwrap_or(self.src.len() - self.pos);
        if self.src[start..self.pos].ends_with('\r') {
            self.pos -= 1;
        }
        let s = self.span(start);
        self.comments.push(s);
    }
    fn eat_while(&mut self, f: impl Fn(char) -> bool) {
        while let Some(c) = self.peek().filter(|c| f(*c)) {
            self.pos += c.len_utf8();
        }
    }

    /// `inside`: lexing `{...}` in a string; stops after the matching `}`.
    fn run(&mut self, inside: bool) -> Result<Vec<Token>, Diag> {
        let mut out: Vec<Token> = vec![];
        let mut open: Vec<(&'static str, Span)> = vec![];
        loop {
            let start = self.pos;
            let Some(c) = self.peek() else {
                if let Some((b, s)) = open.last() {
                    let d = Diag::error(*s, format!("this `{b}` is never closed"));
                    let line = self.src[s.start as usize..].lines().next().unwrap_or("");
                    let comment = !inside && line.contains("//");
                    return Err(if comment { d.hint("`//` starts a comment; `/` alone divides whole numbers") } else { d });
                }
                if inside {
                    return Err(Diag::error(self.span(start), "this `{` in the string is never closed")
                        .hint("write `\\{` for a plain brace in a string"));
                }
                // One line end, whether or not the file has a final line break.
                if !matches!(out.last(), Some(Token { tok: Tok::Newline, .. })) {
                    out.push(Token { tok: Tok::Newline, span: self.span(start) });
                }
                out.push(Token { tok: Tok::Eof, span: self.span(start) });
                return Ok(out);
            };
            if c == '\n' {
                self.pos += 1;
                let grouped = inside && open.is_empty() || matches!(open.last(), Some(("(" | "[", _)));
                if !grouped && out.last().is_some_and(|t| !continues(&t.tok)) && !self.next_line_is_method() {
                    out.push(Token { tok: Tok::Newline, span: self.span(start) });
                }
                continue;
            }
            if c.is_whitespace() {
                self.pos += c.len_utf8();
                continue;
            }
            if self.starts("//") {
                self.line_comment();
                continue;
            }
            let tok = if c.is_ascii_digit() {
                self.number()?
            } else if c == '"' {
                self.string()?
            } else if c == 'r' && (self.starts("r\"") || self.starts("r#")) {
                self.raw_string()?
            } else if c.is_alphabetic() || c == '_' {
                self.eat_while(|c| c.is_alphanumeric() || c == '_');
                let w = &self.src[start..self.pos];
                if !w.is_ascii() {
                    return Err(Diag::error(self.span(start), "names may only use the letters a-z, A-Z, digits and `_`")
                        .hint("any text is fine inside strings and comments"));
                }
                match KEYWORDS.iter().find(|k| **k == w) {
                    Some(k) => Tok::Kw(k),
                    None if c.is_ascii_uppercase() => Tok::Type(w.into()),
                    None => Tok::Ident(w.into()),
                }
            } else if self.starts("||") {
                self.pos += 2;
                return Err(Diag::error(self.span(start), "unexpected `||`").hint("use `or` for logic"));
            } else if let Some(p) = PUNCT.iter().find(|p| self.starts(p)) {
                self.pos += p.len();
                let sp = self.span(start);
                match *p {
                    "(" | "[" | "{" => {
                        open.push((p, sp));
                        if open.len() + self.depth > MAX_NEST {
                            return Err(Diag::error(sp, "brackets are nested too deeply"));
                        }
                    }
                    "}" if inside && open.is_empty() => {
                        out.push(Token { tok: Tok::Newline, span: sp });
                        out.push(Token { tok: Tok::Eof, span: sp });
                        return Ok(out);
                    }
                    ")" | "]" | "}" => {
                        let want = match *p {
                            ")" => "(",
                            "]" => "[",
                            _ => "{",
                        };
                        match open.pop() {
                            Some((b, _)) if b == want => {}
                            Some((b, s)) => {
                                return Err(Diag::error(sp, format!("this `{p}` does not match the open `{b}`")).hint(format!(
                                    "the `{b}` was opened on line {}",
                                    self.src[..s.start as usize].matches('\n').count() + 1
                                )))
                            }
                            None => return Err(Diag::error(sp, format!("this `{p}` has no matching `{want}`"))),
                        }
                    }
                    _ => {}
                }
                Tok::P(p)
            } else {
                self.pos += c.len_utf8();
                let d = Diag::error(self.span(start), format!("unexpected character `{}`", c.escape_default()));
                return Err(match c {
                    ';' => d.hint("statements end at the end of the line; no `;` is needed"),
                    '&' => d.hint("use `and` for logic, or `a.bit_and(b)` for bits"),
                    '!' => d.hint("use `not`"),
                    '\'' => d.hint("text uses double quotes: \"like this\""),
                    '`' => d.hint("text uses double quotes: \"like {this}\""),
                    '@' => d.hint("there are no decorators; call the function yourself"),
                    '#' => d.hint("comments start with `//`"),
                    _ => d,
                });
            };
            out.push(Token { tok, span: self.span(start) });
        }
    }

    /// `foo\n    .bar()` continues the statement.
    fn next_line_is_method(&self) -> bool {
        let mut rest = self.src[self.pos..].trim_start();
        while rest.starts_with("//") {
            rest = rest.find('\n').map_or("", |i| &rest[i..]).trim_start();
        }
        let mut cs = rest.chars();
        cs.next() == Some('.') && cs.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
    }

    fn number(&mut self) -> Result<Tok, Diag> {
        let start = self.pos;
        for (prefix, radix) in [("0x", 16), ("0b", 2), ("0o", 8)] {
            if self.starts(prefix) {
                self.pos += 2;
                self.eat_while(|c| c.is_ascii_alphanumeric() || c == '_');
                let digits = self.src[start + 2..self.pos].replace('_', "");
                return u64::from_str_radix(&digits, radix).map(Tok::Int).map_err(|e| self.bad_int(start, &e));
            }
        }
        let digit = |c: char| c.is_ascii_digit() || c == '_';
        self.eat_while(digit);
        let mut float = false;
        let after_dot = self.src[self.pos..].strip_prefix('.').and_then(|r| r.chars().next());
        if after_dot.is_some_and(|c| c.is_ascii_digit()) {
            float = true;
            self.pos += 1;
            self.eat_while(digit);
        }
        if matches!(self.peek(), Some('e' | 'E')) {
            float = true;
            self.pos += 1;
            if matches!(self.peek(), Some('+' | '-')) {
                self.pos += 1;
            }
            self.eat_while(digit);
        }
        if self.peek().is_some_and(|c| c.is_alphanumeric() || c == '_') {
            self.eat_while(|c| c.is_alphanumeric() || c == '_');
            return Err(Diag::error(self.span(start), "a number cannot be followed directly by letters"));
        }
        let text = self.src[start..self.pos].replace('_', "");
        if float {
            match text.parse::<f64>() {
                Ok(f) if f.is_finite() => Ok(Tok::Float(f)),
                _ => Err(Diag::error(self.span(start), "this is not a valid Float")),
            }
        } else {
            text.parse::<u64>().map(Tok::Int).map_err(|e| self.bad_int(start, &e))
        }
    }

    fn bad_int(&self, start: usize, e: &std::num::ParseIntError) -> Diag {
        use std::num::IntErrorKind::*;
        let msg = match e.kind() {
            PosOverflow => "this number is too large for Int (64-bit)",
            _ => "this is not a valid number",
        };
        Diag::error(self.span(start), msg)
    }

    fn string(&mut self) -> Result<Tok, Diag> {
        let start = self.pos;
        self.pos += 1;
        let mut parts = vec![];
        let mut lit = String::new();
        loop {
            let at = self.pos;
            let unclosed = |s: &Self| {
                Diag { span: Span { end: start as u32 + 1, ..s.span(start) }, ..Diag::error(s.span(start), "this string is never closed") }
                    .hint("for text over several lines use r\"...\" or \\n")
            };
            let Some(c) = self.peek() else { return Err(unclosed(self)) };
            self.pos += c.len_utf8();
            match c {
                '"' => break,
                '\n' => return Err(unclosed(self)),
                '{' => {
                    parts.push(Part::Lit(std::mem::take(&mut lit)));
                    self.depth += 1;
                    if self.depth > 8 {
                        return Err(Diag::error(self.span(at), "strings are nested too deeply"));
                    }
                    let toks = self.run(true)?;
                    self.depth -= 1;
                    if toks.len() == 2 {
                        return Err(
                            Diag::error(self.span(at), "there is no value inside `{}`").hint("write `\\{` for a plain brace in a string")
                        );
                    }
                    parts.push(Part::Expr(toks));
                }
                '}' => {
                    return Err(Diag::error(self.span(at), "this `}` has no matching `{`").hint("write `\\}` for a plain brace in a string"))
                }
                '\\' => {
                    let e = self.peek();
                    self.pos += e.map_or(0, char::len_utf8);
                    match e {
                        Some('n') => lit.push('\n'),
                        Some('t') => lit.push('\t'),
                        Some('r') => lit.push('\r'),
                        Some('0') => lit.push('\0'),
                        Some(c @ ('\\' | '"' | '{' | '}')) => lit.push(c),
                        Some('u') if self.starts("{") => {
                            let s = self.pos + 1;
                            self.eat_while(|c| c != '}' && c != '"' && c != '\n');
                            let ch = u32::from_str_radix(&self.src[s..self.pos], 16).ok().and_then(char::from_u32);
                            if ch.is_none() || !self.starts("}") {
                                return Err(Diag::error(self.span(at), "invalid character code").hint("write it like \\u{1F600}"));
                            }
                            self.pos += 1;
                            lit.extend(ch);
                        }
                        _ => {
                            return Err(Diag::error(self.span(at), "unknown escape in string")
                                .hint("known: \\n \\t \\r \\0 \\\\ \\\" \\{ \\} \\u{...}; Windows paths are easier as r\"C:\\dir\""))
                        }
                    }
                }
                c => lit.push(c),
            }
        }
        if !lit.is_empty() || parts.is_empty() {
            parts.push(Part::Lit(lit));
        }
        Ok(Tok::Str(parts))
    }

    fn raw_string(&mut self) -> Result<Tok, Diag> {
        let start = self.pos;
        self.pos += 1;
        let hashes = self.src[self.pos..].chars().take_while(|c| *c == '#').count();
        self.pos += hashes;
        if !self.starts("\"") {
            return Err(Diag::error(self.span(start), "expected `\"` here"));
        }
        self.pos += 1;
        let close = format!("\"{}", "#".repeat(hashes));
        match self.src[self.pos..].find(&close) {
            Some(i) => {
                let s = self.src[self.pos..self.pos + i].replace("\r\n", "\n");
                self.pos += i + close.len();
                Ok(Tok::Str(vec![Part::Lit(s)]))
            }
            None => Err(Diag::error(self.span(start), "this string is never closed")),
        }
    }
}
