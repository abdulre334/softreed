//! Browser apps without a browser: the same session code that runs inside the page.
use softreed::web::{split_parts, start, Event, Session, Start};

include!("../web/fingerprint.rs");

fn open(text: &str, storage: &[(&str, &str)], stdin: &str) -> (Option<Session>, String) {
    let storage = storage.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    start(Start { name: "main.reed", text, modules: &[], stdin, storage, clock_ms: 5000.0, seed: 1, path: "/a" })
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
            let (running, r) = s.event(Event::Handler(0, ""), 1.0);
            assert!(running && r.contains(want), "{r}");
        }
        // An event nobody offered.
        let (running, r) = s.event(Event::Handler(9, ""), 1.0);
        assert!(!running && r.contains("unknown event"), "{r}");
    });
}

#[test]
fn a_bug_in_an_app_stops_it_with_a_message() {
    big(|| {
        let (s, _) = open("import std.web\nweb.run(0, fn(n: Int) { web.button(\"x {n}\", 0) }, fn(n, m) { n / m })", &[], "");
        let (running, r) = s.unwrap().event(Event::Handler(0, ""), 1.0);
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
        assert!(r.contains("already running"), "{r}");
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
fn a_drawing_is_shapes_and_a_description() {
    big(|| {
        let shapes = r##"[web.Shape.Rect(1, 2, 3, 4, "red\nr 0 0 9 9 blue"), web.Shape.Line(0, 0, 5, 5, 2, "#fff"), web.Shape.Circle(7, 8, -1, "x\"y")]"##;
        let (s, r) = open(&app(&format!("fn view(n: Int) -> web.Node[Int] {{ web.canvas(\"map {{n}}\", 40, 20, {shapes}) }}")), &[], "");
        assert!(s.is_some() && r.contains(r#""t":"canvas""#) && r.contains(r#""aria-label":"map 0""#), "{r}");
        assert!(r.contains(r#""width":"40""#) && r.contains(r#""height":"20""#), "{r}");
        // A color cannot add a shape of its own.
        assert!(r.contains(r##""draw":"r 1 2 3 4 red r 0 0 9 9 blue\u000al 0 0 5 5 2 #fff\u000ac 7 8 -1 x\"y""##), "{r}");
    });
}

#[test]
fn messages_from_the_page_are_checked() {
    assert_eq!(split_parts(b"5:hello0:2:hi"), Some(vec!["hello".into(), String::new(), "hi".into()]));
    for bad in [&b"5:hell"[..], b"x:a", b"3", b":", b"-1:a", b"18446744073709551615:a", b"1:\xff"] {
        assert_eq!(split_parts(bad), None, "{bad:?}");
    }
}

#[test]
fn addresses_requests_and_timers() {
    let app = r#"
import std.web
import std.random
enum Msg { Path(Str), Got(Result[web.Answer]), Tick, Open, Leave }
test "steps" { assert_eq(update("s", Msg.Tick).state, "s tick") }
fn view(s: Str) -> web.Node[Msg] {
    web.page("t", [web.text(s), web.button("o", Msg.Open), web.button("l", Msg.Leave), web.image("assets/a.png", "A").class("x").class("y")])
}
fn update(s: Str, m: Msg) -> web.Step[Str, Msg] {
    match m {
        Msg.Path(p) => web.step_with("{s} path {p}", [web.fetch("https://x.example/", Msg.Got), web.after(50, Msg.Tick)])
        Msg.Got(ok(a)) => web.step("{s} got {a.status} {a.body}")
        Msg.Got(err(e)) => web.step("{s} failed {e.message}")
        Msg.Tick => web.step("{s} tick")
        Msg.Open => web.step_with(s, [web.go("/b")])
        Msg.Leave => web.step_with(s, [web.back()])
    }
}
web.launch(web.step("start"), view, update, Msg.Path)
"#;
    big(move || {
        let (s, r) = open(app, &[], "");
        let mut s = s.unwrap();
        assert!(r.contains("start path /a"), "{r}");
        assert!(r.contains(r#""jobs":[{"do":"fetch","method":"GET","url":"https://x.example/","body":"","headers":{},"id":1},{"do":"wait","ms":50,"id":2}]"#), "{r}");
        assert!(r.contains(r#""class":"x y""#), "{r}");
        let mut ev = |e| s.event(e, 1.0).1;
        assert!(ev(Event::Done(1, 200, "hi")).contains("got 200 hi"));
        // Each answer counts once.
        assert_eq!(ev(Event::Done(1, 200, "again")), "{}");
        assert!(ev(Event::Done(2, 1, "")).contains("hi tick"));
        assert!(ev(Event::Path("/c")).contains("path /c"));
        assert!(ev(Event::Done(3, 0, "no net")).contains("failed no net"));
        assert!(ev(Event::Handler(0, "")).contains(r#"{"do":"go","path":"/b"}"#));
        assert!(ev(Event::Handler(1, "")).contains(r#"{"do":"back"}"#));
    });
}

#[test]
fn keys_places_and_copying() {
    let app = r#"
import std.web
enum Msg { Path(Str), Key(Str, Bool), At(Int, Int, Bool), Copy, Copied(Bool) }
fn view(s: Str) -> web.Node[Msg] {
    web.column([web.text(s), web.button("c", Msg.Copy), web.canvas("d", 20, 10, []).on_point(Msg.At)]).on_key(Msg.Key)
}
fn update(s: Str, m: Msg) -> web.Step[Str, Msg] {
    match m {
        Msg.Path(_) => web.step(s)
        Msg.Key(name, down) => web.step("key [{name}] {down}")
        Msg.At(x, y, first) => web.step("at {x} {y} {first}")
        Msg.Copy => web.step_with(s, [web.copy("a\n\"b\"", Msg.Copied)])
        Msg.Copied(done) => web.step("copied {done}")
    }
}
web.launch(web.step("start"), view, update, Msg.Path)
"#;
    big(move || {
        let (s, r) = open(app, &[], "");
        let mut s = s.unwrap();
        // Handlers are numbered in the order of the screen, the outer part first.
        assert!(r.contains(r#""on":{"key":0}"#) && r.contains(r#""on":{"point":2}"#), "{r}");
        let mut ev = |e| s.event(e, 1.0).1;
        assert!(ev(Event::Handler(0, "1ArrowLeft")).contains("key [ArrowLeft] true"));
        assert!(ev(Event::Handler(0, "01")).contains("key [1] false"));
        assert!(ev(Event::Handler(0, "1 ")).contains("key [ ] true"));
        assert!(ev(Event::Handler(2, "3 9 1")).contains("at 3 9 true"));
        assert!(ev(Event::Handler(2, "4 9 0")).contains("at 4 9 false"));
        assert!(ev(Event::Handler(1, "")).contains(r#""jobs":[{"do":"copy","text":"a\u000a\"b\"","id":1}]"#));
        assert!(ev(Event::Done(1, 0, "")).contains("copied false"));
        // Damaged messages stop the app with a message, not with a crash.
        let (running, r) = s.event(Event::Handler(2, "1 x 1"), 1.0);
        assert!(!running && r.contains("not a place"), "{r}");
    });
}

#[test]
fn answers_in_pieces_and_files() {
    let app = r#"
import std.json
import std.web
enum Msg { Path(Str), Go, Part(Str), Done(Result[web.Answer]), File(Str, Result[Str]) }
fn view(s: Str) -> web.Node[Msg] { web.column([web.text(s), web.file_field("f", ".txt", Msg.File)]) }
fn update(s: Str, m: Msg) -> web.Step[Str, Msg] {
    match m {
        Msg.Path(p) => if p == "/a" { web.step_with("", [web.stream("/a", json.of([1]), Msg.Part, Msg.Done), web.save_file("n", "t")]) } else { web.step(s) }
        Msg.Go => web.step(s)
        Msg.Part(t) => web.step("{s}[{t}]")
        Msg.Done(ok(a)) => web.step("{s} end {a.status} {a.body}")
        Msg.Done(err(e)) => web.step("{s} failed {e.message}")
        Msg.File(name, text) => web.step("{name} {text}")
    }
}
web.launch(web.step("start"), view, update, Msg.Path)
"#;
    big(move || {
        let (s, r) = open(app, &[], "/");
        let mut s = s.unwrap();
        assert!(r.contains(r#"{"do":"stream","url":"/a","body":"[1]","id":1},{"do":"save","name":"n","text":"t"}"#), "{r}");
        let mut ev = |e| s.event(e, 1.0).1;
        assert!(ev(Event::Part(1, "a\n")).contains("[a"));
        assert!(ev(Event::Part(1, "b")).contains("[b]"));
        assert!(!ev(Event::Part(9, "c")).contains("[c]"));
        assert!(ev(Event::Done(1, 200, "")).contains("[b] end 200"));
        // Nothing comes after the end.
        assert!(!ev(Event::Part(1, "late")).contains("late"));
        assert!(ev(Event::Handler(0, "1a.txt\nx\ny")).contains(r"a.txt ok(\"));
        assert!(ev(Event::Handler(0, "0a.txt\ntoo large")).contains("a.txt err("));
        let (running, r) = s.event(Event::Handler(0, "damaged"), 1.0);
        assert!(!running && r.contains("not a file"), "{r}");
    });
}
