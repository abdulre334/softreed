//! The `reed` command.
mod dap;
mod doc;
mod lsp;
mod page;
mod setup;

use softreed::check::Mode;
use softreed::debug::Debugger;
use softreed::diag::{Diag, Sources};
use softreed::driver::{
    compile, compile_with, execute, grant, module_name, parse_manifest, read_source, render_trap, Manifest, Root, Unit,
};
use softreed::natives::{Host, Perms, Program};
use softreed::vm::{Trap, Vm};
use softreed::{fmt, package, repl, EXT, LANG};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const HELP: &str = "\
Usage: reed <command> [options]

  run [file] [args...]   run a file, or the project in this folder
  check [file]           look for mistakes without running
  lint [file or folder]  look for risks and leftovers in code that compiles
  test [file or folder]  run the `test` blocks (--only=NAME: just this one)
  fmt [file or folder]   format code (--check: only report)
  new <name>             create a project folder. Kinds: --cli a tool for the
                         terminal, --lib a package, --web a browser app, --api a
                         web service, --full page, server and accounts, --ai a
                         chat with an AI, --files a report from many files
  add <address>          use a package from Git or a folder (--as=NAME,
                         --at=1.2, a tag or a commit); `remove <name>` undoes it
  fetch                  get the packages that reed.toml names
  update [name]          newer versions of packages that promise to break nothing
  clean                  remove what can be made again: packages, finished pages
  doc [file]             write the documentation of a file or project as Markdown
  repl                   try code line by line
  build [file]           make a web page (.html) from a program (--out=FILE,
                         --allow-net=HOST for servers that the page may ask)
  build --part [file]    make an app for a place inside a page that you have
                         (--out=FOLDER)
  build --exe [file]     make one program file that runs without reed; it keeps
                         the permissions that you give here or in reed.toml
  playground             make a page to write and run code in the browser
  doctor                 look for problems of this installation and project
  upgrade [from]         a new version of SoftReed from a folder or address;
                         --back returns to the version before
  vscode                 install the extension for VS Code (--out=FILE: write it)
  lsp, dap               language server and debugger for editors
  version, help

Debugging: reed run --debug file.reed, or --break=LINE (or FILE:LINE), then type ?

Permissions for `run` and `test` (nothing is allowed by default):
  --allow-read[=FOLDER]  --allow-write[=FOLDER]  --allow-env
  --allow-net[=HOST]     --allow-run[=PROGRAM]   --allow-serve
";

fn main() {
    // The compiler uses recursion for nested code; the parser limits the nesting so that
    // this stack is always enough.
    let t = std::thread::Builder::new().stack_size(256 << 20).spawn(|| real_main(std::env::args().skip(1).collect()));
    let code = t.ok().and_then(|t| t.join().ok()).unwrap_or(70);
    std::process::exit(code);
}

fn usage(msg: &str) -> i32 {
    eprintln!("error: {msg}\n  `reed help` lists every command and option");
    2
}

fn real_main(args: Vec<String>) -> i32 {
    if let Some(p) = sealed() {
        return run_sealed(&p, args);
    }
    let Some(cmd) = args.first() else {
        print!("{HELP}");
        return 0;
    };
    let rest = &args[1..];
    match cmd.as_str() {
        "run" => run(rest),
        "check" => match targets(rest.first().map(Path::new)) {
            Ok(p) => check_all(&p),
            Err(e) => fail(&e),
        },
        "lint" => match rest {
            [] => lint_all(None),
            [f] if !f.starts_with("--") => lint_all(Some(Path::new(f))),
            _ => usage("`lint` takes one file or folder, or nothing inside a project"),
        },
        "test" => test(rest),
        "fmt" => format(rest),
        "new" => match rest {
            [name] => new_project(name, ""),
            [kind, name] | [name, kind] if KINDS.iter().any(|k| k.0 == kind) => new_project(name, kind),
            _ => usage("`new` needs exactly one project name, and maybe one of --cli, --lib, --web, --api, --full, --ai, --files"),
        },
        "add" => add_package(rest),
        "remove" => remove_package(rest),
        "fetch" => match rest {
            [] => fetch_packages(),
            _ => usage("`fetch` takes nothing else; to use a new package write `reed add ADDRESS`"),
        },
        "update" => update_packages(rest),
        "clean" => match rest {
            [] => clean(),
            _ => usage("`clean` takes nothing else"),
        },
        "doc" => write_docs(rest),
        "lsp" => lsp::run(&mut std::io::stdin().lock(), &mut std::io::stdout().lock()),
        "doctor" => setup::doctor(rest),
        "upgrade" => setup::upgrade(rest),
        "vscode" => setup::vscode(rest),
        "dap" => dap::run(std::io::stdin(), std::io::stdout().lock()),
        "repl" => repl::run(),
        "build" => build_page(rest),
        "playground" => write_page(Path::new("playground.html"), &page::playground()),
        "version" | "--version" | "-V" => {
            println!("{LANG} {}", env!("CARGO_PKG_VERSION"));
            0
        }
        "help" | "--help" | "-h" => {
            print!("{HELP}");
            0
        }
        f if f.ends_with(&format!(".{EXT}")) => usage(&format!("to run a file write `reed run {f}`")),
        c => {
            let all = [
                "run",
                "check",
                "test",
                "fmt",
                "new",
                "add",
                "remove",
                "fetch",
                "update",
                "clean",
                "lint",
                "doc",
                "repl",
                "build",
                "playground",
                "doctor",
                "upgrade",
                "vscode",
                "lsp",
                "dap",
                "version",
                "help",
            ];
            let near = softreed::check::suggest(c, all.into_iter()).map_or(String::new(), |s| format!("; {s}"));
            usage(&format!("unknown command `{c}`{near}"))
        }
    }
}

fn fail(msg: &str) -> i32 {
    eprintln!("error: {msg}");
    1
}

struct Project {
    dir: PathBuf,
    manifest: Manifest,
}

