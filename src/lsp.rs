//! `reed lsp`: a language server. Editors talk to it over standard input and output.
//! It knows what the compiler knows: errors, types, where names come from.
use serde_json::{json, Value as J};
use softreed::check::{Index, Mode};
use softreed::diag::{Diag, Sources, Span};
use softreed::driver::{analyze, module_name, Root, Unit, STD};
use softreed::{fmt, lexer, parser, EXT};
use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

pub fn read(input: &mut impl BufRead) -> Option<J> {
    let mut length = 0;
    loop {
        let mut line = String::new();
        if input.read_line(&mut line).ok()? == 0 {
            return None;
        }
        let line = line.trim();
        if line.is_empty() {
            break;
        }
        if let Some(n) = line.to_ascii_lowercase().strip_prefix("content-length:") {
            length = n.trim().parse().ok()?;
        }
    }
    if length > 64 << 20 {
        return None;
    }
    let mut body = vec![0; length];
    input.read_exact(&mut body).ok()?;
    Some(serde_json::from_slice(&body).unwrap_or(J::Null))
}

pub fn write(out: &mut impl Write, j: &J) {
    let s = j.to_string();
    write!(out, "Content-Length: {}\r\n\r\n{s}", s.len()).ok();
    out.flush().ok();
}

fn hex(b: &[u8]) -> Option<u8> {
    u8::from_str_radix(std::str::from_utf8(b).ok()?, 16).ok()
}

fn to_path(uri: &str) -> Option<PathBuf> {
    let raw = uri.strip_prefix("file://")?.as_bytes();
    let (mut out, mut i) = (vec![], 0);
    while i < raw.len() {
        if raw[i] == b'%' && i + 2 < raw.len() {
            out.push(hex(&raw[i + 1..i + 3])?);
            i += 3;
        } else {
            out.push(raw[i]);
            i += 1;
        }
    }
    let s = String::from_utf8(out).ok()?;
    // `/C:/x` on Windows
    let drive = s.len() > 2 && s.as_bytes()[2] == b':';
    Some(PathBuf::from(if drive { &s[1..] } else { &s }))
}

fn to_uri(p: &Path) -> String {
    let s = p.canonicalize().unwrap_or(p.to_path_buf()).to_string_lossy().replace('\\', "/").replace("//?/", "");
    let mut out = String::from(if s.starts_with('/') { "file://" } else { "file:///" });
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out += &format!("%{b:02X}");
        }
    }
    out
}

/// Editors count columns in UTF-16 units, the compiler in bytes.
fn position(text: &str, at: usize) -> J {
    let mut at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    let start = text[..at].rfind('\n').map_or(0, |i| i + 1);
    json!({"line": text[..at].matches('\n').count(), "character": text[start..at].encode_utf16().count()})
}

fn offset(text: &str, p: &J) -> usize {
    let (line, column) = (p["line"].as_u64().unwrap_or(0) as usize, p["character"].as_u64().unwrap_or(0) as usize);
    let start = if line == 0 { 0 } else { text.match_indices('\n').nth(line - 1).map_or(text.len(), |m| m.0 + 1) };
    let mut units = 0;
    for (i, c) in text[start..].char_indices() {
        if units >= column || c == '\n' {
            return start + i;
        }
        units += c.len_utf16();
    }
    text.len()
}

fn range(text: &str, s: Span) -> J {
    json!({"start": position(text, s.start as usize), "end": position(text, s.end as usize)})
}

struct Known {
    src: Sources,
    index: Index,
}

/// Where the imports of a file start: `src` inside a project, else its own folder.
fn root_of(path: &Path) -> PathBuf {
    if let Some(p) = path.ancestors().skip(1).find(|d| d.join("reed.toml").is_file()) {
        if ["src", "tests"].iter().any(|d| path.starts_with(p.join(d))) {
            return p.join("src");
        }
    }
    path.parent().map_or(PathBuf::from("."), Path::to_path_buf)
}

