//! Finds modules, runs the compiler stages and reports what went wrong.
use crate::check::{check, LoadedModule};
use crate::codegen::{generate, Code};
use crate::diag::{Diag, Sources, Span};
use crate::natives::{resolve, Access, Host, Perms, Program};
use crate::vm::{Trap, Vm};
use crate::{ast, lexer, parser, EXT};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const CORE: &str = include_str!("../lib/core.reed");
pub const STD: &[(&str, &str)] = &[
    ("std.crypto", include_str!("../lib/std/crypto.reed")),
    ("std.env", include_str!("../lib/std/env.reed")),
    ("std.fs", include_str!("../lib/std/fs.reed")),
    ("std.http", include_str!("../lib/std/http.reed")),
    ("std.json", include_str!("../lib/std/json.reed")),
    ("std.log", include_str!("../lib/std/log.reed")),
    ("std.math", include_str!("../lib/std/math.reed")),
    ("std.path", include_str!("../lib/std/path.reed")),
    ("std.process", include_str!("../lib/std/process.reed")),
    ("std.random", include_str!("../lib/std/random.reed")),
    ("std.server", include_str!("../lib/std/server.reed")),
    ("std.sqlite", include_str!("../lib/std/sqlite.reed")),
    ("std.task", include_str!("../lib/std/task.reed")),
    ("std.time", include_str!("../lib/std/time.reed")),
    ("std.web", include_str!("../lib/std/web.reed")),
];

pub fn parse(src: &mut Sources, name: &str, text: &str) -> Result<ast::Module, Vec<Diag>> {
    let file = src.add(name, text);
    parser::parse(lexer::lex(text, file).map_err(|d| vec![d])?.tokens)
}

/// Reads `path` only if every part is spelled exactly like this on disk: Windows would
/// accept `import Utils` for `utils.reed`, and the program would then break elsewhere.
fn read_module(root: &Path, parts: &[&str]) -> Result<(PathBuf, String), String> {
    let mut dir = root.to_path_buf();
    for (i, p) in parts.iter().enumerate() {
        let want = if i + 1 == parts.len() { format!("{p}.{EXT}") } else { p.to_string() };
        let found = std::fs::read_dir(&dir).is_ok_and(|mut d| d.any(|e| e.is_ok_and(|e| e.file_name().to_str() == Some(&want))));
        dir.push(want);
        if !found {
            return Err(format!("cannot find `{}`", dir.display()));
        }
    }
    read_source(&dir).map(|t| (dir, t))
}

pub fn read_source(p: &Path) -> Result<String, String> {
    std::fs::read_to_string(p).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => format!("cannot find `{}`", p.display()),
        std::io::ErrorKind::InvalidData => format!("`{}` is not UTF-8 text", p.display()),
        _ => format!("cannot read `{}`: {e}", p.display()),
    })
}

/// Where `import` looks for modules that are not in `std`.
#[derive(Clone, Copy)]
pub enum Root<'a> {
    None,
    Dir(&'a Path),
    /// (module name, text), for a program that travels inside a page.
    Memory(&'a [(String, String)]),
}

pub struct Unit<'a> {
    /// Shown in messages.
    pub name: &'a str,
    /// How other modules would import this file.
    pub module: &'a str,
    pub text: &'a str,
    pub root: Root<'a>,
    pub repl: bool,
}

/// On success: the program and its warnings.
pub fn compile(src: &mut Sources, unit: &Unit) -> Result<(Code, Vec<Diag>), Vec<Diag>> {
    compile_with(src, unit).map(|(code, warnings, _)| (code, warnings))
}

