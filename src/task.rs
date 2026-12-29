//! Threads. Values never cross between them: they are copied into a `Parcel` and built
//! again on the other side, so no program can have a data race. What tasks say to each
//! other goes through a `Handle`: a channel, or a shared value that is replaced whole.
use crate::memory::full;
use crate::natives::Host;
use crate::types::ids;
use crate::value::{Native, Obj, Value};
use crate::vm::{Stop, Trap, Vm};
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

const MAX_DEPTH: usize = 5_000;
/// Enough for `MAX_DEPTH` nested parcels.
pub const STACK: usize = 32 << 20;

#[derive(Clone)]
pub enum Parcel {
    Unit,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    /// List, Map (key, value, key, ...) and Set, told apart by the type number
    Many(u32, Vec<Parcel>),
    Obj(bool, u32, u32, Vec<Parcel>),
    Tag(u32, u32),
    Native(Arc<Native>),
}

pub fn pack(v: &Value, depth: usize) -> Result<Parcel, Stop> {
    if depth > MAX_DEPTH {
        return Err(format!("this value is nested too deeply to hand to a task (more than {MAX_DEPTH} levels)").into());
    }
    if full() {
        return Err("no memory left".into());
    }
    let all = |i: &mut dyn Iterator<Item = &Value>| i.map(|v| pack(v, depth + 1)).collect::<Result<Vec<_>, _>>();
    Ok(match v {
        Value::Unit => Parcel::Unit,
        Value::Bool(b) => Parcel::Bool(*b),
        Value::Int(n) => Parcel::Int(*n),
        Value::Float(f) => Parcel::Float(*f),
        Value::Str(s) => Parcel::Str(s.to_string()),
        Value::List(l) => Parcel::Many(ids::LIST, all(&mut l.iter())?),
        Value::Map(m) => Parcel::Many(ids::MAP, all(&mut m.iter().flat_map(|(k, v)| [k, v]))?),
        Value::Set(s) => Parcel::Many(ids::SET, all(&mut s.iter())?),
        Value::Obj(o) => Parcel::Obj(false, o.ty, o.tag, all(&mut o.fields.iter())?),
        Value::Fn(o) => Parcel::Obj(true, o.ty, o.tag, all(&mut o.fields.iter())?),
        Value::Tag(a, b) => Parcel::Tag(*a, *b),
        // The only things that threads really share. Neither can change behind anybody's back.
        Value::Native(n) => Parcel::Native(n.clone()),
    })
}

pub fn unpack(p: Parcel) -> Value {
    let all = |v: Vec<Parcel>| v.into_iter().map(unpack);
    match p {
        Parcel::Unit => Value::Unit,
        Parcel::Bool(b) => Value::Bool(b),
        Parcel::Int(n) => Value::Int(n),
        Parcel::Float(f) => Value::Float(f),
        Parcel::Str(s) => Value::str(s),
        Parcel::Many(ids::LIST, v) => Value::list(all(v).collect()),
        Parcel::Many(ids::SET, v) => Value::Set(Rc::new(all(v).collect())),
        Parcel::Many(_, v) => {
            let mut i = all(v);
            Value::Map(Rc::new(std::iter::from_fn(|| Some((i.next()?, i.next()?))).collect()))
        }
        Parcel::Obj(is_fn, ty, tag, v) => {
            let o = Rc::new(Obj { ty, tag, fields: all(v).collect() });
            if is_fn {
                Value::Fn(o)
            } else {
                Value::Obj(o)
            }
        }
        Parcel::Tag(a, b) => Value::Tag(a, b),
        Parcel::Native(n) => Value::Native(n),
    }
}

// ---- stopping ----

/// Tells tasks to stop. A task sees the wishes of everything it runs inside of.
#[derive(Default)]
pub struct Cancel {
    flag: AtomicBool,
    until: Option<Instant>,
    outer: Option<Arc<Cancel>>,
}