/// All `.reed` files that could mention something from `path`.
fn around(path: &Path) -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(list) = std::fs::read_dir(dir) else { return };
        for p in list.filter_map(|e| e.ok().map(|e| e.path())) {
            let hidden = p.file_name().and_then(|n| n.to_str()).is_none_or(|n| n.starts_with('.'));
            if hidden || p.symlink_metadata().is_ok_and(|m| m.is_symlink()) || out.len() > 5000 {
                continue;
            }
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|e| e == EXT) {
                out.push(p);
            }
        }
    }
    let mut out = vec![];
    match path.ancestors().skip(1).find(|d| d.join("reed.toml").is_file()) {
        Some(p) => ["src", "tests"].iter().for_each(|d| walk(&p.join(d), &mut out)),
        // Loose files: only the ones next to it.
        None => {
            let list = path.parent().and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten();
            out.extend(list.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|e| e == EXT)));
        }
    }
    if !out.iter().any(|p| p == path) {
        out.push(path.to_path_buf());
    }
    out.sort();
    out
}

/// A name under the cursor and every place that means the same thing.
struct Uses {
    name: String,
    /// The declaration first.
    places: Vec<(PathBuf, Span)>,
    /// The text of every file that was looked at.
    texts: Vec<(PathBuf, String)>,
}

#[derive(Default)]
struct Server {
    open: HashMap<String, String>,
}

impl Server {
    /// Every open file by its path, as the editor shows it.
    fn files(&self) -> Vec<(PathBuf, String)> {
        self.open.iter().filter_map(|(u, t)| Some((to_path(u)?, t.clone()))).collect()
    }

    fn compile(path: &Path, text: &str, open: &[(PathBuf, String)]) -> (Sources, Vec<Diag>, Option<Index>) {
        let root = root_of(path);
        let module = module_name(path, &root);
        let name = path.display().to_string();
        let mut src = Sources::default();
        let mode = Mode { index: true, ..Mode::default() };
        let (diags, index) = analyze(&mut src, &Unit { name: &name, module: &module, text, root: Root::Open(&root, open), mode });
        (src, diags, index)
    }

    /// Compiles one open file, with the modules around it from the editor or the disk.
    fn look(&self, uri: &str, text: &str) -> (Vec<J>, Option<Known>) {
        let path = to_path(uri).unwrap_or(PathBuf::from(format!("untitled.{EXT}")));
        let (src, diags, index) = Server::compile(&path, text, &self.files());
        let mut out = vec![];
        for d in &diags {
            // A mistake in an imported file is shown at the top of this one.
            let own = d.span.file == 1;
            let mut message = d.msg.clone();
            if let Some(h) = &d.hint {
                message += &format!("\n{h}");
            }
            if !own {
                message = format!("{}: {message}", src.location(d.span));
            }
            let at = if own { d.span } else { Span { file: 1, start: 0, end: 0 } };
            out.push(json!({"range": range(text, at), "severity": if d.warning { 2 } else { 1 }, "source": "reed", "message": message}));
        }
        (out, index.map(|index| Known { src, index }))
    }

    fn known(&self, uri: &str) -> Option<(&str, Known)> {
        let text = self.open.get(uri)?;
        Some((text, self.look(uri, text).1?))
    }

    fn hover(&self, p: &J) -> Option<J> {
        let (text, k) = self.known(p["textDocument"]["uri"].as_str()?)?;
        let at = offset(text, &p["position"]) as u32;
        let hit = |s: &Span| s.file == 1 && s.start <= at && at <= s.end;
        let size = |s: &Span| s.end - s.start;
        // The narrowest thing under the mouse; a name says more than the type of its expression.
        let name = k.index.uses.iter().filter(|u| hit(&u.0)).min_by_key(|u| size(&u.0));
        let expr = k.index.exprs.iter().filter(|e| hit(&e.0)).min_by_key(|e| size(&e.0));
        let (span, words) = match (name, expr) {
            (Some(n), Some(e)) if size(&e.0) < size(&n.0) => (e.0, e.1.clone()),
            (Some(n), _) => (n.0, n.2.clone()),
            (None, Some(e)) => (e.0, e.1.clone()),
            (None, None) => return None,
        };
        Some(json!({"contents": {"kind": "markdown", "value": format!("```reed\n{words}\n```")}, "range": range(text, span)}))
    }