/// Also returns the text of the imported modules that are not in `std`.
#[allow(clippy::type_complexity)]
pub fn compile_with(src: &mut Sources, unit: &Unit) -> Result<(Code, Vec<Diag>, Vec<(String, String)>), Vec<Diag>> {
    let mut diags = vec![];
    let mut mods: Vec<LoadedModule> = vec![];
    for (name, mod_name, text, trusted) in [("core", "core", CORE, true), (unit.name, unit.module, unit.text, false)] {
        match parse(src, name, text) {
            Ok(ast) => mods.push(LoadedModule { name: mod_name.into(), ast, imports: vec![], trusted }),
            Err(d) => return Err(d),
        }
    }
    let mut at = 1;
    while at < mods.len() {
        for path in mods[at].ast.imports.clone() {
            let parts: Vec<&str> = path.iter().map(|i| i.name.as_str()).collect();
            let full = parts.join(".");
            let Some(alias) = path.last() else { continue };
            let span = path[0].span.to(alias.span);
            let id = match mods.iter().position(|m| m.name == full) {
                Some(i) => i,
                None => match load(src, &full, &parts, span, unit.root) {
                    Ok(m) => {
                        mods.push(m);
                        mods.len() - 1
                    }
                    Err(d) => {
                        diags.extend(d);
                        continue;
                    }
                },
            };
            if mods[at].imports.iter().any(|(a, i)| *a == alias.name && *i != id as u32) {
                diags.push(Diag::error(span, format!("two imports are both called `{}`", alias.name)));
            }
            mods[at].imports.push((alias.name.clone(), id as u32));
        }
        at += 1;
    }
    if !diags.is_empty() {
        return Err(diags);
    }
    let c = check(&mods, 1, unit.repl, false);
    match c.program {
        // Files are added in the same order as modules.
        Some(p) => {
            let own = mods.iter().zip(&src.files).skip(2).filter(|(m, _)| !m.trusted).map(|(m, f)| (m.name.clone(), f.text.clone()));
            Ok((generate(p), c.diags, own.collect()))
        }
        None => Err(c.diags),
    }
}

fn load(src: &mut Sources, full: &str, parts: &[&str], span: Span, root: Root) -> Result<LoadedModule, Vec<Diag>> {
    let (name, text, trusted) = if parts[0] == "std" {
        match STD.iter().find(|s| s.0 == full) {
            Some(s) => (s.0.to_string(), s.1.to_string(), true),
            None => {
                let known = STD.iter().map(|s| s.0).collect::<Vec<_>>().join(", ");
                return Err(vec![Diag::error(span, format!("there is no standard module `{full}`")).hint(format!("available: {known}"))]);
            }
        }
    } else {
        let found = match root {
            Root::None => return Err(vec![Diag::error(span, "only `std` modules can be imported here")]),
            Root::Dir(d) => read_module(d, parts),
            Root::Memory(m) => {
                let file = format!("{}.{EXT}", parts.join("/"));
                match m.iter().find(|x| x.0 == full) {
                    Some(x) => Ok((PathBuf::from(file), x.1.clone())),
                    None => Err(format!("cannot find `{file}`")),
                }
            }
        };
        match found {
            Ok((p, t)) => (p.display().to_string(), t, false),
            Err(e) => {
                let mut d = Diag::error(span, e);
                let std = format!("std.{full}");
                if STD.iter().any(|s| s.0 == std) {
                    d = d.hint(format!("did you mean `import {std}`?"));
                }
                return Err(vec![d]);
            }
        }
    };
    let ast = parse(src, &name, &text)?;
    Ok(LoadedModule { name: full.into(), ast, imports: vec![], trusted })
}

pub fn render_trap(src: &Sources, msg: &str, trace: &[(String, Span)]) -> String {
    let mut out = format!("panic: {msg}\n");
    let shown = 12;
    for (i, (name, span)) in trace.iter().enumerate() {
        if trace.len() > shown && i == shown / 2 {
            out += &format!("  ... {} more calls ...\n", trace.len() - shown);
        }
        if i < shown / 2 || trace.len() - i <= shown / 2 || trace.len() <= shown {
            out += &format!("  at {} in {name}\n", src.location(*span));
        }
    }
    out
}

