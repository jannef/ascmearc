//! Miscasts (#1271): every spell cast with the caster's own mana,
//! the player's (`cast.rs`) or a creature's (`creature_cast.rs`), makes a **Spellcraft check**
//! as it is paid ([`World::check_cast`]), before it goes off; a scroll, a wand, a flask, and a
//! miscast's own echo make none.
//!
//! - **Fizzles** (#2819, the spell components design §6): a failure that lands on a `fizzle`
//!   entry stops the spell there: it never goes off, its mana and its time are spent, and the
//!   entry follows in its place. Any other entry follows the spell, which goes off in full
//!   ([`World::after_cast`]). A fizzle trains what spending the mana trains, not the spell's
//!   stats, school, or style.
//! - **The check** ([`check::roll`]): 2d12 + [`Actor::cast_bonus`] (the modifier of
//!   `data/miscast.toml`'s `stat`, what talents add to its checks, Spellcraft's `cast`
//!   points, [`Effect::Cast`], and the spell's school skill's, [`Actor::school_bonus`]) against [`Actor::cast_difficulty`] (the spell's difficulty,
//!   [`SpellData::difficulty`], + a point for each `armour_percent` of
//!   [`Actor::armour_spell_cost`] − `rank_ease` for each 10 points of the caster's value in the
//!   spell above 10, level from 100, [`Actor::spell_value`]; a creature's spells are value 10). No sure ends (#2578): a caster whose
//!   bonus reaches the difficulty on a natural 2 never miscasts that spell.
//! - **The table**: a failure rolls the table's die (`die`, a dice expression: 2d12), adds
//!   `per_margin` × how far the check fell short, and takes off [`Actor::miscast_ward`]
//!   (Spellcraft's `ward` points, [`Effect::Ward`], and the stance's `miscast`); the total, at
//!   least 1, picks the one entry of `data/miscasts/` whose range holds it
//!   ([`crate::content::Miscast`]).
//! - **The entry**: its message (the player's own, or its `seen` line of a creature the player
//!   sees), then its effect, the mishaps' machinery generalized to any caster: statuses, mana,
//!   the teleport trap's [`World::teleport`], stat marks, a [`Drain`] (`times` over, each its
//!   own draw and check), stat damage that mends (`miscast_stat_damage`), a summon beside the
//!   caster, harm through [`World::resisted`] and [`World::hurt`], the mana refunded, the spell
//!   again ([`Cast::by_creature`]: already paid), a swap of places (a creature's never with the
//!   player), a boon on someone near, a thunderclap's sound of the entry's loudness on the
//!   caster's cell ([`World::sound_at`]), a zone around the caster (`zone.rs`; none on the
//!   overworld), the spell's value lost or the spell forgotten (`forget.rs`), and a Pit opened
//!   beside the caster with a gate at its mouth (`pit.rs`; the gate alone where refused). "Near" is
//!   within `near` cells (`data/miscast.toml`) in a clear line ([`World::clear_shot`]), in actor-id
//!   order. A death of the player by their own miscast is [`Cause::Miscast`].
//! - **Protected entries** ([`crate::content::MiscastRules::protects`], those ending below
//!   `safe_below`): their harm takes the caster to 1 hit point at the least, nothing at 1; the
//!   loader keeps every effect that could kill or cost for good off them.
//!
//! Determinism: the check's two draws and the table's die as the cast is paid, before the spell's
//! own draws; the effect's own draws after them (after the spell's, when it went off). Each is
//! keyed by its name and the caster's key (`miscast/check/{key}`, `miscast/total/{key}`, ...), so
//! moving the check before the spell moves no other stream; no draw without `data/miscast.toml`.

use super::cast::Cast;
use super::spell::Caster;
use crate::action::{Event, ReadTarget};
use crate::check::{self, Checked};
use crate::content::data_line;
use crate::content::{
    Burst, Content, CreatureId, CreatureSpawn, Drain, Miscast, MishapEffect, SpellData, SpellId,
    Trait, TrapNoise,
};
use crate::damage::Damage;
use crate::dice::{Dice, Roll};
use crate::geom::{Dir, Pos};
use crate::lang::{Arg, MessageId, Msg};
use crate::msg;
use crate::noise::SoundKind;
use crate::rng::draw;
use crate::skills::Effect;
use crate::stats::Stat;
use crate::world::combat::fight::Harm;
use crate::world::levels::pit::Refused;
use crate::world::{Actor, ActorId, Cause, World};

