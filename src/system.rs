//! Functions that need the operating system: network, database, processes, secrets.
//! The browser build has none of them; there each one stops with a clear message.
use crate::natives::Native;
#[cfg(not(feature = "native"))]
use crate::{hir::TypeInfo, natives::Host, value::Value, vm::Stop};

macro_rules! natives {
    ($($name:literal $f:ident $n:literal,)*) => {
        #[cfg(feature = "native")]
        pub static TABLE: &[Native] = &[$(($name, imp::$f, $n),)*];
        #[cfg(not(feature = "native"))]
        pub static TABLE: &[Native] = &[$(($name, unavailable, $n),)*];
    };
}

natives! {
    "std.http.exchange" exchange 6,
    "std.http.exchange_bytes" exchange 6,
    "std.http.begin" begin 6,
    "Stream.head" stream_head 1,
    "Stream.part" stream_part 2,
    "std.server.listen" listen 5,
    "std.server.percent_decode" percent_decode 1,
    "std.server.keep" keep 1,
    "std.server.kept" kept 1,
    "std.server.begin" stream_begin 1,
    "std.server.push" stream_push 1,
    "std.server.finish" stream_finish 0,
    "std.sqlite.connect" db_connect 1,
    "std.sqlite.finish" db_finish 1,
    "std.sqlite.run" db_run 5,
    "std.sqlite.script" db_script 2,
    "std.process.start" process 4,
    "std.crypto.hash_password" hash_password 1,
    "std.crypto.verify_password" verify_password 2,
    "std.crypto.random_token" random_token 0,
    "std.crypto.sha256" sha256 1,
    "std.crypto.same" same 2,
    "std.crypto.sha256_bytes" sha256_bytes 1,
    "std.crypto.hmac_sha256" hmac_sha256 2,
    "std.crypto.random_bytes" random_bytes 1,
}

#[cfg(not(feature = "native"))]
fn unavailable(_: &mut Host, _: &[TypeInfo], _: &mut [Value]) -> Result<Value, Stop> {
    Err("this function is not available in a browser app".into())
}

/// A start for random numbers. In a page the browser gives one instead.
#[cfg(not(feature = "native"))]
pub fn seed() -> u64 {
    1
}
#[cfg(feature = "native")]
pub fn seed() -> u64 {
    let mut b = [0; 8];
    // Not for secrets, so the clock is an acceptable replacement.
    match getrandom::fill(&mut b) {
        Ok(()) => u64::from_le_bytes(b) | 1,
        Err(_) => std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64 | 1),
    }
}

#[cfg(feature = "native")]
pub use imp::Db;
#[cfg(feature = "native")]
mod imp {
    use crate::get;
    use crate::hir::TypeInfo;
    use crate::natives::{get_bytes, Host, R};
    use crate::value::{Native, Obj, Stream, StreamState, Value};
    use crate::vm::Stop;
    use rusqlite::{limits::Limit, types::ValueRef, Connection, OpenFlags};
    use sha2::{Digest, Sha256};
    use std::io::{Read, Write};
    use std::rc::Rc;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    const MAX_BODY: u64 = 64 << 20;

    fn strs(v: Vec<String>) -> Value {
        Value::list(v.into_iter().map(Value::str).collect())
    }
    fn texts(v: &Value) -> Result<Vec<&str>, Stop> {
        let Value::List(l) = v else { return Err(crate::natives::wrong()) };
        l.iter().map(|x| if let Value::Str(s) = x { Ok(s.as_str()) } else { Err(crate::natives::wrong()) }).collect()
    }

    // ---- HTTP client ----

    /// (method, address, [name, value, ...], body, milliseconds, redirects) -> [status, body, name, value, ...],
    /// everything as bytes if the body was given as bytes.
    pub fn exchange(h: &mut Host, _: &[TypeInfo], a: &mut [Value]) -> R {
        ask(h, a, false)
    }

    /// Like `exchange`, but gives a `Stream` as soon as the answer begins.
    pub fn begin(h: &mut Host, _: &[TypeInfo], a: &mut [Value]) -> R {
        ask(h, a, true)
    }

    fn stream(v: &Value) -> Result<&Stream, Stop> {
        match v {
            Value::Native(n) => match &**n {
                Native::Stream(s) => Ok(s),
                _ => Err(crate::natives::wrong()),
            },
            _ => Err(crate::natives::wrong()),
        }
    }
    pub fn stream_head(_: &mut Host, _: &[TypeInfo], a: &mut [Value]) -> R {
        Ok(strs(stream(&a[0])?.head.clone()))
    }

