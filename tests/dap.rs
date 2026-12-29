//! The debugger for editors, spoken to as VS Code does it, with real programs.
use serde_json::{json, Value as J};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

const REED: &str = env!("CARGO_BIN_EXE_reed");

struct Editor {
    child: Child,
    input: ChildStdin,
    messages: Receiver<J>,
    /// Came while something else was awaited.
    later: Vec<J>,
    seq: u64,
    dir: PathBuf,
    output: String,
}

impl Editor {
    fn new(name: &str, program: &str) -> Editor {
        let dir = std::env::temp_dir().join(format!("reed-dap-{}-{name}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("p.reed"), program).unwrap();
        let mut child = Command::new(REED).arg("dap").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let input = child.stdin.take().unwrap();
        let mut out = BufReader::new(child.stdout.take().unwrap());
        let (tell, messages) = channel();
        std::thread::spawn(move || loop {
            let mut length = 0;
            loop {
                let mut line = String::new();
                if out.read_line(&mut line).unwrap_or(0) == 0 {
                    return;
                }
                if line.trim().is_empty() {
                    break;
                }
                length = line.trim().rsplit(' ').next().unwrap().parse().unwrap();
            }
            let mut body = vec![0; length];
            out.read_exact(&mut body).unwrap();
            tell.send(serde_json::from_slice(&body).unwrap()).ok();
        });
        Editor { child, input, messages, later: vec![], seq: 0, dir, output: String::new() }
    }
    fn file(&self) -> String {
        self.dir.join("p.reed").to_str().unwrap().into()
    }
    fn send(&mut self, mut m: J) -> u64 {
        self.seq += 1;
        m["seq"] = json!(self.seq);
        let s = m.to_string();
        write!(self.input, "Content-Length: {}\r\n\r\n{s}", s.len()).unwrap();
        self.input.flush().unwrap();
        self.seq
    }
    fn until(&mut self, fits: impl Fn(&J) -> bool) -> J {
        if let Some(i) = self.later.iter().position(&fits) {
            return self.later.remove(i);
        }
        loop {
            let m =
                self.messages.recv_timeout(Duration::from_secs(20)).unwrap_or_else(|_| panic!("no answer; still here: {:?}", self.later));
            if m["event"] == "output" {
                self.output += m["body"]["output"].as_str().unwrap();
            } else if fits(&m) {
                return m;
            } else {
                self.later.push(m);
            }
        }
    }
    fn ask(&mut self, command: &str, arguments: J) -> J {
        let seq = self.send(json!({"type": "request", "command": command, "arguments": arguments}));
        self.until(|m| m["request_seq"] == seq)
    }
    fn good(&mut self, command: &str, arguments: J) -> J {
        let m = self.ask(command, arguments);
        assert_eq!(m["success"], true, "{m}");
        m["body"].clone()
    }
    fn event(&mut self, name: &str) -> J {
        self.until(|m| m["event"] == name)["body"].clone()
    }
    /// Starts the program with breakpoints on these lines and returns what the editor hears about them.
    fn start(&mut self, lines: &[u64], more: &J) -> J {
        self.good("initialize", json!({"adapterID": "softreed", "supportsRunInTerminalRequest": more["terminal"]}));
        let mut launch = json!({"program": self.file(), "cwd": self.dir});
        for (k, v) in more.as_object().into_iter().flatten() {
            launch[k] = v.clone();
        }
        self.good("launch", launch);
        if more["terminal"] == true {
            // What VS Code does: run this in its terminal.
            let r = self.until(|m| m["command"] == "runInTerminal");
            let a = &r["arguments"];
            let args: Vec<&str> = a["args"].as_array().unwrap().iter().map(|x| x.as_str().unwrap()).collect();
            let mut c = Command::new(args[0]);
            c.args(&args[1..]).current_dir(a["cwd"].as_str().unwrap()).stdin(Stdio::null()).stdout(Stdio::null());
            for (k, v) in a["env"].as_object().unwrap() {
                c.env(k, v.as_str().unwrap());
            }
            let mut child = c.spawn().unwrap();
            std::thread::spawn(move || child.wait());
            self.send(json!({"type": "response", "request_seq": r["seq"], "command": "runInTerminal", "success": true, "body": {}}));
        }
        self.event("initialized");
        let lines: Vec<J> = lines.iter().map(|l| json!({"line": l})).collect();
        let points = self.good("setBreakpoints", json!({"source": {"path": self.file()}, "breakpoints": lines}));
        self.good("configurationDone", json!({}));
        points["breakpoints"].clone()
    }
    /// "function:line" of every frame.
    fn stack(&mut self, thread: &J) -> Vec<String> {
        let s = self.good("stackTrace", json!({"threadId": thread}));
        s["stackFrames"].as_array().unwrap().iter().map(|f| format!("{}:{}", f["name"].as_str().unwrap(), f["line"])).collect()
    }
    fn values(&mut self, reference: &J) -> Vec<(String, String, J)> {
        let v = self.good("variables", json!({"variablesReference": reference}));
        let text = |j: &J| j.as_str().unwrap().to_string();
        v["variables"].as_array().unwrap().iter().map(|v| (text(&v["name"]), text(&v["value"]), v["variablesReference"].clone())).collect()
    }
    /// The next stop: its reason and the places.
    fn stop(&mut self) -> (String, Vec<String>) {
        let s = self.event("stopped");
        (s["reason"].as_str().unwrap().into(), self.stack(&s["threadId"]))
    }
    fn go(&mut self, command: &str) {
        self.good(command, json!({"threadId": 1}));
    }
}
impl Drop for Editor {
    fn drop(&mut self) {
        self.child.kill().ok();
        self.child.wait().ok();
        std::fs::remove_dir_all(&self.dir).ok();
    }
}

const PROGRAM: &str = r#"struct Point { x: Int, tags: List[Str] }

fn shift(p: Point, by: Int) -> Point {
    var q = p
    q.x += by
    q
}

fn main() {
    let a = Point { x: 1, tags: ["one", "two \"quoted\""] }
    let b = shift(a, 10)
    _ = ["k": some(b)]
    print("x is {b.x}")
}
"#;

#[test]
fn breakpoints_steps_and_values() {
    let mut e = Editor::new("steps", PROGRAM);
    // Line 7 has no statement: the next one that has is used. Behind the end there is none.
    let points = e.start(&[5, 7, 99], &json!({}));
    assert_eq!((&points[0]["verified"], &points[0]["line"]), (&json!(true), &json!(5)));
    assert_eq!(points[1]["line"], 10);
    assert_eq!(points[2]["verified"], false);
    assert_eq!(e.stop(), ("breakpoint".into(), vec!["main:10".into()]));
    e.go("continue");
    assert_eq!(e.stop(), ("breakpoint".into(), vec!["shift:5".into(), "main:11".into()]));
    // The inner function, and its caller, which does not have `b` yet.
    let scopes = e.good("scopes", json!({"frameId": 1}));
    let inner = e.values(&scopes["scopes"][0]["variablesReference"]);
    assert_eq!(inner.iter().map(|v| v.0.as_str()).collect::<Vec<_>>(), ["p", "by", "q"]);
    assert_eq!(inner[1].1, "10");
    let point = e.values(&inner[0].2);
    assert_eq!((point[0].0.as_str(), point[0].1.as_str(), &point[0].2), ("x", "1", &json!(0)));
    let tags = e.values(&point[1].2);
    assert_eq!((tags[1].0.as_str(), tags[1].1.as_str()), ("[1]", r#""two \"quoted\"""#));
    assert_eq!(e.values(&json!(2)).iter().map(|v| v.0.as_str()).collect::<Vec<_>>(), ["a"]);
    assert_eq!(e.good("evaluate", json!({"expression": "p.tags[0]", "frameId": 1}))["result"], "\"one\"");
    assert_eq!(e.ask("evaluate", json!({"expression": "p.x + 1", "frameId": 1}))["success"], false);
    e.go("next");
    assert_eq!(e.stop(), ("step".into(), vec!["shift:6".into(), "main:11".into()]));
    assert_eq!(e.good("evaluate", json!({"expression": "q.x", "frameId": 1}))["result"], "11");
    e.go("stepOut");
    assert_eq!(e.stop(), ("step".into(), vec!["main:12".into()]));
    // Taking the breakpoints away while it stands.
    e.good("setBreakpoints", json!({"source": {"path": e.file()}, "breakpoints": []}));
    e.go("continue");
    assert_eq!(e.event("exited")["exitCode"], 0);
    e.event("terminated");
    assert_eq!(e.output, "x is 11\n");
}

#[test]
fn it_stops_where_a_mistake_happens() {
    let mut e =
        Editor::new("mistake", "fn pick(l: List[Int], n: Int) -> Int {\n    l[n]\n}\nprint(pick([1, 2], 1))\nprint(pick([1, 2], 7))\n");
    e.start(&[], &json!({"stopOnEntry": true}));
    assert_eq!(e.stop(), ("entry".into(), vec!["the script:4".into()]));
    e.go("stepIn");
    assert_eq!(e.stop(), ("step".into(), vec!["pick:2".into(), "the script:4".into()]));
    e.go("continue");
    let s = e.event("stopped");
    assert_eq!(s["reason"], "exception");
    assert!(s["text"].as_str().unwrap().contains("index 7 is out of range"), "{s}");
    assert_eq!(e.stack(&json!(1)), ["pick:2", "the script:5"]);
    assert_eq!(e.values(&json!(1))[1].1, "7");
    e.go("continue");
    assert_eq!(e.event("exited")["exitCode"], 101);
    assert!(e.output.starts_with("2\npanic: index 7"), "{}", e.output);
}

#[test]
fn tasks_pausing_and_ending() {
    let mut e = Editor::new(
        "tasks",
        "import std.task\nfn work(n: Int) -> Int {\n    n * 2\n}\nprint(task.map([1, 2, 3], work))\nvar i = 0\nwhile true {\n    i += 1\n}\n",
    );
    e.start(&[3], &json!({}));
    let mut seen = vec![];
    for _ in 0..3 {
        // Each in its own thread, one after the other.
        let s = e.event("stopped");
        assert_ne!(s["threadId"], 1);
        assert_eq!(e.stack(&s["threadId"])[0], "work:3");
        seen.push(e.good("evaluate", json!({"expression": "n", "frameId": 1}))["result"].as_str().unwrap().to_string());
        e.go("continue");
    }
    seen.sort();
    assert_eq!(seen, ["1", "2", "3"]);
    // Now it runs without end; stop it from outside.
    std::thread::sleep(Duration::from_millis(300));
    e.go("pause");
    let (why, at) = e.stop();
    assert!(why == "pause" && ["the script:7", "the script:8"].contains(&at[0].as_str()), "{why} {at:?}");
    e.good("terminate", json!({}));
    e.event("terminated");
    assert_eq!(e.output, "[2, 4, 6]\n");
}

#[test]
fn errors_and_terminals() {
    let mut e = Editor::new("errors", "let x: Int = \"a\"\n");
    e.good("initialize", json!({}));
    let r = e.ask("launch", json!({"program": e.file(), "cwd": e.dir}));
    assert!(r["success"] == false && e.output.contains("expected Int, found Str"), "{r} {}", e.output);
    let r = e.ask("launch", json!({"program": e.file(), "cwd": e.dir, "permissions": ["; rm -rf /"]}));
    assert!(r["message"].as_str().unwrap().contains("not a permission"), "{r}");
    assert_eq!(e.ask("gotoTargets", json!({}))["success"], false);

    let mut e = Editor::new("terminal", "import std.env\nlet x = 1\nprint(x)\nenv.exit(3)\n");
    e.start(&[3], &json!({"terminal": true}));
    assert_eq!(e.stop(), ("breakpoint".into(), vec!["the script:3".into()]));
    e.go("continue");
    assert_eq!(e.event("exited")["exitCode"], 3);
    // Only the adapter may use this option.
    let o = Command::new(REED).args(["run", "--debug-connect", &e.file()]).output().unwrap();
    assert!(!o.status.success() && String::from_utf8_lossy(&o.stderr).contains("only for `reed dap`"));
}