/// What a cast was aimed at, so a miscast's echo goes the same way.
#[derive(Clone, Copy, Debug)]
pub(in crate::world) enum Aim {
    /// The player's cast, at its cell or stack (or none).
    Player(Option<ReadTarget>),
    /// A creature's cast at actor `on`.
    Creature(ActorId),
}

impl Actor {
    /// The bonus of its Spellcraft check on a cast of `spell` (module docs): 0 without the
    /// rules.
    pub fn cast_bonus(&self, content: &Content, spell: &SpellData) -> i32 {
        let Some(rules) = content.miscast_rules() else {
            return 0;
        };
        self.check_modifier(content, rules.stat)
            + self.skill_effect(content, Effect::Cast)
            + self.school_bonus(content, spell.school)
    }

    /// The difficulty of its Spellcraft check on a cast of `spell` (`def`), at its value in it,
    /// in what it wears; `None` without the rules (no check).
    pub fn cast_difficulty(
        &self,
        content: &Content,
        (spell, def): (SpellId, &SpellData),
    ) -> Option<i32> {
        let rules = content.miscast_rules()?;
        let learned = super::spell_value::LEARNED;
        let value = self
            .spell_value(content, spell)
            .map_or(learned, |t| t.value);
        Some(rules.difficulty(def.difficulty, self.spell_hindrance(content, def), value))
    }

    /// What it takes off a miscast's total: Spellcraft's `ward` and its stance's `miscast`.
    pub fn miscast_ward(&self, content: &Content) -> i32 {
        self.skill_effect(content, Effect::Ward)
            + content.stance_def(self.fought_as(content)).miscast
    }
}

/// What the player is told of a portal the level refuses (`pit.rs`): their own line, and the
/// line of a creature's they see (its `who` the caster).
fn pit_refused_words(why: Refused) -> (MessageId, MessageId) {
    match why {
        Refused::Ground => (
            msg::magic::PIT_REFUSED_GROUND,
            msg::magic::PIT_REFUSED_GROUND_SEEN,
        ),
        Refused::InPit => (
            msg::magic::PIT_REFUSED_IN_PIT,
            msg::magic::PIT_REFUSED_IN_PIT_SEEN,
        ),
    }
}

/// The entry of `table` (ordered by its totals) that `total` falls in.
pub fn entry_for(table: &[Miscast], total: i32) -> Option<&Miscast> {
    table.iter().find(|m| m.covers(total))
}

impl World {
    /// `caster`'s Spellcraft check on paying for `cast` (module docs): on a failure, the entry
    /// of the table its total lands on is kept on the cast ([`Cast::checked`]) for
    /// [`World::after_cast`]. Whether it fizzled: the spell then does not go off. Nothing for a
    /// dead caster, or without the rules.
    pub(in crate::world) fn check_cast(&mut self, caster: ActorId, cast: &Cast<'_>) -> bool {
        let content = self.content.clone();
        let Some(rules) = content.miscast_rules().copied() else {
            return false;
        };
        let Some(me) = self.state.actors.get(&caster).filter(|a| a.hp > 0) else {
            return false;
        };
        let (bonus, ward) = (me.cast_bonus(&content, cast.def), me.miscast_ward(&content));
        let Some(difficulty) = me.cast_difficulty(&content, (cast.spell, cast.def)) else {
            return false;
        };
        let Checked::Failed { by } = check::roll(
            &mut draw!(self, "miscast/check/{}", me.key),
            bonus,
            difficulty,
        ) else {
            return false;
        };
        let total = self.miscast_total(caster, rules.die, rules.per_margin * by, ward);
        let entry = entry_for(content.miscasts(), total).cloned();
        let fizzled = entry.as_ref().is_some_and(|e| e.fizzle);
        cast.checked.set(entry);
        fizzled
    }

    /// The entry `caster`'s check drew for `cast` ([`World::check_cast`]), aimed by `aim`,
    /// befalls it now: a fizzle in the spell's place, any other once the spell went off. Nothing
    /// without one, or for a dead caster.
    pub(in crate::world) fn after_cast(
        &mut self,
        caster: ActorId,
        cast: &Cast<'_>,
        aim: Aim,
        events: &mut Vec<Event>,
    ) {
        let Some(entry) = cast.checked.take() else {
            return;
        };
        if self.state.death.is_some() && caster == self.state.player {
            return;
        }
        if !self.state.actors.get(&caster).is_some_and(|a| a.hp > 0) {
            return;
        }
        self.miscast(caster, cast, aim, &entry, events);
    }