impl Cancel {
    pub fn wanted(&self) -> bool {
        self.flag.load(Ordering::Relaxed)
            || self.until.is_some_and(|t| Instant::now() >= t)
            || self.outer.as_ref().is_some_and(|o| o.wanted())
    }
    /// Time left until the nearest limit.
    pub fn left(&self) -> Option<Duration> {
        let own = self.until.map(|t| t.saturating_duration_since(Instant::now()));
        let outer = self.outer.as_ref().and_then(|o| o.left());
        own.into_iter().chain(outer).min()
    }
}

/// What a stopped task ends with. Nobody sees it: whoever stopped the task does not ask.
pub const STOPPED: &str = "this task was stopped";

/// Waits, but not longer than the task may live.
pub fn sleep(host: &Host, ms: u64) -> Result<(), Stop> {
    let Some(c) = &host.cancel else {
        std::thread::sleep(Duration::from_millis(ms));
        return Ok(());
    };
    let start = Instant::now();
    loop {
        if c.wanted() {
            return Err(STOPPED.into());
        }
        let Some(rest) = Duration::from_millis(ms).checked_sub(start.elapsed()).filter(|r| !r.is_zero()) else { return Ok(()) };
        std::thread::sleep(rest.min(Duration::from_millis(10)));
    }
}

// ---- talking ----

pub struct Handle {
    /// For comparing; also gives handles an order that is the same in every run.
    pub id: u64,
    kind: Kind,
}

impl std::fmt::Debug for Handle {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{}({})", self.name(), self.id)
    }
}

impl Handle {
    pub fn name(&self) -> &'static str {
        match self.kind {
            Kind::Channel(_) => "Channel",
            Kind::Shared(_) => "Shared",
        }
    }
}

enum Kind {
    Channel(Mutex<Queue>),
    /// (how often it was changed, value)
    Shared(Mutex<(u64, Parcel)>),
}

struct Queue {
    items: VecDeque<Parcel>,
    room: usize,
    closed: bool,
}

/// Finds out when nobody can go on. `waiting` counts the threads that looked at their channel
/// since the last change (`epoch`) and found nothing to do; one that was woken but did not
/// look yet is not among them.
struct Watch {
    active: usize,
    waiting: usize,
    epoch: u64,
    stuck: bool,
}

impl Watch {
    fn moved(&mut self) {
        self.epoch += 1;
        self.waiting = 0;
        self.stuck = false;
        CHANGED.notify_all();
    }
    fn check(&mut self) {
        if self.waiting > 0 && self.waiting >= self.active {
            self.stuck = true;
            CHANGED.notify_all();
        }
    }
}
static WATCH: Mutex<Watch> = Mutex::new(Watch { active: 1, waiting: 0, epoch: 0, stuck: false });
static CHANGED: Condvar = Condvar::new();

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Changes the number of running threads. Fewer may mean that all others wait.
pub fn active(change: isize) {
    let mut w = lock(&WATCH);
    w.active = w.active.saturating_add_signed(change);
    w.check();
}

/// Tries `f` until it gives something, sleeping while nothing changes.
fn wait<T>(host: &Host, mut f: impl FnMut() -> Option<T>) -> Result<T, Stop> {
    let mut w = lock(&WATCH);
    loop {
        if let Some(v) = f() {
            w.moved();
            return Ok(v);
        }
        if host.cancel.as_ref().is_some_and(|c| c.wanted()) {
            return Err(STOPPED.into());
        }
        let seen = w.epoch;
        w.waiting += 1;
        w.check();
        while w.epoch == seen && !w.stuck {
            // Somebody may want this task to stop; that is looked at now and then.
            w = CHANGED.wait_timeout(w, Duration::from_millis(20)).unwrap_or_else(PoisonError::into_inner).0;
            if host.cancel.as_ref().is_some_and(|c| c.wanted()) {
                break;
            }
        }
        if w.epoch == seen {
            w.waiting -= 1;
            if w.stuck {
                return Err("every task waits for a channel, so none can go on\n  is a `close()` missing, or a `send` without anybody who receives?".into());
            }
        }
    }
}

