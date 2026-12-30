//! The `reed` command as a user runs it: projects, modules, permissions, formatting, prompt.
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

struct Dir(PathBuf);
impl Dir {
    fn new(name: &str) -> Dir {
        let d = std::env::temp_dir().join(format!("reed-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Dir(d)
    }
    fn write(&self, name: &str, text: &str) {
        let p = self.0.join(name);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.0.join(name)).unwrap()
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn reed(dir: &Path, args: &[&str], input: &str) -> (i32, String, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_reed"))
        .args(args)
        // Not the cache of the person who runs the tests.
        .env("REED_CACHE", std::env::temp_dir().join(format!("reed-test-cache-{}", std::process::id())))
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // The program may end without reading its input.
    let _ = c.stdin.take().unwrap().write_all(input.as_bytes());
    let o = c.wait_with_output().unwrap();
    let text = |b: Vec<u8>| String::from_utf8(b).unwrap().replace("\r\n", "\n");
    (o.status.code().unwrap_or(-1), text(o.stdout), text(o.stderr))
}

/// `reed build --part`: three files, names that change with their contents, nothing of others replaced.
#[test]
fn an_app_for_a_place_inside_a_page() {
    let d = Dir::new("part");
    let app = |text: &str| {
        format!("import std.web\nfn view(n: Int) -> web.Node[Int] {{ web.box(\"x\", [web.text(\"{text}\")]).with_arrows() }}\nfn main() {{ web.run(0, view, fn(_, m) {{ m }}) }}\n")
    };
    d.write("find.reed", &app("one\u{2028}</script>"));
    let build = || {
        let (code, out, err) = reed(&d.0, &["build", "--part", "--out=parts", "find.reed"], "");
        (code, out + &err)
    };
    let (code, out) = build();
    assert!(code == 0 && out.contains("data-reed-part=\"find\""), "{out}");
    let names = || {
        let mut n: Vec<String> =
            std::fs::read_dir(d.0.join("parts")).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
        n.sort();
        n
    };
    let first = names();
    assert!(first.len() == 3 && first[0].starts_with("find-") && first[1] == "find.js" && first[2].ends_with(".wasm"), "{first:?}");
    let start = d.read("parts/find.js");
    assert!(start.contains(&first[0]) && start.contains(&first[2]) && !start.contains("@@") && start.len() < 4000);
    // A line sign that old browsers read as the end of a line inside a text.
    assert!(!d.read(&format!("parts/{}", first[0])).contains('\u{2028}'));
    // The same again gives the same; a change gives another name, and the machine stays.
    assert_eq!(build().0, 0);
    assert_eq!(names(), first);
    d.write("find.reed", &app("two"));
    assert_eq!(build().0, 0);
    assert!(names().len() == 4 && names().contains(&first[2]));
    // A script that somebody wrote stays, and so does a name that would leave the text.
    d.write("parts/find.js", "// mine");
    let (code, out) = build();
    assert!(code == 1 && out.contains("was not made by reed") && d.read("parts/find.js") == "// mine", "{out}");
    d.write("a'b.reed", &app("x"));
    let (code, _, err) = reed(&d.0, &["build", "--part", "--out=other", "a'b.reed"], "");
    assert!(code == 1 && err.contains("cannot be the name of a part"), "{err}");
}

#[test]
fn new_project_runs_tests_and_is_formatted() {
    let d = Dir::new("new");
    assert_eq!(reed(&d.0, &["new", "my-app"], "").0, 0);
    let app = d.0.join("my-app");
    assert_eq!(reed(&app, &["run"], ""), (0, "Hello, world!\n".into(), String::new()));
    let (code, out, _) = reed(&app, &["test"], "");
    assert_eq!(code, 0);
    assert!(out.contains("1 passed, 0 failed"), "{out}");
    assert_eq!(reed(&app, &["fmt", "--check"], "").0, 0);
    assert_eq!(reed(&app, &["check"], "").0, 0);
    // Also from a folder inside the project.
    assert_eq!(reed(&app.join("src"), &["run"], "").1, "Hello, world!\n");
    assert_eq!(reed(&d.0, &["new", "my-app"], "").0, 1);
    for bad in ["My App", "../x", "", "con", "com1", "1a"] {
        assert_eq!(reed(&d.0, &["new", bad], "").0, 2, "{bad}");
    }
}

#[test]
fn modules() {
    let d = Dir::new("modules");
    d.write("main.reed", "import shapes\nimport util.text\n\nlet s = shapes.Square.of(2)\nprint(s.area())\nprint(text.shout(\"hi\"))\nprint(shapes.unit)\nprint(shapes.Kind.Round)\n");
    d.write("shapes.reed", "import util.text\npub enum Kind { Round }\npub const unit = \"cm\"\npub struct Square {\n    side: Int\n    pub fn of(side: Int) -> Square { Square { side: side } }\n    pub fn area(self) -> Int { self.side * self.side }\n    fn secret(self) -> Str { text.shout(\"x\") }\n}\nfn hidden() { }\n");
    d.write("util/text.reed", "import shapes\npub fn shout(s: Str) -> Str { s.upper() + shapes.unit }\n");
    let (code, out, err) = reed(&d.0, &["run", "main.reed"], "");
    assert_eq!((code, out.as_str()), (0, "4\nHIcm\ncm\nKind.Round\n"), "{err}");
    let fails = |text: &str, want: &str| {
        d.write("bad.reed", text);
        let (code, _, err) = reed(&d.0, &["check", "bad.reed"], "");
        assert!(code == 1 && err.contains(want), "{text}: {err}");
    };
    fails("import shapes\nshapes.hidden()", "private to module");
    fails("import shapes\nprint(shapes.Square.of(1).side)", "is private");
    fails("import shapes\nprint(shapes.Square.of(1).secret())", "is private");
    fails("import shapes\nlet s = shapes.Square { side: 1 }", "private fields");
    fails("import nothing\n", "cannot find");
    fails("import Shapes\n", "must start with a lowercase letter");
    fails("import shapes\nimport util.shapes\n", "cannot find");
    d.write("util/shapes.reed", "");
    fails("import shapes\nimport util.shapes\n", "both called `shapes`");
    d.write("effects.reed", "print(1)\n");
    fails("import effects\n", "cannot run statements at the top level");
    // Exact spelling matters, also on systems that ignore case.
    d.write("lower.reed", "");
    fails("import loweR\n", "cannot find");
}

#[test]
fn file_permissions_cannot_be_escaped() {
    let d = Dir::new("perms");
    d.write("ok/a.txt", "inside");
    d.write("secret.txt", "outside");
    d.write("read.reed", "import std.env\nimport std.fs\nprint(fs.read_text(env.args()[0])?)\n");
    d.write("write.reed", "import std.env\nimport std.fs\nfs.write_text(env.args()[0], \"new\")?\n");
    let run = |args: &[&str]| reed(&d.0, args, "");
    assert_eq!(run(&["run", "read.reed", "ok/a.txt"]).0, 101);
    assert_eq!(run(&["run", "--allow-read=ok", "read.reed", "ok/a.txt"]).1, "inside\n");
    assert_eq!(run(&["run", "--allow-read", "read.reed", "secret.txt"]).1, "outside\n");
    let absolute = d.0.join("secret.txt").display().to_string();
    for p in ["secret.txt", "ok/../secret.txt", "./ok/./../secret.txt", "ok/missing/../../secret.txt", &absolute] {
        let (code, out, _) = run(&["run", "--allow-read=ok", "read.reed", p]);
        assert!(code != 0 && !out.contains("outside"), "{p}");
    }
    // Reading does not imply writing.
    assert_eq!(run(&["run", "--allow-read", "write.reed", "ok/b.txt"]).0, 101);
    assert_eq!(run(&["run", "--allow-write=ok", "write.reed", "ok/b.txt"]).0, 0);
    assert_eq!(d.read("ok/b.txt"), "new");
    for p in ["secret.txt", "ok/../secret.txt", "ok/no/../../secret.txt", "new.txt"] {
        assert_ne!(run(&["run", "--allow-write=ok", "write.reed", p]).0, 0, "{p}");
    }
    assert_eq!(d.read("secret.txt"), "outside");
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("../secret.txt", d.0.join("ok/link")).unwrap();
        std::os::unix::fs::symlink("../created.txt", d.0.join("ok/dangling")).unwrap();
        assert_eq!(run(&["run", "--allow-read=ok", "read.reed", "ok/link"]).0, 101);
        assert_eq!(run(&["run", "--allow-write=ok", "write.reed", "ok/link"]).0, 101);
        assert_eq!(run(&["run", "--allow-write=ok", "write.reed", "ok/dangling"]).0, 101);
        assert!(!d.0.join("created.txt").exists());
        assert_eq!(d.read("secret.txt"), "outside");
    }
    // Options after the file belong to the program.
    let (_, _, err) = run(&["run", "read.reed", "--allow-read"]);
    assert!(err.contains("not allowed"), "{err}");
}

#[test]
fn manifest_permissions_and_errors() {
    let d = Dir::new("manifest");
    d.write("src/main.reed", "import std.fs\nprint(fs.read_text(\"data/x\")?)\nprint(fs.exists(\"reed.toml\"))\n");
    d.write("data/x", "X");
    d.write("reed.toml", "name = \"a\"\nallow = [\"read=data\"]\n");
    let (code, out, err) = reed(&d.0, &["run"], "");
    assert_eq!((code, out.as_str()), (101, "X\n"), "{err}");
    for (bad, want) in [
        ("", "needs a line"),
        ("name = a", "double quotes"),
        ("name = \"a\"\n[other]", "the only section"),
        ("nam = \"a\"", "unknown key"),
        ("name = \"a\"\nallow = [\"all\"]", "unknown permission"),
    ] {
        d.write("reed.toml", bad);
        let (code, _, err) = reed(&d.0, &["run"], "");
        assert!(code == 1 && err.contains(want), "{bad}: {err}");
    }
}

#[test]
fn file_errors_are_values() {
    let d = Dir::new("fserr");
    d.write("a.reed", "import std.fs\nfor r in [fs.read_text(\"nope\"), fs.read_text(\"bin\")] {\n    match r { ok(_) => print(\"ok\"), err(e) => print(e.message) }\n}\nfs.create_dir(\"x/y\")?\nfs.write_text(\"x/y/f\", \"1\")?\nfs.append_text(\"x/y/f\", \"2\")?\nprint(fs.read_text(\"x/y/f\")?)\nprint(fs.list_dir(\"x/y\")?)\nfs.remove_file(\"x/y/f\")?\nprint(fs.exists(\"x/y/f\"))\nprint(fs.read_text(\"x/y/f\")?)\n");
    std::fs::write(d.0.join("bin"), [0xff, 0xfe]).unwrap();
    let (code, out, err) = reed(&d.0, &["run", "--allow-read", "--allow-write", "a.reed"], "");
    assert_eq!(out, "cannot read \"nope\": it does not exist\ncannot read \"bin\": it is not valid UTF-8 text\n12\n[\"f\"]\nfalse\n");
    assert_eq!((code, err.as_str()), (1, "error: cannot read \"x/y/f\": it does not exist\n"));
}

#[test]
fn input_and_arguments() {
    let d = Dir::new("input");
    d.write("a.reed", "import std.env\nwhile let some(line) = input(\"\") { print(\"<{line}>\") }\nprint(env.args())\n");
    let (_, out, _) = reed(&d.0, &["run", "a.reed", "x", "--y"], "one\r\ntwo\n\nlast");
    assert_eq!(out, "<one>\n<two>\n<>\n<last>\n[\"x\", \"--y\"]\n");
}

#[test]
fn failing_tests_fail_the_command() {
    let d = Dir::new("failtest");
    d.write("a.reed", "test \"good\" { assert(true) }\ntest \"bad\" {\n    print(\"seen\")\n    assert_eq(1, 2)\n}\ntest \"error\" { _ = \"x\".to_int().or_fail(\"oops\")? }\n");
    let (code, out, _) = reed(&d.0, &["test", "a.reed"], "");
    assert_eq!(code, 1);
    for s in ["ok    good", "FAIL  bad", "seen", "actual:   [1]", "a.reed:4:5", "FAIL  error", "oops", "1 passed, 2 failed"] {
        assert!(out.contains(s), "missing {s} in:\n{out}");
    }
    d.write("b.reed", "let x: Int = \"a\"");
    assert_eq!(reed(&d.0, &["test", "b.reed"], "").0, 1);
    assert_eq!(reed(&d.0, &["run", "b.reed"], "").0, 1);
}

#[test]
fn formatting() {
    let d = Dir::new("fmt");
    let ugly = "\n\nfn  f( a:Int,b :Int )->Int{\n// note\nif a<b{\nreturn -a+b   // tail\n}\n\n\n\n  let x=[1,\n2,]\nx\n.len( )+a*-1\n}\n\nlet m:Map[Str,Int]=[ : ]\nprint( f(1,2) )\nprint(m)\nprint([1,2][0]??3)\r\n".replace("??3", "");
    d.write("a.reed", &ugly);
    assert_eq!(reed(&d.0, &["fmt", "--check", "a.reed"], "").0, 1);
    assert_eq!(d.read("a.reed"), ugly);
    assert_eq!(reed(&d.0, &["fmt", "a.reed"], "").0, 0);
    let want = "fn f(a: Int, b: Int) -> Int {\n    // note\n    if a < b {\n        return -a + b // tail\n    }\n\n    let x = [1,\n        2,]\n    x\n        .len() + a * -1\n}\n\nlet m: Map[Str, Int] = [:]\nprint(f(1, 2))\nprint(m)\nprint([1, 2][0])\n";
    assert_eq!(d.read("a.reed"), want);
    assert_eq!(reed(&d.0, &["fmt", "--check", "a.reed"], "").0, 0);
    // Files without a final line break, with and without a comment there.
    for (from, to) in [("print( 1 )", "print(1)\n"), ("print(1) // x", "print(1) // x\n"), ("print(1)\n// x", "print(1)\n// x\n")] {
        d.write("c.reed", from);
        assert_eq!(reed(&d.0, &["fmt", "c.reed"], "").0, 0, "{from}");
        assert_eq!(d.read("c.reed"), to);
    }
    // A file with a mistake is reported and left alone.
    d.write("b.reed", "let x  = (");
    assert_eq!(reed(&d.0, &["fmt", "b.reed"], "").0, 1);
    assert_eq!(d.read("b.reed"), "let x  = (");
}

#[test]
fn prompt() {
    let d = Dir::new("repl");
    let input = "let x = 20\nx + 1\n\"a\"\nvar xs = [1]\nxs.push(x)\nxs\nfn f(n: Int) -> Int {\nn * x2()\n}\nfn x2() -> Int { 2 }\nfn f(n: Int) -> Int {\n  n * 2\n}\nf(x)\nlet g = fn(n: Int) { n + x }\nfn unrelated() -> Int { 1 }\nenum E { A\nB(Int) }\nlet e = E.B(1)\nimport std.math\ng(1)\ne\nxs[9]\nxs.pop()\nxs\nnope\n_ = xs.push(xs[5])\nxs\nlet x = 5\nx\nmath.gcd(4, 6)\n:reset\nx\n";
    let (code, out, err) = reed(&d.0, &["repl"], input);
    assert_eq!(code, 0);
    assert_eq!(out, "21\n\"a\"\n[1, 20]\n40\n21\nE.B(1)\nsome(20)\n[1]\n[1]\n5\n2\n", "{err}");
    assert!(err.contains("index 9 is out of range") && err.contains("unknown name `nope`") && err.contains("unknown name `x2`"), "{err}");
}

#[test]
fn build_makes_one_file_with_all_modules() {
    let d = Dir::new("build");
    d.write("app.reed", "import lib.words\nimport std.web\nweb.run(0, fn(_n: Int) { web.text(words.greet()) }, fn(n, _m: Int) { n })\n");
    d.write("lib/words.reed", "pub fn greet() -> Str { \"</script><b>\" }\n");
    assert_eq!(reed(&d.0, &["build", "app.reed"], "").0, 0);
    let page = d.read("app.html");
    assert!(page.contains("<title>app</title>") && !page.contains("@@") && !page.contains("</script><b>"));
    // A program with a mistake makes no page.
    d.write("bad.reed", "let x: Int = \"a\"");
    assert_eq!(reed(&d.0, &["build", "bad.reed"], "").0, 1);
    assert!(!d.0.join("bad.html").exists());
    // In a project the page goes to dist.
    assert_eq!(reed(&d.0, &["new", "site"], "").0, 0);
    assert_eq!(reed(&d.0.join("site"), &["build"], "").0, 0);
    assert!(d.read("site/dist/index.html").contains("<title>site</title>"));
    assert_eq!(reed(&d.0, &["playground"], "").0, 0);
    assert!(!d.read("playground.html").contains("\"@@WASM"));
    // Run in a terminal, a browser app explains itself.
    let (code, _, err) = reed(&d.0, &["run", "app.reed"], "");
    assert!(code == 101 && err.contains("reed build"), "{err}");
}

#[test]
fn usage_errors() {
    let d = Dir::new("usage");
    assert_eq!(reed(&d.0, &[], "").0, 0);
    assert!(reed(&d.0, &["version"], "").1.starts_with("SoftReed "));
    assert_eq!(reed(&d.0, &["dance"], "").0, 2);
    assert_eq!(reed(&d.0, &["run"], "").0, 2);
    assert_eq!(reed(&d.0, &["run", "--allow-everything", "x.reed"], "").0, 2);
    assert_eq!(reed(&d.0, &["run", "missing.reed"], "").0, 1);
    d.write("lib.reed", "pub fn f() { }\n");
    assert!(reed(&d.0, &["run", "lib.reed"], "").2.contains("no `fn main()`"));
}

#[test]
fn examples_run() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut n = 0;
    for f in std::fs::read_dir(root.join("examples")).unwrap() {
        let p = f.unwrap().path();
        if p.is_dir() {
            continue; // examples/web: see tests/web.rs
        }
        let (code, out, err) = reed(root, &["run", "--allow-read", p.to_str().unwrap()], "");
        assert!(code == 0 && !out.is_empty() && err.is_empty(), "{}: {code} {err}", p.display());
        n += 1;
    }
    assert!(n >= 2);
}

#[test]
fn library_tests_pass() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for dir in ["tests/reed", "examples"] {
        let (code, out, err) = reed(root, &["test", dir], "");
        assert_eq!(code, 0, "{out}{err}");
    }
}

