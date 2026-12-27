//! A creature reads the scrolls and zaps the wands and rods it carries ([`World::magic_carried`],
//! asked in `technique.rs::fight` once no potion is wanted): what it was made with, stole, or was
//! given. What they do is `magic/read.rs` and `magic/zap.rs`, the same as for the player.
//!
//! **Which**: a scroll or a wand is a spell it may cast without mana, so its spell is chosen as its
//! own are (`creature_cast.rs`): by its tags, for the same moments, the most pressing first, in
//! reach, and with no friend in its area; a rod by its effect's, the same way. Of those for one
//! moment, the first in its pack: no draw. It knows what it carries, a wand's charges too, and uses
//! it before it casts a spell of its own. What is `player_only`, or a scroll of no spell
//! (restoration), it leaves be.
//!
//! **Who**: a creature whose body and statuses let it read, or shoot, as a wand and a rod are used
//! (no beast's body does), and cast, for a rod, whose mana it must have. It reads only a scroll it
//! would make out more often than not (`magic/decipher.rs`): one it cannot read costs it its turn.
//! In the hands of a hole in the world they are all dead.

use super::creature_cast::{Moment, Way};
use crate::action::ReadTarget;
use crate::check;
use crate::content::{ActionKind, Reading, Rod, RodDoes, RodShape, Shape, SpellId};
use crate::geom::Pos;
use crate::world::health::form::body_refuses;
use crate::world::turn::plan::Plan;
use crate::world::{Actor, ActorId, World};

/// The middle of a check's natural roll (2d12): what makes it with this makes it more often than
/// not.
const MIDDLING: i32 = 13;

impl World {
    /// The scroll creature `id` reads now, or the wand or the rod it zaps, fighting `target` on
    /// `at` (module docs).
    pub(super) fn magic_carried(&self, id: ActorId, target: ActorId, at: Pos) -> Option<Plan> {
        let (me, content, foe) = (&self.state.actors[&id], &self.content, (target, at));
        (me.inventory.iter().enumerate())
            .filter_map(|(item, stack)| {
                let def = content.object(stack.object);
                if let Some(reading) = &def.read {
                    let (moment, at) = self.reading_suits(me, reading, foe)?;
                    let at = ReadTarget::Cell(at);
                    return Some((moment, Plan::Read { item, at }));
                }
                let (moment, at) = match (def.wand, &def.rod) {
                    (Some(wand), _) if stack.charges_left(content) != Some(0) => {
                        let zaps = self.takes_up(me, ActionKind::Shoot);
                        zaps.then(|| self.spell_suits(me, wand.spell, foe))??
                    }
                    (None, Some(rod)) => (self.rod_suits(me, rod, foe)?, at),
                    _ => return None,
                };
                Some((moment, Plan::Zap { item, at }))
            })
            .min_by_key(|&(moment, _)| moment)
            .map(|(_, plan)| plan)
    }

    /// The moment a scroll of `reading` is for, read by `me` now, and where (module docs).
    fn reading_suits(
        &self,
        me: &Actor,
        reading: &Reading,
        foe: (ActorId, Pos),
    ) -> Option<(Moment, Pos)> {
        let spell = reading.spell()?;
        let reads = self.takes_up(me, ActionKind::Read)
            && !self.hushed(me.id)
            && self.likely_makes_out(me, reading);
        reads.then(|| self.spell_suits(me, spell, foe))?
    }

    /// The moment `spell` is for, from something `me` carries, now, and where it goes.
    fn spell_suits(
        &self,
        me: &Actor,
        spell: SpellId,
        foe: (ActorId, Pos),
    ) -> Option<(Moment, Pos)> {
        let (moment, on) =
            (self.considers(me, spell)).then(|| self.suits_now(me.id, spell, foe))??;
        Some((moment, self.state.actors[&on].pos))
    }

    /// The moment `rod` is for, zapped by `me` at its `foe` now.
    fn rod_suits(&self, me: &Actor, rod: &Rod, foe: (ActorId, Pos)) -> Option<Moment> {
        let content = &self.content;
        let effect = content.rod_effect(rod.effect.id());
        let moment = Moment::of(effect.purpose.tags)?;
        let works = match effect.does {
            RodDoes::Dig { .. } | RodDoes::Teleport => true,
            RodDoes::Status {
                status,
                up_to_level,
                ..
            } => {
                self.would_take(foe.0, status)
                    && up_to_level.is_none_or(|most| self.level_of(foe.0) <= most)
            }
        };
        let way = Way {
            shape: match effect.shape {
                RodShape::Line => Shape::Line,
                RodShape::Bolt => Shape::Bolt,
                RodShape::Burst => Shape::Burst,
            },
            seeking: false,
            about: false,
            range: me.rod_reach(effect),
            radius: i32::from(effect.radius),
        };
        let zaps = effect.purpose.player_only.is_none()
            && self.takes_up(me, ActionKind::Shoot)
            && (me.effects.blocking(content, ActionKind::Cast)).is_none()
            && me.mana >= me.rod_cost(content, rod);
        (zaps && works && !moment.too_well(me) && self.goes_to(me.id, &way, foe)).then_some(moment)
    }

    /// Whether `me` uses magic things by an action of `kind` at all, where it stands (module docs,
    /// "Who").
    fn takes_up(&self, me: &Actor, kind: ActionKind) -> bool {
        let content = &self.content;
        !me.is_hole()
            && !body_refuses(content, me, kind)
            && (me.effects.blocking(content, kind)).is_none()
            && self.may_loose_here().is_ok()
    }

    /// Whether `me` would make out a scroll of `reading` more often than not.
    fn likely_makes_out(&self, me: &Actor, reading: &Reading) -> bool {
        (self.makes_out_by(me, reading))
            .is_none_or(|(bonus, difficulty)| check::makes(MIDDLING, bonus, difficulty))
    }
}

#[cfg(test)]
#[path = "scroll_tests.rs"]
mod scroll_tests;
#[cfg(test)]
#[path = "zap_tests.rs"]
mod zap_tests;
