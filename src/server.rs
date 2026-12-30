//! A small HTTP/1.1 server. Each connection carries one request, which keeps the reading
//! simple and strict: known length, limited size, limited time. One thread per connection
//! reads and writes; a few workers, each with its own VM, run the program.
use crate::driver::render_trap;
use crate::memory::Purse;
use crate::natives::{Host, Program, Settings, R};
use crate::task::{pack, unpack, Parcel, STACK};
use crate::value::Value;
use crate::vm::{Stop, Trap, Vm};
use std::collections::{HashMap, VecDeque};
use std::io::{Read, Write};
use std::net::IpAddr;
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, sync_channel, Receiver, Sender, SyncSender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

const MAX_HEAD: usize = 16 << 10;
/// Requests that the program works on at the same time.
const MAX_WORKERS: usize = 64;
/// For requests that still run when the program is asked to end.
const LAST_TIME: Duration = Duration::from_secs(10);
const READ_TIME: Duration = Duration::from_secs(20);
const WRITE_TIME: Duration = Duration::from_secs(30);
/// Who sends or takes at least this many bytes in a second gets more time.
const SLOWEST: u64 = 10_000;
/// Steps for one request: some ten seconds, then it is stopped.
const FUEL: u64 = 1 << 30;
const MAX_FILE: u64 = 256 << 20;

/// What a server allows. The program can change it with `server.limits()`.
#[derive(Clone)]
pub struct Limits {
    pub body: usize,
    pub request_memory: isize,
    pub all_memory: isize,
    pub database: Duration,
    pub connections: usize,
    /// Requests of one address that are not complete yet.
    pub per_client: usize,
    /// Requests of one address that the program works on at the same time.
    pub busy_per_client: usize,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Who asks. One household or company has a whole /64 of IPv6 addresses.
type Client = IpAddr;
fn client(a: IpAddr) -> Client {
    match a.to_canonical() {
        IpAddr::V6(a) => {
            let s = a.segments();
            IpAddr::from([s[0], s[1], s[2], s[3], 0, 0, 0, 0])
        }
        a => a,
    }
}

// ---- who may come in ----

const READING: u8 = 0;
const WAITING: u8 = 1;
const RUNNING: u8 = 2;
const WRITING: u8 = 3;

/// One open connection.
struct Ticket {
    client: Client,
    stage: AtomicU8,
    /// It had to make room for somebody else.
    gone: AtomicBool,
    stream: Option<TcpStream>,
}
impl Ticket {
    fn is(&self, stage: u8) -> bool {
        self.stage.load(Ordering::Relaxed) == stage
    }
}

/// All open connections, oldest first.
struct Door {
    limits: Limits,
    open: Mutex<Vec<Arc<Ticket>>>,
    /// Bytes of bodies that no worker has taken yet, and of answers on their way.
    bodies: AtomicUsize,
}

impl Door {
    /// Lets a connection in, or gives the status to refuse it with. When all places are taken,
    /// whoever has the most gives one up for somebody with fewer.
    fn enter(&self, client: Client, stream: Option<TcpStream>) -> Result<Arc<Ticket>, u16> {
        let mut open = lock(&self.open);
        let mine = open.iter().filter(|t| t.client == client);
        if mine.clone().filter(|t| t.is(READING)).count() >= self.limits.per_client {
            return Err(429);
        }
        if open.len() >= self.limits.connections {
            let mine = mine.count();
            let mut count: HashMap<Client, usize> = HashMap::new();
            for t in open.iter() {
                *count.entry(t.client).or_default() += 1;
            }
            // Work that has begun is never thrown away.
            let give = open.iter().enumerate().filter(|(_, t)| !t.is(RUNNING) && count[&t.client] > mine + 1);
            let Some((i, _)) = give.max_by_key(|(i, t)| (count[&t.client], std::cmp::Reverse(*i))) else { return Err(503) };
            let t = open.remove(i);
            t.gone.store(true, Ordering::Relaxed);
            if let Some(s) = &t.stream {
                s.shutdown(std::net::Shutdown::Both).ok();
            }
        }
        let t = Arc::new(Ticket { client, stage: AtomicU8::new(READING), gone: AtomicBool::new(false), stream });
        open.push(t.clone());
        Ok(t)
    }
    fn leave(&self, t: &Arc<Ticket>) {
        lock(&self.open).retain(|o| !Arc::ptr_eq(o, t));
    }
    fn len(&self) -> usize {
        lock(&self.open).len()
    }
}

/// The part of the waiting bodies that one request has; given back when it is dropped.
struct Room<'a>(&'a Door, usize);
impl Room<'_> {
    fn take(&mut self, n: usize) -> Result<(), u16> {
        self.1 += n;
        // One full body always fits, or a large `max_body` could never be used.
        let most = (self.0.limits.all_memory as usize / 2).max(self.0.limits.body.saturating_mul(2));
        let before = self.0.bodies.fetch_add(n, Ordering::Relaxed);
        // Small ones always fit, so large ones of others cannot shut anybody out.
        if self.1 > 1 << 16 && before + n > most {
            return Err(503);
        }
        Ok(())
    }
}
impl Drop for Room<'_> {
    fn drop(&mut self) {
        self.0.bodies.fetch_sub(self.1, Ordering::Relaxed);
    }
}