/// Runs the entry of a program. Returns the exit code and what to print on the error output.
pub fn execute(program: &Arc<Program>, host: &mut Host) -> (i32, String) {
    let Program { src, code } = &**program;
    host.program = Some(program.clone());
    let Some(entry) = code.entry else { return (0, String::new()) };
    let mut vm = Vm::new(code, host);
    let r = vm.init().and_then(|()| vm.call(entry));
    let flushed = host.flush().is_ok();
    match r {
        Ok(v) if v.tag() == 1 => {
            // `err(e)` from `main` or `?` in a script.
            let msg = match &v {
                crate::value::Value::Obj(o) => match &o.fields[0] {
                    crate::value::Value::Obj(e) => e.fields[0].show(&code.types),
                    e => e.show(&code.types),
                },
                v => v.show(&code.types),
            };
            (1, format!("error: {msg}\n"))
        }
        Ok(_) => (i32::from(!flushed), String::new()),
        Err(Trap::Exit(c)) => (c, String::new()),
        Err(Trap::Panic(m, t)) => (101, render_trap(src, &m, &t)),
    }
}

/// What `reed.toml` may say. Only this small part of TOML is understood.
#[derive(Debug, Default, PartialEq)]
pub struct Manifest {
    pub name: String,
    pub version: String,
    pub allow: Vec<String>,
}

pub fn parse_manifest(text: &str) -> Result<Manifest, String> {
    let mut m = Manifest::default();
    for (i, line) in text.lines().enumerate() {
        let bad = |why: &str| Err(format!("reed.toml line {}: {why}", i + 1));
        let line = line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            return bad("sections are not supported yet; packages from elsewhere cannot be used in this version");
        }
        let Some((k, v)) = line.split_once('=') else { return bad("expected `key = \"value\"`") };
        let text =
            |v: &str| v.trim().strip_prefix('"').and_then(|v| v.strip_suffix('"')).filter(|v| !v.contains(['"', '\\'])).map(String::from);
        match k.trim() {
            "name" | "version" => {
                let Some(v) = text(v) else { return bad("expected text in double quotes") };
                *(if k.trim() == "name" { &mut m.name } else { &mut m.version }) = v;
            }
            "allow" => {
                let Some(items) = v.trim().strip_prefix('[').and_then(|v| v.strip_suffix(']')) else {
                    return bad("expected a list like [\"read\", \"write\"]");
                };
                for it in items.split(',').filter(|s| !s.trim().is_empty()) {
                    match text(it) {
                        Some(p) => m.allow.push(p),
                        None => return bad("expected text in double quotes"),
                    }
                }
            }
            k => return bad(&format!("unknown key `{k}`; known keys are name, version and allow")),
        }
    }
    if m.name.is_empty() {
        return Err("reed.toml needs a line like `name = \"my-project\"`".into());
    }
    Ok(m)
}

/// Adds one permission, for example `read` or `read=folder`.
/// Folders are relative to `base`.
pub fn grant(perms: &mut Perms, what: &str, base: &Path) -> Result<(), String> {
    let (kind, folder) = match what.split_once('=') {
        Some((k, f)) => (k, Some(f)),
        None => (what, None),
    };
    let slot = match kind {
        "read" => &mut perms.read,
        "write" => &mut perms.write,
        "env" | "serve" if folder.is_none() => {
            *(if kind == "env" { &mut perms.env } else { &mut perms.serve }) = true;
            return Ok(());
        }
        "net" => {
            perms.net.add(folder.map(str::to_lowercase).as_deref());
            return Ok(());
        }
        "run" => {
            perms.run.add(folder);
            return Ok(());
        }
        _ => {
            return Err(format!(
                "unknown permission `{what}`; use read, read=FOLDER, write, write=FOLDER, env, net, net=HOST, serve, run or run=PROGRAM"
            ))
        }
    };
    match (folder, &mut *slot) {
        (None, _) => *slot = Access::All,
        (Some(_), Access::All) => {}
        (Some(f), s) => {
            let full = resolve(&base.join(f)).ok_or_else(|| format!("cannot use the folder `{f}`"))?;
            match s {
                Access::Under(v) => v.push(full),
                s => *s = Access::Under(vec![full]),
            }
        }
    }
    Ok(())
}