#[test]
fn every_template_works() {
    let d = Dir::new("templates");
    for kind in ["--cli", "--lib", "--web", "--api", "--full", "--ai", "--files"] {
        let name = kind.trim_start_matches('-');
        assert_eq!(reed(&d.0, &["new", name, kind], "").0, 0);
        let app = d.0.join(name);
        for args in [&["check"][..], &["test"], &["lint"], &["fmt", "--check"]] {
            let (code, out, err) = reed(&app, args, "");
            assert_eq!(code, 0, "{kind} {args:?} {out}{err}");
            assert!(args != ["test"] || !out.contains("0 passed"), "{kind} has no tests");
        }
        assert!(!d.read(&format!("{name}/reed.toml")).contains("NAME"), "{kind}");
        if app.join("web").exists() {
            let build = ["build", "web/app.reed", "--allow-net=self", "--out=public/index.html"];
            assert_eq!(reed(&app, &build, "").0, 0, "{kind}");
            assert!(d.read(&format!("{name}/.gitignore")).contains(".env"));
        }
    }
    assert_eq!(reed(&d.0.join("web"), &["build"], "").0, 0);
    let page = d.read("web/dist/index.html");
    assert!(page.contains("connect-src 'none'") && !page.contains("@@CONNECT@@"));
    // The option may also come first.
    assert_eq!(reed(&d.0, &["new", "--web", "web-2"], "").0, 0);
    let (code, out, err) = reed(&d.0.join("files"), &["run", "shops", "report.md"], "");
    assert!(code == 0 && out.contains("read 2 files") && d.read("files/report.md").contains("## By month"), "{out}{err}");
    let (code, out, _) = reed(&d.0.join("cli"), &["run", "top", "3", "README.md"], "");
    assert!(code == 0 && out.lines().count() == 3, "{out}");
    let (code, _, err) = reed(&d.0.join("cli"), &["run", "fly"], "");
    assert!(code == 1 && err.contains("unknown command \"fly\""), "{err}");
}