    /// The next part: with 0 whatever is there, with 1 a line. `none` at the end.
    pub fn stream_part(h: &mut Host, _: &[TypeInfo], a: &mut [Value]) -> R {
        const MAX_LINE: usize = 1 << 20;
        let lines = *get!(a, 1, Int) == 1;
        let mut s = stream(&a[0])?.read.lock().unwrap_or_else(|e| e.into_inner());
        let mut buf = vec![0; 16 << 10];
        loop {
            let ready = if lines {
                s.rest.iter().position(|b| *b == b'\n').map(|i| i + 1)
            } else {
                // A letter of several bytes may be cut in two; its start waits for the rest.
                match std::str::from_utf8(&s.rest) {
                    Ok(t) => Some(t.len()),
                    Err(e) if e.error_len().is_none() => Some(e.valid_up_to()),
                    Err(_) => return Ok(Value::fail("the answer is not UTF-8 text")),
                }
                .filter(|n| *n > 0)
            };
            let ready = ready.or((s.ended && !s.rest.is_empty()).then_some(s.rest.len()));
            if let Some(n) = ready {
                let mut part: Vec<u8> = s.rest.drain(..n).collect();
                if lines {
                    while matches!(part.last(), Some(b'\n' | b'\r')) {
                        part.pop();
                    }
                }
                return Ok(match String::from_utf8(part) {
                    Ok(t) => Value::ok(Value::some(Value::str(t))),
                    Err(_) => Value::fail("the answer is not UTF-8 text"),
                });
            }
            if s.ended {
                return Ok(Value::ok(Value::NONE));
            }
            if s.rest.len() > MAX_LINE {
                return Ok(Value::fail("a line of the answer is longer than 1 MB"));
            }
            if h.cancel.as_ref().is_some_and(|c| c.wanted()) {
                return Err(crate::task::STOPPED.into());
            }
            match s.from.read(&mut buf) {
                Ok(0) => s.ended = true,
                Ok(n) => s.rest.extend_from_slice(&buf[..n]),
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(e) => {
                    s.ended = true;
                    s.rest.clear();
                    return Ok(Value::fail(format!("the answer broke off: {e}")));
                }
            }
        }
    }