// ---- whose turn it is ----

/// Requests that wait for a worker. The next one is that of the client for whom the fewest are
/// worked on, so one busy client cannot keep others waiting.
#[derive(Default)]
struct Queue {
    waiting: Vec<(Client, VecDeque<Job>)>,
    running: HashMap<Client, usize>,
}
impl Queue {
    fn add(&mut self, client: Client, job: Job) {
        match self.waiting.iter_mut().find(|w| w.0 == client) {
            Some(w) => w.1.push_back(job),
            None => self.waiting.push((client, VecDeque::from([job]))),
        }
    }
    fn next(&mut self, most: usize) -> Option<(Client, Job)> {
        let busy = |c: &Client| self.running.get(c).copied().unwrap_or(0);
        let i = (0..self.waiting.len()).filter(|i| busy(&self.waiting[*i].0) < most).min_by_key(|i| busy(&self.waiting[*i].0))?;
        // To the end of the line, so that equal clients take turns.
        let (client, mut jobs) = self.waiting.remove(i);
        let job = jobs.pop_front()?;
        if !jobs.is_empty() {
            self.waiting.push((client, jobs));
        }
        *self.running.entry(client).or_default() += 1;
        Some((client, job))
    }
    fn done(&mut self, client: Client) {
        if let Some(n) = self.running.get_mut(&client) {
            *n -= 1;
            if *n == 0 {
                self.running.remove(&client);
            }
        }
    }
}

struct Job {
    ticket: Arc<Ticket>,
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
    Bytes(Vec<u8>),
    File(PathBuf),
    /// Comes while the program makes it. Without `End` something went wrong.
    Stream(Receiver<Part>),
}

enum Part {
    Text(String),
    End,
}

/// Where `push` sends its text.
#[derive(Default)]
pub struct Writing {
    /// Of the request that runs now.
    reply: Option<Sender<Answer>>,
    to: Option<SyncSender<Part>>,
    /// Without a request, as in tests: the text itself.
    kept: String,
}

/// Set when the program is asked to end.
static STOP: AtomicBool = AtomicBool::new(false);

/// The head of an answer goes out; what `push` gets follows.
pub fn begin(h: &mut Host, v: &Value) -> R {
    let mut a = answer(h, v).map_err(Stop::Panic)?;
    // Few, so that a slow reader slows the program down instead of filling the memory.
    let (to, from) = sync_channel(16);
    a.body = Body::Stream(from);
    h.writing.to = Some(to);
    if let Some(r) = h.writing.reply.take() {
        r.send(a).ok();
    }
    Ok(Value::Unit)
}
/// `false`: nobody listens any more.
pub fn push(h: &mut Host, text: &str) -> bool {
    if STOP.load(Ordering::Relaxed) {
        return false;
    }
    match &h.writing.to {
        Some(to) => text.is_empty() || to.send(Part::Text(text.into())).is_ok(),
        None => {
            h.writing.kept += text;
            true
        }
    }
}
pub fn finish(h: &mut Host) -> String {
    if let Some(to) = h.writing.to.take() {
        to.send(Part::End).ok();
    }
    std::mem::take(&mut h.writing.kept)
}