static NEXT: AtomicU64 = AtomicU64::new(1);
fn handle(kind: Kind) -> Value {
    Value::Native(Arc::new(Native::Handle(Handle { id: NEXT.fetch_add(1, Ordering::Relaxed), kind })))
}

pub fn channel(room: i64) -> Result<Value, Stop> {
    let room = usize::try_from(room).ok().filter(|r| (1..=1 << 20).contains(r));
    let Some(room) = room else { return Err("a channel has room for 1 to 1048576 values".into()) };
    Ok(handle(Kind::Channel(Mutex::new(Queue { items: VecDeque::new(), room, closed: false }))))
}

fn queue(v: &Value) -> Result<&Mutex<Queue>, Stop> {
    match v {
        Value::Native(n) => match &**n {
            Native::Handle(Handle { kind: Kind::Channel(q), .. }) => Ok(q),
            _ => Err(crate::natives::wrong()),
        },
        _ => Err(crate::natives::wrong()),
    }
}

pub fn send(host: &Host, ch: &Value, v: &Value) -> Result<Value, Stop> {
    let (q, mut p) = (queue(ch)?, Some(pack(v, 0)?));
    let sent = wait(host, || {
        let mut q = lock(q);
        if q.closed {
            return Some(false);
        }
        if q.items.len() >= q.room {
            return None;
        }
        q.items.extend(p.take());
        Some(true)
    })?;
    Ok(Value::Bool(sent))
}

pub fn receive(host: &Host, ch: &Value) -> Result<Value, Stop> {
    let q = queue(ch)?;
    let got = wait(host, || {
        let mut q = lock(q);
        match q.items.pop_front() {
            Some(p) => Some(Some(p)),
            None if q.closed => Some(None),
            None => None,
        }
    })?;
    Ok(Value::option(got.map(unpack)))
}

pub fn close(ch: &Value) -> Result<Value, Stop> {
    let q = queue(ch)?;
    let mut w = lock(&WATCH);
    lock(q).closed = true;
    w.moved();
    Ok(Value::Unit)
}

pub fn shared(v: &Value) -> Result<Value, Stop> {
    Ok(handle(Kind::Shared(Mutex::new((0, pack(v, 0)?)))))
}

fn cell(v: &Value) -> Result<&Mutex<(u64, Parcel)>, Stop> {
    match v {
        Value::Native(n) => match &**n {
            Native::Handle(Handle { kind: Kind::Shared(c), .. }) => Ok(c),
            _ => Err(crate::natives::wrong()),
        },
        _ => Err(crate::natives::wrong()),
    }
}

/// The value now, and how often it was changed.
pub fn look(v: &Value) -> Result<(i64, Value), Stop> {
    let (n, p) = lock(cell(v)?).clone();
    Ok((n as i64, unpack(p)))
}

/// Replaces the value if nobody did since it was looked at; -1 replaces it always.
pub fn swap(v: &Value, seen: i64, new: &Value) -> Result<bool, Stop> {
    let p = pack(new, 0)?;
    let mut c = lock(cell(v)?);
    let good = seen < 0 || c.0 == seen as u64;
    if good {
        *c = (c.0 + 1, p);
    }
    Ok(good)
}

// ---- running ----

/// When the other tasks are stopped.
#[derive(Clone, Copy, PartialEq)]
pub enum Until {
    All,
    FirstDone,
    FirstError,
}

/// More threads than cores, because tasks often wait for the network, a disk or a channel.
pub const MAX_THREADS: usize = 64;
/// Tasks inside tasks inside tasks; deeper ones run one after the other.
pub const MAX_NESTING: usize = 3;

type Done = (usize, Result<Parcel, Trap>, Vec<u8>);

fn is_error(p: &Parcel) -> bool {
    matches!(p, Parcel::Obj(false, ids::RESULT, 1, _))
}

