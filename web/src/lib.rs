//! The WebAssembly side of SoftReed in a browser.
//!
//! The page writes text into a buffer, calls a function, and reads the answer. There are
//! no imports: the module cannot reach the page, the network or anything else by itself.
//! `#[no_mangle]` is the only reason this crate needs an exception from the `unsafe` rule;
//! there is no `unsafe` block.
use softreed::web::{self, Event, Session, Start};
use softreed::{diag::Sources, fmt};
use std::cell::{Cell, RefCell};

thread_local! {
    static INPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static OUTPUT: RefCell<String> = const { RefCell::new(String::new()) };
    static SESSION: RefCell<Option<Session>> = const { RefCell::new(None) };
    static HOOK: Cell<bool> = const { Cell::new(false) };
}

/// Compared with the sources by `tests/web.rs`, so an old build cannot go unnoticed.
static FINGERPRINT: &str = env!("SOFTREED_FINGERPRINT");

fn answer(s: String) -> usize {
    OUTPUT.with(|o| {
        let mut o = o.borrow_mut();
        *o = s;
        o.len()
    })
}

fn problem(message: &str) -> String {
    let mut out = String::from("{\"problem\":");
    web::json_text(message, &mut out);
    out + "}"
}

fn parts() -> Option<Vec<String>> {
    if !HOOK.with(|h| h.replace(true)) {
        // After a crash the page can still read what happened.
        std::panic::set_hook(Box::new(|i| {
            OUTPUT.with(|o| {
                if let Ok(mut o) = o.try_borrow_mut() {
                    *o = problem(&format!("internal error in SoftReed, please report it: {i}"));
                }
            });
        }));
    }
    INPUT.with(|i| web::split_parts(&i.borrow()))
}

/// Makes room for `len` bytes and says where to write them.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn input(len: usize) -> *mut u8 {
    INPUT.with(|i| {
        let mut i = i.borrow_mut();
        i.clear();
        i.resize(len, 0);
        i.as_mut_ptr()
    })
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn output() -> *const u8 {
    OUTPUT.with(|o| o.borrow().as_ptr())
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn output_len() -> usize {
    OUTPUT.with(|o| o.borrow().len())
}

/// Parts: file name, program, text for `input()`, path, seed, number of modules, then name and text of
/// each module, then key and value of everything saved.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn start(clock_ms: f64) -> usize {
    SESSION.with(|s| *s.borrow_mut() = None);
    let Some(parts) = parts().filter(|p| p.len() >= 6) else { return answer(problem("internal error: bad start")) };
    let count = parts[5].parse::<usize>().unwrap_or(0);
    let mut pairs: Vec<(String, String)> = parts[6..].chunks_exact(2).map(|p| (p[0].clone(), p[1].clone())).collect();
    let storage = pairs.split_off(count.min(pairs.len()));
    let (session, reply) = web::start(Start {
        name: &parts[0],
        text: &parts[1],
        modules: &pairs,
        stdin: &parts[2],
        storage,
        clock_ms,
        path: &parts[3],
        seed: parts[4].parse().unwrap_or(1),
    });
    SESSION.with(|s| *s.borrow_mut() = session);
    answer(reply)
}

/// Parts: `event`, handler, value of the field; or `path`, path; or `done`, job, status, text.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn event(clock_ms: f64) -> usize {
    let parts = parts().unwrap_or_default();
    let reply = SESSION.with(|s| {
        let mut s = s.borrow_mut();
        match (s.as_mut(), parts.as_slice()) {
            (Some(session), [kind, first, rest @ ..]) => {
                let event = match (kind.as_str(), rest) {
                    ("path", _) => Event::Path(first),
                    ("done", [status, text]) => Event::Done(first.parse().unwrap_or(0), status.parse().unwrap_or(0), text),
                    ("part", [text]) => Event::Part(first.parse().unwrap_or(0), text),
                    (_, [value, ..]) => Event::Handler(first.parse().unwrap_or(usize::MAX), value),
                    _ => return "{}".into(),
                };
                let (running, reply) = session.event(event, clock_ms);
                if !running {
                    *s = None;
                }
                reply
            }
            _ => "{}".into(),
        }
    });
    answer(reply)
}

/// Part: the program. Answers `{"text": formatted}` or `{"problem": message}`.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn format() -> usize {
    let text = parts().and_then(|mut p| p.pop()).unwrap_or_default();
    answer(match fmt::format(&text) {
        Ok(t) => {
            let mut out = String::from("{\"text\":");
            web::json_text(&t, &mut out);
            out + "}"
        }
        Err(d) => {
            let mut src = Sources::default();
            src.add("main.reed", text);
            problem(&src.render(&d))
        }
    })
}

/// The language version and the fingerprint of the sources.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn version() -> usize {
    answer(format!("{} {} {FINGERPRINT}", softreed::LANG, env!("CARGO_PKG_VERSION")))
}
