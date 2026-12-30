//! Spells aimed at a corpse (the spell types design §7 entries 2, 29, 30;
//! `docs/dev/magic.md`): `[spell.effect] corpse` asks for a cell where the caster **sees** a
//! corpse (their own cell too), the pile's top-most corpse stack is the one used, and with
//! `corpse = "consumed"` one corpse of it is gone. Refused, with no time and no mana, with no corpse.
//!
//! - **Charnel burst**, a burst of harm: goes off where the corpse lies, flying nowhere, and
//!   spatters its blood ([`World::corpse_bursts`]).
//! - **Grave feast**, a touch that heals: [`World::cast_feast`], its roll in hit points and its
//!   `mana` in mana back to the caster, each held to its maximum.
//! - **Rouse the dead**, a summon with `rise` in place of `summon`: [`World::cast_rise`]. The
//!   corpse rises as every corpse does ([`Content::raised`], which refuses what cannot) on its cell
//!   or the nearest free one, at `hit_points` percent of its maximum rounded up, with no pack and no
//!   `npc`. A second death leaves nothing (`fight.rs::creature_dies`). The cap of `[allies] most`
//!   refuses too, unless one of this spell's own would give way. A rotten corpse with no bones is
//!   refused only after the cast is paid for: no free refusal tells a corpse's age.
//! - **Serving**: as a summon's (`summon_spell.rs`), through [`World::make_ally`] with
//!   [`AllySource::Summoned`]: `most`, the oldest giving way, and the clock of its minutes.
//! - **Berserk**: one `below(100)` against `berserk` on the gameplay stream, after every refusal.
//!   Drawn, it rises in `berserk_faction` (`hostile_to_all`: friendly to nothing, its own kind
//!   among them) as its `faction_override`: no ally, the plain AI, no orders, counting toward
//!   neither `most` nor the cap. [`Actor::risen`] holds its clock: it always ends
//!   ([`World::allies_lapse`]). Its kill pays as any of its type,
//!   and it counts in no level's population (`spawn.rs`).
//!
//! [`Content::raised`]: crate::content::Content::raised
//! [`Actor::risen`]: crate::world::turn::actor_rare::Rare::risen

use super::cast::Cast;
use crate::action::Event;
use crate::content::{
    CorpseUse, CreatureId, CreatureSpawn, FactionId, LevelKind, SpellData, SpellRise, data_line,
};
use crate::geom::Pos;
use crate::lang::{MessageId, Msg, Phrase};
use crate::msg;
use crate::rng::draw;
use crate::time::{Duration, GameTime};
use crate::world::allies::ally::AllySource;
use crate::world::{ActorId, World, levels::travel};

impl World {
    /// The position in the pile at `at` of its top-most corpse stack, if the player sees the
    /// cell.
    pub(super) fn corpse_in_sight(&self, at: Pos) -> Option<usize> {
        if !self.perception.sees_actors_at(at) {
            return None;
        }
        (self.state.current().objects_at(at).iter())
            .position(|s| self.content.object(s.object).corpse.is_some())
    }

    /// Spell `def` uses the corpse the player sees at `at`: with `consumed` one of its stack is
    /// gone. The creature type it was the corpse of.
    fn use_corpse(&mut self, def: &SpellData, at: Pos) -> Option<CreatureId> {
        let index = self.corpse_in_sight(at)?;
        let content = self.content.clone();
        let level = self.state.current_mut();
        let mut pile = level.objects_at(at).to_vec();
        let creature = content.object(pile[index].object).corpse?;
        if def.effect.corpse == Some(CorpseUse::Consumed) {
            pile[index].count -= 1;
            if pile[index].count == 0 {
                pile.remove(index);
            }
            level.set_pile(at, pile);
        }
        Some(creature)
    }

    /// Charnel burst goes off at `at`: the corpse used, its blood spattered as a kill's.
    pub(super) fn corpse_bursts(&mut self, def: &SpellData, at: Pos) {
        if let Some(creature) = self.use_corpse(def, at) {
            self.spill_corpse(creature, at, self.player_pos());
        }
    }

    /// Grave feast at `at` asks for a corpse within a touch, and something to give back.
    pub(super) fn may_feast(&self, def: &SpellData, at: Pos) -> Result<(), Msg> {
        let me = self.state.player();
        if me.pos.chebyshev(at) > 1 {
            return Err(msg::magic::TOUCH_CORPSE_NEXT_TO_YOU.into());
        }
        (self.corpse_in_sight(at)).ok_or(msg::magic::NO_CORPSE_THERE)?;
        let gives_mana = def.effect.mana.is_some() && me.mana < me.max_mana();
        if me.hp >= me.max_hp() && !gives_mana && self.cured_by_magic(me.id).is_empty() {
            return Err(Msg::new(msg::magic::NOT_HURT).role("who", self.you()));
        }
        Ok(())
    }