    fn definition(&self, p: &J) -> Option<J> {
        let (text, k) = self.known(p["textDocument"]["uri"].as_str()?)?;
        let at = offset(text, &p["position"]) as u32;
        let hit = k.index.uses.iter().filter(|u| u.0.file == 1 && u.0.start <= at && at <= u.0.end).min_by_key(|u| u.0.end - u.0.start)?;
        let f = &k.src.files[hit.1.file as usize];
        // The standard library is inside the program `reed`, not on the disk.
        if hit.1.file == 0 || STD.iter().any(|s| s.0 == f.name) {
            return None;
        }
        Some(json!({"uri": to_uri(Path::new(&f.name)), "range": range(&f.text, hit.1)}))
    }

    /// Looks through all files of the project, because any of them may use the name.
    fn uses(&self, p: &J) -> Result<Uses, &'static str> {
        const NOTHING: &str = "there is no name here that reed knows";
        let uri = p["textDocument"]["uri"].as_str().ok_or(NOTHING)?;
        let path = to_path(uri).ok_or(NOTHING)?;
        let text = self.open.get(uri).ok_or(NOTHING)?;
        let at = offset(text, &p["position"]) as u32;
        let open = self.files();
        // What a place is called: the last word of its span, as in `shapes.area`.
        let last = |text: &str, s: Span| {
            let t = text.get(s.start as usize..s.end as usize).unwrap_or("");
            let name: String =
                t.chars().rev().take_while(|c| c.is_alphanumeric() || *c == '_').collect::<Vec<_>>().into_iter().rev().collect();
            (Span { start: s.end - name.len() as u32, ..s }, name)
        };
        let (src, _, index) = Server::compile(&path, text, &open);
        let index = index.ok_or("the file has a mistake; correct it first")?;
        let own = |s: &Span| s.file == 1 && s.start <= at && at <= s.end;
        let hit = index.uses.iter().filter(|u| own(&last(text, u.0).0) || own(&u.1)).min_by_key(|u| u.0.end - u.0.start);
        let target = match hit {
            Some(u) => u.1,
            None => self.declared(text, at).ok_or(NOTHING)?,
        };
        let home = &src.files[target.file as usize];
        if target.file == 0 || STD.iter().any(|s| s.0 == home.name) {
            return Err("this belongs to the standard library");
        }
        let home = PathBuf::from(&home.name);
        let (target, name) = last(&src.files[target.file as usize].text, target);
        if name.is_empty() {
            return Err(NOTHING);
        }
        let mut out = Uses { name, places: vec![(home.clone(), target)], texts: vec![] };
        for file in around(&path) {
            let text = match open.iter().find(|o| o.0 == file) {
                Some(o) => o.1.clone(),
                None => softreed::driver::read_source(&file).map_err(|_| "a file of the project cannot be read")?,
            };
            if text.contains(&out.name) {
                let (src, _, index) = Server::compile(&file, &text, &open);
                let index = index.ok_or("another file of the project has a mistake; correct it first")?;
                for (at, def, _) in &index.uses {
                    let same = Path::new(&src.files[def.file as usize].name) == home
                        && last(&src.files[def.file as usize].text, *def).0.start == target.start;
                    let (s, word) = last(&src.files[at.file as usize].text, *at);
                    if same && word == out.name {
                        out.places.push((PathBuf::from(&src.files[at.file as usize].name), s));
                    }
                }
            }
            out.texts.push((file, text));
        }
        out.places[1..].sort_by(|a, b| (&a.0, a.1.start).cmp(&(&b.0, b.1.start)));
        let mut seen = std::collections::HashSet::new();
        out.places.retain(|p| seen.insert((p.0.clone(), p.1.start)));
        Ok(out)
    }

    /// The name of a declaration that nothing uses.
    fn declared(&self, text: &str, at: u32) -> Option<Span> {
        let (m, _) = parser::parse_partly(lexer::lex(text, 1).ok()?.tokens);
        let mut names: Vec<Span> = m.fns.iter().map(|f| f.name.span).chain(m.consts.iter().map(|c| c.name.span)).collect();
        for t in &m.types {
            names.push(t.name.span);
            names.extend(t.fields.iter().map(|f| f.name.span));
            names.extend(t.methods.iter().map(|f| f.name.span));
            names.extend(t.variants.iter().flatten().map(|v| v.0.span));
        }
        names.into_iter().find(|s| s.start <= at && at <= s.end)
    }

    fn references(&self, p: &J) -> Option<J> {
        let u = self.uses(p).ok()?;
        let skip = usize::from(p["context"]["includeDeclaration"] == json!(false));
        let place = |(file, s): &(PathBuf, Span)| {
            let text = &u.texts.iter().find(|t| t.0 == *file)?.1;
            Some(json!({"uri": to_uri(file), "range": range(text, *s)}))
        };
        Some(u.places.iter().skip(skip).filter_map(place).collect())
    }

    /// New text for every place, but only if the project still compiles with it: a name that
    /// is taken, or a place that was not found, would otherwise break the program.
    fn rename(&self, p: &J) -> Result<J, String> {
        let new = p["newName"].as_str().unwrap_or("");
        let u = self.uses(p)?;
        let upper = |s: &str| s.starts_with(|c: char| c.is_uppercase());
        let word =
            new.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && new.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_');
        if !word || lexer::KEYWORDS.contains(&new) || upper(new) != upper(&u.name) {
            return Err(format!("`{new}` cannot be the new name of `{}`", u.name));
        }
        let mut texts = u.texts.clone();
        for (file, s) in u.places.iter().rev() {
            // From the end of each file, so that earlier places keep their position.
            let t = texts.iter_mut().find(|t| t.0 == *file).ok_or("this name belongs to a package")?;
            t.1.replace_range(s.start as usize..s.end as usize, new);
        }
        for (file, text) in &texts {
            let bad = |t: &str, open: &[(PathBuf, String)]| Server::compile(file, t, open).1.into_iter().find(|d| !d.warning);
            let old = u.texts.iter().find(|t| t.0 == *file).map_or("", |t| &t.1);
            if let Some(d) = bad(text, &texts) {
                if bad(old, &u.texts).is_none() {
                    return Err(format!("the program would not compile with this name: {}", d.msg));
                }
            }
        }
        let mut changes = serde_json::Map::new();
        for (file, s) in &u.places {
            let old = u.texts.iter().find(|t| t.0 == *file).map_or("", |t| &t.1);
            let list = changes.entry(to_uri(file)).or_insert(json!([]));
            if let Some(l) = list.as_array_mut() {
                l.push(json!({"range": range(old, *s), "newText": new}));
            }
        }
        Ok(json!({"changes": changes}))
    }

    fn completion(&self, p: &J) -> Option<J> {
        let uri = p["textDocument"]["uri"].as_str()?;
        let text = self.open.get(uri)?;
        let at = offset(text, &p["position"]);
        let word = text[..at].char_indices().rev().take_while(|(_, c)| c.is_alphanumeric() || *c == '_').last().map_or(at, |w| w.0);
        let item = |(name, words): &(String, String)| {
            let kind = match words.split(' ').next() {
                Some("fn") => 3,
                Some("const") => 21,
                Some("type") => 7,
                _ => 5,
            };
            json!({"label": name, "detail": words, "kind": kind})
        };
        let line = text[..word].rsplit('\n').next().unwrap_or("");
        if line.trim_start().starts_with("import std.") {
            return Some(STD.iter().map(|s| json!({"label": &s.0[4..], "kind": 9})).collect());
        }
        let after_dot = text[..word].ends_with('.');
        // `value.na` does not compile yet: look at the text without the unfinished part.
        let cut = if after_dot { word - 1 } else { word };
        let whole = format!("{}{}", &text[..cut], &text[at..]);
        let known = self.look(uri, &whole).1;
        if after_dot {
            let k = known?;
            let before = text[..cut].char_indices().rev().take_while(|(_, c)| c.is_alphanumeric() || *c == '_').last().map_or(cut, |w| w.0);
            let name = &text[before..cut];
            let module = k.index.modules.iter().find(|m| m.0 == format!("std.{name}") || m.0 == name || m.0.ends_with(&format!(".{name}")));
            let e = k
                .index
                .exprs
                .iter()
                .filter(|e| e.0.file == 1 && e.0.end as usize == cut && e.2.is_some())
                .max_by_key(|e| e.0.end - e.0.start);
            return match (e.and_then(|e| e.2), module) {
                (Some(t), _) => Some(k.index.members[t as usize].iter().map(item).collect()),
                (None, Some(m)) => Some(m.1.iter().map(item).collect()),
                // `Shape.` lists the variants and functions of a type.
                (None, None) => None,
            };
        }
        let mut out: Vec<J> = lexer::KEYWORDS.iter().map(|k| json!({"label": k, "kind": 14})).collect();
        if let Some(k) = known {
            for m in k.index.modules.iter().take(2) {
                out.extend(m.1.iter().map(item));
            }
            let mut seen = std::collections::BTreeMap::new();
            for (at, _, words) in &k.index.uses {
                if at.file == 1 && (at.end as usize) < cut && !words.starts_with("fn ") && !words.starts_with("const ") {
                    seen.insert(words.split(':').next().unwrap_or("").to_string(), words.clone());
                }
            }
            out.extend(seen.into_iter().map(|(n, w)| json!({"label": n, "detail": w, "kind": 6})));
        }
        Some(J::Array(out))
    }

    fn symbols(&self, p: &J) -> Option<J> {
        let text = self.open.get(p["textDocument"]["uri"].as_str()?)?;
        let (m, _) = parser::parse_partly(lexer::lex(text, 1).ok()?.tokens);
        let one = |name: &str, s: Span, kind: u32, children: Vec<J>| {
            let r = range(text, s);
            json!({"name": name, "kind": kind, "range": r, "selectionRange": r, "children": children})
        };
        let mut out = vec![];
        for t in &m.types {
            let inner = t.methods.iter().map(|f| one(&f.name.name, f.name.span, 6, vec![])).collect();
            out.push(one(&t.name.name, t.name.span, if t.variants.is_some() { 10 } else { 23 }, inner));
        }
        for t in &m.traits {
            out.push(one(&t.name.name, t.name.span, 11, vec![]));
        }
        out.extend(m.consts.iter().map(|c| one(&c.name.name, c.name.span, 14, vec![])));
        out.extend(m.fns.iter().map(|f| one(&f.name.name, f.name.span, 12, vec![])));
        Some(J::Array(out))
    }

    fn format(&self, p: &J) -> Option<J> {
        let text = self.open.get(p["textDocument"]["uri"].as_str()?)?;
        let new = fmt::format(text).ok()?;
        Some(if new == *text {
            json!([])
        } else {
            json!([{"range": range(text, Span { file: 1, start: 0, end: text.len() as u32 }), "newText": new}])
        })
    }
}

