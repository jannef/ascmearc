//! The module's allocator, counted (docs/design/music.md §11.4): the system's (on wasm32 the
//! standard library's `dlmalloc`), with a count of the calls and of the bytes it holds beside
//! it. It is the global allocator of the wasm module and of this crate's tests, and of nothing
//! else that links the crate.
//!
//! - [`allocations`] is the module's `allocations()` export: the worklet's script reads it on
//!   a sync, so the smoke test sees that a render allocated nothing.
//! - [`measure`] is how the worker learns what a stream of a piece takes (the most bytes held
//!   while it is made, over what was held before), which it sends with the piece: the worklet's
//!   memory is fixed, so it counts what it holds against its room rather than learn it from an
//!   allocation that fails, which would be a trap.
//!
//! The counts are a thread's own (a test's thread, or the module's one), so tests that run at
//! once do not see each other's.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

/// Calls, frees, bytes held, and the most bytes held since [`measure`] began.
#[derive(Clone, Copy, Debug, Default)]
struct Counts {
    calls: usize,
    frees: usize,
    held: usize,
    most: usize,
}

thread_local! {
    static COUNTS: Cell<Counts> = const {
        Cell::new(Counts {
            calls: 0,
            frees: 0,
            held: 0,
            most: 0,
        })
    };
}

fn count(f: impl FnOnce(&mut Counts)) {
    let _ = COUNTS.try_with(|cell| {
        let mut counts = cell.get();
        f(&mut counts);
        counts.most = counts.most.max(counts.held);
        cell.set(counts);
    });
}

/// The system's allocator, counted.
#[derive(Debug)]
pub struct Counting;

#[allow(unsafe_code)]
// SAFETY: every call is the system allocator's, with the same arguments; the count beside it
// allocates nothing.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count(|c| (c.calls, c.held) = (c.calls + 1, c.held + layout.size()));
        // SAFETY: as the caller's.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        count(|c| (c.calls, c.held) = (c.calls + 1, c.held + layout.size()));
        // SAFETY: as the caller's.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        count(|c| (c.frees, c.held) = (c.frees + 1, c.held.saturating_sub(layout.size())));
        // SAFETY: as the caller's.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        count(|c| {
            c.calls += 1;
            c.held = c.held.saturating_sub(layout.size()) + new_size;
        });
        // SAFETY: as the caller's.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[cfg(any(target_arch = "wasm32", test))]
#[global_allocator]
static COUNTING: Counting = Counting;

/// How many times the allocator has been called (an allocation or a reallocation).
pub fn allocations() -> usize {
    COUNTS.with(|cell| cell.get().calls)
}

/// How many times memory has been given back to the allocator.
pub fn frees() -> usize {
    COUNTS.with(|cell| cell.get().frees)
}

/// Bytes the allocator holds for this thread.
pub fn held() -> usize {
    COUNTS.with(|cell| cell.get().held)
}

/// What `make` returns, and the most bytes held while it ran over those held before it: what
/// it needs of the allocator's free memory.
pub fn measure<T>(make: impl FnOnce() -> T) -> (T, usize) {
    let before = COUNTS.with(|cell| {
        let mut counts = cell.get();
        counts.most = counts.held;
        cell.set(counts);
        counts.held
    });
    let made = make();
    let most = COUNTS.with(|cell| cell.get().most);
    (made, most - before)
}
