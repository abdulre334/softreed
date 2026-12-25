//! Source files, spans and error messages.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Span {
    pub file: u32,
    pub start: u32,
    pub end: u32,
}

impl Span {
    pub fn to(self, other: Span) -> Span {
        Span { file: self.file, start: self.start, end: other.end.max(self.end) }
    }
}

#[derive(Clone, Debug)]
pub struct Diag {
    pub warning: bool,
    pub msg: String,
    pub span: Span,
    pub hint: Option<String>,
}

impl Diag {
    pub fn error(span: Span, msg: impl Into<String>) -> Diag {
        Diag { warning: false, msg: msg.into(), span, hint: None }
    }
    pub fn warn(span: Span, msg: impl Into<String>) -> Diag {
        Diag { warning: true, ..Diag::error(span, msg) }
    }
    pub fn hint(mut self, h: impl Into<String>) -> Diag {
        self.hint = Some(h.into());
        self
    }
}

pub struct SourceFile {
    pub name: String,
    pub text: String,
}

#[derive(Default)]
pub struct Sources {
    pub files: Vec<SourceFile>,
}

impl Sources {
    pub fn add(&mut self, name: impl Into<String>, text: impl Into<String>) -> u32 {
        self.files.push(SourceFile { name: name.into(), text: text.into() });
        self.files.len() as u32 - 1
    }

    /// 1-based line and column (in characters).
    pub fn line_col(&self, span: Span) -> (usize, usize) {
        let text = &self.files[span.file as usize].text;
        let mut at = (span.start as usize).min(text.len());
        while !text.is_char_boundary(at) {
            at -= 1;
        }
        let before = &text[..at];
        let line_start = before.rfind('\n').map_or(0, |i| i + 1);
        (before.matches('\n').count() + 1, before[line_start..].chars().count() + 1)
    }

    pub fn location(&self, span: Span) -> String {
        let (l, c) = self.line_col(span);
        format!("{}:{}:{}", self.files[span.file as usize].name, l, c)
    }

    pub fn render(&self, d: &Diag) -> String {
        let (line, col) = self.line_col(d.span);
        let text = &self.files[d.span.file as usize].text;
        let src = text.lines().nth(line - 1).unwrap_or("").replace('\t', " ");
        let len = (d.span.end.saturating_sub(d.span.start) as usize).max(1);
        let room = (src.chars().count() + 1).saturating_sub(col).max(1);
        let gutter = line.to_string().len();
        // Very long lines are cut so that one bad line cannot flood the terminal.
        let shown: String = src.chars().take(200).collect();
        let mut out = format!(
            "{}: {}\n{:g$}--> {}\n{:g$} |\n{} | {}\n",
            if d.warning { "warning" } else { "error" },
            d.msg,
            "",
            self.location(d.span),
            "",
            line,
            shown,
            g = gutter
        );
        if col <= 200 {
            out += &format!("{:g$} | {}{}\n", "", " ".repeat(col - 1), "^".repeat(len.min(room).min(200)), g = gutter);
        }
        if let Some(h) = &d.hint {
            out += &format!("{:g$} = help: {}\n", "", h, g = gutter);
        }
        out
    }
}