fn plain(status: u16) -> Answer {
    Answer {
        status,
        headers: vec![("content-type".into(), "text/plain; charset=utf-8".into())],
        body: Body::Bytes(format!("{status} {}\n", reason(status)).into_bytes()),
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

/// The parts of a request, its body, and whether it speaks HTTP/1.1.
type Asked = (Vec<String>, Vec<u8>, bool);

/// Reads one request: [method, path, query, "text" or "bytes", address, name, value, ...] and the body.
/// `None`: nothing was sent.
/// `room` is told of every piece and may refuse it.
fn read(s: &mut impl Read, address: &str, limit: usize, room: &mut dyn FnMut(usize) -> Result<(), u16>) -> Result<Option<Asked>, u16> {
    let mut buf = vec![];
    let mut chunk = [0; 4096];
    let mut more = |buf: &mut Vec<u8>| -> Result<usize, u16> {
        room(0)?;
        match s.read(&mut chunk) {
            Ok(n) => {
                room(n)?;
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
    let modern = version == "HTTP/1.1";
    let mut body = buf.split_off(end + 4);
    while body.len() < length {
        if more(&mut body)? == 0 {
            return Err(400);
        }
    }
    body.truncate(length);
    out[3] = if std::str::from_utf8(&body).is_ok() { "text" } else { "bytes" }.into();
    Ok(Some((out, body, modern)))
}

fn write(s: &mut impl Write, a: Answer, head_only: bool, modern: bool) -> std::io::Result<()> {
    let (mut a, mut file) = (a, None);
    if let Body::File(p) = &a.body {
        match std::fs::File::open(p).and_then(|f| Ok((f.metadata()?, f))) {
            Ok((m, f)) if m.is_file() && m.len() <= MAX_FILE => file = Some((f, m.len())),
            _ => a = plain(404),
        }
    }
    if let Body::Stream(parts) = &a.body {
        let mut head = format!("HTTP/1.1 {} {}\r\n", a.status, reason(a.status));
        for (k, v) in &a.headers {
            head += &format!("{k}: {v}\r\n");
        }
        if modern {
            head += "transfer-encoding: chunked\r\n";
        }
        head += "x-content-type-options: nosniff\r\nconnection: close\r\n\r\n";
        s.write_all(head.as_bytes())?;
        s.flush()?;
        if head_only {
            return Ok(());
        }
        loop {
            match parts.recv() {
                Ok(Part::Text(t)) if modern => write!(s, "{:x}\r\n{t}\r\n", t.len())?,
                Ok(Part::Text(t)) => s.write_all(t.as_bytes())?,
                Ok(Part::End) if modern => return s.write_all(b"0\r\n\r\n"),
                // Without the last chunk the other side knows that something is missing.
                Ok(Part::End) | Err(_) => return Ok(()),
            }
            s.flush()?;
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
    let part = |i: usize| l.get(i).and_then(|v| v.as_bytes()).cloned().unwrap_or_default();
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

/// Ends an answer that is taken too slowly. Only waiting for the other side counts, so a
/// stream may be as slow as the program makes it.
struct Patient<'a> {
    s: &'a TcpStream,
    waited: Duration,
    sent: u64,
}
impl Write for Patient<'_> {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        if self.waited > WRITE_TIME + Duration::from_secs(self.sent / SLOWEST) {
            return Err(std::io::ErrorKind::TimedOut.into());
        }
        let begin = Instant::now();
        let n = self.s.write(b);
        self.waited += begin.elapsed();
        self.sent += *n.as_ref().unwrap_or(&0) as u64;
        n
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.s.flush()
    }
}

fn serve_one(mut s: TcpStream, work: &Work, ticket: &Arc<Ticket>) {
    let start = Instant::now();
    s.set_read_timeout(Some(Duration::from_secs(10))).ok();
    s.set_write_timeout(Some(WRITE_TIME)).ok();
    let address = s.peer_addr().map_or(String::new(), |a| a.ip().to_string());
    let mut bodies = Room(&work.door, 0);
    let mut room = |n: usize| {
        if start.elapsed() > READ_TIME + Duration::from_secs(bodies.1 as u64 / SLOWEST) {
            return Err(408);
        }
        bodies.take(n)
    };
    let (a, head, modern) = match read(&mut s, &address, work.door.limits.body, &mut room) {
        Ok(None) => return,
        Err(status) => (plain(status), false, true),
        Ok(Some((parts, body, modern))) => {
            let head = parts[0] == "HEAD";
            let (reply, get) = channel();
            ticket.stage.store(WAITING, Ordering::Relaxed);
            lock(&work.queue).add(ticket.client, Job { ticket: ticket.clone(), parts, body, reply });
            work.more.notify_one();
            (get.recv().unwrap_or_else(|_| plain(500)), head, modern)
        }
    };
    drop(bodies);
    // Answers that nobody takes must not pile up.
    let mut answers = Room(&work.door, 0);
    let a = match &a.body {
        Body::Bytes(b) if answers.take(b.len()).is_err() => {
            eprintln!("a request failed: too many large answers wait for their visitors");
            plain(503)
        }
        _ => a,
    };
    // A stream still has its worker.
    if !matches!(a.body, Body::Stream(_)) {
        ticket.stage.store(WRITING, Ordering::Relaxed);
    }
    let refused = a.status == 413 || a.status == 431;
    if write(&mut Patient { s: &s, waited: Duration::ZERO, sent: 0 }, a, head, modern).is_err() {
        return;
    }
    s.shutdown(std::net::Shutdown::Write).ok();
    if refused {
        // Closing with unread data can destroy the answer on its way; read a little more.
        s.set_read_timeout(Some(Duration::from_millis(500))).ok();
        std::io::copy(&mut (&s).take(1 << 20), &mut std::io::sink()).ok();
    }
}

/// What all workers of a server share.
struct Work {
    program: Arc<Program>,
    door: Door,
    purse: Arc<Purse>,
    queue: Mutex<Queue>,
    more: Condvar,
    /// Workers that wait for something to do, and all of them.
    idle: AtomicUsize,
    count: AtomicUsize,
    limit: usize,
}

/// A transaction that a request began by hand and forgot must not swallow the next request.
fn close_open(host: &mut Host) {
    host.dbs.retain(|d| !d.1.in_transaction());
}

type Ready = Option<SyncSender<Result<(), String>>>;

/// Answers requests until the server ends. A worker that waits, for example for another
/// service, must not keep visitors waiting; so whoever takes the last free place makes another.
fn worker(work: &Arc<Work>, settings: Settings, handler: Parcel, ready: Ready) {
    let spare = settings.clone();
    let mut host = Host::from_settings(settings);
    let handler = unpack(handler);
    let program = work.program.clone();
    let mut vm = Vm::new(&program.code, &mut host);
    let first = vm.init().map_err(|t| if let Trap::Panic(m, t) = t { render_trap(&program.src, &m, &t) } else { "stopped".into() });
    let mut state = vm.ready();
    let bad = first.is_err();
    if ready.is_some_and(|r| r.send(first).is_err()) || bad {
        return;
    }
    loop {
        work.idle.fetch_add(1, Ordering::SeqCst);
        let (client, job) = {
            let mut q = lock(&work.queue);
            loop {
                match q.next(work.door.limits.busy_per_client) {
                    Some(x) => break x,
                    None => q = work.more.wait(q).unwrap_or_else(PoisonError::into_inner),
                }
            }
        };
        let last = work.idle.fetch_sub(1, Ordering::SeqCst) == 1;
        if last && work.count.fetch_add(1, Ordering::SeqCst) < work.limit {
            crate::task::active(1);
            let more = pack(&handler, 0).ok().is_some_and(|h| {
                let (work, spare) = (work.clone(), spare.clone());
                std::thread::Builder::new().stack_size(STACK).spawn(move || worker(&work, spare, h, None)).is_ok()
            });
            if !more {
                crate::task::active(-1);
                work.count.fetch_sub(1, Ordering::SeqCst);
            }
        } else if last {
            work.count.fetch_sub(1, Ordering::SeqCst);
        }
        job.ticket.stage.store(RUNNING, Ordering::Relaxed);
        let done = |work: &Work| {
            lock(&work.queue).done(client);
            // Several, because the one that wakes may not take this client's next request.
            work.more.notify_all();
        };
        // Nobody waits for this answer any more.
        if job.ticket.gone.load(Ordering::Relaxed) {
            done(work);
            continue;
        }
        host.fuel = FUEL;
        host.db_time = Some(work.door.limits.database);
        // What the request before had in memory is over.
        host.dbs.retain(|d| !d.0.starts_with(":memory:"));
        // The body came from another thread.
        host.count_memory(work.purse.clone(), job.body.len());
        host.writers.clear();
        host.writing = Writing { reply: Some(job.reply.clone()), ..Writing::default() };
        let parts = Value::list(job.parts.into_iter().map(Value::str).collect());
        let mut vm = Vm::with(&program.code, &mut host, state);
        let r = vm.call_value(&handler, vec![parts, Value::bytes(job.body)]);
        state = vm.ready();
        // Already on its way if it came bit by bit.
        let sent = host.writing.reply.is_none();
        host.writing = Writing::default();
        let (limited, r) = (host.limited, r);
        let a = match r {
            Ok(_) if sent => {
                close_open(&mut host);
                host.share = None;
                host.mark = isize::MAX;
                done(work);
                continue;
            }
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
        close_open(&mut host);
        host.flush().ok();
        // Nothing is counted while this worker waits.
        host.share = None;
        host.mark = isize::MAX;
        done(work);
        job.reply
            .send(a.unwrap_or_else(|why| {
                // Details are for the log, never for the visitor.
                eprintln!("a request failed: {}", why.trim_end());
                plain(if limited { 503 } else { 500 })
            }))
            .ok();
    }
}

/// The loop that waits for connections looks again whether it should end.
fn wake(at: std::net::SocketAddr) {
    let ip = if at.ip().is_unspecified() { std::net::Ipv4Addr::LOCALHOST.into() } else { at.ip() };
    TcpStream::connect_timeout(&(ip, at.port()).into(), Duration::from_secs(1)).ok();
}

/// Ctrl+C, or the system: the first time lets `listen` end, the second time ends at once.
fn stop_on_signal(at: std::net::SocketAddr) {
    let ask = move || {
        if STOP.swap(true, Ordering::SeqCst) {
            std::process::exit(130);
        }
        wake(at);
    };
    // Without it, for example a second server in one program, the system simply ends the program.
    ctrlc::set_handler(ask).ok();
}

/// Runs until the program is asked to end.
pub fn listen(host: &mut Host, address: &str, port: i64, limits: Limits, handler: &Value) -> R {
    let Some(program) = host.program.clone() else { return Err("a server cannot run here".into()) };
    // Only a request has a share of the memory, and so have the tasks that it starts.
    if host.share.is_some() {
        return Err("a server cannot start inside a request of another server".into());
    }
    let Ok(port) = u16::try_from(port) else { return Ok(Value::fail(format!("{port} is not a port; use 0 to 65535"))) };
    let listener = match TcpListener::bind((address, port)) {
        Ok(l) => l,
        Err(e) => return Ok(Value::fail(format!("cannot listen on {address}:{port}: {e}"))),
    };
    let at = listener.local_addr().map_or(format!("{address}:{port}"), |a| a.to_string());
    host.flush().map_err(|_| Stop::Exit(1))?;
    let count = std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(2, 64);
    let work = Arc::new(Work {
        program,
        purse: Purse::new(limits.request_memory, limits.all_memory),
        door: Door { limits, open: Mutex::default(), bodies: AtomicUsize::new(0) },
        queue: Mutex::default(),
        more: Condvar::new(),
        idle: AtomicUsize::new(0),
        count: AtomicUsize::new(count),
        limit: MAX_WORKERS.max(count),
    });
    let (ready, started) = sync_channel::<Result<(), String>>(count);
    crate::task::active(count as isize);
    for _ in 0..count {
        let (mut settings, handler, work, ready) = (host.child(Default::default()), pack(handler, 0)?, work.clone(), ready.clone());
        // A request may use as many tasks inside each other, no matter where the server runs.
        settings.nesting = 1;
        let run = move || worker(&work, settings, handler, Some(ready));
        if let Err(e) = std::thread::Builder::new().stack_size(STACK).spawn(run) {
            return Err(format!("the system could not start another thread: {e}").into());
        }
    }
    for _ in 0..count {
        if let Ok(Err(e)) = started.recv() {
            return Err(Stop::Panic(format!("the server could not start\n{e}")));
        }
    }
    let outer = host.cancel.clone();
    let over = move || STOP.load(Ordering::SeqCst) || outer.as_ref().is_some_and(|c| c.wanted());
    if let Ok(a) = listener.local_addr() {
        stop_on_signal(a);
        // Beside other tasks: it ends with them too, and so does every server of the program.
        if host.cancel.is_some() {
            let over = over.clone();
            std::thread::spawn(move || {
                while !over() {
                    std::thread::sleep(Duration::from_millis(50));
                }
                wake(a);
            });
        }
    }
    eprintln!("listening on http://{at} (stop with Ctrl+C)");
    // Closing with unread data can destroy the answer on its way. So whoever is refused stays a
    // moment, in one thread for all; if too many come, the rest is closed at once.
    let (bye, leaving) = sync_channel::<(TcpStream, Instant)>(256);
    std::thread::spawn(move || {
        for (mut s, since) in leaving {
            std::thread::sleep(Duration::from_millis(200).saturating_sub(since.elapsed()));
            s.set_nonblocking(true).ok();
            std::io::copy(&mut Read::by_ref(&mut s).take(1 << 20), &mut std::io::sink()).ok();
        }
    });
    for s in listener.incoming() {
        if over() {
            break;
        }
        let Ok(mut s) = s else {
            // For example too many open files: wait instead of spinning.
            std::thread::sleep(Duration::from_millis(20));
            continue;
        };
        // Without an address it is already closed again.
        let Ok(from) = s.peer_addr() else { continue };
        let ticket = match work.door.enter(client(from.ip()), s.try_clone().ok()) {
            Ok(t) => t,
            Err(status) => {
                s.set_write_timeout(Some(Duration::from_millis(100))).ok();
                write(&mut s, plain(status), false, true).ok();
                s.shutdown(std::net::Shutdown::Write).ok();
                bye.try_send((s, Instant::now())).ok();
                continue;
            }
        };
        let (all, mine) = (work.clone(), ticket.clone());
        let run = move || {
            serve_one(s, &all, &mine);
            all.door.leave(&mine);
        };
        if std::thread::Builder::new().stack_size(256 << 10).spawn(run).is_err() {
            work.door.leave(&ticket);
        }
    }
    drop(listener);
    eprintln!("stopping; requests that run are finished first");
    let begin = Instant::now();
    while work.door.len() > 0 && begin.elapsed() < LAST_TIME {
        std::thread::sleep(Duration::from_millis(10));
    }
    Ok(Value::ok(Value::Unit))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn try_read(text: &str) -> Result<Option<Asked>, u16> {
        read(&mut text.as_bytes(), "ip", 10, &mut |_| Ok(()))
    }

    #[test]
    fn requests_are_read_strictly() {
        let (r, body, modern) =
            try_read("POST /a%20b?x=1 HTTP/1.1\r\nHost: h\r\nContent-Length: 2\r\nCookie: a=1\r\ncookie: b=2\r\n\r\nhiEXTRA")
                .unwrap()
                .unwrap();
        assert_eq!(r[..5], ["POST", "/a b", "x=1", "text", "ip"]);
        assert_eq!(body, b"hi");
        assert!(modern);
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
        assert_eq!(read(&mut "GET".as_bytes(), "ip", 10, &mut |_| Err(408)), Err(408));
    }

    fn at(n: u8) -> Client {
        IpAddr::from([10, 0, 0, n])
    }
    fn limits(connections: usize, per_client: usize) -> Limits {
        Limits {
            body: 10,
            request_memory: 1 << 20,
            all_memory: 1 << 24,
            database: Duration::from_secs(1),
            connections,
            per_client,
            busy_per_client: 2,
        }
    }

    #[test]
    fn nobody_can_take_all_places() {
        let door = Door { limits: limits(8, 6), open: Mutex::default(), bodies: AtomicUsize::new(0) };
        let enter = |n: u8| door.enter(at(n), None);
        let first: Vec<_> = (0..6).map(|_| enter(1).unwrap()).collect();
        assert_eq!(enter(1).err(), Some(429), "too many that are not complete");
        // Complete ones do not count for that limit, but for all places.
        first[0].stage.store(RUNNING, Ordering::Relaxed);
        first[1].stage.store(WAITING, Ordering::Relaxed);
        enter(1).unwrap();
        enter(1).unwrap();
        first[2].stage.store(WRITING, Ordering::Relaxed);
        assert_eq!(enter(1).err(), Some(503));
        // Others still get in: the oldest that nobody works on makes room.
        for _ in 0..3 {
            enter(2).unwrap();
        }
        let gone: Vec<bool> = first.iter().map(|t| t.gone.load(Ordering::Relaxed)).collect();
        assert_eq!(gone, [false, true, true, true, false, false]);
        assert_eq!(door.len(), 8);
        // Five and three: one more would only turn it around.
        enter(2).unwrap();
        assert_eq!(enter(2).err(), Some(503));
        enter(3).unwrap();
        door.leave(&first[0]);
        assert_eq!(door.len(), 7);
    }

    #[test]
    fn clients_take_turns() {
        let mut q = Queue::default();
        let door = Door { limits: limits(99, 99), open: Mutex::default(), bodies: AtomicUsize::new(0) };
        for (who, name) in [(1, "a"), (1, "b"), (1, "c"), (1, "d"), (2, "x"), (2, "y"), (3, "z")] {
            let job = Job { ticket: door.enter(at(who), None).unwrap(), parts: vec![name.into()], body: vec![], reply: channel().0 };
            q.add(at(who), job);
        }
        let mut names = vec![];
        while let Some((_, j)) = q.next(2) {
            names.push(j.parts[0].clone());
        }
        // Two at most for each; `c` and `d` wait until something is done.
        assert_eq!(names, ["a", "x", "z", "b", "y"]);
        q.done(at(1));
        assert_eq!(q.next(2).unwrap().1.parts[0], "c");
        assert!(q.next(2).is_none());
        for (who, n) in [(1, 2), (2, 2), (3, 1)] {
            (0..n).for_each(|_| q.done(at(who)));
        }
        assert!(q.running.is_empty());
    }

    #[test]
    fn one_home_is_one_client() {
        let c = |s: &str| client(s.parse().unwrap());
        assert_eq!(c("2001:db8:1:2:3::4"), c("2001:db8:1:2:ffff::1"));
        assert_ne!(c("2001:db8:1:2::1"), c("2001:db8:1:3::1"));
        assert_eq!(c("::ffff:10.0.0.1"), at(1));
        assert_ne!(at(1), at(2));
    }

    #[test]
    fn headers_cannot_be_smuggled_out() {
        let host = Host::new(Default::default(), vec![], false);
        let v = |p: &[&str]| Value::list(p.iter().map(|s| Value::bytes(s.as_bytes().to_vec())).collect());
        assert!(answer(&host, &v(&["200", "body", "", "x", "a\r\nset-cookie: b=1"])).is_err());
        assert!(answer(&host, &v(&["200", "body", "", "x y", "a"])).is_err());
        assert!(answer(&host, &v(&["99", "body", ""])).is_err());
        assert!(answer(&host, &v(&["200", "file", "/etc/passwd"])).is_err(), "needs permission");
        assert!(answer(&host, &v(&["200", "body", "", "x", "a"])).is_ok());
    }
}
