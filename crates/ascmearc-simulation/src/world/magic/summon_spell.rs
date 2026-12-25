//! Player summons (`docs/dev/creatures.md`): a spell of `kind = "summon"` calls creatures of its pool
//! to the
//! caster's side, as allies ([`crate::world::Ally`]) that follow and fight for them until their time
//! runs out or they are slain.
//!
//! **The cast** ([`World::cast_summon`], the summon arm of `cast.rs::goes_off`, after the cast
//! path's own refusals): refused, with no time and no mana, on the
//! overworld (which has no creatures), with no free cell within the call's `spread`
//! (`World::summon_cells`, the enemy summoner's), and at the global cap (`[allies] most` of the
//! player's allies on the level) unless one of this spell's own would give way. Then: paid, said
//! (`[spell.cast] message`), heard (`[spell.cast] noise`); if this spell's calls alive (on any
//! level and in the retinue) are already at its `most`, the
//! **oldest** (lowest id) departs first, so a call always brings at least one. The count is the
//! spell's roll at the caster's rung (its `count` ladder, the rung and dice hooks: worn rungs and Brimming
//! act on it), at least 1, then held to the spell's room, the global
//! cap's, and the free cells. Each comes from the pool by [`World::summon_draw`] (the enemy
//! summoner's draw), made by `World::make_ally` beside
//! the caster, nearest first, with no gear.
//!
//! **Its time**: the spell's minutes (its `degrees` ladder, Lingering's degrees; at least 1) set
//! [`crate::world::Ally::until`] on the clock.
//!
//! **Its death**: a summoned ally leaves no corpse and drops nothing (`fight.rs::creature_dies`).
//!
//! Draws: the count roll, then one draw per creature, on the gameplay stream, only when a call
//! goes off.

use super::cast::Cast;
use crate::action::Event;
use crate::content::{CreatureId, LevelKind, SpellId};
use crate::lang::{Arg, Msg, Phrase};
use crate::msg;
use crate::rng::draw;
use crate::time::Duration;
use crate::world::allies::ally::AllySource;
use crate::world::combat::fight;
use crate::world::{ActorId, World};

impl World {
    /// A summon spell asks for a place that answers, room beside the player, and room for one
    /// more at their side.
    pub(super) fn may_summon(&self, cast: &Cast<'_>) -> Result<(), Msg> {
        let call = (cast.def.effect.summon.as_ref()).ok_or(msg::magic::NOTHING_HAPPENS)?;
        if self.state.current().kind() == LevelKind::Overworld {
            return Err(msg::magic::NOTHING_ANSWERS_OUT_HERE.into());
        }
        if (self.summon_cells(self.state.player, call.spread)).is_empty() {
            return Err(msg::magic::NO_ROOM_BESIDE_YOU.into());
        }
        self.may_lead_another(cast.spell, call.most)
    }

    /// The player's summon spell `cast` (module docs).
    pub(super) fn cast_summon(&mut self, cast: &Cast<'_>, events: &mut Vec<Event>) {
        let content = self.content.clone();
        let Some(call) = cast.def.effect.summon.as_ref() else {
            return;
        };
        let player = self.state.player;
        self.sound_at(cast.def.look.noise, self.player_pos());
        let give_way = self.giving_way(cast.spell, call.most);
        let mine = self.calls_of(cast.spell).len() - give_way.len();
        for id in give_way {
            self.gives_way(id, events);
        }
        let mut rng = draw!(self, "summon_spell/count/player");
        let rolled = cast.roll.map_or(1, |r| r.roll(&mut rng, cast.reroll));
        let cells = self.summon_cells(player, call.spread);
        let room =
            usize::from(content.allies().most).saturating_sub(self.allies_here(player).len());
        let count = usize::try_from(rolled.max(1))
            .unwrap_or(1)
            .min(usize::from(call.most).max(1) - mine)
            .min(room)
            .min(cells.len());
        let minutes = cast.degrees.unwrap_or(call.minutes).max(1);
        let until = Some(self.state.time + Duration::minutes(u64::from(minutes)));
        let mut came: Vec<(CreatureId, u32)> = Vec::new();
        for &at in cells.iter().take(count) {
            let creature = self.summon_draw(player, &call.pool);
            let source = AllySource::Summoned {
                spell: Some(cast.spell),
            };
            self.make_ally(creature, at, source, until);
            match came.iter_mut().find(|(c, _)| *c == creature) {
                Some((_, n)) => *n += 1,
                None => came.push((creature, 1)),
            }
        }
        // One type: that phrase, its count picking the line. Several: a list of them, each type
        // an item that takes its own form ("a wolf and two rats", `magic.hostile_creatures`).
        let mut who: Vec<Phrase> = (came.iter())
            .map(|&(c, n)| fight::creature(content.creature(c)).count(n))
            .collect();
        match who.len() {
            0 => {}
            1 => self.say(Msg::new(msg::magic::COMES_TO_CALL).role("who", who.remove(0))),
            _ => {
                let items = who.into_iter().map(super::backfire::hostile_creatures);
                let list = Arg::List(items.collect());
                self.say(Msg::new(msg::magic::COMES_TO_CALL_MIXED).role("who", list));
            }
        }
        for &(creature, n) in &came {
            (0..n).for_each(|_| self.player_summoned(creature));
        }
        self.spell_landed(cast, player, true);
    }

    /// The player's allies called by spell `spell`, on any level and in the retinue, oldest
    /// (lowest id) first.
    pub(super) fn calls_of(&self, spell: SpellId) -> Vec<ActorId> {
        let player = self.state.player;
        (self.allies_of(player).into_iter())
            .filter(|id| {
                (self.state.actors[id].rare().ally.as_ref())
                    .is_some_and(|a| a.source == AllySource::Summoned { spell: Some(spell) })
            })
            .collect()
    }

    /// Those of the player's calls by spell `spell` that give way, the oldest first, so that one
    /// more fits among the `most` it keeps.
    pub(super) fn giving_way(&self, spell: SpellId, most: impl Into<usize>) -> Vec<ActorId> {
        let mut mine = self.calls_of(spell);
        mine.truncate((mine.len() + 1).saturating_sub(most.into().max(1)));
        mine
    }

    /// Whether the player may lead one more by spell `spell`, which keeps `most`: those that give
    /// way to it here make room.
    pub(super) fn may_lead_another(
        &self,
        spell: SpellId,
        most: impl Into<usize>,
    ) -> Result<(), Msg> {
        let freed_here = (self.giving_way(spell, most).iter())
            .map(|id| &self.state.actors[id])
            .filter(|a| a.level == self.state.current_level && !a.in_retinue())
            .count();
        let led = self.allies_here(self.state.player).len() - freed_here;
        match led >= usize::from(self.content.allies().most) {
            true => Err(msg::magic::CANNOT_LEAD_MORE.into()),
            false => Ok(()),
        }
    }

    /// Ally `id` gives way to a new call of its spell: it departs as a lapsed one does where the
    /// player is, and is removed silently on another level or in the retinue.
    pub(super) fn gives_way(&mut self, id: ActorId, events: &mut Vec<Event>) {
        let Some(a) = self.state.actors.get(&id) else {
            return;
        };
        if a.level == self.state.current_level && !a.in_retinue() {
            self.ally_departs(id, events);
        } else {
            self.state.actors.remove(&id);
        }
    }
}