fn project() -> Result<Option<Project>, String> {
    let mut dir = std::env::current_dir().map_err(|e| e.to_string())?;
    loop {
        let f = dir.join("reed.toml");
        if f.is_file() {
            let manifest = parse_manifest(&read_source(&f)?)?;
            return Ok(Some(Project { dir, manifest }));
        }
        if !dir.pop() {
            return Ok(None);
        }
    }
}

/// Files to work on.
struct Targets {
    files: Vec<PathBuf>,
    src: Option<PathBuf>,
    /// The folders `src` and `tests` of the project.
    own: Vec<PathBuf>,
}

impl Targets {
    /// The folder that `import` starts from: `src` for what lies in `src` and `tests`, otherwise
    /// the file's own folder (`None`). The same as in `reed run`, `reed build` and the editor.
    fn root(&self, file: &Path) -> Option<&Path> {
        let full = file.canonicalize().ok()?;
        self.src.as_deref().filter(|_| self.own.iter().any(|d| full.starts_with(d)))
    }
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let list = std::fs::read_dir(dir).map_err(|e| format!("cannot open `{}`: {e}", dir.display()))?;
    let mut paths: Vec<PathBuf> = list.filter_map(|e| e.ok().map(|e| e.path())).collect();
    paths.sort();
    for p in paths {
        let hidden = p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with('.'));
        let link = p.symlink_metadata().is_ok_and(|m| m.is_symlink());
        if p.is_dir() && !hidden && !link {
            collect(&p, out)?;
        } else if p.extension().is_some_and(|e| e == EXT) {
            out.push(p);
        }
    }
    Ok(())
}

fn targets(arg: Option<&Path>) -> Result<Targets, String> {
    let project = project()?;
    let src = project.as_ref().map(|p| p.dir.join("src"));
    let mut files = vec![];
    match (arg, &project) {
        (Some(p), _) if p.is_dir() => collect(p, &mut files)?,
        (Some(p), _) => {
            files.push(p.to_path_buf());
            read_source(p)?;
        }
        (None, Some(p)) => {
            for d in ["src", "tests"] {
                if p.dir.join(d).is_dir() {
                    collect(&p.dir.join(d), &mut files)?;
                }
            }
        }
        (None, None) => return Err("name a file, or go to a folder with a reed.toml (create one with `reed new`)".into()),
    }
    if files.is_empty() {
        return Err(format!("no .{EXT} files found"));
    }
    // These import most of the others, which then need no look of their own.
    files.sort_by_key(|f| !matches!(f.file_stem().and_then(|n| n.to_str()), Some("main" | "lib")));
    let own = project.as_ref().map(|p| ["src", "tests"].map(|d| p.dir.join(d)).into_iter().filter_map(|d| d.canonicalize().ok()).collect());
    Ok(Targets { files, src, own: own.unwrap_or_default() })
}

fn show(src: &Sources, diags: &[Diag]) {
    for d in diags {
        eprintln!("{}", src.render(d));
    }
}

/// Files that were checked as a part of another one; `true`: they have tests of their own.
type Covered = HashMap<PathBuf, bool>;
/// `None` if this file needs nothing more.
fn known(covered: &Covered, file: &Path) -> Option<bool> {
    covered.get(&file.canonicalize().ok()?).copied()
}

/// Compiles a file, and remembers what else was checked on the way.
fn build_covering(src: &mut Sources, file: &Path, root: Option<&Path>, covered: &mut Covered) -> Option<(softreed::codegen::Code, usize)> {
    build_with(src, file, root, Mode::default(), |src, unit| {
        let (code, warnings, more) = softreed::driver::compile_covering(src, unit)?;
        // Without a shared root another file would find other modules under the same names.
        if root.is_some() {
            covered.extend(more.into_iter().filter_map(|(f, tests)| Some((Path::new(&f).canonicalize().ok()?, tests))));
        }
        Ok((code, warnings))
    })
}

fn build_as(src: &mut Sources, file: &Path, root: Option<&Path>, mode: Mode) -> Option<(softreed::codegen::Code, usize)> {
    build_with(src, file, root, mode, compile)
}

type Built = Result<(softreed::codegen::Code, Vec<softreed::diag::Diag>), Vec<softreed::diag::Diag>>;
fn build_with(
    src: &mut Sources,
    file: &Path,
    root: Option<&Path>,
    mode: Mode,
    make: impl FnOnce(&mut Sources, &Unit) -> Built,
) -> Option<(softreed::codegen::Code, usize)> {
    let text = match read_source(file) {
        Ok(t) => t,
        Err(e) => {
            fail(&e);
            return None;
        }
    };
    let root = root.or(file.parent().map(|p| if p.as_os_str().is_empty() { Path::new(".") } else { p }));
    let module = module_name(file, root.unwrap_or(Path::new("")));
    let name = file.display().to_string();
    match make(src, &Unit { name: &name, module: &module, text: &text, root: root.map_or(Root::None, Root::Dir), mode }) {
        Ok((code, warnings)) => {
            show(src, &warnings);
            Some((code, warnings.len()))
        }
        Err(diags) => {
            show(src, &diags);
            let n = diags.iter().filter(|d| !d.warning).count();
            eprintln!("{n} error(s) in {name}");
            None
        }
    }
}

/// Splits off `--allow-...`; stops at the first other word so that a program keeps its own options.
fn permissions<'a>(mut args: &'a [String], perms: &mut Perms) -> Result<&'a [String], String> {
    while let Some(p) = args.first().and_then(|a| a.strip_prefix("--")) {
        let Some(p) = p.strip_prefix("allow-") else { return Err(format!("unknown option `--{p}`")) };
        grant(perms, p, Path::new("."))?;
        args = &args[1..];
    }
    Ok(args)
}

