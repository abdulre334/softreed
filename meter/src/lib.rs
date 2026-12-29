//! Counts the bytes that each thread takes from the system and gives back.
//!
//! This is a crate of its own because an allocator can only be written with `unsafe`, which
//! the compiler and the machine forbid themselves. Every `unsafe` block here only hands a call
//! on to the allocator of the system, unchanged. See docs/adr/0035-limits-for-requests.md.
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

thread_local! {
    // `const` and without `Drop`: reading it never takes memory itself.
    static USED: Cell<isize> = const { Cell::new(0) };
}

#[inline(always)]
fn add(n: isize) {
    // Fails only while a thread ends; then nobody counts any more.
    _ = USED.try_with(|u| u.set(u.get().wrapping_add(n)));
}

/// Bytes this thread took minus those it gave back, since the last `set`.
/// Negative if it gave back what another thread took.
#[inline(always)]
pub fn used() -> isize {
    USED.try_with(Cell::get).unwrap_or(0)
}

pub fn set(n: isize) {
    _ = USED.try_with(|u| u.set(n));
}

pub struct Meter;

// SAFETY: every call goes to `System` with the same arguments, and its answer comes back
// unchanged. Counting neither takes memory nor panics.
unsafe impl GlobalAlloc for Meter {
    #[inline]
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        add(l.size() as isize);
        // SAFETY: the caller keeps the rules of `alloc`.
        unsafe { System.alloc(l) }
    }
    #[inline]
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        add(l.size() as isize);
        // SAFETY: the caller keeps the rules of `alloc_zeroed`.
        unsafe { System.alloc_zeroed(l) }
    }
    #[inline]
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        add(-(l.size() as isize));
        // SAFETY: `p` came from `System` through this allocator, with this layout.
        unsafe { System.dealloc(p, l) }
    }
    #[inline]
    unsafe fn realloc(&self, p: *mut u8, l: Layout, size: usize) -> *mut u8 {
        add(size as isize - l.size() as isize);
        // SAFETY: as in `dealloc`; the caller promises that `size` is allowed.
        unsafe { System.realloc(p, l, size) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[global_allocator]
    static ALL: Meter = Meter;

    #[test]
    fn threads_are_counted_apart() {
        set(0);
        let mut v: Vec<u8> = Vec::with_capacity(1000);
        assert_eq!(used(), 1000);
        v.reserve_exact(5000);
        assert_eq!(used(), 5000);
        std::thread::spawn(|| {
            let before = used();
            let z = vec![0u8; 1 << 20];
            assert_eq!(used() - before, 1 << 20);
            drop(z);
            assert_eq!(used(), before);
        })
        .join()
        .unwrap();
        assert!(used() < 100_000);
        set(0);
        drop(v);
        assert_eq!(used(), -5000);
    }
}