/// Calls every function of the list, several at the same time. The results keep the order;
/// a job that was stopped has none.
pub fn run(host: &mut Host, jobs: &Value, until: Until, ms: i64) -> Result<Value, Stop> {
    let Value::List(jobs) = jobs else { return Err("internal error: not a list".into()) };
    let Some(program) = host.program.clone() else { return Err("tasks cannot run here".into()) };
    let todo: Vec<Mutex<Option<Parcel>>> = jobs.iter().map(|j| pack(j, 0).map(|p| Mutex::new(Some(p)))).collect::<Result<_, _>>()?;
    if todo.is_empty() {
        return Ok(Value::list(vec![]));
    }
    let next = AtomicUsize::new(0);
    let limited = AtomicBool::new(false);
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    let count = todo.len().min(cores.max(MAX_THREADS));
    host.flush().map_err(|_| Stop::Exit(1))?;
    let limit = u64::try_from(ms).ok().filter(|m| *m > 0).and_then(|m| Instant::now().checked_add(Duration::from_millis(m)));
    let cancel = Arc::new(Cancel { flag: AtomicBool::new(false), until: limit, outer: host.cancel.clone() });
    // Hosts hold values and stay on their thread, so each is made there from plain settings.
    let settings: Vec<_> = (0..count).map(|_| host.child(cancel.clone())).collect();
    let (tell, results) = mpsc::channel::<Done>();
    // This thread only waits now.
    active(count as isize - 1);
    let (mut out, mut trap): (Vec<Value>, Option<Trap>) = (vec![Value::NONE; todo.len()], None);
    let mut texts: Vec<Vec<u8>> = vec![vec![]; todo.len()];
    let started = std::thread::scope(|s| {
        let mut good = true;
        for set in settings {
            let (program, todo, next, tell, cancel, limited) = (&program, &todo, &next, tell.clone(), &cancel, &limited);
            let work = move || {
                let mut host = Host::from_settings(set);
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(job) = todo.get(i).and_then(|j| lock(j).take()) else { break };
                    if cancel.wanted() {
                        break;
                    }
                    let mut vm = Vm::new(&program.code, &mut host);
                    let r = vm.init().and_then(|()| vm.call_value(&unpack(job), vec![]));
                    // Without memory the message of the request's share says more.
                    let r = r.and_then(|v| match pack(&v, 0).or_else(|e| host.measure().and(Err(e))) {
                        Ok(p) => Ok(p),
                        Err(Stop::Panic(m)) => Err(Trap::Panic(m, vec![])),
                        Err(Stop::Exit(c)) => Err(Trap::Exit(c)),
                    });
                    limited.fetch_or(host.limited, Ordering::Relaxed);
                    host.flush().ok();
                    if tell.send((i, r, std::mem::take(&mut host.out))).is_err() {
                        break;
                    }
                }
                active(-1);
            };
            if std::thread::Builder::new().stack_size(STACK).spawn_scoped(s, work).is_err() {
                active(-1);
                cancel.flag.store(true, Ordering::Relaxed);
                good = false;
            }
        }
        drop(tell);
        for (i, r, text) in &results {
            let over = cancel.wanted();
            match r {
                // What a task says after it was told to stop does not count.
                Err(Trap::Panic(m, _)) if over && m == STOPPED => continue,
                Ok(_) if over && until == Until::FirstDone && out.iter().any(|v| v.tag() == 0) => continue,
                Ok(p) => {
                    if until == Until::FirstDone || until == Until::FirstError && is_error(&p) {
                        cancel.flag.store(true, Ordering::Relaxed);
                    }
                    out[i] = Value::some(unpack(p));
                }
                Err(t) => {
                    cancel.flag.store(true, Ordering::Relaxed);
                    trap.get_or_insert(t);
                }
            }
            texts[i] = text;
        }
        good
    });
    active(1);
    host.limited |= limited.into_inner();
    host.out.extend(texts.concat());
    if !started {
        return Err("the system could not start another thread".into());
    }
    match trap {
        Some(Trap::Exit(c)) => Err(Stop::Exit(c)),
        Some(Trap::Panic(m, t)) => {
            host.deeper = t;
            Err(Stop::Panic(m))
        }
        None if host.cancel.as_ref().is_some_and(|c| c.wanted()) => Err(STOPPED.into()),
        None => Ok(Value::list(out)),
    }
}