    /// The table's total for `caster`'s miscast: the die + `margin` − `ward`, at least 1.
    pub(super) fn miscast_total(
        &mut self,
        caster: ActorId,
        die: Dice,
        margin: i32,
        ward: i32,
    ) -> i32 {
        let rolled = die.roll(&mut draw!(
            self,
            "miscast/total/{}",
            self.state.actors.key(caster)
        ));
        rolled.saturating_add(margin).saturating_sub(ward).max(1)
    }

    /// Miscast `entry` befalls `caster` after `cast` (module docs): said, then done.
    pub(in crate::world) fn miscast(
        &mut self,
        caster: ActorId,
        cast: &Cast<'_>,
        aim: Aim,
        entry: &Miscast,
        events: &mut Vec<Event>,
    ) {
        let player = self.state.player;
        let Some(me) = self.state.actors.get(&caster) else {
            return;
        };
        let here = me.pos;
        // Noise and zones go off on the level in play only (a creature's miscast elsewhere is
        // unheard and lays nothing).
        let in_play = me.level == self.state.current().record.id;
        // A portal the level refuses is told as the gate it makes alone (`pit.rs`).
        let refused = match entry.effect {
            MishapEffect::Portal { .. } if in_play => self.pit_refused(here),
            _ => None,
        };
        if caster == player {
            match refused {
                Some(why) => self.say(pit_refused_words(why).0),
                // A line of data, by its key (`docs/dev/localization.md` "Lines of data").
                None => self.say(data_line::said(data_line::miscast_message(&entry.id))),
            }
        } else if self.perception.sees_actors_at(here) {
            let who = self.called_phrase(me);
            match refused {
                Some(why) => self.say(Msg::new(pit_refused_words(why).1).role("who", who)),
                // A line of data, by its key (`docs/dev/localization.md` "Lines of data").
                None => self.say(crate::lang::data_line(
                    Arg::said(entry.seen_key()).with(crate::content::MISCAST_WHO, who),
                )),
            }
        }
        let alive = self.state.death.is_none();
        let content = self.content.clone();
        let protected = (content.miscast_rules()).is_some_and(|r| r.protects(entry));
        match entry.effect {
            MishapEffect::Nothing | MishapEffect::Learn => {}
            MishapEffect::Status {
                status,
                severity,
                difficulty,
            } => {
                // Fear (a flinch) by the fear rule (`fear.rs`).
                let fear = self.fear_of("miscast", (status, severity), difficulty, false);
                self.lay_status(None, caster, (status, severity), fear, events);
            }
            MishapEffect::Backfire { full } => self.miscast_backfire(caster, cast, full, events),
            MishapEffect::Mana { percent } => {
                if let Some(me) = self.state.actors.get_mut(&caster) {
                    let lost = (me.mana.max(0) * i32::from(percent) + 99) / 100;
                    me.mana = (me.mana - lost).max(0);
                }
            }
            MishapEffect::Teleport => {
                self.teleport(caster, here, events);
            }
            MishapEffect::LoseMark => {
                let Some(me) = self.state.actors.get(&caster) else {
                    return;
                };
                let marked: Vec<Stat> = (Stat::ALL.iter().copied())
                    .filter(|&s| me.rare().stat_marks[s] > 0)
                    .collect();
                if !marked.is_empty() {
                    let i = draw!(self, "miscast/lose_mark/{}", me.key).below(marked.len() as u32)
                        as usize;
                    if let Some(me) = self.state.actors.get_mut(&caster) {
                        me.rare_mut().stat_marks[marked[i]] -= 1;
                    }
                }
            }
            MishapEffect::Mark { stat } if caster == self.state.player => {
                self.gain_stat_marks(stat, 1);
            }
            MishapEffect::Mark { stat } => {
                if let Some(me) = self.state.actors.get_mut(&caster) {
                    me.rare_mut().stat_marks[stat] = me.rare().stat_marks[stat].saturating_add(1);
                }
            }
            MishapEffect::ValueLoss { points } => {
                self.miscast_value_loss(caster, cast.spell, points)
            }
            MishapEffect::Forget { spells } => self.miscast_forget(caster, cast.spell, spells),
            MishapEffect::Drain {
                stat,
                points,
                difficulty,
                times,
            } => {
                let drain = Drain {
                    stat,
                    points,
                    check: Stat::Willpower,
                    difficulty,
                };
                for _ in 0..times {
                    self.drain(caster, drain, None, events);
                }
            }
            MishapEffect::StatDamage { stat, points } => {
                self.miscast_stat_damage(caster, stat, points);
            }
            MishapEffect::Summon { creature } => self.miscast_summon(caster, here, creature, None),
            MishapEffect::Portal { gate } if in_play => self.open_pit(caster, here, gate),
            MishapEffect::Harm { dice, damage } => {
                let amount = dice
                    .roll(&mut draw!(
                        self,
                        "miscast/harm/{}",
                        self.state.actors.key(caster)
                    ))
                    .max(1);
                let kind = damage.or(cast.def.damage_type);
                let mut amount = self.resisted(caster, Damage::new(amount, kind));
                if protected && let Some(me) = self.state.actors.get(&caster) {
                    amount = amount.min(me.hp - 1);
                }
                if amount > 0 {
                    self.hurt(caster, amount, Harm::Place, events);
                }
            }
            MishapEffect::Refund => {
                if let Some(me) = self.state.actors.get(&caster) {
                    let back = me.spell_cost(&content, cast.def);
                    let most = me.max_mana();
                    if let Some(me) = self.state.actors.get_mut(&caster) {
                        me.mana = (me.mana + back).min(most.max(me.mana));
                    }
                }
            }
            MishapEffect::Twice => self.miscast_echo(caster, cast, aim, events),
            MishapEffect::Swap => {
                // A creature's swap never drags the player in among its friends,
                // and a rooted one never swaps (`rooted.rs`).
                let mut near = self.near_caster(caster);
                near.retain(|&(id, _)| {
                    (caster == player || id != player) && !self.has_trait(id, Trait::Rooted)
                });
                if !near.is_empty()
                    && !self.has_trait(caster, Trait::Rooted)
                    && !self.teleport_barred(caster)
                {
                    let i = draw!(self, "miscast/swap/{}", self.state.actors.key(caster))
                        .below(near.len() as u32) as usize;
                    let (other, there) = near[i];
                    self.teleport_to(caster, (here, there), events);
                    self.teleport_to(other, (there, here), events);
                }
            }
            MishapEffect::Boon { status, severity } => {
                let mut near: Vec<ActorId> = vec![caster];
                near.extend(self.near_caster(caster).into_iter().map(|(id, _)| id));
                let i = draw!(self, "miscast/boon/{}", self.state.actors.key(caster))
                    .below(near.len() as u32) as usize;
                self.afflict(near[i], status, severity, None, events);
            }
            MishapEffect::Noise { loudness } if in_play => {
                let sound = TrapNoise {
                    sound: SoundKind::Thunder,
                    loudness,
                };
                self.sound_at(Some(sound), here);
            }
            MishapEffect::Zone {
                kind,
                radius,
                turns,
            } if in_play => {
                let around = (here, i32::from(radius));
                self.lay_zone_around((kind, caster), around, u64::from(turns), events);
            }
            MishapEffect::Noise { .. }
            | MishapEffect::Zone { .. }
            | MishapEffect::Portal { .. } => {}
        }
        if caster == player
            && alive
            && let Some(death) = &mut self.state.death
        {
            death.by = None;
            death.cause = Some(Cause::Miscast(cast.spell));
        }
    }