fn run(args: &[String]) -> i32 {
    let mut perms = Perms::default();
    // Only options before the file are ours.
    let own = args.iter().take_while(|a| a.starts_with("--")).count();
    let (debug, plain): (Vec<String>, Vec<String>) =
        args[..own].iter().cloned().partition(|a| ["--debug", "--debug-connect"].contains(&a.as_str()) || a.starts_with("--break="));
    let args = &[plain, args[own..].to_vec()].concat();
    let args = match permissions(args, &mut perms) {
        Ok(a) => a,
        Err(e) => return usage(&e),
    };
    let is_file = |a: &String| a.ends_with(&format!(".{EXT}"));
    let (file, root, args) = match args.first() {
        Some(f) if is_file(f) => (PathBuf::from(f), None, &args[1..]),
        _ => match project() {
            Err(e) => return fail(&e),
            Ok(None) => return usage("`run` needs a .reed file, or a folder with a reed.toml"),
            Ok(Some(p)) => {
                for a in &p.manifest.allow {
                    if let Err(e) = grant(&mut perms, a, &p.dir) {
                        return fail(&format!("reed.toml: {e}"));
                    }
                }
                let main = p.dir.join("src").join(format!("main.{EXT}"));
                // Shorter names in messages when run from the project folder.
                let main = std::env::current_dir().ok().and_then(|d| main.strip_prefix(d).ok().map(PathBuf::from)).unwrap_or(main);
                (main, None, args)
            }
        },
    };
    let mut src = Sources::default();
    let mode = Mode { debug: !debug.is_empty(), ..Mode::default() };
    let Some((code, _)) = build_as(&mut src, &file, root, mode) else { return 1 };
    if code.entry.is_none() {
        return fail(&format!("`{}` has no `fn main()` and no statements to run", file.display()));
    }
    let mut host = Host::new(perms, args.to_vec(), true);
    let program = Program::new(src, code);
    let connect = debug.iter().any(|d| d == "--debug-connect");
    if connect {
        match dap::connect(&program) {
            Ok((remote, first)) => host.debugger = Some(Debugger::remote(remote, first)),
            Err(e) => return fail(&e),
        }
    } else if !debug.is_empty() {
        let points: Vec<String> = debug.iter().filter_map(|d| d.strip_prefix("--break=")).map(String::from).collect();
        match Debugger::new(&program, &points) {
            Ok(d) => host.debugger = Some(d),
            Err(e) => return fail(&e),
        }
    }
    let (status, err) = execute(&program, &mut host);
    eprint!("{err}");
    if connect {
        dap::ended(status);
    }
    status
}

fn made_by_us(page: &str) -> bool {
    page.contains("name=\"generator\" content=\"SoftReed\"") || page.contains("<title>SoftReed Playground</title>")
}

fn write_page(path: &Path, text: &str) -> i32 {
    // `reed build index.reed` must not replace a page that somebody wrote by hand.
    if path.exists() && !std::fs::read_to_string(path).is_ok_and(|t| made_by_us(&t)) {
        return fail(&format!(
            "`{}` exists and was not made by reed; move it away, or choose another name with --out=FILE",
            path.display()
        ));
    }
    let folder = path.parent().filter(|p| !p.as_os_str().is_empty());
    match folder.map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(path, text)) {
        Ok(()) => {
            println!("made {}\nopen it in Chrome with a double click", path.display());
            0
        }
        Err(e) => fail(&format!("cannot write `{}`: {e}", path.display())),
    }
}

/// Pictures and fonts in `dir/assets`, named as a program writes them.
fn assets(dir: &Path) -> Result<Vec<(String, Vec<u8>)>, String> {
    fn walk(dir: &Path, name: &str, out: &mut Vec<(String, Vec<u8>)>, size: &mut usize) -> Result<(), String> {
        let list = std::fs::read_dir(dir).map_err(|e| format!("cannot open `{}`: {e}", dir.display()))?;
        let mut paths: Vec<PathBuf> = list.filter_map(|e| e.ok().map(|e| e.path())).collect();
        paths.sort();
        for p in paths {
            let Some(own) = p.file_name().and_then(|n| n.to_str()).filter(|n| !n.starts_with('.')) else { continue };
            let name = format!("{name}/{own}");
            if p.is_dir() {
                walk(&p, &name, out, size)?;
            } else {
                let data = std::fs::read(&p).map_err(|e| format!("cannot read `{}`: {e}", p.display()))?;
                *size += data.len();
                if *size > 30 << 20 {
                    return Err("the folder `assets` holds more than 30 MB, too much for one page".into());
                }
                out.push((name, data));
            }
        }
        Ok(())
    }
    let (mut out, dir) = (vec![], dir.join("assets"));
    if dir.is_dir() {
        walk(&dir, "assets", &mut out, &mut 0)?;
    }
    Ok(out)
}