    fn ask(h: &mut Host, a: &mut [Value], open: bool) -> R {
        let (method, mut url) = (get!(a, 0, Str).to_uppercase(), get!(a, 1, Str).to_string());
        let mut headers: Vec<(String, String)> = texts(&a[2])?.chunks(2).map(|c| (c[0].into(), c[1].into())).collect();
        let raw = a[3].as_bytes().is_some();
        let (mut body, mut ms, redirects) = (
            match &a[3] {
                Value::Str(s) => s.as_bytes().to_vec(),
                b => get_bytes(b)?.clone(),
            },
            *get!(a, 4, Int),
            *get!(a, 5, Int),
        );
        // A task with a time limit does not wait longer than that.
        if let Some(left) = h.cancel.as_ref().and_then(|c| c.left()) {
            ms = ms.min(left.as_millis() as i64);
        }
        let mut method = match ureq::http::Method::from_bytes(method.as_bytes()) {
            Ok(m) => m,
            Err(_) => return Ok(Value::fail(format!("\"{method}\" is not a request method"))),
        };
        let limit = Duration::from_millis(ms.clamp(1, 3_600_000) as u64);
        // An answer that comes bit by bit may take longer than its beginning.
        let all = if open { limit.max(Duration::from_secs(600)) } else { limit };
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_recv_response(Some(limit))
            .timeout_connect(Some(limit))
            .http_status_as_error(false)
            .max_redirects(0)
            .max_redirects_will_error(false)
            .allow_non_standard_methods(true)
            .timeout_global(Some(all))
            .user_agent(concat!("SoftReed/", env!("CARGO_PKG_VERSION")))
            .tls_config(ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build())
            .build()
            .into();
        for hop in 0.. {
            let uri: ureq::http::Uri = match url.parse() {
                Ok(u) => u,
                Err(_) => return Ok(Value::fail(format!("\"{url}\" is not a web address"))),
            };
            let (Some(scheme @ ("http" | "https")), Some(host)) = (uri.scheme_str(), uri.host()) else {
                return Ok(Value::fail(format!("\"{url}\" is not a web address; it must start with http:// or https://")));
            };
            let host = host.to_lowercase();
            let port = uri.port_u16().unwrap_or(if scheme == "https" { 443 } else { 80 });
            // Checked again for every redirect.
            if !h.perms.net.has(&[&host, &format!("{host}:{port}")]) {
                return Err(format!(
                    "this program is not allowed to connect to \"{host}\"\n  to allow it, run with --allow-net or --allow-net={host}"
                )
                .into());
            }
            let mut b = ureq::http::Request::builder().method(method.clone()).uri(&uri);
            for (k, v) in &headers {
                b = b.header(k, v);
            }
            let req = match b.body(body.clone()) {
                Ok(r) => r,
                Err(e) => return Ok(Value::fail(format!("cannot send this request: {e}"))),
            };
            let shown = format!("{scheme}://{host}");
            let mut res = match agent.run(req) {
                Ok(r) => r,
                Err(e) => return Ok(Value::fail(format!("cannot reach {shown}: {e}"))),
            };
            let status = res.status().as_u16();
            let to = res.headers().get("location").and_then(|l| l.to_str().ok()).map(String::from);
            if let (301 | 302 | 303 | 307 | 308, Some(to)) = (status, to.filter(|_| hop < redirects)) {
                let next = join_url(scheme, uri.authority().map_or("", |a| a.as_str()), uri.path(), &to);
                let same = next.parse::<ureq::http::Uri>().is_ok_and(|n| n.scheme() == uri.scheme() && n.authority() == uri.authority());
                if scheme == "https" && !next.to_lowercase().starts_with("https:") {
                    return Ok(Value::fail(format!("{shown} leads to an address without HTTPS; that is not followed")));
                }
                if !same {
                    // Secrets for one site are not for another, and any header can hold one.
                    headers.retain(|(k, _)| {
                        ["accept", "accept-language", "content-type", "range", "user-agent"].contains(&k.to_lowercase().as_str())
                    });
                }
                if status == 303 || status < 303 && method == "POST" {
                    method = ureq::http::Method::GET;
                    body.clear();
                    headers.retain(|(k, _)| !k.eq_ignore_ascii_case("content-type") && !k.eq_ignore_ascii_case("content-length"));
                }
                url = next;
                continue;
            }
            let mut out = vec![status.to_string(), String::new()];
            for (k, v) in res.headers() {
                out.extend([k.to_string(), String::from_utf8_lossy(v.as_bytes()).into_owned()]);
            }
            if open {
                let from = Box::new(res.into_body().into_reader());
                let read = std::sync::Mutex::new(StreamState { from, rest: vec![], ended: false });
                return Ok(Value::ok(Value::Native(std::sync::Arc::new(Native::Stream(Stream { head: out, read })))));
            }
            let mut bytes = vec![];
            if let Err(e) = res.body_mut().as_reader().take(MAX_BODY + 1).read_to_end(&mut bytes) {
                return Ok(Value::fail(format!("the answer of {shown} broke off: {e}")));
            }
            if bytes.len() as u64 > MAX_BODY {
                return Ok(Value::fail(format!("the answer of {shown} is larger than 64 MB")));
            }
            if raw {
                let mut out: Vec<Value> = out.into_iter().map(|s| Value::bytes(s.into_bytes())).collect();
                out[1] = Value::bytes(bytes);
                return Ok(Value::ok(Value::list(out)));
            }
            match String::from_utf8(bytes) {
                Ok(t) => out[1] = t,
                Err(_) => return Ok(Value::fail(format!("the answer of {shown} is not UTF-8 text"))),
            }
            return Ok(Value::ok(strs(out)));
        }
        Ok(Value::fail("too many redirects"))
    }

    fn join_url(scheme: &str, authority: &str, path: &str, to: &str) -> String {
        if to.contains("://") {
            to.into()
        } else if let Some(rest) = to.strip_prefix("//") {
            format!("{scheme}://{rest}")
        } else if to.starts_with('/') {
            format!("{scheme}://{authority}{to}")
        } else {
            let folder = path.rfind('/').map_or("/", |i| &path[..=i]);
            format!("{scheme}://{authority}{folder}{to}")
        }
    }

    pub fn percent_decode(_: &mut Host, _: &[TypeInfo], a: &mut [Value]) -> R {
        Ok(Value::option(crate::server::percent(get!(a, 0, Str)).map(Value::str)))
    }

