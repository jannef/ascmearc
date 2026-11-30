//! Watching the client's state for change (`docs/dev/client.md` "Change").
//!
//! What draws, composes, or uploads only when something changed has to know that it did. Each
//! watched piece of state has a [`Revision`], and each reader keeps the one it [`Seen`] last:
//! - [`Tracked<T>`] is a value with its revision. Reading it is free; **taking it mutably
//!   (`DerefMut`) gives it a new revision**, whether or not the borrower then changes it. So a
//!   writer that may leave the value as it was reads first and writes only on a difference.
//! - [`Seen`] is a reader's memory of one piece: [`Seen::changed`] says whether the piece has
//!   another revision than at the last look, and notes the new one.
//!
//! A reader looks **once each time it runs, before anything can return early**: a look that is
//! skipped leaves the change to be found by a later run, which then redraws for nothing.

use std::ops::{Deref, DerefMut};
use std::sync::atomic::{AtomicU64, Ordering};

/// One state of one watched piece. No two states have the same revision, of the same piece or
/// of two (the numbers come from one counter), so a piece that was replaced by another, a new
/// run after the last one, never looks unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Revision(u64);

impl Revision {
    /// A revision nothing has had.
    pub fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

impl Default for Revision {
    fn default() -> Self {
        Self::new()
    }
}

/// A value and its [`Revision`]: see the module's words.
// A resource while the legacy world borrows it (`client/bridge.rs`); the derive goes with the
// bridge.
#[derive(Debug, bevy::prelude::Resource)]
pub struct Tracked<T: Send + Sync + 'static> {
    value: T,
    /// The revision it was made with.
    made: Revision,
    revision: Revision,
}

impl<T: Send + Sync + 'static> Tracked<T> {
    pub fn new(value: T) -> Self {
        let made = Revision::new();
        Self {
            value,
            made,
            revision: made,
        }
    }

    /// The state it is in: another one after every mutable borrow.
    pub fn revision(&self) -> Revision {
        self.revision
    }

    /// The revision it was made with, which says which value this is: a reader that watches it
    /// learns that the value was replaced by a new one (a new run), not only changed.
    pub fn made(&self) -> Revision {
        self.made
    }
}

impl<T: Default + Send + Sync + 'static> Default for Tracked<T> {
    fn default() -> Self {
        Self::new(T::default())
    }
}

impl<T: Send + Sync + 'static> From<T> for Tracked<T> {
    fn from(value: T) -> Self {
        Self::new(value)
    }
}

impl<T: Send + Sync + 'static> Deref for Tracked<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.value
    }
}

impl<T: Send + Sync + 'static> DerefMut for Tracked<T> {
    fn deref_mut(&mut self) -> &mut T {
        self.revision = Revision::new();
        &mut self.value
    }
}

/// What a reader saw of one watched piece when it last looked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Seen(Option<Revision>);

impl Seen {
    /// Whether the piece is at another revision than at the last look (at the first look it
    /// always is), noting `now`.
    pub fn changed(&mut self, now: Revision) -> bool {
        self.0.replace(now) != Some(now)
    }

    /// As [`Seen::changed`], but the first look finds nothing changed: for a reader whose
    /// work was done from the piece as it was at the start.
    pub fn changed_since_first(&mut self, now: Revision) -> bool {
        self.0.replace(now).is_some_and(|was| was != now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mutable_borrow_is_a_new_revision_and_a_read_is_not() {
        let mut value = Tracked::new(vec![1]);
        let mut seen = Seen::default();
        assert!(seen.changed(value.revision()), "the first look");
        assert_eq!(value.len(), 1);
        assert!(!seen.changed(value.revision()), "reading changes nothing");
        value.push(2);
        assert!(seen.changed(value.revision()));
        assert!(!seen.changed(value.revision()), "seen once");
        // Borrowed mutably and left as it was: changed all the same.
        let _ = &mut *value;
        assert!(seen.changed(value.revision()));
        assert_eq!(*value, [1, 2]);
    }

    #[test]
    fn a_new_value_is_never_taken_for_the_old_one() {
        let old = Tracked::new(0);
        let new = Tracked::new(0);
        let mut seen = Seen::default();
        seen.changed(old.revision());
        assert!(seen.changed(new.revision()));
        assert_ne!(old.made(), new.made());
        // What it was made with stays while it changes.
        let mut value = Tracked::new(0);
        let made = value.made();
        *value += 1;
        assert_eq!(value.made(), made);
        assert_ne!(value.revision(), made);
    }

    #[test]
    fn the_first_look_can_count_as_seen() {
        let mut value = Tracked::new(0);
        let mut seen = Seen::default();
        assert!(!seen.changed_since_first(value.revision()));
        *value = 1;
        assert!(seen.changed_since_first(value.revision()));
        assert!(!seen.changed_since_first(value.revision()));
    }
}
