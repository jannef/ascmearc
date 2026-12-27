//! A creature drinks what it carries ([`World::draught_for`], asked in `technique.rs::fight`
//! before anything else it might do): a potion it bought, stole, was given, or was made with.
//! What a drink does is `health/potion.rs`, the same as for the player.
//!
//! **Which**: the first in its pack whose tags ([`Drink::tags`]) suit the moment and that would do
//! it some good. It knows what it carries. No draw, and no weighing one against another:
//! - `heal`: itself below half its hit points;
//! - `flee`: so hurt, and with nothing to heal it;
//! - `strengthen`: the fight only begins, its foe not beside it yet.
//!
//! A harm, a gamble, or an elixir has no such tag: none drinks one for a fight.
//!
//! **Who**: a `sapient` creature whose body and statuses let it drink. A beast has no wits for a
//! stopper. The undead heal no wounds of theirs by magic (`heal_harm.rs`), so they leave potions
//! be, and so does one they would do nothing for: a hole in the world, or a bearer of a talent
//! that makes them inert.

use crate::content::{ActionKind, Draught, Drink, Tag, Trait};
use crate::geom::Pos;
use crate::world::health::form::body_refuses;
use crate::world::health::potion::RESTORE;
use crate::world::{Actor, ActorId, World};

impl World {
    /// The potion creature `id` drinks now, fighting one on `at`: its place in the pack (module
    /// docs).
    pub(super) fn draught_for(&self, id: ActorId, at: Pos) -> Option<usize> {
        let (me, content) = (&self.state.actors[&id], &self.content);
        let drinks: Vec<(usize, &Drink)> = (me.inventory.iter().enumerate())
            .filter_map(|(i, stack)| Some((i, content.object(stack.object).drink.as_ref()?)))
            .collect();
        if drinks.is_empty() || !self.takes_draughts(me) {
            return None;
        }
        let first = |tag| {
            (drinks.iter())
                .find(|(_, drink)| drink.tags.has(tag) && self.does_good(me, &drink.does))
                .map(|&(i, _)| i)
        };
        if me.hp * 2 < me.max_hp() {
            return first(Tag::Heal).or_else(|| first(Tag::Flee));
        }
        let begins = me.pos.chebyshev(at) > 1;
        begins.then(|| first(Tag::Strengthen)).flatten()
    }

    /// Whether `me` drinks potions at all (module docs, "Who").
    fn takes_draughts(&self, me: &Actor) -> bool {
        let content = &self.content;
        me.is(Trait::Sapient)
            && !me.is(Trait::Undead)
            && !me.is_hole()
            && !me.talent_mods(content).magic.potions_inert
            && !body_refuses(content, me, ActionKind::Drink)
            && (me.effects.blocking(content, ActionKind::Drink)).is_none()
    }

    /// Whether a drink that `does` this would do `me` any good now: a cure what it suffers from, a
    /// lent status one it has not.
    fn does_good(&self, me: &Actor, does: &Draught) -> bool {
        if let Some((status, _)) = does.lends() {
            return !me.effects.has(status);
        }
        match does {
            Draught::Heal { .. } => !self.healing_wounds(me.id),
            Draught::Cure { cures, diseases } => {
                (*diseases && !me.rare().diseases.is_empty())
                    || (cures.iter()).any(|means| !self.cured_by(me.id, means).is_empty())
            }
            Draught::Restore => self.needs_cleansing(me.id, RESTORE),
            _ => true,
        }
    }
}

#[cfg(test)]
#[path = "draught_tests.rs"]
mod tests;
