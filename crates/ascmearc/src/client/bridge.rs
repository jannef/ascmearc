//! The bridge between the client's own state and the systems that have not become its
//! methods (`docs/dev/client.md` "In transition").
//!
//! The run, the saves, the settings, the keys, the content, and the queues are fields of
//! [`Client`]. The systems of steps 5b to 5d still read them as Bevy resources, so while such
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
//! its line here and its `Lent` go; with the last one, this file and the `Resource` derives of
//! the lent types.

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
    /// Moves the client's state into the legacy world, for the systems run until
    /// [`Client::take_back`].
    pub(super) fn lend(&mut self, legacy: &mut World) {
        self.content.lend(legacy);
        self.saves.lend(legacy);
        self.settings.lend(legacy);
        self.settings_store.lend(legacy);
        self.bindings.lend(legacy);
        self.actions.lend(legacy);
        self.save_commands.lend(legacy);
        self.choices.lend(legacy);
        if let Some(run) = self.run.take() {
            legacy.insert_resource(run);
        }
    }

    /// Takes the state back as the systems left it: a run they started or resumed is the
    /// client's, and one they ended is gone.
    pub(super) fn take_back(&mut self, legacy: &mut World) {
        self.content.take_back(legacy);
        self.saves.take_back(legacy);
        self.settings.take_back(legacy);
        self.settings_store.take_back(legacy);
        self.bindings.take_back(legacy);
        self.actions.take_back(legacy);
        self.save_commands.take_back(legacy);
        self.choices.take_back(legacy);
        self.run = legacy.remove_resource();
    }
}

/// A frame's beginning for the tests that run the systems in a world of their own, with no
/// client: nothing is asked yet (`Client::frame` empties its queues itself).
#[cfg(test)]
pub fn new_frame(
    mut actions: bevy::prelude::ResMut<super::Queue<crate::game::PlayerAction>>,
    mut saves: bevy::prelude::ResMut<super::Queue<crate::save::SaveCommand>>,
    mut choices: bevy::prelude::ResMut<super::Queue<crate::ui::MenuChoice>>,
) {
    actions.clear();
    saves.clear();
    choices.clear();
}