/// The page holds the source and runs it with the same compiler, built for WebAssembly.
fn build_page(args: &[String]) -> i32 {
    if args.iter().any(|a| a == "--exe") {
        return build_program(&args.iter().filter(|a| *a != "--exe").cloned().collect::<Vec<_>>());
    }
    let mut perms = Perms::default();
    let part = args.iter().any(|a| a == "--part");
    let to = args.iter().find_map(|a| a.strip_prefix("--out=")).map(PathBuf::from);
    // Options may stand before or after the file.
    let (mut options, file): (Vec<String>, Vec<String>) =
        args.iter().filter(|a| !a.starts_with("--out=") && *a != "--part").cloned().partition(|a| a.starts_with("--"));
    options.extend(file);
    let args = options;
    let file = match permissions(&args, &mut perms) {
        Ok([]) => None,
        Ok([f]) if !f.starts_with("--") => Some(Path::new(f)),
        Ok(_) => return usage("`build` takes one file, or nothing inside a project"),
        Err(e) => return usage(&e),
    };
    let own =
        |f: &Path| f.parent().map_or(PathBuf::from("."), |p| if p.as_os_str().is_empty() { PathBuf::from(".") } else { p.to_path_buf() });
    let (file, title, out, base, css) = match file {
        Some(f) => {
            let stem = f.file_stem().map_or("app".into(), |s| s.to_string_lossy().into_owned());
            (f.to_path_buf(), stem.clone(), PathBuf::from(format!("{stem}.html")), own(f), f.with_extension("css"))
        }
        None => match project() {
            Err(e) => return fail(&e),
            Ok(None) => return usage("`build` needs a .reed file, or a folder with a reed.toml"),
            Ok(Some(p)) => {
                for a in p.manifest.allow.iter().filter(|a| a.starts_with("net")) {
                    if let Err(e) = grant(&mut perms, a, &p.dir) {
                        return fail(&format!("reed.toml: {e}"));
                    }
                }
                let out = p.dir.join("dist");
                if let Err(e) = std::fs::create_dir_all(&out) {
                    return fail(&format!("cannot create `{}`: {e}", out.display()));
                }
                let src = p.dir.join("src");
                (src.join(format!("main.{EXT}")), p.manifest.name, out.join("index.html"), p.dir, src.join("style.css"))
            }
        },
    };
    let text = match read_source(&file) {
        Ok(t) => t,
        Err(e) => return fail(&e),
    };
    let css = if css.is_file() { read_source(&css) } else { Ok(String::new()) };
    let (css, assets) = match (css, assets(&base)) {
        (Ok(c), Ok(a)) => (c, a),
        (Err(e), _) | (_, Err(e)) => return fail(&e),
    };
    let root = own(&file);
    let name = file.file_name().map_or("main.reed".into(), |n| n.to_string_lossy().into_owned());
    let shown = file.display().to_string();
    let module = name.trim_end_matches(&format!(".{EXT}")).to_string();
    let unit = Unit { name: &shown, module: &module, text: &text, root: Root::Dir(&root), mode: Default::default() };
    let mut src = Sources::default();
    match compile_with(&mut src, &unit) {
        Err(diags) => {
            show(&src, &diags);
            1
        }
        Ok((code, _, _)) if code.entry.is_none() => fail(&format!("`{shown}` has no `fn main()` and no statements to run")),
        Ok((_, warnings, modules)) => {
            show(&src, &warnings);
            // Its text would be inside the page, for everybody to read, and it could not run there.
            if std::iter::once(&text)
                .chain(modules.iter().map(|m| &m.1))
                .any(|t| t.lines().any(|l| l.trim_end() == "import std.server") && t.contains("server.serve"))
            {
                return fail("this program is a server, not a page; `reed build --exe` makes one file from it, and `reed run` starts it");
            }
            let app = page::App { title: &title, name: &name, text: &text, modules: &modules, css, assets, net: perms.net };
            if part {
                if !app.css.is_empty() {
                    eprintln!("note: the style beside the program is not used; a part looks as the page around it says");
                }
                let folder = to.unwrap_or_else(|| out.parent().map(Path::to_path_buf).unwrap_or_default());
                return match page::part(app).and_then(|files| write_part(&folder, &files)) {
                    Ok(()) => 0,
                    Err(e) => fail(&e),
                };
            }
            match page::app(app) {
                Ok(page) => write_page(&to.unwrap_or(out), &page),
                Err(e) => fail(&e),
            }
        }
    }
}

/// Writes the files of `reed build --part`.
fn write_part(folder: &Path, files: &[(String, Vec<u8>)]) -> Result<(), String> {
    let bad = |p: &Path, e: std::io::Error| format!("cannot write `{}`: {e}", p.display());
    if !folder.as_os_str().is_empty() {
        std::fs::create_dir_all(folder).map_err(|e| bad(folder, e))?;
    }
    let first = folder.join(&files[0].0);
    // As with pages: a script that somebody wrote by hand is not ours to replace.
    if first.exists() && !std::fs::read_to_string(&first).is_ok_and(|t| t.starts_with("// Starts a SoftReed app inside a page")) {
        return Err(format!("`{}` exists and was not made by reed; choose another folder with --out=FOLDER", first.display()));
    }
    for (name, data) in files {
        std::fs::write(folder.join(name), data).map_err(|e| bad(&folder.join(name), e))?;
    }
    let name = files[0].0.trim_end_matches(".js");
    println!("made {}, and beside it {} and {}\n", first.display(), files[1].0, files[2].0);
    println!("In your page:\n  <div data-reed-part=\"{name}\"></div>\n  <script src=\"{name}.js\" defer></script>\nThe page must come from a server: `reed build` makes files that open with a double click.");
    Ok(())
}

/// Marks the end of a program made by `reed build --exe`.
const SEAL: &[u8; 16] = b"SOFTREED-PROGRAM";