/// A computer of its own: `reed` with other folders for the installation.
fn at_home(home: &Path, program: &Path, args: &[&str]) -> (i32, String) {
    let bin = place(home);
    let mut path = vec![bin];
    path.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap()));
    let mut c = Command::new(program);
    for v in ["XDG_BIN_HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME", "REED_CACHE"] {
        c.env_remove(v);
    }
    let local = home.join("local");
    c.args(args).envs([("HOME", home), ("USERPROFILE", home), ("LOCALAPPDATA", &local)]).env("PATH", std::env::join_paths(path).unwrap());
    let o = c.current_dir(home).stdin(Stdio::null()).output().unwrap();
    (o.status.code().unwrap_or(-1), String::from_utf8(o.stdout).unwrap() + &String::from_utf8(o.stderr).unwrap())
}

fn place(home: &Path) -> PathBuf {
    if cfg!(windows) {
        home.join("local/Programs/SoftReed")
    } else {
        home.join(".local/bin")
    }
}

/// A package with one program, as the releases have it.
fn package(dir: &Path, version: &str, program: &[u8]) {
    std::fs::create_dir_all(dir).unwrap();
    let name = format!("reed{}", std::env::consts::EXE_SUFFIX);
    std::fs::write(dir.join(&name), program).unwrap();
    #[cfg(unix)]
    std::fs::set_permissions(dir.join(&name), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let hash = <sha2::Sha256 as sha2::Digest>::digest(program).iter().map(|b| format!("{b:02x}")).collect::<String>();
    let channel = if version.contains('-') { "preview" } else { "stable" };
    let list = format!("softreed-releases 1\n{channel} {version} {}-{} {hash} {name}\n", std::env::consts::OS, std::env::consts::ARCH);
    std::fs::write(dir.join("releases.txt"), list).unwrap();
}

#[test]
fn installing_and_the_doctor() {
    let d = Dir::new("install");
    let version = env!("CARGO_PKG_VERSION");
    let new = d.0.join("package");
    package(&new, version, &std::fs::read(env!("CARGO_BIN_EXE_reed")).unwrap());
    let from = new.to_str().unwrap();
    let program = new.join(format!("reed{}", std::env::consts::EXE_SUFFIX));
    let to = format!("--into={}", place(&d.0).display());
    let (code, out) = at_home(&d.0, &program, &["upgrade", from, &to]);
    assert!(code == 0 && out.contains(&format!("installed SoftReed {version}")), "{out}");
    let installed = place(&d.0).join(program.file_name().unwrap());
    // A project with a key in it: the report must not show it, nor the name of the person.
    d.write("reed.toml", "name = \"x\"\nversion = \"0.1.0\"\nallow = [\"net=secret.example.com\"]\n");
    d.write("src/main.reed", "print(1)");
    d.write(".env", "KEY=do-not-show");
    let (code, out) = at_home(&d.0, &installed, &["doctor"]);
    assert_eq!(code, 0, "{out}");
    for want in [
        "installed for this account",
        "is the one that was installed",
        "a terminal starts ~",
        "library: work",
        "may use: net",
        ".gitignore does not name it",
    ] {
        assert!(out.contains(want), "{want}\n{out}");
    }
    for never in ["do-not-show", "secret.example.com", d.0.to_str().unwrap()] {
        assert!(!out.contains(never), "{never}\n{out}");
    }
    // Again: nothing is newer. A changed file is refused before anything happens.
    assert!(at_home(&d.0, &installed, &["upgrade", from]).1.contains("is not newer"));
    package(&new, "99.0.0", b"something else");
    let list = d.read("package/releases.txt");
    d.write("package/releases.txt", &list.replace(&list.split_whitespace().nth(5).unwrap()[..8], "00000000"));
    let (code, out) = at_home(&d.0, &installed, &["upgrade", from, "--yes"]);
    assert!(code == 1 && out.contains("SHA-256"), "{out}");
    // The right SHA-256, but it does not start.
    package(&new, "99.0.0", b"something else");
    assert!(at_home(&d.0, &installed, &["upgrade", from, "--check"]).1.contains("99.0.0 is there"));
    let (code, out) = at_home(&d.0, &installed, &["upgrade", from]);
    assert!(code == 1 && out.contains("add --yes"), "nobody was asked: {out}");
    let (code, out) = at_home(&d.0, &installed, &["upgrade", from, "--yes"]);
    assert!(code == 1 && out.contains("Nothing has changed"), "{out}");
    assert!(at_home(&d.0, &installed, &["version"]).1.contains(version));
    // Somebody changes the program afterwards.
    let mut data = std::fs::read(&installed).unwrap();
    data.push(0);
    std::fs::remove_file(&installed).unwrap();
    std::fs::write(&installed, data).unwrap();
    #[cfg(unix)]
    std::fs::set_permissions(&installed, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let (code, out) = at_home(&d.0, &installed, &["doctor"]);
    assert!(code == 1 && out.contains("has changed since"), "{out}");
}

/// Programs that only say another version, so only where scripts are programs.
#[cfg(unix)]
#[test]
fn upgrading_and_going_back() {
    let d = Dir::new("upgrade");
    let say = |v: &str, more: &str| {
        format!(
            "#!/bin/sh\nif [ \"$1\" = version ]; then echo \"SoftReed {v}\"; exit; fi\n{more}\nexec {} \"$@\"\n",
            env!("CARGO_BIN_EXE_reed")
        )
    };
    let exe = Path::new(env!("CARGO_BIN_EXE_reed"));
    let into = format!("--into={}", place(&d.0).display());
    let install = |v: &str, more: &str| {
        let dir = d.0.join(format!("p{v}"));
        package(&dir, v, say(v, more).as_bytes());
        at_home(&d.0, exe, &["upgrade", dir.to_str().unwrap(), &into])
    };
    let now = || at_home(&d.0, &place(&d.0).join("reed"), &["version"]).1;
    d.write("my-app/src/main.reed", "print(1)");
    assert_eq!(install("1.0.0", "").0, 0);
    let (code, out) = install("1.1.0", "");
    assert!(code == 0 && out.contains("before: 1.0.0"), "{out}");
    assert_eq!(now(), "SoftReed 1.1.0\n");
    let (code, out) = at_home(&d.0, exe, &["upgrade", "--back", &into]);
    assert!(code == 0 && out.contains("now 1.0.0"), "{out}");
    assert_eq!(now(), "SoftReed 1.0.0\n");
    assert_eq!(at_home(&d.0, exe, &["upgrade", "--back", &into]).0, 0);
    assert_eq!(now(), "SoftReed 1.1.0\n");
    assert_eq!(at_home(&d.0, exe, &["upgrade", "--to=1.0.0", &into]).0, 0);
    let (code, out) = at_home(&d.0, exe, &["upgrade", "--to=7.0.0", &into]);
    assert!(code == 1 && out.contains("there are: 1.0.0, 1.1.0"), "{out}");
    // It starts, but cannot do its work: found before anything is replaced.
    let (code, out) = install("1.2.0", "if [ \"$1\" = test ]; then echo broken; exit 1; fi");
    assert!(code == 1 && out.contains("Nothing has changed") && out.contains("broken"), "{out}");
    // It works where it was tried, but not where it is put: the old one comes back.
    let (code, out) = install("1.3.0", "").clone();
    assert_eq!(code, 0, "{out}");
    let bad = format!("#!/bin/sh\ncase \"$0\" in *.local/bin*) exit 1;; esac\n{}", say("1.4.0", "").split_once('\n').unwrap().1);
    package(&d.0.join("bad"), "1.4.0", bad.as_bytes());
    let (code, out) = at_home(&d.0, exe, &["upgrade", d.0.join("bad").to_str().unwrap(), &into]);
    assert!(code == 1 && out.contains("Nothing has changed"), "{out}");
    assert_eq!(now(), "SoftReed 1.3.0\n");
    let left: Vec<_> = std::fs::read_dir(place(&d.0)).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(left, ["reed"]);
    assert_eq!(d.read("my-app/src/main.reed"), "print(1)");
    // From a server on this computer.
    let web = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/pick", web.local_addr().unwrap());
    package(&d.0.join("pick"), "2.0.0", say("2.0.0", "").as_bytes());
    let root = d.0.clone();
    std::thread::spawn(move || {
        for s in web.incoming() {
            let mut s = s.unwrap();
            let mut head = [0; 2000];
            let n = std::io::Read::read(&mut s, &mut head).unwrap();
            let file = String::from_utf8_lossy(&head[..n]).split(' ').nth(1).unwrap()[1..].to_string();
            let body = std::fs::read(root.join(file)).unwrap();
            write!(s, "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", body.len()).unwrap();
            s.write_all(&body).unwrap();
        }
    });
    assert!(at_home(&d.0, exe, &["upgrade", &address, "--check"]).1.contains("2.0.0 is there (installed: 1.3.0)"));
    let (code, out) = at_home(&d.0, exe, &["upgrade", &address, &into]);
    assert!(code == 0 && now() == "SoftReed 2.0.0\n", "{out}");
    let (code, out) = at_home(&d.0, exe, &["upgrade", "http://example.com/x", "--check"]);
    assert!(code == 1 && out.contains("https://"), "{out}");
}

#[test]
fn the_extension_can_be_written() {
    let d = Dir::new("vsix");
    assert_eq!(reed(&d.0, &["vscode", "--out=x.vsix"], "").0, 0);
    let data = std::fs::read(d.0.join("x.vsix")).unwrap();
    assert!(data.starts_with(b"PK\x03\x04") && data.windows(22).any(|w| w == b"extension.vsixmanifest"));
}

#[test]
fn packages_from_folders() {
    let dir = Dir::new("packages");
    for (f, t) in [
        ("app/reed.toml", "name = \"app\"\n[dependencies]\nshapes = \"../shapes\"\n"),
        (
            "app/src/main.reed",
            "import shapes\nimport shapes.round\nimport colors\nprint(\"{shapes.square(3)} {round.circle(1)} {colors.name()}\")\n",
        ),
        ("app/src/colors.reed", "pub fn name() -> Str { \"mine\" }\n"),
        ("app/tests/a.reed", "import shapes\ntest \"t\" { assert_eq(shapes.square(2), 4) }\n"),
        ("shapes/reed.toml", "name = \"shapes\"\n[dependencies]\ncolors = \"../colors\"\n"),
        ("shapes/src/lib.reed", "import round\npub fn square(n: Int) -> Int { n * n * round.one }\n"),
        ("shapes/src/round.reed", "import colors\npub const one = 1\npub fn circle(r: Int) -> Str { \"{r} {colors.name()}\" }\n"),
        ("colors/reed.toml", "name = \"colors\"\n"),
        ("colors/src/lib.reed", "pub fn name() -> Str { \"theirs\" }\n"),
    ] {
        let p = dir.0.join(f);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, t).unwrap();
    }
    let app = dir.0.join("app");
    let run = |args: &[&str]| reed(&app, args, "");
    let (code, out, err) = run(&["run"]);
    assert_eq!((code, out.as_str()), (0, "9 1 theirs mine\n"), "{err}");
    assert_eq!(run(&["test"]).0, 0);
    // The page carries the packages with it.
    assert_eq!(run(&["build"]).0, 0);
    let bad = |toml: &str, main: &str, want: &str| {
        std::fs::write(app.join("reed.toml"), toml).unwrap();
        std::fs::write(app.join("src/main.reed"), main).unwrap();
        let (code, _, err) = run(&["run"]);
        assert!(code == 1 && err.contains(want), "expected {want}: {err}");
    };
    let good = "name = \"app\"\n[dependencies]\nshapes = \"../shapes\"\n";
    bad(good, "import shapes.nope", "the package `shapes` has no module `shapes.nope`");
    bad(good, "import theirs", "cannot find");
    bad("name = \"app\"\n[dependencies]\nshapes = \"../none\"\n", "import shapes", "there is no reed.toml");
    bad("name = \"app\"\n[dependencies]\nshapes = \"https://x.example/a\"\n", "import shapes", "run `reed add https://x.example/a`");
    bad("name = \"app\"\n[dependencies]\nstd = \"../a\"\n", "import shapes", "not a package name");
}

#[test]
fn the_debugger_stops_and_shows_values() {
    let dir = Dir::new("debug");
    std::fs::write(
        dir.0.join("d.reed"),
        "fn double(n: Int) -> Int {\n    let twice = n * 2\n    twice\n}\nlet a = double(4)\nlet b = \"x{a}\"\nprint(b)\n",
    )
    .unwrap();
    let (code, out, err) = reed(&dir.0, &["run", "--break=3", "d.reed"], "v\nw\no\na\nn\nb\nc\n");
    assert_eq!((code, out.as_str()), (0, "x8\n"), "{err}");
    for want in [
        "d.reed:3:5\n    3 |     twice",
        "  n = 4\n  twice = 8\n",
        "at d.reed:3:5 in double\n  at d.reed:5:9 in the script",
        "    6 | let b",
        "  a = 8",
        "    7 | print(b)",
        "  b = \"x8\"",
    ] {
        assert!(err.contains(want), "missing {want}:\n{err}");
    }
    let (code, out, err) = reed(&dir.0, &["run", "--debug", "d.reed"], "s\n\nq\n");
    assert!(
        code == 1 && out.is_empty() && err.contains("5 | let a") && err.contains("2 |     let twice") && err.contains("3 |     twice"),
        "{err}"
    );
    assert!(reed(&dir.0, &["run", "--break=99", "d.reed"], "").2.contains("there is no statement"));
}

#[test]
fn the_library_documentation_is_fresh() {
    let (_, out, _) = reed(&std::env::temp_dir(), &["doc", "--std"], "");
    let have = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/library.md")).unwrap();
    assert!(have.replace("\r\n", "\n") == out, "run: reed doc --std > docs/library.md");
}

#[test]
fn a_page_made_by_hand_is_not_replaced() {
    let d = Dir::new("replace");
    d.write("index.reed", "print(1)\n");
    d.write("index.html", "<h1>my own page</h1>");
    let (code, _, err) = reed(&d.0, &["build", "index.reed"], "");
    assert!(code == 1 && err.contains("was not made by reed"), "{err}");
    assert_eq!(d.read("index.html"), "<h1>my own page</h1>");
    // Its own pages it does replace, and the same program always makes the same page.
    assert_eq!(reed(&d.0, &["build", "index.reed", "--out=a.html"], "").0, 0);
    let first = d.read("a.html");
    assert_eq!(reed(&d.0, &["build", "index.reed", "--out=a.html"], "").0, 0);
    assert_eq!(d.read("a.html"), first);
    assert_eq!(reed(&d.0, &["playground"], "").0, 0);
    assert_eq!(reed(&d.0, &["playground"], "").0, 0);
}

#[test]
fn files_from_windows_keep_their_line_ends() {
    let d = Dir::new("crlf");
    d.write("a.reed", "print( 1 )\r\nprint(2)\r\n");
    assert_eq!(reed(&d.0, &["fmt", "a.reed"], "").0, 0);
    assert_eq!(d.read("a.reed"), "print(1)\r\nprint(2)\r\n");
    assert_eq!(reed(&d.0, &["fmt", "--check", "a.reed"], "").0, 0);
}

#[test]
fn a_typing_mistake_gets_a_short_answer() {
    let (code, _, err) = reed(&std::env::temp_dir(), &["buld", "x.reed"], "");
    assert_eq!(
        (code, err.as_str()),
        (2, "error: unknown command `buld`; did you mean `build`?\n  `reed help` lists every command and option\n")
    );
}

/// A Git repository with these files; returns its address and commit.
fn repository(d: &Dir, name: &str, files: &[(&str, &str)]) -> (String, String) {
    tagged(d, name, files, None)
}
fn tagged(d: &Dir, name: &str, files: &[(&str, &str)], tag: Option<&str>) -> (String, String) {
    for (f, text) in files {
        d.write(&format!("{name}/{f}"), text);
    }
    let dir = d.0.join(name);
    let git = |args: &[&str]| {
        let mut c = Command::new("git");
        c.arg("-C").arg(&dir).args(["-c", "user.name=t", "-c", "user.email=t@localhost", "-c", "core.autocrlf=false"]).args(args);
        let o = c.output().expect("these tests need git");
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        String::from_utf8(o.stdout).unwrap().trim().to_string()
    };
    git(&["init", "--quiet"]);
    git(&["add", "-A"]);
    git(&["commit", "--quiet", "--allow-empty", "-m", "x"]);
    if let Some(t) = tag {
        git(&["tag", "-a", t, "-m", t]);
    }
    let path = dir.canonicalize().unwrap().display().to_string().replace('\\', "/").replace("//?/", "");
    (format!("file://{}{path}", if path.starts_with('/') { "" } else { "/" }), git(&["rev-parse", "HEAD"]))
}

#[test]
fn packages_from_git() {
    let d = Dir::new("git-packages");
    let (base, _) = repository(&d, "base", &[("reed.toml", "name = \"base\"\n"), ("src/lib.reed", "pub fn two() -> Int { 2 }\n")]);
    assert_eq!(reed(&d.0, &["new", "shapes"], "").0, 0);
    let (code, _, err) = reed(&d.0.join("shapes"), &["add", &base], "");
    assert_eq!((code, err.as_str()), (0, ""));
    d.write("shapes/src/lib.reed", "import base\n/// Doubles.\npub fn double(n: Int) -> Int { n * base.two() }\n");
    d.write("shapes/install.sh", "touch /tmp/reed-must-not-run\n");
    #[cfg(unix)]
    std::os::unix::fs::symlink("/etc/passwd", d.0.join("shapes/src/secret.reed")).unwrap();
    let (shapes, first) = repository(&d, "shapes", &[]);
    let tag = Command::new("git").arg("-C").arg(d.0.join("shapes")).args(["tag", "v1"]).status().unwrap();
    assert!(tag.success());

    assert_eq!(reed(&d.0, &["new", "app"], "").0, 0);
    let app = d.0.join("app");
    let (code, out, err) = reed(&app, &["add", &shapes, "--at=v1", "--as=shapes"], "");
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(out.contains("import shapes"), "{out}");
    d.write("app/src/main.reed", "import shapes\nprint(shapes.double(21))\n");
    assert_eq!(reed(&app, &["run"], ""), (0, "42\n".into(), String::new()));
    let lock = d.read("app/reed.lock");
    // The package of the package is locked too.
    assert!(lock.contains(&first) && lock.contains(&base), "{lock}");
    let store = app.join(".reed/packages").join(&first);
    assert!(store.join("src/lib.reed").is_file());
    assert!(!store.join("install.sh").exists() && !store.join("src/secret.reed").exists());

    // A new commit upstream changes nothing here, also not after a fresh download.
    d.write("shapes/src/lib.reed", "pub fn double(n: Int) -> Int { 0 }\n");
    repository(&d, "shapes", &[]);
    std::fs::remove_dir_all(app.join(".reed")).unwrap();
    let (code, _, err) = reed(&app, &["run"], "");
    assert!(code == 1 && err.contains("run `reed fetch`"), "{err}");
    let (code, out, err) = reed(&app, &["fetch"], "");
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(out.contains("shapes  ") && out.contains("base  "), "{out}");
    assert_eq!(d.read("app/reed.lock"), lock);
    assert_eq!(reed(&app, &["run"], "").1, "42\n");
    assert_eq!(reed(&app, &["fetch"], "").1, "all packages are here\n");

    // Changed files are noticed: in the copy here, and against the lock file.
    d.write(&format!("app/.reed/packages/{first}/src/lib.reed"), "pub fn double(n: Int) -> Int { 666 }\n");
    let (code, _, err) = reed(&app, &["run"], "");
    assert!(code == 1 && err.contains("are not the ones in reed.lock"), "{err}");
    let hash = lock.lines().find(|l| l.starts_with(&first)).unwrap().split(' ').nth(1).unwrap().to_string();
    d.write("app/reed.lock", &lock.replace(&hash, &"0".repeat(64)));
    let (code, _, err) = reed(&app, &["fetch"], "");
    assert!(code == 1 && err.contains("Somebody changed them"), "{err}");
    d.write("app/reed.lock", &lock);
    assert_eq!(reed(&app, &["fetch"], "").0, 0);
    assert_eq!(reed(&app, &["run"], "").1, "42\n");

    // Mistakes leave the project as it was.
    let toml = d.read("app/reed.toml");
    for (args, want) in [
        (vec!["add", "ext::sh -c id"], "neither a folder"),
        (vec!["add", &shapes, "--at=v9"], "no version, tag or branch `v9`"),
        (vec!["add", "file:///no/such/place"], "cannot reach"),
        (vec!["remove", "nothing"], "no package `nothing`"),
        (vec!["add", &shapes, "--as=Bad Name"], "is not a package name"),
    ] {
        let (code, _, err) = reed(&app, &args, "");
        assert!(code == 1 && err.contains(want), "{args:?}: {err}");
        assert_eq!(d.read("app/reed.toml"), toml);
    }
    assert_eq!(reed(&app, &["add", "../base", "--as=near"], "").0, 0);
    assert!(d.read("app/reed.toml").contains("near = \"../base\""));
    assert_eq!(reed(&app, &["remove", "shapes"], "").0, 0);
    assert!(!d.read("app/reed.toml").contains("shapes"));
    assert!(!d.read("app/reed.lock").contains(&first));
    // A manifest that somebody else wrote cannot reach other kinds of addresses.
    d.write("app/reed.toml", &format!("name = \"a\"\n[dependencies]\nx = {{ git = \"ext::sh\", rev = \"{first}\" }}\n"));
    assert!(reed(&app, &["fetch"], "").2.contains("an address starts with"));
    d.write("app/reed.toml", "name = \"a\"\n[dependencies]\nx = { git = \"https://example.com/x\", rev = \"main\" }\n");
    assert!(reed(&app, &["run"], "").2.contains("full commit"));
}

#[test]
fn lint_finds_risks_and_leftovers() {
    let d = Dir::new("lint");
    d.write(
        "bad.reed",
        r#"import std.json
import std.server
import std.sqlite

const api_key = "abcdef123456"

fn find(db: sqlite.Db, name: Str) -> Result[Int] { ok(db.query("SELECT 1 FROM t WHERE n = '{name}'", [])?.len()) }
fn show(name: Str) -> server.Response { server.html("<p>{name}</p>").with_cookie("a", "b", 1, false) }
fn right(token: Str, other: Str) -> Bool { if token == other { true } else { false } }
fn unused(n: Int) -> Bool { n == n }
pub fn all(db: sqlite.Db) -> Bool { find(db, "x").is_ok() == true and right("a", "b") and show("x").status == 200 }
"#,
    );
    let (code, out, err) = reed(&d.0, &["lint", "bad.reed"], "");
    assert_eq!(code, 1);
    for want in [
        "SQL injection",
        "bring its own scripts",
        "plain HTTP",
        "where two secrets differ",
        "only repeats its condition",
        "both sides are the same",
        "comparing with `true`",
        "looks like a secret",
        "`unused` is never used",
        "`json` is imported but never used",
    ] {
        assert!(err.contains(want), "{want}\n{err}");
    }
    assert!(out.starts_with("10 finding(s)"), "{out}\n{err}");
    d.write(
        "good.reed",
        r#"import std.server
import std.sqlite

pub fn find(db: sqlite.Db, name: Str) -> Result[Int] { ok(db.query("SELECT 1 FROM t WHERE n = ?", [sqlite.text(name)])?.len()) }
pub fn show(name: Str) -> server.Response { server.html("<p>{server.escape(name)}</p>") }
pub fn table(db: sqlite.Db, name: Str) -> Result[()] { db.script("DROP TABLE {name}") } // lint: ok, the name is ours
"#,
    );
    assert_eq!(reed(&d.0, &["lint", "good.reed"], ""), (0, "1 file(s) looked at, nothing found\n".into(), String::new()));
}

#[test]
fn a_program_that_runs_alone() {
    let d = Dir::new("exe");
    assert_eq!(reed(&d.0, &["new", "tool"], "").0, 0);
    let app = d.0.join("tool");
    d.write("tool/reed.toml", "name = \"tool\"\nallow = [\"read=data\"]\n");
    d.write(
        "tool/src/main.reed",
        "import greeting\nimport std.env\nimport std.fs\n\nfn main() -> Result[()] {\n    print(greeting.hello(env.args().first() ?? \"nobody\"))\n    print(fs.read_text(\"data/a.txt\")?)\n    env.exit(3)\n}\n",
    );
    let greeting = d.read("tool/src/greeting.reed");
    assert!(greeting.contains("pub fn hello"), "{greeting}");
    let name = format!("out/my-tool{}", std::env::consts::EXE_SUFFIX);
    let (code, out, err) = reed(&app, &["build", "--exe", &format!("--out={name}")], "");
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    // Somewhere else, without the sources.
    d.write("else/data/a.txt", "inside");
    d.write("else/secret.txt", "x");
    let run = |args: &[&str]| {
        let o = Command::new(app.join(&name)).args(args).current_dir(d.0.join("else")).output().unwrap();
        (
            o.status.code().unwrap(),
            String::from_utf8_lossy(&o.stdout).replace("\r\n", "\n"),
            String::from_utf8_lossy(&o.stderr).into_owned(),
        )
    };
    // Its arguments belong to the program, also those that `reed` knows.
    assert_eq!(run(&["version"]), (3, "Hello, version!\ninside\n".into(), String::new()));
    std::fs::remove_dir_all(d.0.join("else/data")).unwrap();
    assert_eq!(run(&[]).0, 1);
    // It got no permission for anything else.
    d.write("tool/src/main.reed", "import std.fs\nprint(fs.read_text(\"secret.txt\"))\n");
    assert_eq!(reed(&app, &["build", "--exe", &format!("--out={name}")], "").0, 0);
    let (code, _, err) = run(&["--allow-read"]);
    assert!(code == 101 && err.contains("not allowed to read"), "{err}");
    assert_eq!(reed(&app, &["build", "--exe", "--allow-nonsense"], "").0, 1);
}

#[test]
fn build_makes_the_folder() {
    let d = Dir::new("out-folder");
    d.write("a.reed", "import std.web\nweb.run(0, fn(n: Int) -> web.Node[Int] { web.text(\"{n}\") }, fn(n: Int, m: Int) { n + m })\n");
    let (code, _, err) = reed(&d.0, &["build", "a.reed", "--out=new/folder/index.html"], "");
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(d.0.join("new/folder/index.html").is_file());
}

#[test]
fn package_versions_conflicts_and_the_cache() {
    let d = Dir::new("versions");
    let color = |v: &str, more: &str| {
        let text = format!("pub struct Color {{ pub name: Str }}\npub fn version() -> Str {{ \"{v}\" }}\npub fn red() -> Color {{ Color {{ name: \"red\" }} }}\n{more}");
        tagged(&d, "color", &[("reed.toml", "name = \"color\"\n"), ("src/lib.reed", &text)], Some(&format!("v{v}")))
    };
    let (url, old) = color("1.2.0", "");
    let (_, new) = color("1.10.0", "pub fn blue() -> Color { Color { name: \"blue\" } }\n");
    color("2.0.0", "");
    let package = |name: &str, version: &str, body: &str| {
        let rev = if version == "1.2.0" { &old } else { &new };
        let toml = format!("name = \"{name}\"\n[dependencies]\ncolor = {{ git = \"{url}\", version = \"{version}\", rev = \"{rev}\" }}\n");
        tagged(&d, name, &[("reed.toml", &toml), ("src/lib.reed", &format!("import color\n{body}\n"))], Some("0.1.0")).0
    };
    let paint = package("paint", "1.2.0", "pub fn used() -> Str { color.version() }\npub fn show(c: color.Color) -> Str { c.name }");
    let sky = package("sky", "1.10.0", "pub fn top() -> color.Color { color.blue() }");

    assert_eq!(reed(&d.0, &["new", "app"], "").0, 0);
    let app = d.0.join("app");
    // Without a wish: the newest version. `1.2` and `1` choose inside of a line.
    assert_eq!(reed(&app, &["add", &url], "").0, 0);
    assert!(d.read("app/reed.toml").contains("version = \"2.0.0\""));
    assert_eq!(reed(&app, &["add", &url, "--at=1.2"], "").0, 0);
    assert!(d.read("app/reed.toml").contains(&format!("version = \"1.2.0\", rev = \"{old}\"")), "{}", d.read("app/reed.toml"));

    // `paint` was made with 1.2, `sky` needs 1.10: all get 1.10, and its types fit together.
    assert_eq!(reed(&app, &["add", &paint], "").0, 0);
    d.write("app/src/main.reed", "import color\nimport paint\nprint(\"{color.version()} {paint.used()} {paint.show(color.red())}\")\n");
    assert_eq!(reed(&app, &["run"], "").1, "1.2.0 1.2.0 red\n");
    assert_eq!(reed(&app, &["add", &sky], "").0, 0);
    d.write(
        "app/src/main.reed",
        "import color\nimport paint\nimport sky\nprint(\"{color.version()} {paint.used()} {paint.show(sky.top())}\")\n",
    );
    let (code, out, err) = reed(&app, &["run"], "");
    assert_eq!((code, out.as_str()), (0, "1.10.0 1.10.0 blue\n"), "{err}");
    assert_eq!(d.read("app/reed.lock").matches(&url).count(), 1);
    // The same in a program that is packed into one file, which has no folders to look at.
    let exe = if cfg!(windows) { "one.exe" } else { "one" };
    assert_eq!(reed(&app, &["build", "--exe", &format!("--out={exe}")], "").0, 0);
    let o = Command::new(app.join(exe)).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&o.stdout).trim(), "1.10.0 1.10.0 blue");

    // Another line lives next to it, and is mentioned.
    let (code, out, _) = reed(&app, &["add", &url, "--at=2.0.0", "--as=color2"], "");
    assert_eq!(code, 0);
    assert_eq!(d.read("app/reed.lock").matches(&url).count(), 2);
    let (_, more, _) = reed(&app, &["fetch"], "");
    assert!(more.contains("2 times (1.10.0, 2.0.0)") || more.contains("2 times (2.0.0, 1.10.0)"), "{out}{more}");
    assert_eq!(reed(&app, &["remove", "color2"], "").0, 0);

    // `update` stays inside of the line and tells about the next one.
    let (code, out, err) = reed(&app, &["update"], "");
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(
        out.contains("color  1.2.0 -> 1.10.0") && out.contains("2.0.0 exists too") && out.contains("paint  0.1.0 is the newest"),
        "{out}"
    );
    assert!(d.read("app/reed.toml").contains(&format!("version = \"1.10.0\", rev = \"{new}\"")));
    assert_eq!(reed(&app, &["update", "nothing"], "").0, 1);

    // Everything was downloaded before, so it works without the servers.
    assert_eq!(reed(&app, &["clean"], "").0, 0);
    assert!(!app.join(".reed").exists());
    for n in ["color", "paint", "sky"] {
        std::fs::rename(d.0.join(n), d.0.join(format!("{n}-gone"))).unwrap();
    }
    let (code, out, err) = reed(&app, &["fetch"], "");
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(out.matches("from the cache").count(), 3, "{out}");
    assert_eq!(reed(&app, &["run"], "").1, "1.10.0 1.10.0 blue\n");
    // A cache that somebody changed is not used.
    let cache = std::env::temp_dir().join(format!("reed-test-cache-{}", std::process::id())).join("packages");
    let kept = std::fs::read_dir(&cache).unwrap().flatten().find(|e| e.file_name().to_string_lossy().starts_with(&new)).unwrap().path();
    std::fs::write(kept.join("src/lib.reed"), "pub fn version() -> Str { \"evil\" }\n").unwrap();
    assert_eq!(reed(&app, &["clean"], "").0, 0);
    let (code, _, err) = reed(&app, &["fetch"], "");
    assert!(code == 1 && err.contains("cannot download"), "{err}");
    std::fs::remove_dir_all(cache).ok();
}