    // ---- answers that come bit by bit ----
    // A response holds only the number of the function that writes it, so that responses can
    // still be compared and printed.

    pub fn keep(h: &mut Host, _: &[TypeInfo], a: &mut [Value]) -> R {
        h.writers.push(a[0].clone());
        Ok(Value::Int(h.writers.len() as i64 - 1))
    }
    pub fn kept(h: &mut Host, _: &[TypeInfo], a: &mut [Value]) -> R {
        let i = usize::try_from(*get!(a, 0, Int)).unwrap_or(usize::MAX);
        Ok(Value::option(h.writers.get(i).cloned()))
    }
    pub fn stream_begin(h: &mut Host, _: &[TypeInfo], a: &mut [Value]) -> R {
        crate::server::begin(h, &a[0])
    }
    pub fn stream_push(h: &mut Host, _: &[TypeInfo], a: &mut [Value]) -> R {
        Ok(Value::Bool(crate::server::push(h, get!(a, 0, Str))))
    }
    pub fn stream_finish(h: &mut Host, _: &[TypeInfo], _: &mut [Value]) -> R {
        Ok(Value::str(crate::server::finish(h)))
    }

    pub fn listen(h: &mut Host, _: &[TypeInfo], a: &mut [Value]) -> R {
        if !h.perms.serve {
            return Err("this program is not allowed to listen for connections\n  to allow it, run with --allow-serve".into());
        }
        let limit = (*get!(a, 2, Int)).clamp(0, MAX_BODY as i64) as usize;
        let l: Vec<i64> = get!(a, 3, List).iter().map(|v| if let Value::Int(n) = v { *n } else { 0 }).collect();
        // Small enough to be useful, large enough to work at all.
        let at = |i: usize, low: i64, high: i64| l.get(i).copied().unwrap_or(low).clamp(low, high);
        let limits = crate::server::Limits {
            body: limit,
            request_memory: at(0, 1 << 20, 1 << 40) as isize,
            all_memory: at(1, 1 << 24, 1 << 44) as isize,
            database: Duration::from_millis(at(2, 1, 86_400_000) as u64),
            connections: at(3, 1, 10_000) as usize,
            per_client: at(4, 1, 10_000) as usize,
            busy_per_client: at(5, 1, 10_000) as usize,
        };
        crate::server::listen(h, get!(a, 0, Str), *get!(a, 1, Int), limits, &a[4])
    }

    // ---- SQLite ----

    /// A connection, and what may end its work early.
    pub struct Db {
        c: Connection,
        ends: Arc<Ends>,
    }
    impl Db {
        pub fn in_transaction(&self) -> bool {
            !self.c.is_autocommit()
        }
    }
    #[derive(Default)]
    struct Ends {
        /// The work under way: when it must be over, and who may stop it.
        now: Mutex<(Option<Instant>, Option<Arc<crate::task::Cancel>>)>,
    }
    impl Ends {
        fn wanted(&self) -> bool {
            let now = self.now.lock().unwrap_or_else(|e| e.into_inner());
            now.0.is_some_and(|t| Instant::now() >= t) || now.1.as_ref().is_some_and(|c| c.wanted())
        }
    }

    /// Lets the database work, but not longer than the task or request may. SQLite itself asks
    /// `Ends` every few thousand steps, so work that is too long really stops; its statement is
    /// undone, and a transaction ends with the connection.
    fn working<T>(h: &mut Host, path: &str, f: impl FnOnce(&Connection) -> T) -> Result<T, Result<Value, Stop>> {
        connection(h, path, false)?;
        let at = h.dbs.iter().position(|d| d.0 == path).ok_or(Err(crate::natives::wrong()))?;
        let begin = Instant::now();
        let set = |h: &Host, now| *h.dbs[at].1.ends.now.lock().unwrap_or_else(|e| e.into_inner()) = now;
        set(h, (h.db_time.map(|t| begin + t), h.cancel.clone()));
        let out = f(&h.dbs[at].1.c);
        set(h, (None, None));
        if h.cancel.as_ref().is_some_and(|c| c.wanted()) {
            return Err(Err(crate::task::STOPPED.into()));
        }
        if let Some(t) = h.db_time {
            let left = t.saturating_sub(begin.elapsed());
            h.db_time = Some(left);
            if left.is_zero() {
                h.limited = true;
                return Err(Err("the database worked longer than this request may wait for it\n  a server can allow more: `database_ms` in `server.limits()`".into()));
            }
        }
        Ok(out)
    }

