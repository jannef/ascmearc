//! First-sight lines: a creature type with a
//! `first_sight` line ("A basilisk. Do not meet its eyes.") has it said once a run, the first
//! time the player sees one, after the turn's other perception lines. The types whose line was
//! said are `Progress::sighted`, saved with the run.

use crate::content::data_line;
use crate::world::{ActorKind, World};

impl World {
    /// Says the first-sight line of every type the player sees now for the first time (module
    /// docs), in the order perception lists them. One only sensed (Hound's blood) is not seen
    /// yet, but by the blind, who see no one otherwise.
    pub(in crate::world) fn first_sight(&mut self) {
        let content = self.content.clone();
        let blind = self.state.player().is_blind();
        let seen: Vec<_> = (self.perception().actors().iter())
            .filter(|a| a.kind == ActorKind::Creature && self.state.actors.contains_key(&a.id))
            .filter(|a| blind || self.perception.in_sight(a.pos))
            .map(|a| a.creature)
            .collect();
        for creature in seen {
            let def = content.creature(creature);
            if def.first_sight.is_none() {
                continue;
            }
            if self.state.progress.sighted.insert(def.id.clone()) {
                self.say(data_line::said(data_line::first_sight(def.sight_words())));
            }
        }
    }
}
