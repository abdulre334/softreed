//! Threads. Values never cross between them: they are copied into a `Parcel` and built
//! again on the other side, so no program can have a data race.
use crate::natives::Host;
use crate::types::ids;
use crate::value::{Obj, Value};
use crate::vm::{Stop, Trap, Vm};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

const MAX_DEPTH: usize = 5_000;
/// Enough for `MAX_DEPTH` nested parcels.
pub const STACK: usize = 32 << 20;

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
}

pub fn pack(v: &Value, depth: usize) -> Result<Parcel, Stop> {
    if depth > MAX_DEPTH {
        return Err(format!("this value is nested too deeply to hand to a task (more than {MAX_DEPTH} levels)").into());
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
    }
}

type Done = (Result<Parcel, Trap>, Vec<u8>);

/// Calls every function of the list, several at the same time; the results keep the order.
pub fn all(host: &mut Host, jobs: &Value) -> Result<Value, Stop> {
    let Value::List(jobs) = jobs else { return Err("internal error: not a list".into()) };
    let Some(program) = host.program.clone() else { return Err("tasks cannot run here".into()) };
    let todo: Vec<Mutex<Option<Parcel>>> = jobs.iter().map(|j| pack(j, 0).map(|p| Mutex::new(Some(p)))).collect::<Result<_, _>>()?;
    let done: Vec<Mutex<Option<Done>>> = jobs.iter().map(|_| Mutex::new(None)).collect();
    let next = AtomicUsize::new(0);
    // More threads than cores, because tasks often wait for the network or a disk.
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    let count = todo.len().min(cores.max(16));
    host.flush().map_err(|_| Stop::Exit(1))?;
    // Hosts hold values and stay on their thread, so each is made there from plain settings.
    let settings: Vec<_> = (0..count).map(|_| host.child()).collect();
    let started = std::thread::scope(|s| {
        for set in settings {
            let (program, todo, done, next) = (&program, &todo, &done, &next);
            let work = move || {
                let mut host = Host::from_settings(set);
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(job) = todo.get(i).and_then(|j| j.lock().ok()?.take()) else { return };
                    let mut vm = Vm::new(&program.code, &mut host);
                    let r = vm.init().and_then(|()| vm.call_value(&unpack(job), vec![]));
                    let r = r.and_then(|v| match pack(&v, 0) {
                        Ok(p) => Ok(p),
                        Err(Stop::Panic(m)) => Err(Trap::Panic(m, vec![])),
                        Err(Stop::Exit(c)) => Err(Trap::Exit(c)),
                    });
                    host.flush().ok();
                    if let Ok(mut d) = done[i].lock() {
                        *d = Some((r, std::mem::take(&mut host.out)));
                    }
                }
            };
            if std::thread::Builder::new().stack_size(STACK).spawn_scoped(s, work).is_err() {
                return false;
            }
        }
        true
    });
    if !started {
        return Err("the system could not start another thread".into());
    }
    let mut out = vec![];
    for d in done {
        let Some((r, text)) = d.into_inner().ok().flatten() else { return Err("a task ended without a result".into()) };
        host.out.extend(text);
        match r {
            Ok(p) => out.push(unpack(p)),
            Err(Trap::Exit(c)) => return Err(Stop::Exit(c)),
            Err(Trap::Panic(m, t)) => {
                host.deeper = t;
                return Err(Stop::Panic(m));
            }
        }
    }
    Ok(Value::list(out))
}
