//! A small HTTP/1.1 server. Each connection carries one request, which keeps the reading
//! simple and strict: known length, limited size, limited time. One thread per connection
//! reads and writes; a few workers, each with its own VM, run the program.
use crate::driver::render_trap;
use crate::natives::{Host, R};
use crate::task::{pack, unpack, STACK};
use crate::value::Value;
use crate::vm::{Stop, Trap, Vm};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{channel, sync_channel, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const MAX_HEAD: usize = 16 << 10;
const MAX_CONNECTIONS: usize = 512;
const READ_TIME: Duration = Duration::from_secs(20);
const WRITE_TIME: Duration = Duration::from_secs(30);
/// Steps for one request: some ten seconds, then it is stopped.
const FUEL: u64 = 1 << 30;
const MAX_FILE: u64 = 256 << 20;

struct Job {
    parts: Vec<String>,
    body: Vec<u8>,
    reply: Sender<Answer>,
}

struct Answer {
    status: u16,
    headers: Vec<(String, String)>,
    body: Body,
}

enum Body {
    Bytes(Arc<Vec<u8>>),
    File(PathBuf),
}

fn plain(status: u16) -> Answer {
    Answer {
        status,
        headers: vec![("content-type".into(), "text/plain; charset=utf-8".into())],
        body: Body::Bytes(format!("{status} {}\n", reason(status)).into_bytes().into()),
    }
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        201 => "Created",
        204 => "No Content",
        301 => "Moved Permanently",
        302 => "Found",
        303 => "See Other",
        304 => "Not Modified",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        408 => "Request Timeout",
        409 => "Conflict",
        411 => "Length Required",
        413 => "Content Too Large",
        415 => "Unsupported Media Type",
        422 => "Unprocessable Content",
        429 => "Too Many Requests",
        431 => "Request Header Fields Too Large",
        500 => "Internal Server Error",
        501 => "Not Implemented",
        503 => "Service Unavailable",
        _ => "Status",
    }
}

fn token(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
}

/// `+` stays: it means a space only in a query.
pub fn percent(s: &str) -> Option<String> {
    let mut out = vec![];
    let mut b = s.bytes();
    while let Some(c) = b.next() {
        out.push(if c == b'%' {
            let mut digit = || (b.next()? as char).to_digit(16);
            (digit()? * 16 + digit()?) as u8
        } else {
            c
        });
    }
    String::from_utf8(out).ok().filter(|s| !s.contains('\0'))
}

/// The parts of a request, and its body.
type Asked = (Vec<String>, Vec<u8>);

/// Reads one request: [method, path, query, "text" or "bytes", address, name, value, ...] and the body.
/// `None`: nothing was sent.
fn read(s: &mut impl Read, address: &str, limit: usize, late: &dyn Fn() -> bool) -> Result<Option<Asked>, u16> {
    let mut buf = vec![];
    let mut chunk = [0; 4096];
    let mut more = |buf: &mut Vec<u8>| -> Result<usize, u16> {
        if late() {
            return Err(408);
        }
        match s.read(&mut chunk) {
            Ok(n) => {
                buf.extend_from_slice(&chunk[..n]);
                Ok(n)
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => Ok(1),
            Err(_) => Err(408),
        }
    };
    let end = loop {
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break i;
        }
        if buf.len() > MAX_HEAD {
            return Err(431);
        }
        if more(&mut buf)? == 0 {
            return if buf.is_empty() { Ok(None) } else { Err(400) };
        }
    };
    if end > MAX_HEAD {
        return Err(431);
    }
    let head = std::str::from_utf8(&buf[..end]).map_err(|_| 400u16)?;
    let mut lines = head.split("\r\n");
    let mut first = lines.next().unwrap_or("").split(' ');
    let (Some(method), Some(target), Some(version), None) = (first.next(), first.next(), first.next(), first.next()) else {
        return Err(400);
    };
    if !token(method) || !target.starts_with('/') || !matches!(version, "HTTP/1.1" | "HTTP/1.0") {
        return Err(400);
    }
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let mut out = vec![method.into(), percent(path).ok_or(400u16)?, query.into(), String::new(), address.into()];
    let mut length = None;
    let mut host = 0;
    for l in lines {
        let (name, value) = l.split_once(':').ok_or(400u16)?;
        let value = value.trim_matches([' ', '\t']);
        // Also refuses folded lines and spaces before the colon, which have been used for attacks.
        if !token(name) || value.bytes().any(|b| b < 32 && b != b'\t' || b == 127) {
            return Err(400);
        }
        let name = name.to_ascii_lowercase();
        match name.as_str() {
            "transfer-encoding" => return Err(411),
            "content-length" => {
                if length.is_some() || value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
                    return Err(400);
                }
                length = Some(value.parse::<usize>().map_err(|_| 413u16)?);
            }
            "host" => host += 1,
            _ => {}
        }
        match out[5..].chunks(2).position(|c| c[0] == name) {
            Some(i) => {
                let sep = if name == "cookie" { "; " } else { ", " };
                out[5 + i * 2 + 1] += &format!("{sep}{value}");
            }
            None => out.extend([name, value.to_string()]),
        }
    }
    if host != 1 && version == "HTTP/1.1" {
        return Err(400);
    }
    let length = length.unwrap_or(0);
    if length > limit {
        return Err(413);
    }
    let mut body = buf.split_off(end + 4);
    while body.len() < length {
        if more(&mut body)? == 0 {
            return Err(400);
        }
    }
    body.truncate(length);
    out[3] = if std::str::from_utf8(&body).is_ok() { "text" } else { "bytes" }.into();
    Ok(Some((out, body)))
}