/// A copy of `reed` with the program behind it: one file that runs without anything else.
fn build_program(args: &[String]) -> i32 {
    let out = args.iter().find_map(|a| a.strip_prefix("--out=")).map(PathBuf::from);
    let args: Vec<String> = args.iter().filter(|a| !a.starts_with("--out=")).cloned().collect();
    let (options, files): (Vec<String>, Vec<String>) = args.into_iter().partition(|a| a.starts_with("--"));
    let mut allow: Vec<String> = options.iter().map(|o| o.trim_start_matches("--allow-").to_string()).collect();
    if let Some(o) = options.iter().find(|o| !o.starts_with("--allow-")) {
        return usage(&format!("unknown option `{o}`"));
    }
    let (file, name, root) = match (&files[..], project()) {
        ([f], _) => {
            let f = PathBuf::from(f);
            let name = f.file_stem().map_or("app".into(), |s| s.to_string_lossy().into_owned());
            let root = f.parent().filter(|p| !p.as_os_str().is_empty()).map_or(PathBuf::from("."), Path::to_path_buf);
            (f, name, root)
        }
        ([], Ok(Some(p))) => {
            allow.extend(p.manifest.allow);
            (p.dir.join("src").join(format!("main.{EXT}")), p.manifest.name, p.dir.join("src"))
        }
        ([], Ok(None)) => return usage("`build` needs a .reed file, or a folder with a reed.toml"),
        (_, Err(e)) => return fail(&e),
        _ => return usage("`build` takes one file, or nothing inside a project"),
    };
    // Mistakes in permissions should show now, not on another computer.
    for a in &allow {
        if let Err(e) = grant(&mut Perms::default(), a, Path::new(".")) {
            return fail(&e);
        }
    }
    let text = match read_source(&file) {
        Ok(t) => t,
        Err(e) => return fail(&e),
    };
    let shown = file.display().to_string();
    let module = module_name(&file, &root);
    let mut src = Sources::default();
    let unit = Unit { name: &shown, module: &module, text: &text, root: Root::Dir(&root), mode: Default::default() };
    let modules = match compile_with(&mut src, &unit) {
        Err(diags) => {
            show(&src, &diags);
            return 1;
        }
        Ok((code, _, _)) if code.entry.is_none() => return fail(&format!("`{shown}` has no `fn main()` and no statements to run")),
        Ok((_, warnings, modules)) => {
            show(&src, &warnings);
            modules
        }
    };
    let short = file.file_name().map_or("main.reed".into(), |n| n.to_string_lossy().into_owned());
    let load = serde_json::json!({"file": short, "module": module, "text": text, "modules": modules, "allow": allow}).to_string();
    let out = out.unwrap_or_else(|| PathBuf::from(format!("{name}{}", std::env::consts::EXE_SUFFIX)));
    let work = || -> std::io::Result<()> {
        let mut all = std::fs::read(std::env::current_exe()?)?;
        all.extend_from_slice(load.as_bytes());
        all.extend_from_slice(&(load.len() as u64).to_le_bytes());
        all.extend_from_slice(SEAL);
        if let Some(p) = out.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(p)?;
        }
        std::fs::write(&out, all)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&out, std::fs::Permissions::from_mode(0o755))?;
        }
        Ok(())
    };
    if out.is_dir() {
        return fail(&format!("`{}` is a folder; choose another name with --out=FILE", out.display()));
    }
    match work() {
        Ok(()) => {
            println!(
                "made {}\nit runs on {} without anything else",
                out.display(),
                if cfg!(windows) { "Windows" } else { std::env::consts::OS }
            );
            0
        }
        Err(e) => fail(&format!("cannot write `{}`: {e}", out.display())),
    }
}

/// Is this executable a program made by `reed build --exe`? Then its contents.
fn sealed() -> Option<serde_json::Value> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(std::env::current_exe().ok()?).ok()?;
    let mut end = [0; 24];
    let size = f.seek(SeekFrom::End(-24)).ok()?;
    f.read_exact(&mut end).ok()?;
    if &end[8..] != SEAL {
        return None;
    }
    let length = u64::from_le_bytes(end[..8].try_into().ok()?);
    f.seek(SeekFrom::Start(size.checked_sub(length)?)).ok()?;
    let mut text = vec![0; usize::try_from(length).ok()?];
    f.read_exact(&mut text).ok()?;
    serde_json::from_slice(&text).ok()
}

fn run_sealed(p: &serde_json::Value, args: Vec<String>) -> i32 {
    let text = |j: &serde_json::Value| j.as_str().unwrap_or("").to_string();
    let list = |j: &serde_json::Value| j.as_array().cloned().unwrap_or_default();
    let mut perms = Perms::default();
    for a in list(&p["allow"]) {
        // Folders are meant from where the program is started, as with `reed run`.
        if let Err(e) = grant(&mut perms, &text(&a), Path::new(".")) {
            return fail(&e);
        }
    }
    let modules: Vec<(String, String)> = list(&p["modules"]).iter().map(|m| (text(&m[0]), text(&m[1]))).collect();
    let (name, module, code) = (text(&p["file"]), text(&p["module"]), text(&p["text"]));
    let mut src = Sources::default();
    let unit = Unit { name: &name, module: &module, text: &code, root: Root::Memory(&modules), mode: Default::default() };
    match compile(&mut src, &unit) {
        Err(d) => {
            show(&src, &d);
            fail("this program is damaged")
        }
        Ok((code, _)) => {
            let mut host = Host::new(perms, args, true);
            let (status, err) = execute(&Program::new(src, code), &mut host);
            eprint!("{err}");
            status
        }
    }
}

fn check_all(t: &Targets) -> i32 {
    let (mut bad, mut covered) = (0, Covered::new());
    for f in &t.files {
        if known(&covered, f).is_none() {
            bad += usize::from(build_covering(&mut Sources::default(), f, t.root(f), &mut covered).is_none());
        }
    }
    if bad == 0 {
        println!("{} file(s) checked, no errors", t.files.len());
    }
    i32::from(bad > 0)
}

/// Also fails for warnings, so that a build server can use it.
fn lint_all(arg: Option<&Path>) -> i32 {
    let t = match targets(arg) {
        Ok(t) => t,
        Err(e) => return fail(&e),
    };
    let (mut found, mut bad, mut covered) = (0, 0, Covered::new());
    for f in &t.files {
        // Compiling shows errors and the warnings of the compiler.
        if known(&covered, f).is_none() {
            match build_covering(&mut Sources::default(), f, t.root(f), &mut covered) {
                None => {
                    bad += 1;
                    continue;
                }
                Some((_, warnings)) => found += warnings,
            }
        }
        let Ok(text) = read_source(f) else { continue };
        let mut src = Sources::default();
        if let Ok(m) = softreed::driver::parse(&mut src, &f.display().to_string(), &text) {
            let notes = softreed::lint::lint(&m, &text);
            found += notes.len();
            show(&src, &notes);
        }
    }
    match (bad, found) {
        (0, 0) => println!("{} file(s) looked at, nothing found", t.files.len()),
        (0, n) => println!("{n} finding(s); `// lint: ok` at the end of a line silences it"),
        _ => {}
    }
    i32::from(bad + found > 0)
}

