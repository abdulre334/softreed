//! Finds modules, runs the compiler stages and reports what went wrong.
use crate::check::{check, Checked, Index, LoadedModule, Mode};
use crate::codegen::{generate, Code};
use crate::diag::{Diag, Sources, Span};
use crate::natives::{resolve, Access, Host, Perms, Program};
use crate::vm::{Trap, Vm};
use crate::{ast, lexer, parser, EXT};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const CORE: &str = include_str!("../lib/core.reed");
pub const STD: &[(&str, &str)] = &[
    ("std.bytes", include_str!("../lib/std/bytes.reed")),
    ("std.crypto", include_str!("../lib/std/crypto.reed")),
    ("std.csv", include_str!("../lib/std/csv.reed")),
    ("std.env", include_str!("../lib/std/env.reed")),
    ("std.fs", include_str!("../lib/std/fs.reed")),
    ("std.http", include_str!("../lib/std/http.reed")),
    ("std.json", include_str!("../lib/std/json.reed")),
    ("std.log", include_str!("../lib/std/log.reed")),
    ("std.math", include_str!("../lib/std/math.reed")),
    ("std.path", include_str!("../lib/std/path.reed")),
    ("std.process", include_str!("../lib/std/process.reed")),
    ("std.random", include_str!("../lib/std/random.reed")),
    ("std.regex", include_str!("../lib/std/regex.reed")),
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
fn read_module(root: &Path, parts: &[&str], open: &[(PathBuf, String)]) -> Result<(PathBuf, String), String> {
    let mut dir = root.to_path_buf();
    for (i, p) in parts.iter().enumerate() {
        let want = if i + 1 == parts.len() { format!("{p}.{EXT}") } else { p.to_string() };
        let found = std::fs::read_dir(&dir).is_ok_and(|mut d| d.any(|e| e.is_ok_and(|e| e.file_name().to_str() == Some(&want))));
        dir.push(want);
        if !found {
            return Err(format!("cannot find `{}`", dir.display()));
        }
    }
    if let Some(o) = open.iter().find(|o| o.0 == dir) {
        return Ok(o.clone());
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
///
/// Modules have full names: `a.b` in the program, `shapes:a.b` in the package `shapes`, and
/// `shapes/colors:a` in a package that `shapes` uses. `import shapes` means `shapes:lib`.
#[derive(Clone, Copy)]
pub enum Root<'a> {
    None,
    Dir(&'a Path),
    /// A folder in an editor: these files are open there, maybe not saved yet.
    Open(&'a Path, &'a [(PathBuf, String)]),
    /// (module name, text), for a program that travels inside a page.
    Memory(&'a [(String, String)]),
}

/// The name under which other files of `root` import this one. A file elsewhere gets its
/// own short name; nothing can import it, and `:` (as in `C:`) has a meaning in names.
pub fn module_name(file: &Path, root: &Path) -> String {
    let own = file.strip_prefix(root).ok().filter(|p| !p.is_absolute()).or(file.file_name().map(Path::new)).unwrap_or(file);
    own.with_extension("").iter().map(|p| p.to_string_lossy().replace(':', "_")).collect::<Vec<_>>().join(".")
}

pub struct Unit<'a> {
    /// Shown in messages.
    pub name: &'a str,
    /// How other modules would import this file.
    pub module: &'a str,
    pub text: &'a str,
    pub root: Root<'a>,
    pub mode: Mode,
}

/// On success: the program and its warnings.
pub fn compile(src: &mut Sources, unit: &Unit) -> Result<(Code, Vec<Diag>), Vec<Diag>> {
    compile_with(src, unit).map(|(code, warnings, _)| (code, warnings))
}

/// Checks a program for an editor: also an incomplete one gives what is known about it.
pub fn analyze(src: &mut Sources, unit: &Unit) -> (Vec<Diag>, Option<Index>) {
    match front(src, unit) {
        Ok((c, _)) => (c.diags, c.index),
        Err(d) => (d, None),
    }
}

/// Also returns the text of the imported modules that are not in `std`.
#[allow(clippy::type_complexity)]
pub fn compile_with(src: &mut Sources, unit: &Unit) -> Result<(Code, Vec<Diag>, Vec<(String, String)>), Vec<Diag>> {
    let (c, own) = front(src, unit)?;
    match c.program {
        Some(p) => Ok((generate(p), c.diags, own)),
        None => Err(c.diags),
    }
}

/// Like `compile`, and names the other files that need no check of their own any more, each with
/// "does it have tests?". They were checked completely as parts of this program: every module
/// is, with all functions and tests, whether they are used or not.
#[allow(clippy::type_complexity)]
pub fn compile_covering(src: &mut Sources, unit: &Unit) -> Result<(Code, Vec<Diag>, Vec<(String, bool)>), Vec<Diag>> {
    let mut covered = vec![];
    let (c, _) = front_with(src, unit, |mods, src| covered = covers(mods, src))?;
    match c.program {
        Some(p) => Ok((generate(p), c.diags, covered)),
        None => Err(c.diags),
    }
}

fn covers(mods: &[LoadedModule], src: &Sources) -> Vec<(String, bool)> {
    let foreign = |m: &LoadedModule| m.trusted || m.name.contains(':');
    let with_impls: Vec<usize> = (0..mods.len()).filter(|i| !mods[*i].trusted && !mods[*i].ast.impls.is_empty()).collect();
    // What a file finds when it is compiled alone. An `impl` counts everywhere in a program, so a
    // file that uses one from a module it does not reach only works as a part of this one.
    let reaches_all = |from: usize| {
        let (mut seen, mut todo) = (vec![false; mods.len()], vec![from]);
        while let Some(i) = todo.pop() {
            if !std::mem::replace(&mut seen[i], true) {
                todo.extend(mods[i].imports.iter().map(|x| x.1 as usize));
            }
        }
        with_impls.iter().all(|i| seen[*i])
    };
    let starts = |m: &LoadedModule| !m.ast.script.is_empty() || m.ast.fns.iter().any(|f| f.name.name == "main");
    (2..mods.len())
        .filter(|i| !foreign(&mods[*i]) && !starts(&mods[*i]) && reaches_all(*i))
        .filter_map(|i| Some((src.files.get(i)?.name.clone(), !mods[i].ast.tests.is_empty())))
        .collect()
}

type Texts = Vec<(String, String)>;

fn front(src: &mut Sources, unit: &Unit) -> Result<(Checked, Texts), Vec<Diag>> {
    front_with(src, unit, |_, _| {})
}

fn front_with(src: &mut Sources, unit: &Unit, look: impl FnOnce(&[LoadedModule], &Sources)) -> Result<(Checked, Texts), Vec<Diag>> {
    let mut diags = vec![];
    let mut mods: Vec<LoadedModule> = vec![];
    for (name, mod_name, text, trusted) in [("core", "core", CORE, true), (unit.name, unit.module, unit.text, false)] {
        let ast = parse(src, name, text)?;
        mods.push(LoadedModule { name: mod_name.into(), ast, imports: vec![], trusted });
    }
    let mut packages = Packages::new(unit.root);
    let mut at = 1;
    while at < mods.len() {
        let from = mods[at].name.clone();
        for path in mods[at].ast.imports.clone() {
            let parts: Vec<&str> = path.iter().map(|i| i.name.as_str()).collect();
            let Some(alias) = path.last() else { continue };
            let span = path[0].span.to(alias.span);
            let id = match load(src, &mods, &mut packages, &from, &parts, span) {
                Ok(Loaded::Old(i)) => i,
                Ok(Loaded::New(m)) => {
                    mods.push(*m);
                    mods.len() - 1
                }
                Err(d) => {
                    diags.extend(d);
                    continue;
                }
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
    look(&mods, src);
    // Files are added in the same order as modules.
    let own = mods.iter().zip(&src.files).skip(2).filter(|(m, _)| !m.trusted).map(|(m, f)| (m.name.clone(), f.text.clone()));
    let shared = packages.shared.iter().map(|(path, at)| (format!("={path}"), at.clone()));
    Ok((check(&mods, 1, unit.mode), own.chain(shared).collect()))
}

enum Loaded {
    Old(usize),
    New(Box<LoadedModule>),
}

/// Folders of the packages that `reed.toml` files name, by package path (`shapes/colors`).
struct Packages<'a> {
    root: Root<'a>,
    open: &'a [(PathBuf, String)],
    dirs: Vec<(String, PathBuf)>,
    /// Package paths that lead to a package that is known under another one.
    shared: Vec<(String, String)>,
}

impl<'a> Packages<'a> {
    fn new(root: Root<'a>) -> Packages<'a> {
        let (root, open) = if let Root::Open(d, open) = root { (Root::Dir(d), open) } else { (root, &[][..]) };
        let dirs = if let Root::Dir(d) = root { vec![(String::new(), d.to_path_buf())] } else { vec![] };
        Packages { root, open, dirs, shared: vec![] }
    }

    /// Text of a module, or `Ok(None)` if there is no such file.
    fn read(&self, full: &str) -> Result<Option<(PathBuf, String)>, String> {
        let (package, module) = full.split_once(':').unwrap_or(("", full));
        let parts: Vec<&str> = module.split('.').collect();
        match self.root {
            Root::None => Ok(None),
            Root::Memory(m) => Ok(m.iter().find(|x| x.0 == full).map(|x| (PathBuf::from(format!("{full}.{EXT}")), x.1.clone()))),
            Root::Dir(_) | Root::Open(..) => {
                let Some((_, dir)) = self.dirs.iter().find(|d| d.0 == package) else { return Ok(None) };
                match read_module(dir, &parts, self.open) {
                    Ok(x) => Ok(Some(x)),
                    Err(e) if e.starts_with("cannot find") => Ok(None),
                    Err(e) => Err(e),
                }
            }
        }
    }

    /// Does the package `from` name a dependency `name`? Then its path, with its folder known.
    fn dependency(&mut self, from: &str, name: &str) -> Result<Option<String>, String> {
        let path = if from.is_empty() { name.to_string() } else { format!("{from}/{name}") };
        if let Root::Memory(m) = self.root {
            // Written by `compile_with`.
            if let Some((_, at)) = m.iter().find(|x| x.0.strip_prefix('=') == Some(&path)) {
                return Ok(Some(at.clone()));
            }
            return Ok(m.iter().any(|x| x.0.split(':').next() == Some(&path) && x.0.contains(':')).then_some(path));
        }
        if self.dirs.iter().any(|d| d.0 == path) {
            return Ok(Some(path));
        }
        if let Some((_, at)) = self.shared.iter().find(|s| s.0 == path) {
            return Ok(Some(at.clone()));
        }
        let Some((_, src)) = self.dirs.iter().find(|d| d.0 == from) else { return Ok(None) };
        // The manifest is next to `src`; a loose file has none.
        let Some(base) = src.file_name().filter(|n| *n == "src").and(src.parent()) else { return Ok(None) };
        let base = if base.as_os_str().is_empty() { Path::new(".") } else { base };
        let file = base.join("reed.toml");
        if !file.is_file() {
            return Ok(None);
        }
        let m = parse_manifest(&read_source(&file)?).map_err(|e| format!("{}: {e}", base.display()))?;
        let Some((_, to)) = m.dependencies.iter().find(|d| d.0 == name) else { return Ok(None) };
        let dir = match to {
            Source::Folder(f) => base.join(f),
            // All downloaded packages belong to the program, also those of its packages.
            #[cfg(feature = "native")]
            Source::Git { url, rev, version } => {
                let home = self.dirs.first().and_then(|d| d.1.parent()).map_or(Path::new("."), |p| {
                    if p.as_os_str().is_empty() {
                        Path::new(".")
                    } else {
                        p
                    }
                });
                let dir = crate::package::find(home, name, url, rev, *version)?;
                // One copy for everybody who needs it, so that its types are the same types.
                if let Some((at, _)) = self.dirs.iter().find(|d| d.1.parent() == Some(&dir)) {
                    let at = at.clone();
                    self.shared.push((path, at.clone()));
                    return Ok(Some(at));
                }
                dir
            }
            #[cfg(not(feature = "native"))]
            Source::Git { .. } => return Ok(None),
        };
        if !dir.join("reed.toml").is_file() {
            return Err(format!("the package `{name}` should be in `{}`, but there is no reed.toml", dir.display()));
        }
        if path.matches('/').count() >= 16 {
            return Err(format!("packages use each other in a circle: {path}"));
        }
        self.dirs.push((path.clone(), dir.join("src")));
        Ok(Some(path))
    }
}

fn load(
    src: &mut Sources,
    mods: &[LoadedModule],
    packages: &mut Packages,
    from: &str,
    parts: &[&str],
    span: Span,
) -> Result<Loaded, Vec<Diag>> {
    let fail = |d: Diag| Err(vec![d]);
    let short = parts.join(".");
    let old = |full: &str| mods.iter().position(|m| m.name == full).map(Loaded::Old);
    if parts[0] == "std" {
        if let Some(m) = old(&short) {
            return Ok(m);
        }
        let Some(s) = STD.iter().find(|s| s.0 == short) else {
            let known = STD.iter().map(|s| s.0).collect::<Vec<_>>().join(", ");
            return fail(Diag::error(span, format!("there is no standard module `{short}`")).hint(format!("available: {known}")));
        };
        let ast = parse(src, s.0, s.1)?;
        return Ok(Loaded::New(Box::new(LoadedModule { name: short, ast, imports: vec![], trusted: true })));
    }
    if let Root::None = packages.root {
        return fail(Diag::error(span, "only `std` modules can be imported here"));
    }
    let package = from.split_once(':').map_or("", |p| p.0);
    let own = if package.is_empty() { short.clone() } else { format!("{package}:{short}") };
    // The program's own modules first, then packages.
    let mut names = vec![own];
    match packages.dependency(package, parts[0]) {
        Ok(Some(p)) => names.push(format!("{p}:{}", if parts.len() == 1 { "lib".into() } else { parts[1..].join(".") })),
        Ok(None) => {}
        Err(e) => return fail(Diag::error(span, e)),
    }
    for full in &names {
        if let Some(m) = old(full) {
            return Ok(m);
        }
        match packages.read(full) {
            Ok(Some((file, text))) => {
                let ast = parse(src, &file.display().to_string(), &text)?;
                return Ok(Loaded::New(Box::new(LoadedModule { name: full.clone(), ast, imports: vec![], trusted: false })));
            }
            Ok(None) => {}
            Err(e) => return fail(Diag::error(span, e)),
        }
    }
    let file = format!("{}.{EXT}", parts.join("/"));
    let file = match packages.dirs.iter().find(|d| d.0 == package) {
        Some((_, d)) => d.join(file).display().to_string(),
        None => file,
    };
    let mut d = Diag::error(
        span,
        if names.len() > 1 { format!("the package `{}` has no module `{short}`", parts[0]) } else { format!("cannot find `{file}`") },
    );
    let std = format!("std.{short}");
    if STD.iter().any(|s| s.0 == std) {
        d = d.hint(format!("did you mean `import {std}`?"));
    } else if let Some(m) = crate::habits::module(&short) {
        d = d.hint(format!("this is in `{m}`"));
    }
    fail(d)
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
    pub dependencies: Vec<(String, Source)>,
}

/// Where a package comes from.
#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    Folder(String),
    /// Always a full commit: names like `main` can mean something else tomorrow.
    /// The version says which other commits may take its place.
    Git {
        url: String,
        rev: String,
        version: Option<Version>,
    },
}

/// `1.4.0`: the first number changes when old programs may break; before 1.0 the second does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u32, pub u32, pub u32);

impl Version {
    pub fn read(s: &str) -> Option<Version> {
        let p: Vec<&str> = s.split('.').collect();
        let [a, b, c] = p[..] else { return None };
        let n = |s: &str| s.parse::<u32>().ok().filter(|n| n.to_string() == s);
        Some(Version(n(a)?, n(b)?, n(c)?))
    }
    /// Versions of one line can replace each other, the newer the older.
    pub fn line(self) -> (u32, u32) {
        if self.0 == 0 {
            (0, self.1)
        } else {
            (self.0, 0)
        }
    }
}
impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

pub fn parse_manifest(text: &str) -> Result<Manifest, String> {
    let mut m = Manifest::default();
    let mut packages = false;
    for (i, line) in text.lines().enumerate() {
        let bad = |why: &str| Err(format!("reed.toml line {}: {why}", i + 1));
        let line = line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            if line != "[dependencies]" {
                return bad("the only section is [dependencies]");
            }
            packages = true;
            continue;
        }
        let Some((k, v)) = line.split_once('=') else { return bad("expected `key = \"value\"`") };
        let text =
            |v: &str| v.trim().strip_prefix('"').and_then(|v| v.strip_suffix('"')).filter(|v| !v.contains(['"', '\\'])).map(String::from);
        if packages {
            let name = k.trim();
            let good = name.starts_with(|c: char| c.is_ascii_lowercase())
                && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
                && name != "std";
            if !good {
                return bad(&format!("`{name}` is not a package name; use a-z, 0-9 and `_`"));
            }
            if m.dependencies.iter().any(|d| d.0 == name) {
                return bad(&format!("`{name}` appears twice"));
            }
            let from = match text(v) {
                Some(p) if p.contains("://") || p.starts_with("git@") => {
                    return bad(&format!("run `reed add {p}` to use a package from the internet; it writes this line for you"))
                }
                Some(p) => Source::Folder(p),
                None => match git_source(v, &text) {
                    Ok(s) => s,
                    Err(e) => return bad(e),
                },
            };
            m.dependencies.push((name.into(), from));
            continue;
        }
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

/// `{ git = "https://...", rev = "<commit>" }`
fn git_source(v: &str, text: &dyn Fn(&str) -> Option<String>) -> Result<Source, &'static str> {
    const FORM: &str = "expected a folder like \"../shapes\", or { git = \"https://...\", rev = \"<full commit>\" }";
    let inner = v.trim().strip_prefix('{').and_then(|v| v.strip_suffix('}')).ok_or(FORM)?;
    let (mut url, mut rev, mut version) = (None, None, None);
    for part in inner.split(',') {
        let (k, v) = part.split_once('=').ok_or(FORM)?;
        *(match k.trim() {
            "git" => &mut url,
            "rev" => &mut rev,
            "version" => &mut version,
            _ => return Err(FORM),
        }) = Some(text(v).ok_or(FORM)?);
    }
    let (Some(url), Some(rev)) = (url, rev) else { return Err(FORM) };
    let version = match version.map(|v| Version::read(&v)) {
        Some(None) => return Err("`version` must look like \"1.4.0\""),
        v => v.flatten(),
    };
    #[cfg(feature = "native")]
    {
        if let Some(why) = crate::package::bad_address(&url) {
            return Err(why);
        }
        if !crate::package::is_rev(&rev) {
            return Err("`rev` must be a full commit of 40 letters and digits; `reed add ADDRESS` finds it for you");
        }
    }
    Ok(Source::Git { url, rev, version })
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
