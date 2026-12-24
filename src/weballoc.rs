//! The web build's memory allocator. A game asks for and gives back a great many small
//! pieces of memory; the standard library's web allocator spends about 5% of a game's time
//! on them. This one keeps the pieces up to `MAX` bytes that are given back in one list per
//! size and hands them out again, and leaves everything larger to the standard one. The
//! desktop build doesn't use it.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::UnsafeCell;
use std::ptr::null_mut;

/// Sizes are rounded up to a multiple of this, which is also every piece's alignment.
const STEP: usize = 16;
/// The largest size kept in lists.
const MAX: usize = 1024;
/// How much is taken from the standard allocator at a time, to be cut into small pieces.
const CHUNK: usize = 64 * 1024;

/// A piece on a list: its first bytes point to the next one.
struct Free {
    next: *mut Free,
}

struct Lists {
    free: [*mut Free; MAX / STEP + 1],
    /// The part of the newest chunk not handed out yet: where it starts, and its length.
    rest: *mut u8,
    left: usize,
}

pub struct SmallLists(UnsafeCell<Lists>);

// SAFETY: a WebAssembly build without threads runs on one thread; each web worker has its
// own copy of the program and its memory. (Built with threads, this stops compiling below.)
unsafe impl Sync for SmallLists {}

#[cfg(all(target_arch = "wasm32", target_feature = "atomics"))]
compile_error!("weballoc is for one thread only");

impl SmallLists {
    #[allow(clippy::new_without_default)]
    pub const fn new() -> SmallLists {
        SmallLists(UnsafeCell::new(Lists {
            free: [null_mut(); MAX / STEP + 1],
            rest: null_mut(),
            left: 0,
        }))
    }
}

/// The list a request belongs to; None: it goes to the standard allocator.
#[inline]
fn list_of(layout: &Layout) -> Option<usize> {
    (layout.size() <= MAX && layout.align() <= STEP).then(|| layout.size().div_ceil(STEP))
}

// SAFETY: a piece comes either from `System` or from a chunk of it that is never given
// back; `list_of` sends its return to where it came from, as the layout is the same. A
// piece is on at most one list, and only between `dealloc` and the next `alloc`. Nothing
// here can call back into the allocator while `Lists` is borrowed except `System`.
unsafe impl GlobalAlloc for SmallLists {
    // (Not copied into every place that asks: that made the download a tenth larger.)
    #[inline(never)]
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let Some(k) = list_of(&layout) else {
            return unsafe { System.alloc(layout) };
        };
        let lists = unsafe { &mut *self.0.get() };
        let p = lists.free[k];
        if p.is_null() {
            return unsafe { cut(lists, k * STEP) };
        }
        lists.free[k] = unsafe { (*p).next };
        p.cast()
    }

    #[inline(never)]
    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        let Some(k) = list_of(&layout) else {
            return unsafe { System.dealloc(p, layout) };
        };
        let lists = unsafe { &mut *self.0.get() };
        let p: *mut Free = p.cast();
        unsafe { (*p).next = lists.free[k] };
        lists.free[k] = p;
    }

    #[inline(never)]
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if list_of(&layout).is_none() {
            return unsafe { System.alloc_zeroed(layout) };
        }
        let p = unsafe { self.alloc(layout) };
        if !p.is_null() {
            unsafe { p.write_bytes(0, layout.size()) };
        }
        p
    }

    #[inline(never)]
    unsafe fn realloc(&self, p: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let to = unsafe { Layout::from_size_align_unchecked(size, layout.align()) };
        match (list_of(&layout), list_of(&to)) {
            (None, None) => unsafe { System.realloc(p, layout, size) },
            (a, b) if a == b => p,
            _ => {
                let new = unsafe { self.alloc(to) };
                if !new.is_null() {
                    unsafe {
                        std::ptr::copy_nonoverlapping(p, new, layout.size().min(size));
                        self.dealloc(p, layout);
                    }
                }
                new
            }
        }
    }
}