fn test(args: &[String]) -> i32 {
    let mut perms = Perms::default();
    let (only, args): (Vec<String>, Vec<String>) = args.iter().cloned().partition(|a| a.starts_with("--only="));
    let only: Vec<&str> = only.iter().filter_map(|o| o.strip_prefix("--only=")).collect();
    let args = match permissions(&args, &mut perms) {
        Ok(a) => a,
        Err(e) => return usage(&e),
    };
    let t = match targets(args.first().map(Path::new)) {
        Ok(t) => t,
        Err(e) => return fail(&e),
    };
    let (mut passed, mut failed, mut covered) = (0, 0, Covered::new());
    for f in &t.files {
        if known(&covered, f) == Some(false) {
            continue;
        }
        let mut src = Sources::default();
        let Some((code, _)) = build_covering(&mut src, f, t.root(f), &mut covered) else {
            failed += 1;
            continue;
        };
        let program = Program::new(src, code);
        let Program { src, code } = &*program;
        for (name, func) in code.tests.iter().filter(|t| only.is_empty() || only.contains(&t.0.as_str())) {
            // Every test starts fresh; its output is shown only if it fails.
            let mut host = Host::new(perms.clone(), vec![], false);
            host.program = Some(program.clone());
            let mut vm = Vm::new(code, &mut host);
            let problem = match vm.init().and_then(|()| vm.call(*func)) {
                Ok(v) if v.tag() == 1 => Some(format!("stopped by an error: {}\n", v.show(&code.types))),
                Ok(_) => None,
                Err(Trap::Exit(c)) => Some(format!("the test ended the program with exit({c})\n")),
                Err(Trap::Panic(m, t)) => Some(render_trap(src, &m, &t)),
            };
            match problem {
                None => {
                    passed += 1;
                    println!("ok    {name}");
                }
                Some(p) => {
                    failed += 1;
                    println!("FAIL  {name}  ({})", f.display());
                    let out = String::from_utf8_lossy(&host.out).into_owned() + &p;
                    out.lines().for_each(|l| println!("      {l}"));
                }
            }
        }
    }
    println!("\n{passed} passed, {failed} failed");
    if passed + failed == 0 && !only.is_empty() {
        println!("(no test has this name)");
        return 1;
    }
    if passed + failed == 0 {
        println!("(no tests found; write one like: test \"adds\" {{ assert_eq(1 + 1, 2) }})");
    }
    i32::from(failed > 0)
}

fn format(args: &[String]) -> i32 {
    let check = args.iter().any(|a| a == "--check");
    let rest: Vec<&String> = args.iter().filter(|a| *a != "--check").collect();
    if let Some(o) = rest.iter().find(|a| a.starts_with("--")) {
        return usage(&format!("unknown option `{o}`"));
    }
    let t = match targets(rest.first().map(|a| Path::new(a.as_str()))) {
        Ok(t) => t,
        Err(e) => return fail(&e),
    };
    let (mut changed, mut bad) = (0, 0);
    for f in &t.files {
        let text = match read_source(f) {
            Ok(t) => t,
            Err(e) => {
                bad += 1;
                fail(&e);
                continue;
            }
        };
        // Files from Windows keep their line ends; mixed ones become plain.
        let windows = text.contains("\r\n") && text.matches("\r\n").count() == text.matches('\n').count();
        let formatted = fmt::format(&text).map(|new| if windows { new.replace('\n', "\r\n") } else { new });
        match formatted {
            Ok(new) if new == text => {}
            Ok(new) => {
                changed += 1;
                println!("{} {}", if check { "needs formatting:" } else { "formatted" }, f.display());
                if !check {
                    if let Err(e) = std::fs::write(f, new) {
                        bad += 1;
                        fail(&format!("cannot write `{}`: {e}", f.display()));
                    }
                }
            }
            Err(d) => {
                bad += 1;
                let mut src = Sources::default();
                src.add(f.display().to_string(), text);
                show(&src, &[d]);
            }
        }
    }
    i32::from(bad > 0 || (check && changed > 0))
}

/// Markdown for one file, for every module of a project, or (`--std`) for the library.
fn write_docs(args: &[String]) -> i32 {
    if args == ["--std"] {
        print!("{}", doc::standard());
        return 0;
    }
    let Ok(t) = targets(args.first().map(Path::new)).map_err(|e| fail(&e)) else { return 1 };
    let mut out = String::new();
    for f in &t.files {
        let base = t.src.as_deref().filter(|s| f.starts_with(s)).or(f.parent()).unwrap_or(Path::new(""));
        let Ok(name) = f.strip_prefix(base) else { continue }; // tests are not part of the documentation
        let name = name.with_extension("").iter().map(|p| p.to_string_lossy()).collect::<Vec<_>>().join(".");
        let Ok(text) = read_source(f).map_err(|e| fail(&e)) else { return 1 };
        match doc::module(&name, &text, 1) {
            Ok(d) => out += &d,
            Err(diags) => {
                let mut src = Sources::default();
                src.add(f.display().to_string(), text);
                show(&src, &diags);
                return 1;
            }
        }
    }
    println!("{}", out.trim_end());
    0
}

fn need_project() -> Result<Project, String> {
    project()?.ok_or_else(|| "this needs a folder with a reed.toml; create one with `reed new`".into())
}

fn fetch_packages() -> i32 {
    match need_project().and_then(|p| package::fetch(&p.dir)) {
        Ok(news) if news.is_empty() => {
            println!("all packages are here");
            0
        }
        Ok(news) => {
            news.iter().for_each(|n| println!("{n}"));
            0
        }
        Err(e) => fail(&e),
    }
}