    /// Everyone but `caster` on its level within `near` cells (`data/miscast.toml`) of it in a
    /// clear line, with
    /// where they stand, in actor-id order.
    fn near_caster(&self, caster: ActorId) -> Vec<(ActorId, Pos)> {
        let Some(me) = self.state.actors.get(&caster) else {
            return Vec::new();
        };
        let Some(near) = self.content.miscast_rules().map(|r| r.near) else {
            return Vec::new();
        };
        let (level, here) = (me.level, me.pos);
        let ids = self.state.in_focus(&level);
        (self.state.actors.of(&ids))
            .filter(|a| a.id != caster && a.hp > 0)
            .filter(|a| a.pos.chebyshev(here) <= near)
            .filter(|a| self.clear_shot(here, a.pos, caster, a.id))
            .map(|a| (a.id, a.pos))
            .collect()
    }

    /// `points` of stat damage to `caster`'s `stat` (one of the six drawn for `None`), never
    /// below a score of 1 ([`crate::stats::StatDamage::take`]); hit points and mana are cut to
    /// the new maxima, never below 1. The damage mends a point a day (`disease.rs`'s mending,
    /// which runs with no disease at all). The player is told the stat in words.
    fn miscast_stat_damage(&mut self, caster: ActorId, stat: Option<Stat>, points: u8) {
        let stat = match stat {
            Some(stat) => stat,
            None => {
                Stat::ALL[draw!(self, "miscast/stat/{}", self.state.actors.key(caster))
                    .below(Stat::COUNT as u32) as usize]
            }
        };
        let content = self.content.clone();
        let Some(me) = self.state.actors.get_mut(&caster) else {
            return;
        };
        let before = me.rare().damage.get(stat);
        let score = me.stats.score(stat);
        me.edit(&content)
            .rare()
            .damage
            .take(stat, i32::from(points), score);
        let took = me.rare().damage.get(stat) > before;
        me.hp = me.hp.min(me.max_hp()).max(1);
        me.mana = me.mana.min(me.max_mana());
        if took && caster == self.state.player {
            self.say(crate::world::character::stat_deeds::drop_news(stat));
        }
    }