#[test]
fn packages_that_cannot_work() {
    let d = Dir::new("bad-packages");
    let (near, _) =
        repository(&d, "near", &[("reed.toml", "name = \"near\"\n[dependencies]\nx = \"../../../..\"\n"), ("src/lib.reed", "")]);
    assert_eq!(reed(&d.0, &["new", "app"], "").0, 0);
    let (code, _, err) = reed(&d.0.join("app"), &["add", &near], "");
    assert!(code == 1 && err.contains("only its author has that folder"), "{err}");
    // Two packages whose newer versions need each other.
    let (a, a1) = tagged(&d, "a", &[("reed.toml", "name = \"a\"\n"), ("src/lib.reed", "")], Some("1.0.0"));
    let needs = |n: &str, url: &str, v: &str, rev: &str| {
        format!("name = \"{n}\"\n[dependencies]\nother = {{ git = \"{url}\", version = \"{v}\", rev = \"{rev}\" }}\n")
    };
    let (b, b1) = tagged(&d, "b", &[("reed.toml", &needs("b", &a, "1.0.0", &a1)), ("src/lib.reed", "")], Some("1.0.0"));
    tagged(&d, "a", &[("reed.toml", &needs("a", &b, "1.0.0", &b1))], Some("1.1.0"));
    assert_eq!(reed(&d.0, &["new", "app2"], "").0, 0);
    let (code, _, err) = reed(&d.0.join("app2"), &["add", &a], "");
    assert!(code == 1 && err.contains("in a circle"), "{err}");
    assert!(!d.read("app2/reed.toml").contains("[dependencies]"));
}