fn add_package(args: &[String]) -> i32 {
    let option = |name: &str| args.iter().find_map(|a| a.strip_prefix(name)).map(String::from);
    let plain: Vec<&String> = args.iter().filter(|a| !a.starts_with("--as=") && !a.starts_with("--at=")).collect();
    let [address] = plain[..] else { return usage("`add` needs one address, like `reed add https://github.com/someone/shapes`") };
    let work = || -> Result<(), String> {
        let p = need_project()?;
        let name = option("--as=").unwrap_or_else(|| package::name_from(address));
        let to = if std::path::Path::new(address).join("reed.toml").is_file() {
            // Written as seen from the project, with `/` so that it works everywhere.
            let here = std::env::current_dir().map_err(|e| e.to_string())?;
            let inside = here.strip_prefix(&p.dir).map(|d| d.components().count()).unwrap_or(0);
            if inside > 0 && !Path::new(address).is_absolute() {
                return Err("run this in the folder of reed.toml".into());
            }
            format!("\"{}\"", address.replace('\\', "/"))
        } else {
            if let Some(why) = package::bad_address(address) {
                return Err(format!("`{address}` is neither a folder with a reed.toml nor an address: {why}"));
            }
            let (rev, version) = package::resolve(address, option("--at=").as_deref())?;
            package::line(address, &rev, version)
        };
        let file = p.dir.join("reed.toml");
        let old = read_source(&file)?;
        let new = package::edit(&old, &name, Some(&to));
        parse_manifest(&new).map_err(|e| format!("{e}\n  choose a name with --as=NAME"))?;
        std::fs::write(&file, &new).map_err(|e| format!("cannot write reed.toml: {e}"))?;
        if let Err(e) = package::fetch(&p.dir) {
            // Nothing half done.
            std::fs::write(&file, old).ok();
            return Err(e);
        }
        println!(
            "added {name}\n\n  import {name}\n\nIt may do whatever your program may do. Its code: {}",
            if to.starts_with('"') { address.to_string() } else { ".reed/packages".into() }
        );
        Ok(())
    };
    work().map_or_else(|e| fail(&e), |()| 0)
}

fn remove_package(args: &[String]) -> i32 {
    let [name] = args else { return usage("`remove` needs the name of one package") };
    let work = || -> Result<(), String> {
        let p = need_project()?;
        if !package::has(&p.manifest, name) {
            return Err(format!("reed.toml has no package `{name}`"));
        }
        let file = p.dir.join("reed.toml");
        std::fs::write(&file, package::edit(&read_source(&file)?, name, None)).map_err(|e| format!("cannot write reed.toml: {e}"))?;
        package::fetch(&p.dir)?;
        println!("removed {name}");
        Ok(())
    };
    work().map_or_else(|e| fail(&e), |()| 0)
}

/// Newer versions of the packages in reed.toml, but only such that promise to break nothing.
fn update_packages(args: &[String]) -> i32 {
    let work = || -> Result<(), String> {
        let p = need_project()?;
        if let Some(n) = args.iter().find(|n| !package::has(&p.manifest, n)) {
            return Err(format!("reed.toml has no package `{n}`"));
        }
        let file = p.dir.join("reed.toml");
        let old = read_source(&file)?;
        let mut text = old.clone();
        let mut seen = 0;
        for (name, from) in p.manifest.dependencies.iter().filter(|d| args.is_empty() || args.contains(&d.0)) {
            let softreed::driver::Source::Git { url, version, .. } = from else { continue };
            seen += 1;
            let Some(now) = *version else {
                println!("{name}  has no version; `reed add {url} --as={name}` takes the newest state");
                continue;
            };
            let [own, all] = package::newest(url, now)?;
            match own {
                Some((v, rev)) if v > now => {
                    text = package::edit(&text, name, Some(&package::line(url, &rev, Some(v))));
                    println!("{name}  {now} -> {v}");
                }
                _ => println!("{name}  {now} is the newest of its kind"),
            }
            if let Some((v, _)) = all.filter(|a| a.0 > now && a.0.line() != now.line()) {
                println!("{name}  {v} exists too, but may break your program: `reed add {url} --at={v} --as={name}`");
            }
        }
        if seen == 0 {
            println!("no packages from Git here");
        }
        if text != old {
            std::fs::write(&file, &text).map_err(|e| format!("cannot write reed.toml: {e}"))?;
            match package::fetch(&p.dir) {
                Ok(news) => news.iter().for_each(|n| println!("{n}")),
                Err(e) => {
                    std::fs::write(&file, old).ok();
                    return Err(e);
                }
            }
        }
        Ok(())
    };
    work().map_or_else(|e| fail(&e), |()| 0)
}

/// Removes what `reed` can make again: downloaded packages and finished pages.
fn clean() -> i32 {
    let work = || -> Result<(), String> {
        let p = need_project()?;
        let gone = |what: &Path, r: std::io::Result<()>| r.map_err(|e| format!("cannot remove `{}`: {e}", what.display()));
        let packages = p.dir.join(".reed");
        // Never follows a link out of the project.
        if packages.symlink_metadata().is_ok_and(|m| m.is_dir()) {
            gone(&packages, std::fs::remove_dir_all(&packages))?;
            println!("removed .reed (`reed fetch` brings the packages back)");
        }
        let page = p.dir.join("dist").join("index.html");
        if std::fs::read_to_string(&page).is_ok_and(|t| made_by_us(&t)) {
            gone(&page, std::fs::remove_file(&page))?;
            // Only if nothing else is in there.
            std::fs::remove_dir(p.dir.join("dist")).ok();
            println!("removed dist/index.html");
        }
        Ok(())
    };
    work().map_or_else(|e| fail(&e), |()| 0)
}

type Files = &'static [(&'static str, &'static str)];