    /// `def` goes off as a burst of `roll` centred on `center`, by `caster` (its radius, else
    /// 1), said as any spell's blows are.
    pub(super) fn miscast_burst(
        &mut self,
        caster: ActorId,
        def: &SpellData,
        (center, roll): (Pos, Roll),
        events: &mut Vec<Event>,
    ) {
        let burst = Burst {
            spell: def.look.effect.clone().unwrap_or_default(),
            radius: def.radius.map_or(1, i32::from),
            damage: roll,
            reroll: 0,
            kind: def.damage_type,
            blast: 0,
            ice: None,
        };
        let mut made = Vec::new();
        self.sound_at(def.look.noise, center);
        self.cast_burst(Caster::Actor(caster), (center, center), &burst, &mut made);
        self.spell_lands(caster, (def, &[]), made, None, events);
    }

    /// The spell goes off again at what it was aimed at, already paid for, with no check of its
    /// own.
    fn miscast_echo(
        &mut self,
        caster: ActorId,
        cast: &Cast<'_>,
        aim: Aim,
        events: &mut Vec<Event>,
    ) {
        let content = self.content.clone();
        let Some(me) = self.state.actors.get(&caster) else {
            return;
        };
        let echo = Cast::by_creature(me, &content, (cast.spell, cast.def));
        match aim {
            Aim::Player(target) => {
                self.perform(&echo, target, events);
            }
            Aim::Creature(on) => {
                let here = me.pos;
                let Some(at) = self.state.actors.get(&on).map(|a| a.pos) else {
                    return;
                };
                self.creature_spell_does((caster, here), &echo, (on, at), events);
            }
        }
    }

    /// A `creature` comes to the first free cell around `here` but `besides`, of its own kind's
    /// faction, by `caster`'s miscast (counted against the player's, `world/character/laws.rs`).
    pub(in crate::world) fn miscast_summon(
        &mut self,
        caster: ActorId,
        here: Pos,
        creature: CreatureId,
        besides: Option<Pos>,
    ) {
        let level = self.state.current();
        let free = (Dir::ALL.iter().map(|&d| here.step(d))).find(|&p| {
            Some(p) != besides
                && level.is_walkable(&self.content, p)
                && self.state.actor_at(&level.record.id, p).is_none()
        });
        let Some(pos) = free else {
            return;
        };
        let id = level.record.id;
        let spawn = CreatureSpawn {
            creature,
            faction: None,
            alignment: None,
            npc: None,
            pos,
            route: Vec::new(),
            carry: Vec::new(),
            equipment: Default::default(),
            rolls_gear: true,
            asleep: false,
            status: Vec::new(),
        };
        crate::world::levels::travel::make_creature(&mut self.state, &self.content, &id, &spawn);
        self.spawned += 1;
        if caster == self.state.player {
            self.player_summoned(creature);
        }
    }
}
