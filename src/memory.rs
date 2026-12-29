//! How much memory a request may use. Ordinary programs have no limit: `full` is never true
//! for them. Counting is done by the `softreed-meter` crate, for each thread.
//!
//! The machine compares one number where memory can grow (`Host::mark`). A function that can
//! make much from little asks `full()` on its way and simply stops; the machine then ends the
//! program before anybody sees the unfinished result.
use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::Arc;

#[cfg(feature = "native")]
#[global_allocator]
static METER: softreed_meter::Meter = softreed_meter::Meter;

#[cfg(feature = "native")]
use softreed_meter::set;
#[cfg(feature = "native")]
pub use softreed_meter::used;
/// A page has one program and its own limit.
#[cfg(not(feature = "native"))]
#[inline(always)]
pub fn used() -> isize {
    0
}
#[cfg(not(feature = "native"))]
fn set(_: isize) {}

thread_local! {
    static LIMIT: Cell<isize> = const { Cell::new(isize::MAX) };
    static PURSE: RefCell<Option<Arc<Purse>>> = const { RefCell::new(None) };
}
const FAR: isize = isize::MAX / 2;
/// How much more a request takes before all requests are added up again.
const STEP: isize = 1 << 20;

/// Nothing more fits. Whoever asks and hears "yes" stops; the program ends right after.
pub fn full() -> bool {
    let full = used() >= LIMIT.get();
    if full {
        refuse();
    }
    full
}
/// Something that would not fit was not even started.
pub fn refuse() {
    // What is given back on the way out must not make this forgotten.
    set(FAR);
}
/// Bytes that still fit: for this request, and for all of them together.
pub fn room() -> usize {
    let limit = LIMIT.get();
    if limit == isize::MAX {
        return usize::MAX;
    }
    let used = used();
    let all = PURSE.with_borrow(|p| {
        p.as_ref().map_or(isize::MAX, |p| (p.all - p.total.load(Ordering::Relaxed)).max(p.all / 64 - used))
    });
    usize::try_from(limit.saturating_sub(used).min(all)).unwrap_or(0)
}

/// The rules for all requests of one server.
pub struct Purse {
    pub each: isize,
    pub all: isize,
    /// Used by all requests together, as last told.
    total: AtomicIsize,
}

/// The part of one thread.
pub struct Share {
    purse: Arc<Purse>,
    told: isize,
}

impl Purse {
    pub fn new(each: isize, all: isize) -> Arc<Purse> {
        Arc::new(Purse { each, all, total: AtomicIsize::new(0) })
    }
}

impl Share {
    /// Starts counting on this thread; `already` was made for it by another one.
    pub fn new(purse: Arc<Purse>, already: usize) -> Share {
        set(already as isize);
        LIMIT.set(purse.each);
        PURSE.set(Some(purse.clone()));
        Share { purse, told: 0 }
    }
    pub fn purse(&self) -> Arc<Purse> {
        self.purse.clone()
    }
    fn tell(&mut self, now: isize) -> isize {
        let change = now - self.told;
        self.told = now;
        self.purse.total.fetch_add(change, Ordering::Relaxed) + change
    }
    /// Is there still room? Then also where to ask again.
    pub fn check(&mut self) -> Result<isize, String> {
        let now = used();
        if now >= self.purse.each {
            return Err(format!(
                "this request needs more memory than it may use ({} MB, and {} MB for all together)\n  a server can allow more: `request_memory` and `all_memory` in `server.limits()`",
                self.purse.each >> 20,
                self.purse.all >> 20
            ));
        }
        let total = self.tell(now.max(0));
        // Under pressure those that use much give way, so that small requests still work.
        if total > self.purse.all && now > self.purse.all / 64 {
            return Err(format!(
                "all requests together need more memory than the server may use ({} MB)\n  a server can allow more: `all_memory` in `server.limits()`",
                self.purse.all >> 20
            ));
        }
        Ok((now + STEP).min(self.purse.each))
    }
}
impl Drop for Share {
    fn drop(&mut self) {
        self.tell(0);
        LIMIT.set(isize::MAX);
        PURSE.set(None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_share_ends_where_it_should() {
        std::thread::spawn(|| {
            assert!(!full() && room() == usize::MAX);
            let purse = Purse::new(4 << 20, 100 << 20);
            let mut s = Share::new(purse.clone(), 0);
            assert!(s.check().is_ok() && room() < 5 << 20);
            let v = vec![1u8; 3 << 20];
            assert!(s.check().is_ok() && !full());
            assert!(purse.total.load(Ordering::Relaxed) >= 3 << 20);
            let w = vec![1u8; 3 << 20];
            assert!(full());
            drop((v, w));
            // Still known after everything was given back.
            assert!(s.check().is_err());
            drop(s);
            assert_eq!(purse.total.load(Ordering::Relaxed), 0);
            assert!(!full());
        })
        .join()
        .unwrap();
    }
}