/// The files of `reed new`; `NAME` becomes the name of the project.
const PLAIN: Files = &[
    ("reed.toml", "name = \"NAME\"\nversion = \"0.1.0\"\n# What the program may do, for example \"read\", \"read=data\", \"write\", \"env\", \"net=example.com\"\nallow = []\n"),
    ("src/main.reed", include_str!("../templates/plain/main.reed")),
    ("src/greeting.reed", include_str!("../templates/plain/greeting.reed")),
];
const WEB: Files = &[
    (
        "reed.toml",
        "name = \"NAME\"\nversion = \"0.1.0\"\n# Servers that the page may ask, for example \"net=api.example.com\"\nallow = []\n",
    ),
    ("src/main.reed", include_str!("../templates/web/main.reed")),
    ("src/style.css", include_str!("../templates/web/style.css")),
    ("assets/icon.svg", include_str!("../templates/web/icon.svg")),
];
const API: Files = &[
    ("reed.toml", "name = \"NAME\"\nversion = \"0.1.0\"\nallow = [\"serve\", \"env\", \"read=data\", \"write=data\"]\n"),
    ("src/main.reed", include_str!("../templates/api/main.reed")),
    ("src/api.reed", include_str!("../templates/api/api.reed")),
    ("data/.gitignore", "*\n!.gitignore\n"),
];

const TOOL: Files = &[
    ("reed.toml", "name = \"NAME\"\nversion = \"0.1.0\"\n# This tool reads files that its user names. Remove what your own tool does not need.\nallow = [\"read\"]\n"),
    ("src/main.reed", include_str!("../templates/cli/main.reed")),
    ("src/count.reed", include_str!("../templates/cli/count.reed")),
    ("README.md", include_str!("../templates/cli/README.md")),
];
const LIBRARY: Files = &[
    ("reed.toml", "name = \"NAME\"\nversion = \"0.1.0\"\n"),
    ("src/lib.reed", include_str!("../templates/lib/lib.reed")),
    ("tests/lib_test.reed", include_str!("../templates/lib/lib_test.reed")),
    ("README.md", include_str!("../templates/lib/README.md")),
];
// These three are the examples themselves, so they cannot grow old.
const FULL: Files = &[
    ("reed.toml", "name = \"NAME\"\nversion = \"0.1.0\"\nallow = [\"serve\", \"env\", \"read=data\", \"write=data\", \"read=public\"]\n"),
    ("src/main.reed", include_str!("../examples/notes/src/main.reed")),
    ("src/api.reed", include_str!("../examples/notes/src/api.reed")),
    ("web/app.reed", include_str!("../examples/notes/web/app.reed")),
    ("data/.gitignore", "*\n!.gitignore\n"),
    ("public/.gitignore", "*\n!.gitignore\n"),
    ("README.md", include_str!("../templates/full/README.md")),
];
const AI: Files = &[
    ("reed.toml", "name = \"NAME\"\nversion = \"0.1.0\"\n# To use another service, change `net` here and AI_URL in the file .env.\nallow = [\"serve\", \"read=public\", \"read=.env\", \"net=api.groq.com\"]\n"),
    ("src/main.reed", include_str!("../examples/chat/src/main.reed")),
    ("src/talk.reed", include_str!("../examples/chat/src/talk.reed")),
    ("web/app.reed", include_str!("../examples/chat/web/app.reed")),
    ("web/app.css", include_str!("../examples/chat/web/app.css")),
    ("public/.gitignore", "*\n!.gitignore\n"),
    ("README.md", include_str!("../examples/chat/README.md")),
];
const FILES: Files = &[
    ("reed.toml", "name = \"NAME\"\nversion = \"0.1.0\"\nallow = [\"read=shops\", \"write=.\"]\n"),
    ("src/main.reed", include_str!("../examples/files/sales.reed")),
    ("shops/harbour.csv", include_str!("../examples/files/shops/harbour.csv")),
    ("shops/market.csv", include_str!("../examples/files/shops/market.csv")),
];
/// Option, files, and what to type next.
const KINDS: &[(&str, Files, &str)] = &[
    ("--cli", TOOL, "reed run count README.md\n  reed test\n  reed build --exe"),
    ("--lib", LIBRARY, "reed test\n  reed doc"),
    ("--web", WEB, "reed build\n  reed test"),
    ("--api", API, "reed run\n  reed test"),
    ("--full", FULL, "reed build web/app.reed --allow-net=self --out=public/index.html\n  reed run\n  reed test"),
    ("--ai", AI, "reed build web/app.reed --allow-net=self --out=public/index.html\n  reed run          (needs a key in .env, see README.md)\n  reed test"),
    ("--files", FILES, "reed run shops report.md\n  reed test"),
];

fn new_project(name: &str, kind: &str) -> i32 {
    let ok = name.len() <= 64
        && name.starts_with(|c: char| c.is_ascii_lowercase())
        && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
    // Windows cannot create folders with these names.
    let device = ["con", "prn", "aux", "nul"].contains(&name)
        || name.len() == 4 && (name.starts_with("com") || name.starts_with("lpt")) && name.ends_with(|c: char| c.is_ascii_digit());
    if !ok || device {
        return usage("a project name uses a-z, 0-9, `-` and `_`, and starts with a letter");
    }
    let dir = Path::new(name);
    if let Err(e) = std::fs::create_dir(dir) {
        return fail(&match e.kind() {
            std::io::ErrorKind::AlreadyExists => format!("`{name}` already exists"),
            _ => format!("cannot create `{name}`: {e}"),
        });
    }
    let (_, files, next) = KINDS.iter().find(|k| k.0 == kind).unwrap_or(&("", PLAIN, "reed run\n  reed test"));
    let made = files.iter().chain([(".gitignore", "*.log\ndist/\n.reed/\n.env\n")].iter()).try_for_each(|(p, t)| {
        let to = dir.join(p);
        std::fs::create_dir_all(to.parent().unwrap_or(dir))?;
        std::fs::write(to, t.replace("\r\n", "\n").replace("NAME", name))
    });
    if let Err(e) = made {
        return fail(&format!("cannot create the project: {e}"));
    }
    println!("created {name}\n\n  cd {name}\n  {next}");
    0
}
