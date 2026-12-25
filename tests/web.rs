//! Browser apps without a browser: the same session code that runs inside the page.
use softreed::web::{split_parts, start, Session, Start};

include!("../web/fingerprint.rs");

fn open(text: &str, storage: &[(&str, &str)], stdin: &str) -> (Option<Session>, String) {
    let storage = storage.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    start(Start { name: "main.reed", text, modules: &[], stdin, storage, clock_ms: 5000.0 })
}

fn app(body: &str) -> String {
    format!("import std.web\n{body}\nweb.run(0, view, fn(n: Int, m: Int) {{ n + m }})\n")
}

fn big<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new().stack_size(64 << 20).spawn(f).unwrap().join().unwrap()
}

#[test]
fn the_browser_build_matches_the_sources() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let wasm = std::fs::read(root.join("web/reed.wasm")).unwrap();
    let want = fingerprint(root);
    assert!(
        wasm.windows(want.len()).any(|w| w == want.as_bytes()),
        "web/reed.wasm was made from other sources. Rebuild it, see docs/architecture.md"
    );
}

#[test]
fn clicks_change_the_screen() {
    big(|| {
        let (s, r) = open(&app("fn view(n: Int) -> web.Node[Int] { web.column([web.text(\"n {n}\"), web.button(\"add\", 5)]) }"), &[], "");
        assert!(r.contains(r#""c":["n 0"]"#) && r.contains(r#""on":{"click":0}"#), "{r}");
        let mut s = s.unwrap();
        for want in ["n 5", "n 10"] {
            let (running, r) = s.event(0, "", 1.0);
            assert!(running && r.contains(want), "{r}");
        }
        // An event nobody offered.
        let (running, r) = s.event(9, "", 1.0);
        assert!(!running && r.contains("unknown event"), "{r}");
    });
}

#[test]
fn a_bug_in_an_app_stops_it_with_a_message() {
    big(|| {
        let (s, _) = open("import std.web\nweb.run(0, fn(n: Int) { web.button(\"x {n}\", 0) }, fn(n, m) { n / m })", &[], "");
        let (running, r) = s.unwrap().event(0, "", 1.0);
        assert!(!running && r.contains("division by zero") && r.contains("main.reed:2:"), "{r}");
        let (s, r) = open(&app("fn view(n: Int) -> web.Node[Int] { web.text(\"{[1][n + 3]}\") }"), &[], "");
        assert!(s.is_none() && r.contains("out of range"), "{r}");
        let (s, r) = open("let x: Int = \"a\"", &[], "");
        assert!(s.is_none() && r.contains("expected Int, found Str"), "{r}");
        let (_, r) = open(
            &(app("fn view(n: Int) -> web.Node[Int] { web.text(\"{n}\") }") + "web.run(0, view, fn(n: Int, m: Int) { n + m })\n"),
            &[],
            "",
        );
        assert!(r.contains("already called"), "{r}");
    });
}

#[test]
fn storage_input_clock_and_files() {
    big(|| {
        let (_, r) = open("import std.web\nprint(web.load(\"a\"))\nweb.save(\"b\", \"q\\\"\")\nprint(web.load(\"b\"))", &[("a", "1")], "");
        assert!(r.contains(r#"some(\"1\")"#) && r.contains(r#""save":{"b":"q\""}"#), "{r}");
        let (_, r) = open("import std.web\nweb.save(\"b\", \"x\".repeat(3000000))", &[], "");
        assert!(r.contains("at most 2 MB") && !r.contains("\"save\""), "{}", &r[..200]);
        let (_, r) = open("print(input(\"? \"))\nprint(input(\"\"))", &[], "yes");
        assert!(r.contains(r#"some(\"yes\")"#) && r.contains("none"), "{r}");
        for t in ["import std.fs\nprint(fs.read_text(\"/etc/hostname\"))", "import std.fs\nprint(fs.exists(\"/\"))"] {
            assert!(open(t, &[], "").1.contains("no files in a browser"));
        }
    });
}

#[test]
fn screens_have_limits() {
    big(|| {
        let deep = app("fn view(n: Int) -> web.Node[Int] {\n var x: web.Node[Int] = web.text(\"{n}\")\n for _ in 0..5000 { x = web.column([x]) }\n x\n}");
        assert!(open(&deep, &[], "").1.contains("nested more than"));
        let wide = app("fn view(n: Int) -> web.Node[Int] { web.column(List.filled(60000, web.text(\"{n}\"))) }");
        assert!(open(&wide, &[], "").1.contains("show fewer"));
    });
}

#[test]
fn only_the_library_can_make_elements() {
    big(|| {
        for t in [
            "import std.web\nlet n: web.Node[Int] = web.Node { tag: \"script\", text: \"\", attrs: [], children: [] }",
            "import std.web\nprint(web.element(\"script\", [], []))",
            "import std.web\nprint(web.Attr.Set(\"onclick\", \"x\"))",
        ] {
            let r = open(t, &[], "").1;
            assert!(r.contains("private"), "{r}");
        }
    });
}

#[test]
fn messages_from_the_page_are_checked() {
    assert_eq!(split_parts(b"5:hello0:2:hi"), Some(vec!["hello".into(), String::new(), "hi".into()]));
    for bad in [&b"5:hell"[..], b"x:a", b"3", b":", b"-1:a", b"18446744073709551615:a", b"1:\xff"] {
        assert_eq!(split_parts(bad), None, "{bad:?}");
    }
}