    /// Files that stay open for the next question. One more closes the one that rested longest,
    /// and a question to that one opens it again.
    const OPEN_FILES: usize = 32;
    /// Databases in memory cannot be opened again, so there is an end.
    const OPEN_IN_MEMORY: usize = 4000;

    /// Every thread has its own connection to a file.
    fn connection(h: &mut Host, path: &str, new: bool) -> Result<(), Result<Value, Stop>> {
        if let Some(at) = h.dbs.iter().position(|d| d.0 == path) {
            // The last one is the one used last.
            h.dbs[at..].rotate_left(1);
            return Ok(());
        }
        let memory = path.starts_with(":memory:");
        if memory && !new {
            return Err(Ok(Value::fail("this database in memory is closed, or it belongs to another task or request")));
        }
        if memory && h.dbs.iter().filter(|d| d.0.starts_with(":memory:")).count() >= OPEN_IN_MEMORY {
            return Err(Ok(Value::fail("4,000 databases in memory are open; close those that are done with `.close()`")));
        }
        if !memory && h.dbs.iter().filter(|d| !d.0.starts_with(":memory:")).count() >= OPEN_FILES {
            // Not one in the middle of a transaction.
            if let Some(at) = h.dbs.iter().position(|d| !d.0.starts_with(":memory:") && d.1.c.is_autocommit()) {
                h.dbs.remove(at);
            }
        }
        let full = if memory {
            path.into()
        } else {
            h.read_path(path).map_err(Err)?;
            h.write_path(path).map_err(Err)?
        };
        // Without OPEN_URI a path cannot carry options.
        let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let room = h.share.as_ref().map_or(usize::MAX, |s| s.purse().each as usize);
        let all = h.share.as_ref().map(|s| s.purse().all);
        let open = || -> rusqlite::Result<Db> {
            // A new one is for its owner only; SQLite gives its other files the same rights.
            #[cfg(unix)]
            if !memory {
                use std::os::unix::fs::OpenOptionsExt;
                std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&full).ok();
            }
            let mut c = if memory { Connection::open_in_memory()? } else { Connection::open_with_flags(full, flags)? };
            use rusqlite::config::DbConfig;
            c.set_db_config(DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true)?;
            c.set_db_config(DbConfig::SQLITE_DBCONFIG_TRUSTED_SCHEMA, false)?;
            c.set_db_config(DbConfig::SQLITE_DBCONFIG_DQS_DML, false)?;
            c.set_db_config(DbConfig::SQLITE_DBCONFIG_DQS_DDL, false)?;
            c.busy_timeout(Duration::from_secs(5))?;
            // FULL: what was committed is on the disk, also when the power fails a moment later.
            c.execute_batch("PRAGMA journal_mode = WAL; PRAGMA synchronous = FULL; PRAGMA foreign_keys = ON;")?;
            // SQL cannot open other files: that would go around the permissions.
            c.set_limit(Limit::SQLITE_LIMIT_ATTACHED, 0)?;
            if let Some(all) = all {
                // SQLite counts its own memory, for the whole program.
                c.execute_batch(&format!("PRAGMA hard_heap_limit = {}", all / 2))?;
            }
            if room < 1 << 30 {
                c.set_limit(Limit::SQLITE_LIMIT_LENGTH, room as i32)?;
            }
            let ends = Arc::new(Ends::default());
            let ask = ends.clone();
            c.progress_handler(4000, Some(move || ask.wanted()))?;
            Ok(Db { c, ends })
        };
        match open() {
            Ok(c) => {
                h.dbs.push((path.into(), c));
                Ok(())
            }
            Err(e) => Err(Ok(Value::fail(format!("cannot open the database \"{path}\": {e}")))),
        }
    }

    pub fn db_connect(h: &mut Host, _: &[TypeInfo], a: &mut [Value]) -> R {
        let mut path = get!(a, 0, Str).to_string();
        if path.trim().is_empty() {
            return Ok(Value::fail("a database needs a file name"));
        }
        if path == ":memory:" {
            // Each one is new and separate.
            h.db_count += 1;
            path = format!(":memory:{}", h.db_count);
        }
        match connection(h, &path, true) {
            Ok(_) => Ok(Value::ok(Value::str(path))),
            Err(r) => r,
        }
    }

    pub fn db_finish(h: &mut Host, _: &[TypeInfo], a: &mut [Value]) -> R {
        let path = get!(a, 0, Str).clone();
        h.dbs.retain(|d| d.0 != *path);
        Ok(Value::Unit)
    }

    /// (path, sql, values, a `Null` cell, want rows?) -> [[columns], [cells], ...] or [[changed]]
    pub fn db_run(h: &mut Host, _: &[TypeInfo], a: &mut [Value]) -> R {
        let (path, sql) = (get!(a, 0, Str).clone(), get!(a, 1, Str).clone());
        let (values, want) = (get!(a, 2, List).clone(), *get!(a, 4, Bool));
        let Value::Tag(ty, _) = a[3] else { return Err(crate::natives::wrong()) };
        let cell = |tag: u32, v: Value| Value::Obj(Rc::new(Obj { ty, tag, fields: vec![v] }));
        use rusqlite::types::Value as Sql;
        let params = values.iter().map(|v| match v {
            Value::Obj(o) => match &o.fields[0] {
                Value::Int(n) => Sql::Integer(*n),
                Value::Float(f) => Sql::Real(*f),
                Value::Str(s) => Sql::Text(s.to_string()),
                v => v.as_bytes().map_or(Sql::Null, |b| Sql::Blob(b.clone())),
            },
            _ => Sql::Null,
        });
        let params: Vec<Sql> = params.collect();
        let go = |c: &Connection| -> rusqlite::Result<Vec<Value>> {
            let mut s = c.prepare_cached(&sql)?;
            if !want {
                let n = if s.column_count() == 0 {
                    s.execute(rusqlite::params_from_iter(params))?
                } else {
                    return Err(rusqlite::Error::ExecuteReturnedResults);
                };
                let id = c.last_insert_rowid();
                return Ok(vec![Value::list(vec![cell(1, Value::Int(n as i64)), cell(1, Value::Int(id))])]);
            }
            let names: Vec<String> = s.column_names().map(String::from).collect();
            let width = names.len();
            let mut out = vec![Value::list(names.iter().map(|n| cell(3, Value::str(n.as_str()))).collect())];
            let mut rows = s.query(rusqlite::params_from_iter(params))?;
            while let Some(r) = rows.next()? {
                if crate::memory::full() {
                    break;
                }
                let mut row = Vec::with_capacity(width);
                for (i, name) in names.iter().enumerate() {
                    row.push(match r.get_ref(i)? {
                        ValueRef::Null => Value::Tag(ty, 0),
                        ValueRef::Integer(n) => cell(1, Value::Int(n)),
                        ValueRef::Real(f) => cell(2, Value::Float(f)),
                        ValueRef::Blob(b) => cell(4, Value::bytes(b.to_vec())),
                        // Damaged text would come back changed; say so instead.
                        ValueRef::Text(t) if std::str::from_utf8(t).is_ok() => cell(3, Value::str(String::from_utf8_lossy(t))),
                        ValueRef::Text(_) => {
                            return Err(rusqlite::Error::InvalidColumnType(i, name.clone(), rusqlite::types::Type::Blob));
                        }
                    });
                }
                out.push(Value::list(row));
            }
            Ok(out)
        };
        let done = match working(h, &path, go) {
            Ok(done) => done,
            Err(r) => return r,
        };
        Ok(match done {
            Ok(v) => Value::ok(Value::list(v)),
            Err(rusqlite::Error::InvalidColumnType(_, name, _)) => {
                Value::fail(format!("database: column `{name}` holds text that is not UTF-8"))
            }
            Err(rusqlite::Error::ExecuteReturnedResults) => Value::fail("this statement gives rows; use `query` for it"),
            Err(e) => Value::fail(format!("database: {e}")),
        })
    }

    pub fn db_script(h: &mut Host, _: &[TypeInfo], a: &mut [Value]) -> R {
        let (path, sql) = (get!(a, 0, Str).clone(), get!(a, 1, Str).clone());
        Ok(match working(h, &path, |c| c.execute_batch(&sql)) {
            Ok(done) => match done {
                Ok(()) => Value::ok(Value::Unit),
                Err(e) => Value::fail(format!("database: {e}")),
            },
            Err(r) => return r,
        })
    }

    // ---- processes ----

    /// (program, arguments, input, time limit or -1) -> [exit code, output, error output]
    pub fn process(h: &mut Host, _: &[TypeInfo], a: &mut [Value]) -> R {
        let (program, args, input) = (get!(a, 0, Str).to_string(), texts(&a[1])?, get!(a, 2, Str).to_string());
        if !h.perms.run.has(&[&program]) {
            return Err(format!(
                "this program is not allowed to start \"{program}\"\n  to allow it, run with --allow-run or --allow-run={program}"
            )
            .into());
        }
        h.flush().map_err(|_| Stop::Exit(1))?;
        use std::process::{Command, Stdio};
        let child = Command::new(&program).args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn();
        let mut child = match child {
            Ok(c) => c,
            Err(e) => return Ok(Value::fail(format!("cannot start \"{program}\": {e}"))),
        };
        let stdin = child.stdin.take();
        let writer = std::thread::spawn(move || {
            // The program may end without reading everything; that is not a mistake.
            stdin.map(|mut s| s.write_all(input.as_bytes()).ok())
        });
        // Both outputs are read at the same time, or a full one would block the program.
        let (tell, hear) = std::sync::mpsc::channel();
        let pipes: [Option<Box<dyn Read + Send>>; 2] =
            [child.stdout.take().map(|p| Box::new(p) as _), child.stderr.take().map(|p| Box::new(p) as _)];
        for (i, pipe) in pipes.into_iter().enumerate() {
            let tell = tell.clone();
            std::thread::spawn(move || {
                let mut bytes = vec![];
                let read = pipe.map_or(Ok(0), |mut p| p.read_to_end(&mut bytes));
                tell.send((i, read.map(|_| bytes))).ok();
            });
        }
        let begin = Instant::now();
        let limit = u64::try_from(*get!(a, 3, Int)).ok().map(Duration::from_millis);
        let stop = |mut child: std::process::Child| {
            // It may have ended by itself in this moment.
            child.kill().ok();
            child.wait().ok();
        };
        let (mut texts, mut missing) = ([String::new(), String::new()], 2);
        let mut status = None;
        while missing > 0 || status.is_none() {
            if h.cancel.as_ref().is_some_and(|c| c.wanted()) {
                stop(child);
                return Err(crate::task::STOPPED.into());
            }
            if limit.is_some_and(|l| begin.elapsed() >= l) {
                stop(child);
                let ms = limit.unwrap_or_default().as_millis();
                return Ok(Value::fail(format!("\"{program}\" took longer than {ms} ms and was stopped")));
            }
            if status.is_none() {
                status = match child.try_wait() {
                    Ok(s) => s,
                    Err(e) => return Ok(Value::fail(format!("\"{program}\" failed: {e}"))),
                };
            }
            if missing == 0 {
                std::thread::sleep(Duration::from_millis(1));
                continue;
            }
            let rest = limit.map_or(Duration::from_millis(20), |l| l.saturating_sub(begin.elapsed()).min(Duration::from_millis(20)));
            if let Ok((i, read)) = hear.recv_timeout(rest) {
                missing -= 1;
                match read {
                    Ok(bytes) => texts[i] = String::from_utf8_lossy(&bytes).into_owned(),
                    Err(e) => return Ok(Value::fail(format!("\"{program}\" failed: {e}"))),
                }
            }
        }
        writer.join().ok();
        let [out, errors] = texts;
        Ok(Value::ok(strs(vec![status.and_then(|s| s.code()).unwrap_or(-1).to_string(), out, errors])))
    }

    // ---- secrets ----

    fn random<const N: usize>() -> Result<[u8; N], Stop> {
        let mut b = [0; N];
        getrandom::fill(&mut b).map_err(|e| Stop::Panic(format!("the system has no secure random numbers: {e}")))?;
        Ok(b)
    }
    fn hex(b: &[u8]) -> String {
        b.iter().map(|b| format!("{b:02x}")).collect()
    }

    /// Longer passwords only cost time, which an attacker could use against a server.
    const MAX_PASSWORD: usize = 1024;

    /// One password for each core at a time, the others wait: each needs 19 MB, and more at once are
    /// not faster. Always the same threads, because each keeps its memory for the next one.
    fn in_turn<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Result<T, Stop> {
        use std::sync::{mpsc, Mutex, OnceLock, PoisonError};
        type Work = Box<dyn FnOnce() + Send>;
        static QUEUE: OnceLock<Mutex<mpsc::Sender<Work>>> = OnceLock::new();
        let queue = QUEUE.get_or_init(|| {
            let (give, take) = mpsc::channel::<Work>();
            let take = Arc::new(Mutex::new(take));
            for _ in 0..std::thread::available_parallelism().map_or(2, |n| n.get()) {
                let take = take.clone();
                std::thread::spawn(move || loop {
                    let next = take.lock().unwrap_or_else(PoisonError::into_inner).recv();
                    let Ok(work) = next else { break };
                    work();
                });
            }
            Mutex::new(give)
        });
        let (tell, done) = mpsc::channel();
        let work = Box::new(move || drop(tell.send(work())));
        let sent = queue.lock().unwrap_or_else(PoisonError::into_inner).send(work);
        sent.ok().and_then(|()| done.recv().ok()).ok_or_else(|| "the password could not be worked on".into())
    }

    /// Argon2id with 19 MB of memory, 2 passes, 1 lane: the OWASP minimum.
    pub fn hash_password(_: &mut Host, _: &[TypeInfo], a: &mut [Value]) -> R {
        use argon2::password_hash::{PasswordHasher, SaltString};
        let p = get!(a, 0, Str);
        if p.is_empty() || p.len() > MAX_PASSWORD {
            return Ok(Value::fail(format!("a password needs 1 to {MAX_PASSWORD} bytes")));
        }
        let salt = SaltString::encode_b64(&random::<16>()?).map_err(|e| Stop::Panic(format!("cannot make a salt: {e}")))?;
        let p = p.as_bytes().to_vec();
        let made = in_turn(move || argon2::Argon2::default().hash_password(&p, &salt).map(|h| h.to_string()))?;
        Ok(match made {
            Ok(h) => Value::ok(Value::str(h)),
            Err(e) => Value::fail(format!("cannot hash the password: {e}")),
        })
    }

    pub fn verify_password(_: &mut Host, _: &[TypeInfo], a: &mut [Value]) -> R {
        use argon2::password_hash::{PasswordHash, PasswordVerifier};
        let (p, h) = (get!(a, 0, Str), get!(a, 1, Str));
        if p.len() > MAX_PASSWORD {
            return Ok(Value::Bool(false));
        }
        let (p, h) = (p.as_bytes().to_vec(), h.to_string());
        let ok = in_turn(move || PasswordHash::new(&h).is_ok_and(|h| argon2::Argon2::default().verify_password(&p, &h).is_ok()))?;
        Ok(Value::Bool(ok))
    }

    pub fn random_token(_: &mut Host, _: &[TypeInfo], _: &mut [Value]) -> R {
        Ok(Value::str(hex(&random::<32>()?)))
    }
    pub fn sha256(_: &mut Host, _: &[TypeInfo], a: &mut [Value]) -> R {
        Ok(Value::str(hex(&Sha256::digest(get!(a, 0, Str).as_bytes()))))
    }
    pub fn sha256_bytes(_: &mut Host, _: &[TypeInfo], a: &mut [Value]) -> R {
        Ok(Value::bytes(Sha256::digest(get_bytes(&a[0])?.as_slice()).to_vec()))
    }
    pub fn hmac_sha256(_: &mut Host, _: &[TypeInfo], a: &mut [Value]) -> R {
        use hmac::Mac;
        // Any length of key is fine for HMAC, so this cannot fail.
        let mut m = hmac::Hmac::<Sha256>::new_from_slice(get_bytes(&a[0])?).map_err(|e| Stop::Panic(e.to_string()))?;
        m.update(get_bytes(&a[1])?);
        Ok(Value::bytes(m.finalize().into_bytes().to_vec()))
    }
    pub fn random_bytes(_: &mut Host, _: &[TypeInfo], a: &mut [Value]) -> R {
        let n = *get!(a, 0, Int);
        if !(1..=1024).contains(&n) {
            return Err(format!("the number of random bytes must be 1 to 1024, found {n}").into());
        }
        Ok(Value::bytes(random::<1024>()?[..n as usize].to_vec()))
    }
    /// Takes the same time wherever the two differ.
    pub fn same(_: &mut Host, _: &[TypeInfo], a: &mut [Value]) -> R {
        let (x, y) = (Sha256::digest(get!(a, 0, Str).as_bytes()), Sha256::digest(get!(a, 1, Str).as_bytes()));
        Ok(Value::Bool(x.iter().zip(y.iter()).fold(0, |d, (a, b)| d | (a ^ b)) == 0))
    }
}