/// A new piece of `size` bytes (a multiple of `STEP`) from the newest chunk, or from a new
/// one. What was left of the old chunk goes on the list of its size.
#[cold]
#[inline(never)]
unsafe fn cut(lists: &mut Lists, size: usize) -> *mut u8 {
    if lists.left < size {
        let chunk = unsafe { System.alloc(Layout::from_size_align_unchecked(CHUNK, STEP)) };
        if chunk.is_null() {
            return chunk;
        }
        // (Less than `size`, so it has a list; a piece needs room for its pointer.)
        if lists.left >= STEP {
            let old: *mut Free = lists.rest.cast();
            let k = lists.left / STEP;
            unsafe { (*old).next = lists.free[k] };
            lists.free[k] = old;
        }
        lists.rest = chunk;
        lists.left = CHUNK;
    }
    let p = lists.rest;
    lists.rest = unsafe { p.add(size) };
    lists.left -= size;
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Many pieces of all sizes taken, grown, shrunk and given back in a mixed order: each
    /// keeps its bytes, is aligned, and shares no byte with another.
    #[test]
    fn pieces_keep_their_bytes_and_never_overlap() {
        let a = SmallLists::new();
        let mut held: Vec<(*mut u8, Layout, u8)> = Vec::new();
        let mut r = 12345u32;
        let mut next = |n: usize| {
            r = r.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (r >> 8) as usize % n
        };
        let holds = |&(p, l, b): &(*mut u8, Layout, u8)| {
            unsafe { std::slice::from_raw_parts(p, l.size()) }
                .iter()
                .all(|&x| x == b)
        };
        for step in 0..60_000usize {
            let b = step as u8;
            let size = if next(20) == 0 {
                1 + next(5000)
            } else {
                1 + next(300)
            };
            match next(5) {
                0 | 1 if held.len() < 500 => {
                    let l = Layout::from_size_align(size, 1 << next(6)).unwrap();
                    let zero = next(2) == 0;
                    let p = unsafe { if zero { a.alloc_zeroed(l) } else { a.alloc(l) } };
                    assert!(!p.is_null() && p as usize % l.align() == 0);
                    assert!(!zero || holds(&(p, l, 0)));
                    unsafe { p.write_bytes(b, size) };
                    held.push((p, l, b));
                }
                2 if !held.is_empty() => {
                    let k = next(held.len());
                    let (p, l, old) = held[k];
                    let q = unsafe { a.realloc(p, l, size) };
                    let to = Layout::from_size_align(size, l.align()).unwrap();
                    assert!(!q.is_null() && q as usize % l.align() == 0);
                    let kept = Layout::from_size_align(size.min(l.size()), 1).unwrap();
                    assert!(holds(&(q, kept, old)));
                    unsafe { q.write_bytes(b, size) };
                    held[k] = (q, to, b);
                }
                _ if !held.is_empty() => {
                    let k = next(held.len());
                    let x = held.swap_remove(k);
                    assert!(holds(&x), "step {step}: a held piece changed");
                    unsafe { a.dealloc(x.0, x.1) };
                }
                _ => {}
            }
        }
        assert!(held.len() > 50);
        for x in held {
            assert!(holds(&x));
            unsafe { a.dealloc(x.0, x.1) };
        }
    }

    /// Pieces of every size until dozens of chunks are used up, none given back: each lies
    /// within one chunk and overlaps no other, also those cut from a chunk's leftover.
    #[test]
    fn pieces_stay_within_their_chunk() {
        let a = SmallLists::new();
        let mut chunks: Vec<(usize, usize)> = Vec::new();
        let mut held: Vec<(usize, usize)> = Vec::new();
        for step in 0..20_000usize {
            let size = STEP * (1 + step * 37 % (MAX / STEP));
            let layout = Layout::from_size_align(size, STEP).unwrap();
            let p = unsafe { a.alloc(layout) } as usize;
            let lists = unsafe { &*a.0.get() };
            let end = lists.rest as usize + lists.left;
            if chunks.last().is_none_or(|c| c.1 != end) {
                chunks.push((end - CHUNK, end));
            }
            assert!(
                chunks.iter().any(|c| c.0 <= p && p + size <= c.1),
                "step {step}: {size} bytes reach outside their chunk"
            );
            held.push((p, p + size));
        }
        assert!(chunks.len() > 100, "{}", chunks.len());
        held.sort();
        assert!(
            held.windows(2).all(|w| w[0].1 <= w[1].0),
            "two pieces overlap"
        );
        // Nearly every leftover was handed out: little of the chunks is unused.
        let used: usize = held.iter().map(|h| h.1 - h.0).sum();
        assert!(chunks.len() * CHUNK - used < 4 * CHUNK);
    }
}