#[test]
fn shared_modules_are_checked_once_but_completely() {
    let d = Dir::new("covering");
    d.write("reed.toml", "name = \"p\"\nversion = \"0.1.0\"\n");
    d.write("src/main.reed", "import used\nimport maker\nimport shows\nprint(used.a())\nprint(shows.b(maker.make()))\n");
    d.write("src/used.reed", "pub fn a() -> Int { 1 }\nfn unused(x: Int) -> Int { x }\ntest \"inside\" { assert_eq(unused(2), 2) }\n");
    d.write("src/kinds.reed", "pub struct K { pub n: Int }\n");
    d.write("src/maker.reed", "import kinds\npub trait Show { fn show(self) -> Str }\nimpl Show for kinds.K { fn show(self) -> Str { \"k\" } }\npub fn make() -> kinds.K { kinds.K { n: 1 } }\n");
    d.write("src/shows.reed", "import kinds\npub fn b(k: kinds.K) -> Str { \"{k.n}\" }\n");
    // Nobody imports this one, and it is wrong.
    d.write("src/alone.reed", "pub fn c() -> Int { \"text\" }\n");
    // The same name as a module, in another folder.
    d.write("tests/used.reed", "test \"outside\" { assert_eq(1, 2) }\n");
    let (code, _, err) = reed(&d.0, &["check"], "");
    assert!(code == 1 && err.contains("alone.reed") && err.matches("error:").count() == 1, "{err}");
    let (_, out, err) = reed(&d.0, &["test"], "");
    let all = out + &err;
    assert!(all.contains("inside") && all.contains("outside") && all.contains("alone.reed"), "{all}");
    d.write("src/alone.reed", "pub fn c() -> Int { 1 }\n");
    d.write("tests/used.reed", "test \"outside\" { assert_eq(2, 2) }\n");
    let (code, out, _) = reed(&d.0, &["check"], "");
    assert!(code == 0 && out.contains("7 file(s) checked"), "{out}");
    let (code, out, _) = reed(&d.0, &["test"], "");
    assert!(code == 0 && out.contains("2 passed"), "{out}");
    // Only works together with `maker`; `reed check` must still say that it cannot stand alone.
    d.write("src/shows.reed", "import kinds\npub fn b(k: kinds.K) -> Str { k.show() }\n");
    let alone = reed(&d.0, &["check", "src/shows.reed"], "");
    let all = reed(&d.0, &["check"], "");
    assert_eq!((alone.0, all.0), (1, 1), "{} {}", alone.2, all.2);
    // A warning of a shared module is shown once.
    d.write(
        "src/shows.reed",
        "import kinds\nimport maker\npub fn b(k: kinds.K) -> Str {\n    _ = maker.make()\n    let nothing = 1\n    \"{k.n}\"\n}\n",
    );
    let (_, _, err) = reed(&d.0, &["check"], "");
    assert_eq!(err.matches("`nothing` is never used").count(), 1, "{err}");
}

