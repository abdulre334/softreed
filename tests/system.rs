//! Server, client, processes, tasks and permissions, through the real `reed` command.
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

const REED: &str = env!("CARGO_BIN_EXE_reed");

fn folder(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("softreed-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn reed(dir: &Path, text: &str, args: &[&str]) -> (i32, String, String) {
    std::fs::write(dir.join("t.reed"), text).unwrap();
    let o = Command::new(REED).arg("run").args(args).arg("t.reed").current_dir(dir).output().unwrap();
    let s = |b: Vec<u8>| String::from_utf8(b).unwrap().replace("\r\n", "\n");
    (o.status.code().unwrap(), s(o.stdout), s(o.stderr))
}

struct Server(Child, String);
impl Drop for Server {
    fn drop(&mut self) {
        self.0.kill().ok();
        self.0.wait().ok();
    }
}

impl Server {
    fn start(dir: &Path, text: &str, args: &[&str]) -> Server {
        std::fs::write(dir.join("s.reed"), text).unwrap();
        let mut c = Command::new(REED);
        c.arg("run").args(args).arg("s.reed").current_dir(dir).stderr(Stdio::piped()).stdin(Stdio::null());
        let mut child = c.spawn().unwrap();
        let mut err = BufReader::new(child.stderr.take().unwrap());
        let mut line = String::new();
        // Warnings of the compiler may come first.
        while !line.contains("listening on http://") {
            assert!(err.read_line(&mut line).unwrap() > 0, "{line}");
        }
        let rest = line.split("listening on http://").last().unwrap();
        let at = rest.split(' ').next().unwrap().to_string();
        std::thread::spawn(move || std::io::copy(&mut err, &mut std::io::sink()));
        Server(child, at)
    }
    fn raw(&self, text: &str) -> String {
        let mut s = TcpStream::connect(&self.1).unwrap();
        s.write_all(text.as_bytes()).unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        out
    }
    fn get(&self, target: &str) -> String {
        self.raw(&format!("GET {target} HTTP/1.1\r\nHost: x\r\n\r\n"))
    }
}

const APP: &str = r#"
import std.server
import std.sqlite

fn db() -> Result[sqlite.Db] { sqlite.open("data/app.db") }

fn add(r: server.Request) -> server.Response {
    match db() {
        ok(d) => {
            let done = d.execute("UPDATE n SET x = x + ?", [sqlite.int(1)])
            if done.is_ok() { server.text("added") } else { server.problem(500, "busy") }
        }
        err(e) => server.problem(500, e.message)
    }
}

fn total(r: server.Request) -> server.Response {
    let d = db().expect("open")
    let row = d.first("SELECT x FROM n", []).expect("read").expect("a row")
    server.text("{row.int("x") ?? 0}")
}

fn broken(r: server.Request) -> server.Response {
    let d = db().expect("open")
    _ = d.transaction(fn() {
        _ = d.execute("UPDATE n SET x = 1000", [])?
        panic("secret detail")
        ok(1)
    })
    server.text("")
}

fn endless(r: server.Request) -> server.Response {
    while true { }
    server.text("")
}

let d = db()?
d.script("CREATE TABLE n (x INTEGER); INSERT INTO n VALUES (0)")?
server.serve(0, [
    server.get("/", fn(r) { server.text("hi {r.address}") }),
    server.post("/add", add),
    server.get("/total", total),
    server.get("/broken", broken),
    server.get("/bad-header", fn(r) { server.text("").with_header("x", r.query["v"]) }),
    server.get("/files/*", fn(r) { server.file("public", r.params["*"]) }),
    server.get("/endless", endless),
    server.post("/echo", fn(r) { server.text(r.body) }),
])?
"#;

#[test]
fn a_server_answers_and_survives() {
    let dir = folder("server");
    std::fs::create_dir(dir.join("data")).unwrap();
    std::fs::create_dir(dir.join("public")).unwrap();
    std::fs::write(dir.join("public/a.png"), [0u8, 255, 1]).unwrap();
    std::fs::write(dir.join("secret.txt"), "secret").unwrap();
    let s = Server::start(&dir, APP, &["--allow-serve", "--allow-read=data", "--allow-read=public", "--allow-write=data"]);
    let r = s.get("/");
    assert!(r.starts_with("HTTP/1.1 200 OK\r\n") && r.ends_with("\r\n\r\nhi 127.0.0.1"), "{r}");
    assert!(r.contains("x-content-type-options: nosniff"));
    let head = s.raw("HEAD / HTTP/1.1\r\nHost: x\r\n\r\n");
    assert!(head.contains("content-length: 12") && head.ends_with("\r\n\r\n"), "{head}");
    // Many at once, on several threads, lose no update.
    std::thread::scope(|t| {
        for _ in 0..8 {
            t.spawn(|| {
                for _ in 0..10 {
                    let r = s.raw("POST /add HTTP/1.1\r\nHost: x\r\nContent-Length: 0\r\n\r\n");
                    assert!(r.ends_with("added"), "{r}");
                }
            });
        }
    });
    assert!(s.get("/total").ends_with("\r\n\r\n80"));
    // A panic is a 500 without details, and its transaction is undone.
    let r = s.get("/broken");
    assert!(r.starts_with("HTTP/1.1 500") && !r.contains("secret"), "{r}");
    assert!(s.get("/total").ends_with("\r\n\r\n80"));
    assert!(s.get("/bad-header?v=a%0d%0aset-cookie:%20x=1").starts_with("HTTP/1.1 500"));
    // Endless work is stopped; others are answered meanwhile.
    std::thread::scope(|t| {
        let slow = t.spawn(|| s.get("/endless"));
        assert!(s.get("/").contains("hi"));
        assert!(slow.join().unwrap().starts_with("HTTP/1.1 500"));
    });
    // Files: bytes as they are, nothing outside.
    let mut c = TcpStream::connect(&s.1).unwrap();
    c.write_all(b"GET /files/a.png HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
    let mut bytes = vec![];
    c.read_to_end(&mut bytes).unwrap();
    assert!(bytes.ends_with(&[b'\n', 0, 255, 1]) && bytes.windows(9).any(|w| w == b"image/png"));
    for t in
        ["/files/../secret.txt", "/files/..%2fsecret.txt", "/files/%2e%2e/secret.txt", "/files/..%5csecret.txt", "/files/none", "/files/"]
    {
        assert!(s.get(t).starts_with("HTTP/1.1 404"), "{t}");
    }
    // Limits and nonsense.
    assert!(s.raw("POST /echo HTTP/1.1\r\nHost: x\r\nContent-Length: 2\r\n\r\nhi").ends_with("\r\n\r\nhi"));
    assert!(s.raw("POST /echo HTTP/1.1\r\nHost: x\r\nContent-Length: 9999999\r\n\r\n").starts_with("HTTP/1.1 413"));
    assert!(s.raw("nonsense\r\n\r\n").starts_with("HTTP/1.1 400"));
    assert!(s.get("/none").starts_with("HTTP/1.1 404"));
    assert!(s.get("/").contains("hi"));
    drop(s);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn the_client_talks_to_a_server() {
    let dir = folder("client");
    let s = Server::start(
        &dir,
        r#"
import std.json
import std.server
server.serve(0, [
    server.get("/hello", fn(r) { server.text("{r.query["name"]} {r.headers["x-one"]}") }),
    server.get("/old", fn(r) { server.redirect("/hello?name=moved") }),
    server.get("/away", fn(r) { server.redirect("http://example.invalid/") }),
    server.get("/loop", fn(r) { server.redirect("/loop") }),
    server.post("/json", fn(r) { match r.json() { ok(v) => server.reply(v), err(e) => server.problem(400, e.message) } }),
])?
"#,
        &["--allow-serve"],
    );
    let text = format!(
        r#"
import std.http
import std.json
let base = "http://{}"
var r = http.request("GET", "{{base}}/hello?name={{http.encode("a&b ü")}}")
r.headers["X-One"] = "1"
let a = r.send()?
print("{{a.status}} {{a.is_ok()}} {{a.body}} {{a.headers["content-type"]}}")
r.url = "{{base}}/old"
print(r.send()?.body)
print(http.get("{{base}}/none")?.status)
print(http.post_json("{{base}}/json", json.parse("[1, null]")?)?.body)
print(http.get("{{base}}/loop")?.status)
print(http.get("http://127.0.0.1:1/").is_ok())
print(http.get("ftp://x/"))
print(http.get("nonsense").is_ok())
print(http.get("{{base}}/away").is_ok())
"#,
        s.1
    );
    let (code, out, err) = reed(&dir, &text, &["--allow-net=127.0.0.1"]);
    let want = "200 true a&b ü 1 text/plain; charset=utf-8\nmoved 1\n404\n[1,null]\n303\nfalse\nerr(Error { message: \"\\\"ftp://x/\\\" is not a web address; it must start with http:// or https://\" })\nfalse\n";
    assert_eq!(out, want, "{err}");
    // The last one leads to a host that was not allowed.
    assert!(
        code == 101 && err.contains("not allowed to connect to \"example.invalid\"") && err.contains("--allow-net=example.invalid"),
        "{err}"
    );
    let (code, _, err) = reed(&dir, &text, &[]);
    assert!(code == 101 && err.contains("--allow-net"), "{err}");
    drop(s);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn every_new_power_needs_permission() {
    let dir = folder("perms");
    let no = |text: &str, flag: &str| {
        let (code, _, err) = reed(&dir, text, &[]);
        assert!(code == 101 && err.contains(&format!("--allow-{flag}")), "{text}: {err}");
    };
    no("import std.server\nserver.serve(0, [])?", "serve");
    no("import std.process\n_ = process.run(\"x\", [])?", "run");
    no("import std.sqlite\n_ = sqlite.open(\"x.db\")?", "read");
    no("import std.fs\n_ = fs.copy(\"a\", \"b\")?", "read");
    no("import std.fs\nfs.rename(\"a\", \"b\")?", "read");
    no("import std.fs\nprint(fs.is_dir(\"a\"))", "read");
    no("import std.env\nprint(env.load(\".env\"))", "read");
    // Tasks have no more rights than the program.
    no("import std.fs\nimport std.task\nprint(task.map([\"a\"], fn(p) { fs.exists(p) }))", "read");
    let (code, _, err) = reed(&dir, "import std.sqlite\n_ = sqlite.open(\"../x.db\")?", &["--allow-read=.", "--allow-write=."]);
    assert!(code == 101 && err.contains("not allowed"), "{err}");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn processes_tasks_files_and_settings() {
    let dir = folder("misc");
    std::fs::write(dir.join(".env"), "# settings\nPORT = 8080\nNAME=\"a=b\"\n\n").unwrap();
    std::fs::write(dir.join("echo.reed"), "import std.env\nprint(env.args())\nprint(input(\"\"))\neprint(\"e\")\nenv.exit(3)").unwrap();
    let text = format!(
        r#"
import std.env
import std.fs
import std.log
import std.process
import std.task
let s = env.load(".env")?
print("{{s["PORT"]}} {{s["NAME"]}} {{s.len()}}")
let program = "{}"
let o = process.run_with_input(program, ["run", "echo.reed", "a b", "\"; rm"], "line\n")?
print("{{o.code}} {{o.text.trim()}} {{o.errors.trim()}}")
print(process.run("softreed-no-such-program", []).is_ok())
fs.create_dir("d/e")?
fs.write_text("d/e/x.txt", "123")?
fs.copy("d/e/x.txt", "d/y.txt")?
fs.rename("d/y.txt", "d/z.txt")?
print(fs.walk("d")?)
print("{{fs.size("d/z.txt")?}} {{fs.is_dir("d")}} {{fs.remove_dir("d").is_ok()}}")
log.warn("a\nb")
print(task.map([1, 2], fn(n) {{ if n == 2 {{ panic("in task {{n}}") }} else {{ n }} }}))
"#,
        REED.replace('\\', "\\\\")
    );
    let (code, out, err) = reed(&dir, &text, &["--allow-read", "--allow-write=.", "--allow-run"]);
    let want = "8080 a=b 2\n3 [\"a b\", \"\\\"; rm\"]\nsome(\"line\") e\nfalse\n[\"d/e/x.txt\", \"d/z.txt\"]\n3 true false\n";
    assert_eq!(out, want, "{err}");
    assert!(code == 101 && err.contains("Z warn  a\\nb\n") && err.contains("panic: in task 2\n  at t.reed:20"), "{err}");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn bytes_travel_unchanged() {
    let d = folder("bytes");
    let s = Server::start(
        &d,
        r#"
import std.bytes
import std.fs
import std.server
import std.task

fn main() -> Result[()] {
    let hits = task.shared(0)
    server.serve(0, [
        server.post("/up", fn(r) {
            match r.parts() {
                ok(parts) => {
                    for p in parts {
                        if p.filename.is_some() { fs.write_bytes("got.bin", p.data).expect("saved") }
                    }
                    server.data("application/octet-stream", r.bytes())
                }
                err(e) => server.problem(400, e.message)
            }
        }),
        server.post("/text", fn(r) { server.text(r.body) }),
        server.get("/hit", fn(_) { server.text("{hits.update(fn(n) { n + 1 })}") })
    ])
}
"#,
        &["--allow-serve", "--allow-write"],
    );
    let file: Vec<u8> = (0..=255).cycle().take(5000).collect();
    let body = [b"--B\r\nContent-Disposition: form-data; name=\"f\"; filename=\"x\"\r\n\r\n".as_slice(), &file, b"\r\n--B--\r\n"].concat();
    let send = |kind: &str, body: &[u8]| {
        let mut c = TcpStream::connect(&s.1).unwrap();
        let head = format!(
            "POST {} HTTP/1.1\r\nHost: x\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\r\n",
            if kind == "text/plain" { "/text" } else { "/up" },
            body.len()
        );
        c.write_all(head.as_bytes()).unwrap();
        c.write_all(body).unwrap();
        let mut out = vec![];
        c.read_to_end(&mut out).unwrap();
        out
    };
    let out = send("multipart/form-data; boundary=B", &body);
    assert!(out.starts_with(b"HTTP/1.1 200") && out.ends_with(&body));
    assert_eq!(std::fs::read(d.join("got.bin")).unwrap(), file);
    assert!(send("multipart/form-data; boundary=C", &body).starts_with(b"HTTP/1.1 400"));
    assert!(send("text/plain", "سلام".as_bytes()).ends_with("سلام".as_bytes()));
    // A value that all requests share, on several threads.
    std::thread::scope(|t| {
        for _ in 0..8 {
            t.spawn(|| (0..10).for_each(|_| assert!(s.get("/hit").starts_with("HTTP/1.1 200"))));
        }
    });
    assert!(s.get("/hit").ends_with("\r\n\r\n81"));
}

#[test]
fn programs_that_hang_can_be_stopped() {
    let dir = folder("hang");
    std::fs::write(dir.join("slow.reed"), "import std.time\nprint(\"started\")\ntime.sleep(20000)").unwrap();
    std::fs::write(dir.join("big.reed"), "for i in 0..60000 { print(\"line {i}\")\neprint(\"{i}\") }").unwrap();
    let text = format!(
        r#"
import std.process
import std.task
import std.time
let program = "{}"
let begin = time.now_ms()
match process.run_within(400, program, ["run", "slow.reed"]) {{ ok(_) => print("?"), err(e) => print(e.message.contains("took longer than 400 ms")) }}
// The limit of a task counts too.
match task.within(400, fn() {{ process.run(program, ["run", "slow.reed"]) }}) {{ some(_) => print("?"), none => print("stopped") }}
print(time.now_ms() - begin < 8000)
let o = process.run_within(60000, program, ["run", "big.reed"])?
print("{{o.code}} {{o.text.lines().len()}} {{o.errors.lines().len()}}")
"#,
        REED.replace('\\', "\\\\")
    );
    let (code, out, err) = reed(&dir, &text, &["--allow-run"]);
    assert_eq!((code, out.as_str()), (0, "true\nstopped\ntrue\n0 60000 60000\n"), "{err}");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn answers_that_come_bit_by_bit() {
    let dir = folder("stream");
    let s = Server::start(
        &dir,
        r#"
import std.server
import std.time
import std.env
server.serve(0, [
    server.get("/events", fn(_) {
        server.stream("text/event-stream", fn(send) {
            for i in 1..4 {
                _ = send("data: part {i} é\n\n")
                time.sleep(150)
            }
            _ = send(": a remark\n\ndata: {"\{"}\"a\":1\ndata: 2\n\n")
        })
    }),
    server.get("/endless", fn(_) {
        server.stream("text/plain", fn(send) {
            var n = 0
            while send("{"x".repeat(1000)}") {
                n += 1
                time.sleep(1)
            }
            env.exit(7)
        })
    }),
    server.get("/broken", fn(r) { server.stream("text/plain", fn(send) {
        _ = send("half")
        if r.path != "" { panic("no more") }
    }) }),
    server.get("/bad", fn(_) { server.stream("text/plain", fn(send) { _ = send("x") }).with_header("a b", "c") }),
    server.get("/slow", fn(_) {
        time.sleep(400)
        server.text("done")
    }),
])?
"#,
        &["--allow-serve", "--allow-env"],
    );
    let r = s.get("/events");
    assert!(
        r.contains("transfer-encoding: chunked") && !r.contains("content-length") && r.contains("part 3 é") && r.ends_with("0\r\n\r\n"),
        "{r}"
    );
    let old = s.raw("GET /events HTTP/1.0\r\n\r\n");
    assert!(!old.contains("chunked") && old.contains("\r\n\r\ndata: part 1 é\n\ndata: part 2"), "{old}");
    let head = s.raw("HEAD /events HTTP/1.1\r\nHost: x\r\n\r\n");
    assert!(head.ends_with("\r\n\r\n") && !head.contains("part"), "{head}");
    // The end of a broken answer can be told from a good one, and a wrong header is a 500.
    let r = s.get("/broken");
    assert!(r.contains("half") && !r.ends_with("0\r\n\r\n"), "{r}");
    assert!(s.get("/bad").starts_with("HTTP/1.1 500"));
    // Forty that wait do not wait for each other, however few processors there are.
    let begin = std::time::Instant::now();
    std::thread::scope(|t| {
        for _ in 0..40 {
            t.spawn(|| assert!(s.get("/slow").ends_with("done")));
        }
    });
    assert!(begin.elapsed().as_millis() < 5000, "{:?}", begin.elapsed());
    // The client of the library sees each part when it comes.
    let text = format!(
        r#"
import std.http
import std.time
let a = http.request("GET", "http://{at}/events").open()?
print("{{a.status()}} {{a.headers()["content-type"]}} {{a.is_ok()}}")
let begin = time.now_ms()
var first = -1
while let some(e) = a.next_event()? {{
    if first < 0 {{ first = time.now_ms() - begin }}
    print(e)
}}
print("{{first < 200}} {{time.now_ms() - begin > 400}} {{a.next()?}}")
let b = http.request("GET", "http://{at}/broken").open()?
print(b.next()?)
print(b.next().is_ok())
print(http.request("GET", "http://{at}/none").open()?.rest()?)
"#,
        at = s.1
    );
    let (code, out, err) = reed(&dir, &text, &["--allow-net=127.0.0.1"]);
    assert_eq!(code, 0, "{err}");
    let want = "200 text/event-stream true\npart 1 é\npart 2 é\npart 3 é\n{\"a\":1\n2\ntrue true none\nsome(\"half\")\nfalse\n{\"error\":\"not found\"}\n";
    assert_eq!(out, want);
    let (code, _, err) = reed(&dir, &text, &[]);
    assert!(code == 101 && err.contains("not allowed to connect"), "{err}");
    // When nobody listens any more, `send` says so and the function ends.
    let mut s = s;
    {
        let mut c = TcpStream::connect(&s.1).unwrap();
        c.write_all(b"GET /endless HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        let mut some = [0; 2000];
        c.read_exact(&mut some).unwrap();
    }
    assert_eq!(s.0.wait().unwrap().code(), Some(7));
    std::fs::remove_dir_all(dir).ok();
}

#[cfg(unix)]
#[test]
fn a_server_ends_in_peace() {
    let dir = folder("end");
    let app = r#"
import std.fs
import std.server
import std.time
server.serve(0, [server.get("/", fn(_) {
    time.sleep(600)
    server.text("finished")
})])?
fs.write_text("clean", "yes")?
"#;
    for signal in ["-INT", "-TERM"] {
        let mut s = Server::start(&dir, app, &["--allow-serve", "--allow-write=."]);
        let answer = std::thread::scope(|t| {
            let r = t.spawn(|| s.get("/"));
            std::thread::sleep(std::time::Duration::from_millis(250));
            assert!(Command::new("kill").args([signal, &s.0.id().to_string()]).status().unwrap().success());
            std::thread::sleep(std::time::Duration::from_millis(100));
            assert!(TcpStream::connect(&s.1).is_err(), "takes no more");
            r.join().unwrap()
        });
        assert!(answer.ends_with("finished"), "{answer}");
        assert_eq!(s.0.wait().unwrap().code(), Some(0));
        assert_eq!(std::fs::read_to_string(dir.join("clean")).unwrap(), "yes");
        std::fs::remove_file(dir.join("clean")).unwrap();
    }
    std::fs::remove_dir_all(dir).ok();
}

/// Everything here once stopped the whole server or kept a worker for ever.
const GREEDY: &str = r#"
import std.server
import std.sqlite
import std.json
import std.task
const forever = "WITH RECURSIVE c(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM c) SELECT count(*) AS n FROM c"
fn db() -> sqlite.Db { sqlite.open("data/a.db").expect("open") }
fn ask(work: fn() -> Str) -> fn(server.Request) -> server.Response { fn(_) { server.text(work()) } }
struct Pair { a: List[List[Int]], b: List[List[Int]] }

var limits = server.limits()
limits.database_ms = 700
limits.request_memory = 33554432
_ = db().script("CREATE TABLE IF NOT EXISTS n(x INTEGER); DELETE FROM n; INSERT INTO n VALUES (1)")
let routes = [
    server.get("/ok", ask(fn() { "fine {db().first("SELECT x FROM n", []).expect("read").expect("row").int("x") ?? 0}" })),
    server.get("/query", ask(fn() { "{db().query(forever, []).is_ok()}" })),
    server.get("/again", ask(fn() {
        // Going on after the error must not be possible.
        while true { _ = db().query(forever, []) }
        ""
    })),
    server.get("/write", ask(fn() {
        "{db().execute("UPDATE n SET x = (WITH RECURSIVE c(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM c) SELECT count(*) FROM c)", []).is_ok()}"
    })),
    server.get("/transaction", ask(fn() {
        let r = db().transaction(fn() {
            _ = db().execute("UPDATE n SET x = 99", [])?
            _ = db().query(forever, [])?
            ok(1)
        })
        "{r.is_ok()}"
    })),
    server.get("/within", ask(fn() { match task.within(100, fn() { db().query(forever, []).is_ok() }) { some(_) => "?", none => "stopped" } })),
    server.get("/many-rows", ask(fn() {
        "{db().query("WITH RECURSIVE c(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM c) SELECT x FROM c", []).is_ok()}"
    })),
    server.get("/blob", ask(fn() { "{db().query("SELECT hex(zeroblob(900000000)) AS b", []).is_ok()}" })),
    server.get("/double", ask(fn() {
        var s = "x"
        while true { s = s + s }
        s
    })),
    server.get("/inside", ask(fn() {
        var s = "x"
        while true { s = "{s}{s}" }
        s
    })),
    server.get("/list", ask(fn() {
        var l = [0]
        while true { l.push(1) }
        "{l.len()}"
    })),
    server.get("/copies", ask(fn() {
        let big = List.filled(1000000, 7)
        var all: List[List[Int]] = []
        while true {
            var c = big
            c[0] = all.len()
            all.push(c)
        }
        "{all.len()}"
    })),
    server.get("/repeat", ask(fn() { "ab".repeat(500000000) })),
    server.get("/replace", ask(fn() { "a".repeat(100000).replace("a", "b".repeat(9000)) })),
    server.get("/chars", ask(fn() { "{"a".repeat(20000000).chars().len()}" })),
    server.get("/split", ask(fn() { "{"a,".repeat(9000000).split(",").len()}" })),
    server.get("/show", ask(fn() { "{List.filled(3000, List.filled(3000, 123456))}" })),
    server.get("/json", ask(fn() {
        let l = List.filled(3000, List.filled(3000, 123456))
        json.of(Pair { a: l, b: l }).encode()
    })),
    server.get("/task", ask(fn() {
        let l = task.map([1, 2, 3], fn(n) { List.filled(3000, List.filled(3000, n)) })
        "{l.len()}"
    })),
    server.post("/body", fn(r) {
        let j = json.parse(r.body)
        server.text("{j.is_ok()}")
    }),
]
server.serve_limited(server.Options { address: "127.0.0.1", port: 0, max_body: 20000000 }, limits, fn(r) { server.dispatch(routes, r) })?
"#;

/// The most memory a program held so far, in MB; only Linux tells.
fn peak(id: u32) -> Option<u64> {
    let t = std::fs::read_to_string(format!("/proc/{id}/status")).ok()?;
    let l = t.lines().find(|l| l.starts_with("VmHWM"))?;
    Some(l.split_whitespace().nth(1)?.parse::<u64>().ok()? / 1024)
}

#[test]
fn one_request_cannot_stop_a_server() {
    let dir = folder("greedy");
    std::fs::create_dir(dir.join("data")).unwrap();
    let s = Server::start(&dir, GREEDY, &["--allow-serve", "--allow-read=data", "--allow-write=data"]);
    let fine = || assert!(s.get("/ok").ends_with("fine 1"), "{}", s.get("/ok"));
    fine();
    for path in ["/query", "/again", "/write", "/transaction", "/many-rows"] {
        let begin = std::time::Instant::now();
        let r = s.get(path);
        assert!(r.starts_with("HTTP/1.1 503"), "{path}: {r}");
        assert!(begin.elapsed().as_secs() < 10, "{path}: {:?}", begin.elapsed());
        // Nothing half done is left, and the file is not locked.
        fine();
    }
    assert!(s.get("/within").ends_with("stopped"));
    for path in ["/double", "/inside", "/list", "/copies", "/repeat", "/replace", "/chars", "/split", "/show", "/json", "/task"] {
        let r = s.get(path);
        assert!(r.starts_with("HTTP/1.1 503"), "{path}: {}", &r[..r.len().min(300)]);
        fine();
    }
    // The database says that it is too much, which the program can handle.
    let r = s.get("/blob");
    assert!(r.ends_with("false") || r.starts_with("HTTP/1.1 503"), "{r}");
    // Little text, but many values.
    let body = format!("[{}0]", "0,".repeat(3_000_000));
    let r = s.raw(&format!("POST /body HTTP/1.1\r\nHost: x\r\nContent-Length: {}\r\n\r\n{body}", body.len()));
    assert!(r.starts_with("HTTP/1.1 503"), "{r}");
    // An ordinary body still works.
    let r = s.raw("POST /body HTTP/1.1\r\nHost: x\r\nContent-Length: 5\r\n\r\n[1,2]");
    assert!(r.ends_with("true"), "{r}");
    if let Some(mb) = peak(s.0.id()) {
        assert!(mb < 400, "{mb} MB");
    }
}

#[test]
fn endless_queries_do_not_keep_others_waiting() {
    let dir = folder("queries");
    std::fs::create_dir(dir.join("data")).unwrap();
    let s = Server::start(&dir, GREEDY, &["--allow-serve", "--allow-read=data", "--allow-write=data"]);
    std::thread::scope(|t| {
        // More than there are workers, twice.
        let slow: Vec<_> = (0..130).map(|i| (t.spawn(|| s.get("/query")), i)).collect();
        for (r, i) in slow {
            let r = r.join().unwrap();
            assert!(r.starts_with("HTTP/1.1 503") || r.starts_with("HTTP/1.1 429"), "{i}: {r}");
        }
    });
    assert!(s.get("/ok").ends_with("fine 1"));
}

#[test]
fn many_large_requests_share_what_there_is() {
    let dir = folder("shared");
    let text = r#"
import std.server
import std.time
var limits = server.limits()
limits.request_memory = 100000000
limits.all_memory = 200000000
server.serve_limited(server.Options { address: "127.0.0.1", port: 0, max_body: 1000 }, limits, fn(r) {
    if r.path == "/ok" { return server.text("fine") }
    var l: List[Str] = []
    for i in 0..80 {
        l.push("x".repeat(1000000 + i))
        time.sleep(5)
    }
    server.text("{l.len()}")
})?
"#;
    let s = Server::start(&dir, text, &["--allow-serve"]);
    std::thread::scope(|t| {
        let all: Vec<_> = (0..30).map(|_| t.spawn(|| s.get("/big"))).collect();
        std::thread::sleep(std::time::Duration::from_millis(200));
        // Small ones work meanwhile.
        for _ in 0..5 {
            assert!(s.get("/ok").ends_with("fine"));
        }
        let all: Vec<_> = all.into_iter().map(|r| r.join().unwrap()).collect();
        assert!(all.iter().all(|r| r.ends_with("80") || r.starts_with("HTTP/1.1 503")));
        assert!(all.iter().any(|r| r.starts_with("HTTP/1.1 503")));
    });
    // Everything was given back.
    assert!(s.get("/big").ends_with("80"));
    if let Some(mb) = peak(s.0.id()) {
        assert!(mb < 1000, "{mb} MB");
    }
}

#[test]
fn unfinished_requests_are_limited() {
    let dir = folder("half");
    let s = Server::start(
        &dir,
        "import std.server\nserver.serve(0, [server.get(\"/\", fn(_) { server.text(\"fine\") })])?\n",
        &["--allow-serve"],
    );
    let half = |n: usize| -> Vec<TcpStream> {
        (0..n)
            .map(|_| {
                let mut c = TcpStream::connect(&s.1).unwrap();
                c.write_all(b"GET / HTTP/1.1\r\nHo").ok();
                c
            })
            .collect()
    };
    let some = half(60);
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert!(s.get("/").ends_with("fine"), "sixty are allowed");
    let more = half(40);
    std::thread::sleep(std::time::Duration::from_millis(300));
    let mut c = TcpStream::connect(&s.1).unwrap();
    let mut text = String::new();
    c.read_to_string(&mut text).ok();
    assert!(text.starts_with("HTTP/1.1 429"), "{text}");
    drop((some, more));
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert!(s.get("/").ends_with("fine"));
}

#[test]
fn a_task_can_end_the_work_of_a_database() {
    let dir = folder("dbtask");
    let text = r#"
import std.sqlite
import std.task
let d = sqlite.open("a.db")?
_ = d.script("CREATE TABLE n(x INTEGER)")?
let r = task.within(300, fn() {
    d.query("WITH RECURSIVE c(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM c) SELECT count(*) AS n FROM c", []).is_ok()
})
print(r)
_ = d.execute("INSERT INTO n VALUES (1)", [])?
print(d.query("SELECT x FROM n", [])?.len())
"#;
    let begin = std::time::Instant::now();
    let (code, out, err) = reed(&dir, text, &["--allow-read=.", "--allow-write=."]);
    assert_eq!((code, out.as_str()), (0, "none\n1\n"), "{err}");
    assert!(begin.elapsed().as_secs() < 5);
}

#[test]
fn databases_do_not_pile_up() {
    // 341 files were the end of rc.8: nothing was ever closed.
    let dir = std::env::temp_dir().join(format!("reed-many-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let text = r#"
import std.sqlite

fn main() -> Result[()] {
    let place = "DIR"
    for i in 0..300 {
        let d = sqlite.open("{place}/{i}.db")?
        _ = d.execute("CREATE TABLE t (a)", [])?
        _ = d.execute("INSERT INTO t VALUES (?)", [sqlite.int(i)])?
    }
    // The first one was closed meanwhile, and nobody notices.
    let first = sqlite.open("{place}/0.db")?
    assert_eq(first.query("SELECT a FROM t", [])?.len(), 1)
    // A transaction keeps its database, whatever else is opened inside.
    let r = first.transaction(fn() {
        _ = first.execute("INSERT INTO t VALUES (1)", [])?
        for i in 1..60 { _ = sqlite.open("{place}/{i}.db")?.query("SELECT a FROM t", [])? }
        _ = first.execute("INSERT INTO t VALUES (2)", [])?
        fail("undo")
    })
    let undone: Result[Int] = r
    assert(not undone.is_ok())
    assert_eq(first.query("SELECT a FROM t", [])?.len(), 1)
    for _i in 0..9000 { sqlite.open(":memory:")?.close() }
    let m = sqlite.open(":memory:")?
    m.close()
    assert(not m.query("SELECT 1", []).is_ok())
    var all: List[sqlite.Db] = []
    for _i in 0..4000 { all.push(sqlite.open(":memory:")?) }
    assert(not sqlite.open(":memory:").is_ok())
    ok()
}
"#;
    let file = dir.join("many.reed");
    std::fs::write(&file, text.replace("DIR", &dir.to_string_lossy().replace('\\', "/"))).unwrap();
    let o =
        std::process::Command::new(env!("CARGO_BIN_EXE_reed")).args(["run", "--allow-read", "--allow-write"]).arg(&file).output().unwrap();
    std::fs::remove_dir_all(&dir).ok();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
}

#[test]
fn routes_that_cannot_work_stop_at_the_start() {
    let dir = std::env::temp_dir().join(format!("reed-routes-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for (path, said) in [
        ("/a/*name", "stands alone and last"),
        ("/*/a", "stands alone and last"),
        ("a", "must start with `/`"),
        ("", "must start with `/`"),
        ("/a/*", ""),
        ("/a/:id", ""),
    ] {
        let file = dir.join("r.reed");
        std::fs::write(&file, format!("import std.server\n_ = server.get(\"{path}\", fn(_) {{ server.text(\"\") }})\n")).unwrap();
        let o = std::process::Command::new(env!("CARGO_BIN_EXE_reed")).arg("run").arg(&file).output().unwrap();
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(o.status.success() == said.is_empty() && err.contains(said), "{path}: {err}");
    }
    std::fs::remove_dir_all(&dir).ok();
}

/// Two servers and a loop in one program. Whatever ends first ends the others.
#[test]
fn a_server_runs_beside_other_work() {
    let dir = folder("beside");
    let text = |last: &str| {
        format!(
            r#"
import std.server
import std.task
import std.time
fn main() -> Result[()] {{
    let count = task.shared(0)
    let more = task.shared(0)
    let serve = fn() {{
        server.serve(0, [
            server.get("/", fn(_) {{ server.text("{{count.get() > 2}} {{task.map([1, 2], fn(n) {{ task.within(500, fn() {{ n }}).is_some() }})}}") }}),
            server.get("/inner", fn(_) {{ server.text("{{server.serve(0, [])}}") }}),
            server.get("/end", fn(_) {{
                more.set(1)
                server.text("")
            }})
        ])
    }}
    let work = fn() -> Result[()] {{
        while more.get() == 0 {{
            _ = count.update(fn(n) {{ n + 1 }})
            time.sleep(10)
        }}
        {last}
    }}
    let r = task.race([serve, serve, work])
    print("after")
    r.expect("one ended")
}}
"#
        )
    };
    for (last, code, says) in [("ok()", 0, "after"), ("fail(\"no more\")", 1, "after"), ("panic(\"broken\")", 101, "")] {
        std::fs::write(dir.join("s.reed"), text(last)).unwrap();
        let mut c = Command::new(REED);
        let mut child =
            c.args(["run", "--allow-serve", "s.reed"]).current_dir(&dir).stderr(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let mut err = BufReader::new(child.stderr.take().unwrap());
        let mut lines = String::new();
        while lines.matches("listening on http://").count() < 2 {
            assert!(err.read_line(&mut lines).unwrap() > 0, "{lines}");
        }
        let at = lines.split("listening on http://").last().unwrap().split(' ').next().unwrap().to_string();
        std::thread::spawn(move || std::io::copy(&mut err, &mut std::io::sink()));
        let mut s = Server(child, at);
        std::thread::sleep(std::time::Duration::from_millis(200));
        let r = s.get("/");
        assert!(r.ends_with("true [true, true]"), "{r}");
        assert!(s.get("/inner").starts_with("HTTP/1.1 500"));
        s.get("/end");
        let begin = std::time::Instant::now();
        let done = loop {
            if let Some(d) = s.0.try_wait().unwrap() {
                break d;
            }
            assert!(begin.elapsed().as_secs() < 15, "it does not end");
            std::thread::sleep(std::time::Duration::from_millis(20));
        };
        let mut out = String::new();
        s.0.stdout.take().unwrap().read_to_string(&mut out).unwrap();
        assert_eq!((done.code(), out.trim()), (Some(code), says));
    }
    std::fs::remove_dir_all(dir).ok();
}

/// Found with a payment shop: each of these lost data or gave something away in 0.1.0-dev.
#[test]
fn a_failed_commit_leaves_nothing_open() {
    let dir = folder("commit");
    let text = r#"
import std.sqlite
let d = sqlite.open("a.db")?
d.script("CREATE TABLE p (id INTEGER PRIMARY KEY); CREATE TABLE c (p INTEGER REFERENCES p(id) DEFERRABLE INITIALLY DEFERRED); CREATE TABLE pay (n INTEGER)")?
let r = d.transaction(fn() { d.execute("INSERT INTO c VALUES (99)", []) })
print(r.is_ok())
print(d.transaction(fn() { d.execute("INSERT INTO pay VALUES (1)", []) }).is_ok())
print(d.execute("INSERT INTO pay VALUES (2)", []).is_ok())
print(d.first("PRAGMA synchronous", [])?.expect("a row").int("synchronous"))
"#;
    let rights = ["--allow-read=.", "--allow-write=."];
    let (code, out, err) = reed(&dir, text, &rights);
    assert_eq!((code, out.as_str()), (0, "false\ntrue\ntrue\nsome(2)\n"), "{err}");
    let count = "import std.sqlite\nprint(sqlite.open(\"a.db\")?.query(\"SELECT * FROM pay\", [])?.len())\n";
    assert_eq!(reed(&dir, count, &rights).1, "2\n", "both are in the file");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(dir.join("a.db")).unwrap().permissions().mode() & 0o777, 0o600);
        // The rights of a file that was there stay as they are.
        std::fs::write(dir.join("b.db"), "").unwrap();
        std::fs::set_permissions(dir.join("b.db"), std::fs::Permissions::from_mode(0o640)).unwrap();
        reed(&dir, "import std.sqlite\nsqlite.open(\"b.db\")?.script(\"CREATE TABLE t (a)\")?\n", &rights);
        assert_eq!(std::fs::metadata(dir.join("b.db")).unwrap().permissions().mode() & 0o777, 0o640);
    }
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_forgotten_transaction_ends_with_its_request() {
    let dir = folder("forgotten");
    let s = Server::start(
        &dir,
        r#"
import std.server
import std.sqlite
fn main() -> Result[()] {
    let d = sqlite.open("a.db")?
    d.script("CREATE TABLE t (n INTEGER)")?
    let count = fn() -> Str { match sqlite.open("a.db") { ok(x) => "{x.query("SELECT n FROM t", []).map(fn(r) { r.len() })}", err(e) => e.message } }
    server.serve(0, [
        server.get("/forget", fn(_) { server.text("{d.script("BEGIN IMMEDIATE; INSERT INTO t VALUES (1)")}") }),
        server.get("/add", fn(_) { server.text("{d.execute("INSERT INTO t VALUES (2)", []).is_ok()}") }),
        server.get("/count", fn(_) { server.text(count()) })
    ])
}
"#,
        &["--allow-serve", "--allow-read=.", "--allow-write=."],
    );
    for _ in 0..20 {
        assert!(s.get("/forget").contains("ok("));
    }
    let begin = std::time::Instant::now();
    assert!(s.get("/add").ends_with("true"));
    assert!(begin.elapsed().as_secs() < 4, "somebody still holds the database");
    assert!(s.get("/count").ends_with("ok(1)"), "{}", s.get("/count"));
    drop(s);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn text_from_outside_cannot_forge_the_log() {
    let dir = folder("log");
    let text = "import std.log\nlog.warn(\"a\\u{1b}[2K\\u{85}\\u{2028}\\u{202e}\\u{0}\\u{9b}é😀 \\\\ \\n2026\")\n";
    let (_, _, err) = reed(&dir, text, &[]);
    assert!(err.trim_end().ends_with("warn  a\\x1b[2K\\xc285\\xe280a8\\xe280ae\\x00\\xc29bé😀 \\\\ \\n2026"), "{err}");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn passwords_wait_for_their_turn() {
    let dir = folder("argon");
    let s = Server::start(
        &dir,
        "import std.server\nimport std.crypto\nserver.serve(0, [server.get(\"/\", fn(_) { server.text(\"{crypto.hash_password(\"abc abc\").is_ok()}\") })])?\n",
        &["--allow-serve"],
    );
    std::thread::scope(|t| {
        for _ in 0..40 {
            t.spawn(|| assert!(s.get("/").ends_with("true")));
        }
    });
    if let Some(mb) = peak(s.0.id()) {
        let cores = std::thread::available_parallelism().unwrap().get() as u64;
        assert!(mb < 150 + 20 * cores, "{mb} MB");
    }
}

/// One small server of ours leads to another. Only what every site may see goes along.
#[test]
fn a_redirect_takes_no_secrets_along() {
    use std::net::TcpListener;
    let dir = folder("redirect");
    let (a, b) = (TcpListener::bind("127.0.0.1:0").unwrap(), TcpListener::bind("127.0.0.1:0").unwrap());
    let (pa, pb) = (a.local_addr().unwrap().port(), b.local_addr().unwrap().port());
    let take = |l: TcpListener, answer: String| {
        std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            let mut got = vec![0; 4000];
            let n = s.read(&mut got).unwrap();
            s.write_all(answer.as_bytes()).unwrap();
            String::from_utf8_lossy(&got[..n]).to_lowercase()
        })
    };
    let first =
        take(a, format!("HTTP/1.1 302 x\r\nLocation: http://localhost:{pb}/there\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"));
    let second = take(b, "HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\nfine".into());
    let text = format!(
        "import std.http\nvar r = http.request(\"GET\", \"http://127.0.0.1:{pa}/\")\nr.headers = [\"authorization\": \"secret1\", \"x-api-key\": \"secret2\", \"accept\": \"text/plain\"]\nprint(r.send()?.body)\n"
    );
    let (_, out, err) = reed(&dir, &text, &["--allow-net=127.0.0.1", "--allow-net=localhost"]);
    assert_eq!(out, "fine\n", "{err}");
    let (first, second) = (first.join().unwrap(), second.join().unwrap());
    assert!(first.contains("secret1") && first.contains("secret2"));
    assert!(!second.contains("secret") && second.contains("accept: text/plain"), "{second}");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_server_does_not_become_a_page() {
    let dir = folder("serverpage");
    std::fs::write(dir.join("s.reed"), "import std.server\nserver.serve(0, [])?\n").unwrap();
    let o = Command::new(REED).args(["build", "s.reed"]).current_dir(&dir).output().unwrap();
    assert!(!o.status.success() && String::from_utf8_lossy(&o.stderr).contains("--exe"));
    assert!(!dir.join("s.html").exists());
    // A page may speak about servers.
    std::fs::write(dir.join("p.reed"), "import web\nfn main() { web.show(web.text(\"import std.server, then server.serve\")) }\n").unwrap();
    let o = Command::new(REED).args(["build", "p.reed"]).current_dir(&dir).output().unwrap();
    assert!(!String::from_utf8_lossy(&o.stderr).contains("--exe"), "{}", String::from_utf8_lossy(&o.stderr));
    std::fs::remove_dir_all(dir).ok();
}
