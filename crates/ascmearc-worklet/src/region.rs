//! The worklet's region of buffers (docs/design/audio.md §2.6, §6.6): one block of samples,
//! made once when the worklet starts and sized by the cache's cap at the context's rate, in
//! which each buffer the worker sends has a **place**. Forgetting a buffer frees its place for
//! another; nothing is ever given back to a system, and nothing here allocates after
//! [`Region::new`].
//!
//! A place is written while it is **pending** (the buffer's pieces arriving) and read once it
//! is **adopted** (the mixer plays it, by a `&'static [f32]` over the place: the mixer's buffer
//! handle on the web). The two never overlap: a place is written only before it is adopted,
//! and freed only when the mixer has let it go ([`Region::release`] takes the handle back).
//! That is the region's one rule, and the reason it holds its memory by a raw pointer: no
//! reference to the whole block ever exists, so a place being written aliases nothing the
//! mixer reads.

use std::ops::Range;

/// One place: where it starts, how long it is, and whether the mixer has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Place {
    start: usize,
    len: usize,
    adopted: bool,
}

/// The block of samples and its places.
#[derive(Debug)]
pub struct Region {
    /// The block: made once, never freed, never referenced whole.
    base: *mut f32,
    len: usize,
    /// The places in use, by their start: never grown past the capacity made with it.
    places: Vec<Place>,
}

impl Region {
    /// A region of `len` samples, with room to keep track of `places` places at once.
    pub fn new(len: usize, places: usize) -> Region {
        let block: &'static mut [f32] = vec![0.0; len].leak();
        Region {
            base: block.as_mut_ptr(),
            len,
            places: Vec::with_capacity(places),
        }
    }

    /// Its length in samples.
    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Samples in places.
    pub fn used(&self) -> usize {
        self.places.iter().map(|place| place.len).sum()
    }

    /// A pending place of `len` samples, the first free stretch long enough: its start, or
    /// `None` if there is none (or no room to track another place).
    pub fn take(&mut self, len: usize) -> Option<usize> {
        if len == 0 || self.places.len() == self.places.capacity() {
            return None;
        }
        let mut start = 0;
        let mut index = self.places.len();
        for (i, place) in self.places.iter().enumerate() {
            if place.start - start >= len {
                index = i;
                break;
            }
            start = place.start + place.len;
        }
        if index == self.places.len() && self.len - start < len {
            return None;
        }
        self.places.insert(
            index,
            Place {
                start,
                len,
                adopted: false,
            },
        );
        Some(start)
    }

    /// Writes `data` into the pending place that starts at `start`, `at` samples into it.
    /// `false`: no pending place starts there, or the data runs past its end.
    pub fn write(&mut self, start: usize, at: usize, data: &[f32]) -> bool {
        let Some(place) = self.find(start) else {
            return false;
        };
        let end = at.checked_add(data.len());
        if place.adopted || end.is_none_or(|end| end > place.len) {
            return false;
        }
        #[allow(unsafe_code)]
        // SAFETY: the place is inside the block (`take` keeps places within `len`), and it is
        // pending: no reference to any of it exists (one is made only by `adopt`), and no other
        // place overlaps it.
        let target =
            unsafe { std::slice::from_raw_parts_mut(self.base.add(start + at), data.len()) };
        target.copy_from_slice(data);
        true
    }

    /// The pending place at `start`, adopted: the mixer's handle to it. It is never written
    /// again; it is freed when the handle comes back ([`Region::release`]).
    pub fn adopt(&mut self, start: usize) -> Option<&'static [f32]> {
        let index = self.index(start)?;
        let place = &mut self.places[index];
        if place.adopted {
            return None;
        }
        place.adopted = true;
        let len = place.len;
        #[allow(unsafe_code)]
        // SAFETY: the place is inside the block, which lives for the program's life; it is
        // written no more (`write` refuses an adopted place), and freed only when this handle
        // is given back to `release`, after which it is not used.
        Some(unsafe { std::slice::from_raw_parts(self.base.add(start), len) })
    }

    /// A pending place given up before it was adopted. `false`: there is none at `start`.
    pub fn cancel(&mut self, start: usize) -> bool {
        match self.index(start) {
            Some(index) if !self.places[index].adopted => {
                self.places.remove(index);
                true
            }
            _ => false,
        }
    }

    /// The mixer's handle to an adopted place, given back: the place is free. `false`: the
    /// handle is not one of this region's places (it is let go of as it is).
    pub fn release(&mut self, samples: &'static [f32]) -> bool {
        let Some(start) = self.start_of(samples) else {
            return false;
        };
        match self.index(start) {
            Some(index)
                if self.places[index].adopted && self.places[index].len == samples.len() =>
            {
                self.places.remove(index);
                true
            }
            _ => false,
        }
    }

    /// Where `samples` starts in the block, if it is in it.
    fn start_of(&self, samples: &[f32]) -> Option<usize> {
        let block = Range {
            start: self.base as usize,
            end: self.base as usize + self.len * size_of::<f32>(),
        };
        let at = samples.as_ptr() as usize;
        (block.contains(&at) && (at - block.start).is_multiple_of(size_of::<f32>()))
            .then(|| (at - block.start) / size_of::<f32>())
    }

    fn index(&self, start: usize) -> Option<usize> {
        let index = self.places.partition_point(|place| place.start < start);
        (self.places.get(index)?.start == start).then_some(index)
    }

    fn find(&self, start: usize) -> Option<Place> {
        self.index(start).map(|index| self.places[index])
    }
}