fn write(s: &mut impl Write, a: Answer, head_only: bool) -> std::io::Result<()> {
    let (mut a, mut file) = (a, None);
    if let Body::File(p) = &a.body {
        match std::fs::File::open(p).and_then(|f| Ok((f.metadata()?, f))) {
            Ok((m, f)) if m.is_file() && m.len() <= MAX_FILE => file = Some((f, m.len())),
            _ => a = plain(404),
        }
    }
    let text: &[u8] = if let Body::Bytes(b) = &a.body { b } else { &[] };
    let length = file.as_ref().map_or(text.len() as u64, |f| f.1);
    let mut head = format!("HTTP/1.1 {} {}\r\n", a.status, reason(a.status));
    for (k, v) in &a.headers {
        head += &format!("{k}: {v}\r\n");
    }
    if a.status != 204 && a.status != 304 {
        head += &format!("content-length: {length}\r\n");
    }
    head += "x-content-type-options: nosniff\r\nconnection: close\r\n\r\n";
    s.write_all(head.as_bytes())?;
    if !head_only && a.status != 204 && a.status != 304 {
        match file {
            Some((f, n)) => _ = std::io::copy(&mut f.take(n), s)?,
            None => s.write_all(text)?,
        }
    }
    s.flush()
}

/// [status, "body" or "file", content, name, value, ...] from the program, all as bytes.
fn answer(host: &Host, v: &Value) -> Result<Answer, String> {
    let Value::List(l) = v else { return Err("not a response".into()) };
    let part = |i: usize| if let Some(Value::Bytes(b)) = l.get(i) { b.clone() } else { Default::default() };
    // The content may be anything; the rest was text.
    let p: Vec<String> =
        (0..l.len()).map(|i| if i == 2 { String::new() } else { String::from_utf8_lossy(&part(i)).into_owned() }).collect();
    let status = p[0].parse().ok().filter(|s| (200..600).contains(s)).ok_or(format!("{} is not a response status", p[0]))?;
    let mut headers = vec![];
    for c in p[3..].chunks(2) {
        // A line break would let text from outside add headers.
        if !token(&c[0]) || c[1].bytes().any(|b| !(32..=126).contains(&b)) {
            return Err(format!("the header `{}` has a name or value that is not allowed", c[0].escape_debug()));
        }
        if !["content-length", "connection", "transfer-encoding"].contains(&c[0].to_ascii_lowercase().as_str()) {
            headers.push((c[0].clone(), c[1].clone()));
        }
    }
    let body = match p[1].as_str() {
        "file" => Body::File(host.read_path(&String::from_utf8_lossy(&part(2))).map_err(|e| {
            if let Stop::Panic(m) = e {
                m
            } else {
                String::new()
            }
        })?),
        _ => Body::Bytes(part(2)),
    };
    Ok(Answer { status, headers, body })
}