pub fn run(input: &mut impl BufRead, out: &mut impl Write) -> i32 {
    let mut s = Server::default();
    let mut stopping = false;
    while let Some(m) = read(input) {
        let (method, p) = (m["method"].as_str().unwrap_or(""), &m["params"]);
        let uri = p["textDocument"]["uri"].as_str().unwrap_or("").to_string();
        let answer = match method {
            "initialize" => json!({
                "serverInfo": {"name": "reed", "version": env!("CARGO_PKG_VERSION")},
                "capabilities": {
                    "textDocumentSync": 1, "hoverProvider": true, "definitionProvider": true, "documentFormattingProvider": true, "referencesProvider": true, "renameProvider": true,
                    "documentSymbolProvider": true, "completionProvider": {"triggerCharacters": ["."]}
                }
            }),
            "shutdown" => {
                stopping = true;
                J::Null
            }
            "exit" => return i32::from(!stopping),
            "textDocument/didOpen" | "textDocument/didChange" => {
                let text = p["textDocument"]["text"].as_str().or(p["contentChanges"][0]["text"].as_str()).unwrap_or("").to_string();
                let (diags, _) = s.look(&uri, &text);
                s.open.insert(uri.clone(), text);
                write(
                    out,
                    &json!({"jsonrpc": "2.0", "method": "textDocument/publishDiagnostics", "params": {"uri": uri, "diagnostics": diags}}),
                );
                continue;
            }
            "textDocument/didClose" => {
                s.open.remove(&uri);
                write(
                    out,
                    &json!({"jsonrpc": "2.0", "method": "textDocument/publishDiagnostics", "params": {"uri": uri, "diagnostics": []}}),
                );
                continue;
            }
            "textDocument/hover" => s.hover(p).unwrap_or(J::Null),
            "textDocument/definition" => s.definition(p).unwrap_or(J::Null),
            "textDocument/references" => s.references(p).unwrap_or(json!([])),
            "textDocument/rename" => match s.rename(p) {
                Ok(j) => j,
                Err(why) => {
                    write(out, &json!({"jsonrpc": "2.0", "id": m["id"], "error": {"code": -32803, "message": why}}));
                    continue;
                }
            },
            "textDocument/completion" => s.completion(p).unwrap_or(json!([])),
            "textDocument/documentSymbol" => s.symbols(p).unwrap_or(json!([])),
            "textDocument/formatting" => s.format(p).unwrap_or(json!([])),
            _ => {
                if m.get("id").is_some() && !method.is_empty() {
                    write(
                        out,
                        &json!({"jsonrpc": "2.0", "id": m["id"], "error": {"code": -32601, "message": format!("{method} is not supported")}}),
                    );
                }
                continue;
            }
        };
        write(out, &json!({"jsonrpc": "2.0", "id": m["id"], "result": answer}));
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn talk(text: &str, asks: &[(&str, usize)]) -> Vec<J> {
        let uri = "file:///tmp/softreed%20lsp/a.reed";
        let mut input = vec![];
        write(&mut input, &json!({"id": 0, "method": "initialize", "params": {}}));
        write(&mut input, &json!({"method": "textDocument/didOpen", "params": {"textDocument": {"uri": uri, "text": text}}}));
        for (i, (method, at)) in asks.iter().enumerate() {
            write(
                &mut input,
                &json!({"id": i + 1, "method": format!("textDocument/{method}"), "params": {"textDocument": {"uri": uri}, "position": position(text, *at)}}),
            );
        }
        write(&mut input, &json!({"id": 99, "method": "shutdown"}));
        write(&mut input, &json!({"method": "exit"}));
        let mut out = vec![];
        assert_eq!(run(&mut input.as_slice(), &mut out), 0);
        let (mut r, mut all) = (out.as_slice(), vec![]);
        while let Some(j) = read(&mut r) {
            all.push(j);
        }
        all
    }

    #[test]
    fn an_editor_gets_answers() {
        std::thread::Builder::new().stack_size(64 << 20).spawn(answers).unwrap().join().unwrap();
    }

    fn answers() {
        let text = "import std.math\nstruct P { x: Int\n    pub fn far(self) -> Bool { self.x > 9 } }\nfn double(n: Int) -> Int { n * 2 }\nlet p = P { x: double(4) }\nprint( \"😀{p.far()}\")\n";
        let find = |s: &str| text.find(s).unwrap() + 1;
        let all = talk(
            text,
            &[
                ("hover", find("double(4)")),
                ("definition", find("double(4)")),
                ("hover", find("far()}")),
                ("documentSymbol", 0),
                ("formatting", 0),
                ("hover", find("p.far") - 1),
            ],
        );
        assert_eq!(all[1]["params"]["diagnostics"], json!([]));
        assert_eq!(all[2]["result"]["contents"]["value"], "```reed\nfn double(n: Int) -> Int\n```");
        assert_eq!(all[3]["result"]["range"]["start"], json!({"line": 3, "character": 3}));
        assert!(all[4]["result"]["contents"]["value"].as_str().unwrap().contains("fn P.far(self) -> Bool"));
        assert_eq!(all[5]["result"].as_array().unwrap().len(), 2);
        assert!(all[6]["result"][0]["newText"].as_str().unwrap().contains("fn double"));
        assert_eq!(all[7]["result"]["contents"]["value"], "```reed\np: P\n```");
        assert_eq!(all[7]["result"]["range"]["start"], json!({"line": 5, "character": 11}));

        let labels = |j: &J| j["result"].as_array().unwrap().iter().map(|i| i["label"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        let list = "import std.math\nlet names = [\"a\"]\nprint(names.)\n";
        let all = talk(list, &[("completion", list.find(".)").unwrap() + 1)]);
        assert_eq!(all[1]["params"]["diagnostics"][0]["severity"], 1);
        assert!(labels(&all[2]).contains(&"push".into()));
        let part = "import std.math\nlet n = math.gc\n";
        assert!(labels(&talk(part, &[("completion", part.len() - 1)])[2]).contains(&"gcd".into()));
        let part = "let names = [1]\nnames.\n";
        assert!(labels(&talk(part, &[("completion", part.len() - 1)])[2]).contains(&"push".into()));
        let part = "import std.\n";
        assert!(labels(&talk(part, &[("completion", part.len() - 1)])[2]).contains(&"sqlite".into()));
        let part = "let total = 1\nprint(total)\npr\n";
        let l = labels(&talk(part, &[("completion", part.len() - 1)])[2]);
        assert!(l.contains(&"print".into()) && l.contains(&"total".into()) && l.contains(&"while".into()));
    }

    #[test]
    fn names_are_found_and_changed_everywhere() {
        std::thread::Builder::new().stack_size(64 << 20).spawn(renaming).unwrap().join().unwrap();
    }

    fn renaming() {
        let dir = std::env::temp_dir().join(format!("reed-lsp-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("src")).unwrap();
        let dir = dir.canonicalize().unwrap();
        let put = |n: &str, t: &str| std::fs::write(dir.join(n), t).unwrap();
        put("reed.toml", "name = \"a\"\n");
        let shapes = "pub struct Box { pub side: Int }\npub enum Color { Red, Blue }\npub fn area(b: Box) -> Int { b.side * b.side }\n";
        put("src/shapes.reed", shapes);
        put("src/main.reed", "import nonsense");
        // Only the editor knows this text; the file on the disk is broken.
        let main = "import shapes\nlet total = 2\nvar b = shapes.Box { side: total }\nb.side = 3\nfn far(c: shapes.Color) -> Bool { match c { shapes.Color.Red => true, _ => false } }\nprint(\"{shapes.area(b)} {total} {far(shapes.Color.Red)}\")\n";
        let (main_uri, shapes_uri) = (to_uri(&dir.join("src/main.reed")), to_uri(&dir.join("src/shapes.reed")));
        let mut s = Server::default();
        // `to_uri` and `to_path` turn into each other.
        s.open.insert(main_uri.clone(), main.into());
        s.open.insert(shapes_uri.clone(), shapes.into());
        let ask = |uri: &str, text: &str, word: &str, new: &str| {
            let at = position(text, text.find(word).unwrap() + 1);
            json!({"textDocument": {"uri": uri}, "position": at, "newName": new})
        };
        let count = |j: J| j["changes"].as_object().unwrap().values().map(|v| v.as_array().unwrap().len()).collect::<Vec<_>>();
        assert_eq!(s.references(&ask(&main_uri, main, "total", "")).unwrap().as_array().unwrap().len(), 3);
        assert_eq!(count(s.rename(&ask(&main_uri, main, "total", "sum")).unwrap()), [3]);
        // From both files, for a function, a field, a type and a variant.
        assert_eq!(count(s.rename(&ask(&main_uri, main, "area(b)", "size")).unwrap()), [1, 1]);
        assert_eq!(count(s.rename(&ask(&shapes_uri, shapes, "side", "edge")).unwrap()), [2, 3]);
        assert_eq!(count(s.rename(&ask(&shapes_uri, shapes, "Box", "Square")).unwrap()), [1, 2]);
        assert_eq!(count(s.rename(&ask(&main_uri, main, "Red", "Green")).unwrap()), [2, 1]);
        // Never used: only its declaration.
        assert_eq!(count(s.rename(&ask(&shapes_uri, shapes, "Blue", "Black")).unwrap()), [1]);
        // Refused: taken, not a name, a word of the language, the library.
        for (word, new) in [("total", "b"), ("total", "a b"), ("total", "match"), ("total", "Total"), ("print", "say")] {
            assert!(s.rename(&ask(&main_uri, main, word, new)).is_err(), "{word} {new}");
        }
        assert!(s.rename(&ask(&main_uri, main, "Red", "Blue")).unwrap_err().contains("would not compile"));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn addresses_of_files() {
        assert_eq!(to_path("file:///C%3A/a%20b/x.reed"), Some(PathBuf::from("C:/a b/x.reed")));
        assert_eq!(to_path("file:///home/x.reed"), Some(PathBuf::from("/home/x.reed")));
        assert_eq!(to_path("untitled:1"), None);
        assert!(to_uri(Path::new("/no such/ü.reed")).ends_with("no%20such/%C3%BC.reed"));
    }
}