    /// Grave feast at `at` (module docs).
    pub(super) fn cast_feast(&mut self, cast: &Cast<'_>, at: Pos, events: &mut Vec<Event>) {
        let Some(index) = self.corpse_in_sight(at) else {
            return;
        };
        let corpse = self.state.current().objects_at(at)[index].object;
        self.use_corpse(cast.def, at);
        let mut rng = draw!(self, "corpse_spell/feast/player");
        let back = (cast.roll.unwrap_or_default())
            .roll(&mut rng, cast.reroll)
            .max(0);
        let mana = (cast.def.effect.mana).map_or(0, |m| m.roll(&mut rng, 0).max(0));
        self.heal_by_magic((self.state.player, self.state.player), back, events);
        let me = self.player_mut();
        me.mana = (me.mana + mana).min(me.max_mana()).max(me.mana);
        let what = Phrase::id(format!("object:{}", self.content.object(corpse).id));
        self.say(Msg::new(msg::magic::DRAW_LIFE_OUT_OF).role("what", what));
        self.spell_landed(cast, self.state.player, back + mana > 0);
    }

    /// Rouse the dead at `at` asks for a corpse in sight that may rise, room for it to stand, and
    /// room for one more at the player's side.
    pub(super) fn may_raise(&self, cast: &Cast<'_>, at: Pos) -> Result<(), Msg> {
        if self.state.current().kind() == LevelKind::Overworld {
            return Err(msg::magic::NOTHING_ANSWERS_OUT_HERE.into());
        }
        (self.corpse_in_sight(at)).ok_or(msg::magic::NO_CORPSE_THERE)?;
        // How old a corpse is cannot be told by looking: what only its rot refuses is learnt by
        // paying, after every refusal that is free.
        match self.raised_at(at) {
            Err(why) if why != msg::magic::IT_HAS_NO_BONES => return Err(why.into()),
            _ => {}
        }
        if self.rising_cell(at).is_none() {
            return Err(msg::magic::NO_ROOM_TO_STAND.into());
        }
        let most = cast.def.effect.rise.as_ref().map_or(1, |r| r.most);
        self.may_lead_another(cast.spell, most)
    }

    /// What the corpse on `at` would rise as, or why not.
    fn raised_at(&self, at: Pos) -> Result<CreatureId, MessageId> {
        let index = (self.corpse_in_sight(at)).ok_or(msg::magic::NO_CORPSE_THERE)?;
        let corpse = &self.state.current().objects_at(at)[index];
        self.content.raised(corpse, self.state.time)
    }

    /// Rouse the dead at `at` (module docs).
    pub(super) fn cast_rise(&mut self, cast: &Cast<'_>, at: Pos, events: &mut Vec<Event>) {
        let Some(rise) = cast.def.effect.rise.as_ref() else {
            return;
        };
        let player = self.state.player;
        self.sound_at(cast.noise(), self.player_pos());
        let creature = match self.raised_at(at) {
            Ok(creature) => creature,
            Err(why) => return self.say(why),
        };
        self.use_corpse(cast.def, at);
        let minutes = cast.degrees.unwrap_or(rise.minutes).max(1);
        let ends = self.state.time + Duration::minutes(u64::from(minutes));
        let risen = match self.draw_berserk(rise) {
            Some(faction) => {
                // A line of data, by its key (`docs/dev/localization.md` "Lines of data").
                let key = data_line::rise_berserk(&cast.def.id);
                self.say(data_line::said(key));
                self.rise_berserk(creature, at, faction, ends)
            }
            None => {
                self.say_cast_message(cast.def);
                for id in self.giving_way(cast.spell, rise.most) {
                    self.gives_way(id, events);
                }
                let cell = self.rising_cell(at).unwrap_or(at);
                let source = AllySource::Summoned {
                    spell: Some(cast.spell),
                };
                self.make_ally(creature, cell, source, Some(ends))
            }
        };
        self.stand_risen(risen, rise);
        self.spell_landed(cast, player, true);
    }

    /// The one draw that says whether it rises berserk, and the faction it then rises in (none
    /// where the world has no such faction).
    fn draw_berserk(&mut self, rise: &SpellRise) -> Option<FactionId> {
        let draw = draw!(self, "corpse_spell/berserk/player").below(100);
        (draw < u32::from(rise.berserk))
            .then(|| self.content.factions().id(&rise.berserk_faction))
            .flatten()
    }

    /// The cell a corpse at `at` rises on: its own if it may be stood on and is free, else the
    /// nearest free one.
    pub(super) fn rising_cell(&self, at: Pos) -> Option<Pos> {
        let id = &self.state.current_level;
        let level = self.state.current();
        if level.is_walkable(&self.content, at) && self.state.actor_at(id, at).is_none() {
            return Some(at);
        }
        let reach = level.focus_reach() - 1;
        self.free_cell_within(id, at, reach, |_| true)
    }

    /// A creature of type `creature` rises friendly to nothing, in `faction`, until `ends`.
    fn rise_berserk(
        &mut self,
        creature: CreatureId,
        at: Pos,
        faction: FactionId,
        ends: GameTime,
    ) -> ActorId {
        let content = self.content.clone();
        let spawn = CreatureSpawn {
            faction: Some(faction),
            ..CreatureSpawn::bare(creature, self.rising_cell(at).unwrap_or(at))
        };
        let level = self.state.current_level.clone();
        let id = travel::make_creature(&mut self.state, &content, &level, &spawn);
        if let Some(actor) = self.state.actors.get_mut(&id) {
            actor.rare_mut().risen = Some(ends);
        }
        id
    }

    /// Risen creature `id` stands with its share of its hit points, rounded up.
    fn stand_risen(&mut self, id: ActorId, rise: &SpellRise) {
        if let Some(actor) = self.state.actors.get_mut(&id) {
            actor.hp = crate::damage::share(actor.max_hp(), rise.hit_points.into());
        }
    }
}
