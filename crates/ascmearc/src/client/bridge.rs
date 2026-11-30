//! The bridge between the client's own state and the systems that have not become its
//! methods (`docs/dev/client.md` "In transition").
//!
//! The run, the settings, the keys, the content, the input mode, the developer overlays, and
//! the screen stack are fields of [`Client`], and so is the map grid (in `Client::map`). The
//! systems that are left (the UI's draw, the layout, the consoles' packing) still read them
//! as Bevy resources, so while such
//! systems run, the client **lends** each field to the legacy world ([`Client::lend`]: the
//! value is moved in, as a resource of its own type) and takes it back when they are done
//! ([`Client::take_back`]). Between the two the client's field is empty, and nothing of the
//! client's own reads it; outside them the world has none of it.
//!
//! A value that is moved in every frame is new to Bevy every frame, so **Bevy's change
//! detection says nothing about a lent resource**: its readers watch its revision
//! (`client/watch.rs`).
//!
//! How it goes: a system that becomes a method takes `&self.settings` where it took
//! `Res<Tracked<Settings>>` (the same type behind it). When no system reads a field any more,
//! its line here and its `Lent` go (step 5b's: the queues and the two stores); with the last
//! one, this file and the `Resource` derive of `Tracked`.

use super::Client;
use bevy::prelude::{Resource, World};
use std::ops::{Deref, DerefMut};

/// A field of the client that the legacy world borrows while its systems run.
#[derive(Debug)]
pub struct Lent<T>(Option<T>);

impl<T: Resource> Lent<T> {
    pub fn new(value: T) -> Self {
        Self(Some(value))
    }

    fn lend(&mut self, legacy: &mut World) {
        legacy.insert_resource(self.0.take().expect("lent once"));
    }

    fn take_back(&mut self, legacy: &mut World) {
        self.0 = Some(legacy.remove_resource().expect("the legacy world has it"));
    }
}

impl<T: Resource + Default> Default for Lent<T> {
    fn default() -> Self {
        Self::new(T::default())
    }
}

impl<T> Deref for Lent<T> {
    type Target = T;

    fn deref(&self) -> &T {
        self.0.as_ref().expect("not lent to the legacy world")
    }
}

impl<T> DerefMut for Lent<T> {
    fn deref_mut(&mut self) -> &mut T {
        self.0.as_mut().expect("not lent to the legacy world")
    }
}

impl Client {
    /// Moves the client's state that the legacy systems read into their world, for the
    /// systems run until [`Client::take_back`].
    pub(super) fn lend(&mut self, legacy: &mut World) {
        self.content.lend(legacy);
        self.settings.lend(legacy);
        self.bindings.lend(legacy);
        self.mode.lend(legacy);
        self.overlays.lend(legacy);
        self.screens.lend(legacy);
        legacy.insert_resource(std::mem::take(&mut self.map.grid));
        if let Some(run) = self.run.take() {
            legacy.insert_resource(run);
        }
    }

    /// Takes the state back as the systems left it.
    pub(super) fn take_back(&mut self, legacy: &mut World) {
        self.content.take_back(legacy);
        self.settings.take_back(legacy);
        self.bindings.take_back(legacy);
        self.mode.take_back(legacy);
        self.overlays.take_back(legacy);
        self.screens.take_back(legacy);
        (self.map.grid) = (legacy.remove_resource()).expect("the legacy world has the map grid");
        self.run = legacy.remove_resource();
    }
}