fn serve_one(mut s: TcpStream, jobs: &Sender<Job>, limit: usize) {
    let start = Instant::now();
    s.set_read_timeout(Some(Duration::from_secs(10))).ok();
    s.set_write_timeout(Some(WRITE_TIME)).ok();
    let address = s.peer_addr().map_or(String::new(), |a| a.ip().to_string());
    let (a, head) = match read(&mut s, &address, limit, &|| start.elapsed() > READ_TIME) {
        Ok(None) => return,
        Err(status) => (plain(status), false),
        Ok(Some((parts, body))) => {
            let head = parts[0] == "HEAD";
            let (reply, get) = channel();
            let sent = jobs.send(Job { parts, body, reply }).is_ok();
            (if sent { get.recv().unwrap_or_else(|_| plain(500)) } else { plain(503) }, head)
        }
    };
    let refused = a.status == 413 || a.status == 431;
    if write(&mut s, a, head).is_err() {
        return;
    }
    s.shutdown(std::net::Shutdown::Write).ok();
    if refused {
        // Closing with unread data can destroy the answer on its way; read a little more.
        s.set_read_timeout(Some(Duration::from_millis(500))).ok();
        std::io::copy(&mut (&s).take(1 << 20), &mut std::io::sink()).ok();
    }
}

/// Runs until the process ends.
pub fn listen(host: &mut Host, address: &str, port: i64, limit: usize, handler: &Value) -> R {
    let Some(program) = host.program.clone() else { return Err("a server cannot run here".into()) };
    if host.nesting > 0 {
        return Err("a server cannot start inside a task or another server".into());
    }
    let Ok(port) = u16::try_from(port) else { return Ok(Value::fail(format!("{port} is not a port; use 0 to 65535"))) };
    let listener = match TcpListener::bind((address, port)) {
        Ok(l) => l,
        Err(e) => return Ok(Value::fail(format!("cannot listen on {address}:{port}: {e}"))),
    };
    let at = listener.local_addr().map_or(format!("{address}:{port}"), |a| a.to_string());
    host.flush().map_err(|_| Stop::Exit(1))?;
    eprintln!("listening on http://{at} (stop with Ctrl+C)");
    let (jobs, queue) = channel::<Job>();
    let queue = Arc::new(Mutex::new(queue));
    let count = std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(2, 64);
    let (ready, started) = sync_channel::<Result<(), String>>(count);
    crate::task::active(count as isize);
    for _ in 0..count {
        let (settings, handler, queue, program, ready) =
            (host.child(Default::default()), pack(handler, 0)?, queue.clone(), program.clone(), ready.clone());
        let work = move || {
            let mut host = Host::from_settings(settings);
            let handler = unpack(handler);
            let mut vm = Vm::new(&program.code, &mut host);
            let first = vm.init().map_err(|t| if let Trap::Panic(m, t) = t { render_trap(&program.src, &m, &t) } else { "stopped".into() });
            let mut state = vm.ready();
            if ready.send(first.clone()).is_err() || first.is_err() {
                return;
            }
            loop {
                let Ok(job) = queue.lock().unwrap_or_else(|e| e.into_inner()).recv() else { return };
                host.fuel = FUEL;
                let parts = Value::list(job.parts.into_iter().map(Value::str).collect());
                let mut vm = Vm::with(&program.code, &mut host, state);
                let r = vm.call_value(&handler, vec![parts, Value::Bytes(job.body.into())]);
                state = vm.ready();
                let a = match r {
                    Ok(v) => answer(&host, &v),
                    Err(Trap::Exit(c)) => {
                        host.flush().ok();
                        std::process::exit(c);
                    }
                    Err(Trap::Panic(m, t)) => {
                        // An open transaction must not leak into the next request.
                        host.dbs.clear();
                        Err(render_trap(&program.src, &m, &t))
                    }
                };
                host.flush().ok();
                job.reply
                    .send(a.unwrap_or_else(|why| {
                        // Details are for the log, never for the visitor.
                        eprintln!("a request failed: {}", why.trim_end());
                        plain(500)
                    }))
                    .ok();
            }
        };
        if let Err(e) = std::thread::Builder::new().stack_size(STACK).spawn(work) {
            return Err(format!("the system could not start another thread: {e}").into());
        }
    }
    for _ in 0..count {
        if let Ok(Err(e)) = started.recv() {
            return Err(Stop::Panic(format!("the server could not start\n{e}")));
        }
    }
    let open = Arc::new(AtomicUsize::new(0));
    for s in listener.incoming() {
        let Ok(mut s) = s else {
            // For example too many open files: wait instead of spinning.
            std::thread::sleep(Duration::from_millis(20));
            continue;
        };
        if open.load(Ordering::Relaxed) >= MAX_CONNECTIONS {
            s.set_write_timeout(Some(Duration::from_millis(100))).ok();
            write(&mut s, plain(503), false).ok();
            continue;
        }
        open.fetch_add(1, Ordering::Relaxed);
        let (jobs, count) = (jobs.clone(), open.clone());
        let work = move || {
            serve_one(s, &jobs, limit);
            count.fetch_sub(1, Ordering::Relaxed);
        };
        if std::thread::Builder::new().stack_size(256 << 10).spawn(work).is_err() {
            open.fetch_sub(1, Ordering::Relaxed);
        }
    }
    Ok(Value::ok(Value::Unit))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn try_read(text: &str) -> Result<Option<Asked>, u16> {
        read(&mut text.as_bytes(), "ip", 10, &|| false)
    }

    #[test]
    fn requests_are_read_strictly() {
        let (r, body) = try_read("POST /a%20b?x=1 HTTP/1.1\r\nHost: h\r\nContent-Length: 2\r\nCookie: a=1\r\ncookie: b=2\r\n\r\nhiEXTRA")
            .unwrap()
            .unwrap();
        assert_eq!(r[..5], ["POST", "/a b", "x=1", "text", "ip"]);
        assert_eq!(body, b"hi");
        assert_eq!(r[9..], ["cookie", "a=1; b=2"]);
        assert_eq!(try_read(""), Ok(None));
        let bad = |head: &str, want: u16| assert_eq!(try_read(&format!("{head}\r\n\r\n")), Err(want), "{head}");
        bad("GET / HTTP/1.1", 400); // no Host
        bad("GET / HTTP/1.1\r\nHost: a\r\nHost: b", 400);
        bad("GET / HTTP/2\r\nHost: a", 400);
        bad("GET http://x/ HTTP/1.1\r\nHost: a", 400);
        bad("GET  / HTTP/1.1\r\nHost: a", 400);
        bad("GET /%zz HTTP/1.1\r\nHost: a", 400);
        bad("GET /%00 HTTP/1.1\r\nHost: a", 400);
        bad("GET /%ff HTTP/1.1\r\nHost: a", 400);
        bad("GET / HTTP/1.1\r\nHost: a\r\nX : 1", 400);
        bad("GET / HTTP/1.1\r\nHost: a\r\n folded", 400);
        bad("GET / HTTP/1.1\r\nHost: a\r\nx: a\nb: c", 400);
        bad("GET / HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: chunked", 411);
        bad("GET / HTTP/1.1\r\nHost: a\r\nContent-Length: 1\r\nContent-Length: 1", 400);
        bad("GET / HTTP/1.1\r\nHost: a\r\nContent-Length: +1", 400);
        bad("GET / HTTP/1.1\r\nHost: a\r\nContent-Length: 11", 413);
        bad("GET / HTTP/1.1\r\nHost: a\r\nContent-Length: 99999999999999999999999", 413);
        bad("GET / HTTP/1.1\r\nHost: a\r\nContent-Length: 5", 400); // ends too early
        assert_eq!(try_read(&format!("GET / HTTP/1.1\r\nHost: {}\r\n\r\n", "a".repeat(20_000))), Err(431));
        assert_eq!(read(&mut "GET".as_bytes(), "ip", 10, &|| true), Err(408));
    }

    #[test]
    fn headers_cannot_be_smuggled_out() {
        let host = Host::new(Default::default(), vec![], false);
        let v = |p: &[&str]| Value::list(p.iter().map(|s| Value::Bytes(s.as_bytes().to_vec().into())).collect());
        assert!(answer(&host, &v(&["200", "body", "", "x", "a\r\nset-cookie: b=1"])).is_err());
        assert!(answer(&host, &v(&["200", "body", "", "x y", "a"])).is_err());
        assert!(answer(&host, &v(&["99", "body", ""])).is_err());
        assert!(answer(&host, &v(&["200", "file", "/etc/passwd"])).is_err(), "needs permission");
        assert!(answer(&host, &v(&["200", "body", "", "x", "a"])).is_ok());
    }
}