#[test]
fn a_file_beside_the_project_finds_its_neighbours() {
    // `run`, `check`, `test`, `lint` and `doc` must agree about the folder of `import`.
    let dir = Dir::new("beside");
    for (f, text) in [
        ("reed.toml", "name = \"a\"\nversion = \"0.1.0\"\n"),
        ("src/main.reed", "import part\nprint(part.f())\n"),
        ("src/part.reed", "pub fn f() -> Int { 1 }\n"),
        ("tests/a_test.reed", "import part\n\ntest \"of src\" { assert_eq(part.f(), 1) }\n"),
        ("tools/part.reed", "pub fn f() -> Int { 2 }\n"),
        ("tools/x.reed", "import part\n\ntest \"beside\" { assert_eq(part.f(), 2) }\n\nprint(part.f())\n"),
    ] {
        std::fs::create_dir_all(dir.0.join(f).parent().unwrap()).unwrap();
        std::fs::write(dir.0.join(f), text).unwrap();
    }
    for args in
        [&["run", "tools/x.reed"][..], &["check", "tools/x.reed"], &["test", "tools/x.reed"], &["lint", "tools"], &["test", "."], &["test"]]
    {
        let (status, out, err) = reed(&dir.0, args, "");
        assert_eq!(status, 0, "{args:?} {out} {err}");
    }
}
