//! The one cast path (the magic design §5): a spell of `data/spells/` cast by
//! the player ([`Action::Cast`], `use:arcane_bolt:12,5`), from its cost to what it does.
//!
//! - **Cost** ([`Actor::spell_cost`], the one hook): the cost table's price
//!   ([`crate::content::SpellRules::mana`]: the spell's level, at least 1, × shape × resolution × the armour
//!   worn's hindrance for a somatic spell, `hindrance.rs`, rounded once), then Brimming's
//!   `spell_mana_percent`
//!   ([`Actor::spell_base`], what [`World::spend_mana`] is given), then the talents' cut there
//!   (Frugal caster). Spent only once the cast is sure to go off.
//! - **Reach**: the spell's base range, radius, or length, climbed on its reach ladders by the
//!   caster's scores, then the reach hook's cells (School focus, of Farcasting), held only by the
//!   engine's limits ([`Actor::spell_reach`], `world/magic/spell_rung.rs`); a buff's or a hex's degrees
//!   the same way on its degrees ladder ([`Actor::spell_degrees`]).
//! - **Dice**: the roll at the rung the caster reaches on the spell's damage or heal ladder (a
//!   scroll's or a wand's own rungs plus the reader's scroll or wand rungs), then the dice hook
//!   ([`Actor::spell_roll`]); drawn with the roll hook's rerolls, and the rider hook's statuses
//!   laid on every target harmed (`world/magic/spell_mods.rs`). Nothing holds the roll (the spell
//!   scaling design, decision 16).
//! - **Type**: what every spell of its damage type does beyond its damage, on those it harmed
//!   and the cells it reached (`world/magic/spell_type.rs`), and how it spreads from them through
//!   water and by arcs, at the same roll (`world/magic/spell_arc.rs`).
//! - **Resolution**: `area` (a burst, a cone, a line) strikes everyone in it with one roll, no
//!   roll to hit, Evasion halving it ([`World::spell_hurts`]) and resistances taking their
//!   share; `auto` (a ray or a bolt) strikes the first creature on its way, never missing;
//!   `attack` makes the 2d12 attack roll against Defence (the modifier of the spell's `aim` stat
//!   to hit, Dexterity unless it names another, as a missile is aimed; a scroll or a wand
//!   always Dexterity; Dodge missiles counts), threat and critical as a blow's (a critical
//!   rolls the damage again); `touch` the same roll against one creature
//!   next to the caster. `auto` and `area` never critical.
//! - **Shapes**: a burst flies and goes off as a scroll's does ([`World::burst_center`],
//!   [`World::cast_burst`]); a line runs as a scroll's bolt, through everyone on it
//!   ([`World::cast_bolt`]); a cone fans out from the caster ([`super::spell::cone_cells`],
//!   drawn as a burst around the caster over its cells); a ray or a bolt flies to the first
//!   creature on its line; a touch reaches one cell; a hex falls on the creature the caster sees
//!   at the cell aimed at; self is the caster (a summon calls creatures about them,
//!   `summon_spell.rs`; a familiar spell the caster's familiar, `familiar_spell.rs`). A spell aimed at a corpse asks for a cell in sight with one, whatever
//!   its shape (`corpse_spell.rs`). A spell that identifies (Identify) asks for a
//!   stack the caster carries instead of a cell (`use:identify:c`, [`Action::CastOn`]).
//! - **Explicit costs**: a spell with its own `mana` (Identify) costs that, armour and talents
//!   counted, whatever its level ([`crate::content::SpellRules::mana`]).
//!
//! - **Reflection**: an `attack` or `touch` roll missed by the target's Shield raises Spell
//!   reflection's trigger, and a spell turned back is cast again at its caster with the same
//!   roll, rerolls, to-hit, and riders (`reflect.rs`).
//!
//! - **Material**: a spell with a `material` (a gem, herbs) asks the caster's pack for it, and
//!   one paid in mana uses it up once its check is made and it goes off (`material.rs`); a
//!   fizzle keeps it.
//!
//! - **Miscasts**: a cast paid in mana makes its Spellcraft check as it is paid
//!   ([`World::pay_cast`]), and a failure rolls on the miscast table (`miscast.rs`, #1271): a
//!   fizzle stops the spell there, its mana and time spent (#2819); any other entry follows the
//!   spell, which goes off in full, never weakened.
//!
//! A scroll read and a wand used cast through the same path at their own rungs, paid by the
//! scroll or a charge instead of mana ([`World::read_cast`], [`World::wand_cast`]).
//!
//! A cast is refused, taking no time and no mana, without the spell, without the mana, without its
//! material, without the cell it asks, and where it cannot go (out of range, no one there to hex or touch, a
//! lightning call under a roof, nothing to cure, not hurt). Its blows are the caster's: its
//! kills earn them their experience, and one that kills its caster is what killed them
//! ([`Cause::Spell`]). Determinism: nothing here draws at random but the spell's own rolls (the
//! attack roll, the dice), an area's one roll for all, in the order the shared code strikes
//! (ascending actor id), and its type's rider's and arc's chances; a spell with no roll draws
//! nothing.
//!
//! [`Action::Cast`]: crate::action::Action::Cast
//! [`Action::CastOn`]: crate::action::Action::CastOn

use super::spell::{Caster, burst_cells};
use super::spell_rung::CastBy;
use crate::ability::{Ability, Unavailable};
use crate::action::position_text;
use crate::action::{AttackKind, Event, ReadTarget, SpellShape};
use crate::combat::{self, Attack, Category, Profile, Strike};
use crate::content::data_line;
use crate::content::{
    Bolt, Burst, Content, Flask, Miscast, Resolution, Shape, SpellData, SpellPurpose, StatusId,
    merge_rider,
};
use crate::content::{ObjectId, SpellId};
use crate::damage::{Damage, Kinds};
use crate::dice::Roll;
use crate::geom::Pos;
use crate::lang::{Arg, Msg};
use crate::msg;
use crate::rng::draw;
use crate::talent::{MagicMods, ManaPrice};
use crate::world::combat::fight;
use crate::world::combat::reflect::{Shot, Turned};
use crate::world::health::fear::Fright;
use crate::world::{Actor, ActorId, AttackSkills, Cause, Spent, World};
use std::cell::Cell;

/// How far a spell reaches as one actor casts it, its reach ladders climbed (each `None` where
/// the spell has no such reach).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reach {
    /// The farthest cell it may be aimed at: a ray's, bolt's, or burst's range, a cone's or a
    /// line's length, a touch's 1.
    pub range: Option<i32>,
    /// A burst's radius.
    pub radius: Option<i32>,
    /// A spell with `arcs`: the jumps it takes without a draw (`spell_arc.rs`).
    pub jumps: Option<i32>,
}

impl Actor {
    /// What `spell` asks of it before its talents cut the price: the cost table's price
    /// ([`crate::content::SpellRules::mana`], with its armour), then the cost hook's percent
    /// (School focus's and its value's, [`Actor::spell_mods`]) and Brimming's
    /// (`spell_mana_percent`), at least 1: what is asked. Its full price is the
    /// table's with its value's percent alone (the spell's own, not a talent's or an item's),
    /// what the cap of every cut is counted from (#3038). What a cast gives
    /// [`World::spend_mana`], which takes [`Actor::mana_cost`] (Frugal caster) off it.
    pub fn spell_base(&self, content: &Content, spell: &SpellData) -> ManaPrice {
        let Some(rules) = content.spell_rules() else {
            return ManaPrice::from(1);
        };
        let mods = self.talent_mods(content);
        let armour = self.spell_hindrance(content, spell);
        let price = rules.mana(spell, armour);
        let price = u16::try_from(price).unwrap_or(u16::MAX);
        let own = self.value_mods(content, spell).cost;
        ManaPrice {
            full: MagicMods::default().spell_mana_with(price, own),
            asked: (mods.magic).spell_mana_with(price, self.spell_mods(content, spell).cost),
        }
    }

    /// What `spell` costs it (the one hook): [`Actor::spell_base`] through
    /// [`Actor::mana_cost`], what a cast spends and what the abilities menu's "too little mana"
    /// compares with.
    pub fn spell_cost(&self, content: &Content, spell: &SpellData) -> i32 {
        self.mana_cost(content, self.spell_base(content, spell))
    }
}

impl World {
    /// `use:ID[:X,Y]`impl World {
    /// `use:ID[:X,Y]` ([`crate::action::Action::Cast`]) and `use:ID:c`
    /// ([`crate::action::Action::CastOn`]): the player casts the spell of id `name`, at the cell
    /// or on the stack `target` if it asks for one (module docs).
    pub(in crate::world) fn cast_spell(
        &mut self,
        name: &str,
        target: Option<ReadTarget>,
        events: &mut Vec<Event>,
    ) -> Spent {
        let content = self.content.clone();
        let player = self.state.player;
        let me = self.state.player();
        let spell = content.spell_id(name);
        let (Some(spell), Some(_)) = (spell, content.spell_rules()) else {
            self.say(msg::magic::NO_SUCH_ABILITY);
            return Spent::Nothing;
        };
        let def = content.spell(spell);
        let ability = Ability::Spell(spell);
        if !ability.had_by(me, &content) {
            self.say(msg::magic::NO_SUCH_ABILITY);
            return Spent::Nothing;
        }
        if let Some(why) = ability.unavailable(me, &content) {
            self.say(match why {
                // Said of the spell: a status may deny only some (Silenced the spoken ones).
                Unavailable::While(status) => Msg::new(msg::magic::CANNOT_CAST_WHILE)
                    .role("spell", content.spell_phrase(def))
                    .role("status", content.status_phrase(status)),
                // Said of the spell: only a gestured one needs the hand (`free_hand.rs`).
                Unavailable::NoFreeHand => {
                    Msg::new(msg::magic::HANDS_FULL).role("spell", content.spell_phrase(def))
                }
                other => Msg::new(msg::magic::CANNOT_REASON).role("reason", other.reason(&content)),
            });
            return Spent::Nothing;
        }
        let me = self.state.player();
        if me.mana < me.spell_cost(&content, def) {
            self.say(msg::magic::TOO_LITTLE_MANA);
            return Spent::Nothing;
        }
        let Some(target) = self.cast_aim(def, target, &format!("use:{name}")) else {
            return Spent::Nothing;
        };
        let me = self.state.player();
        let cast = Cast::settle(
            me,
            &content,
            (spell, def),
            Pay::Mana(me.spell_base(&content, def)),
        );
        let price = self.cast_price(player, def);
        let (here, from) = (self.player_pos(), events.len());
        let done = self.perform(&cast, target, events);
        let by = crate::action::SpellCast {
            by: player,
            school: def.school,
        };
        super::spell::mark_cast(&mut events[from..], here, by);
        if done {
            // A gesture made in armour teaches the armour, fizzled or not (`armour_skill.rs`).
            self.armour_gestured(def);
            // Its Spellcraft check was made as it was paid (`pay_cast`): a fizzle stopped it.
            if !cast.fizzled() {
                self.train_spell(def);
                self.train_school(crate::skills::Use::Cast, def.school);
                self.practise_cast(&cast);
                // The spell's own marks (#3359), after its school's and its style's.
                let marks = content.spell_rules().map_or(0, |r| r.cast_marks);
                self.mark_spell(spell, u32::from(marks));
            }
            // The miscast it drew, if any: in its place, or after it (`miscast.rs`).
            self.after_cast(player, &cast, super::miscast::Aim::Player(target), events);
            Spent::Turn(price)
        } else {
            Spent::Nothing
        }
    }

    /// Where a cast of `def` goes: `Some(None)` for a spell on oneself, `Some(target)` for an
    /// aimed one given its cell, or one on a stack given its stack; `None` (said, with `usage`
    /// the action text that would name one) for one without what it asks.
    fn cast_aim(
        &mut self,
        def: &SpellData,
        target: Option<ReadTarget>,
        usage: &str,
    ) -> Option<Option<ReadTarget>> {
        match (def.aims_item(), def.aimed(), target) {
            (true, _, Some(ReadTarget::Item(on))) => Some(Some(ReadTarget::Item(on))),
            (true, _, _) => {
                self.say(Msg::new(msg::magic::CAST_IT_ON_WHAT).role("usage", Arg::id(usage)));
                None
            }
            (false, true, Some(ReadTarget::Cell(at))) => Some(Some(ReadTarget::Cell(at))),
            (false, true, _) => {
                self.say(Msg::new(msg::magic::CAST_IT_WHERE).role("usage", Arg::id(usage)));
                None
            }
            (false, false, _) => Some(None),
        }
    }

    /// The player reads the scroll in inventory stack `item`, which casts `spell` at its own
    /// `rungs`: the cast path's, but paid by the scroll, not mana,
    /// and never refused for what the player knows or holds. Whether it went off (`false`: the
    /// scroll is kept, no time).
    pub(super) fn read_cast(
        &mut self,
        item: usize,
        (spell, rungs): (SpellId, u8),
        target: Option<ReadTarget>,
        events: &mut Vec<Event>,
    ) -> bool {
        let content = self.content.clone();
        let (def, Some(_)) = (content.spell(spell), content.spell_rules()) else {
            self.say(msg::magic::NOTHING_HAPPENS);
            return false;
        };
        let usage = format!("read:{}", position_text(item));
        let Some(target) = self.cast_aim(def, target, &usage) else {
            return false;
        };
        let pay = Pay::Scroll(item, rungs);
        let cast = Cast::settle(self.state.player(), &content, (spell, def), pay);
        self.perform(&cast, target, events)
    }

    /// The player uses the wand in inventory stack `item`, which casts `spell` at its own
    /// `rungs` at cell `at`: the cast path's, paid by a
    /// charge, not mana, and never refused for what the player knows or holds. Whether it went
    /// off (`false`: no charge used, no time).
    pub(super) fn wand_cast(
        &mut self,
        item: usize,
        (spell, rungs): (SpellId, u8),
        at: Pos,
        events: &mut Vec<Event>,
    ) -> bool {
        let content = self.content.clone();
        let (def, Some(_)) = (content.spell(spell), content.spell_rules()) else {
            self.say(msg::magic::NOTHING_HAPPENS);
            return false;
        };
        let target = Some(ReadTarget::Cell(at));
        let pay = Pay::Wand(item, rungs);
        let cast = Cast::settle(self.state.player(), &content, (spell, def), pay);
        self.perform(&cast, target, events)
    }

    /// Casts `cast` at `at` by its kind (module docs); whether it went off. A scroll read is
    /// said kept by Scroll savant afterwards, and a death by it is put down to the scroll.
    pub(super) fn perform(
        &mut self,
        cast: &Cast<'_>,
        target: Option<ReadTarget>,
        events: &mut Vec<Event>,
    ) -> bool {
        let at = match target {
            Some(ReadTarget::Cell(at)) => Some(at),
            _ => None,
        };
        let done = match cast.def.kind {
            SpellPurpose::Buff => self.cast_buff(cast, events),
            SpellPurpose::Heal if cast.def.aims_corpse() => self.cast_feast(cast, at, events),
            SpellPurpose::Heal => self.cast_heal(cast, at, events),
            SpellPurpose::Cleanse => self.cleanse(cast, events),
            SpellPurpose::Hex => self.cast_hex(cast, at, events),
            SpellPurpose::Damage => self.cast_damage(cast, at, events),
            SpellPurpose::Utility if cast.def.effect.identify => {
                let on = match target {
                    Some(ReadTarget::Item(on)) => Some(on),
                    _ => None,
                };
                self.cast_identify(cast, on, events)
            }
            SpellPurpose::Utility if cast.def.effect.unlock => self.cast_knock(cast, at, events),
            SpellPurpose::Utility if cast.def.effect.blink.is_some() => {
                self.cast_blink(cast, events)
            }
            SpellPurpose::Utility if cast.def.effect.weather.is_some() => {
                self.cast_weather(cast, events)
            }
            SpellPurpose::Utility if cast.def.effect.rite.is_some() => self.cast_rite(cast),
            SpellPurpose::Utility => {
                self.say(msg::magic::NOTHING_HAPPENS);
                false
            }
            SpellPurpose::Summon if cast.def.effect.rise.is_some() => {
                self.cast_rise(cast, at, events)
            }
            SpellPurpose::Summon if cast.def.effect.familiar.is_some() => {
                self.cast_familiar(cast, events)
            }
            SpellPurpose::Summon => self.cast_summon(cast, events),
        };
        if let Some((object, kept)) = cast.read.get() {
            if kept && self.state.death.is_none() {
                self.say(msg::magic::WRITING_DOES_NOT_FADE);
            }
            if let Some(death) = &mut self.state.death {
                death.by = None;
                death.cause = Some(Cause::Scroll(object));
            }
        }
        done
    }

    /// Pays for `cast` as nothing refuses it any more: the caster's mana, then its Spellcraft
    /// check (`miscast.rs`), or the scroll read (used up, unless Scroll savant keeps it, and
    /// said as read). Whether it goes off: a cast that fizzles does not, nor a scroll the reader
    /// fails to make out (`decipher.rs`), and the caller ends the cast there, its time spent and
    /// nothing else.
    #[must_use]
    pub(in crate::world) fn pay_cast(&mut self, cast: &Cast<'_>) -> bool {
        match cast.pay {
            Pay::Mana(mana) => {
                let player = self.state.player;
                self.spend_mana(player, mana);
                if self.check_cast(player, cast) {
                    return false;
                }
                // Its material, once it is sure to go off (`material.rs`).
                if let Some(material) = cast.def.material {
                    self.spend_material(material);
                }
            }
            Pay::Scroll(item, _) => {
                let spell = self.content.spell_id(&cast.def.id);
                if !self.deciphers(spell, Some(cast.def.difficulty)) {
                    return false;
                }
                let Some((scroll, kept)) = self.use_up(item) else {
                    return true;
                };
                self.say_read(&scroll);
                cast.read.set(Some((scroll.object, kept)));
            }
            Pay::Wand(item, _) => self.use_charge(item),
            // The flask broke as it landed (`flask.rs`).
            Pay::Creature | Pay::Flask | Pay::Power => {}
        }
        true
    }

    /// The player's cast `cast` went off: one paid in mana
    /// practises the caster style it was cast in (`cast_style.rs`) once, as a blow practises
    /// its style, by the [`Outcome`] its kind filled (an attempt, and a success when it landed,
    /// weighed by the strongest creature it struck at, else the player's own level). A spell
    /// that rolls no attack, out of armour that hinders casting, trains no style. A scroll read
    /// or a wand used trains nothing.
    fn practise_cast(&mut self, cast: &Cast<'_>) {
        if !matches!(cast.pay, Pay::Mana(_)) || self.state.death.is_some() {
            return;
        }
        let player = self.state.player;
        let outcome = cast.outcome.get();
        let level = outcome.level.unwrap_or_else(|| self.level_of(player));
        for skill in [cast.skills.skill, cast.skills.style].into_iter().flatten() {
            self.practise(skill, outcome.landed, level);
        }
    }

    /// `cast` reached creature `other`: its [`Outcome`] weighs
    /// the strongest creature struck at, and `landed` (a harm done, a hex taken, a heal given,
    /// a buff or a cure or a utility's work done) makes it a success. The one place every kind
    /// reports a landing.
    pub(in crate::world) fn spell_landed(&mut self, cast: &Cast<'_>, other: ActorId, landed: bool) {
        let mut outcome = cast.outcome.get();
        let level = self.level_of(other);
        outcome.level = Some(outcome.level.map_or(level, |l| l.max(level)));
        outcome.landed |= landed;
        cast.outcome.set(outcome);
    }

    /// A buff: its status on the caster, at the degrees its ladder and hooks give.
    fn cast_buff(&mut self, cast: &Cast<'_>, events: &mut Vec<Event>) -> bool {
        let (Some((status, _)), Some(severity)) = (cast.def.effect.status, cast.degrees) else {
            return false;
        };
        let player = self.state.player;
        if !self.pay_cast(cast) {
            return true;
        }
        self.afflict(player, status, severity, Some(player), events);
        self.spell_landed(cast, player, true);
        true
    }

    /// Identify: the truth of inventory stack `on`, as the scroll of identify
    /// told it ([`World::identify`]). Refused (said, `false`) without such a stack, or for one
    /// whose truth is known. A scroll read on its own stack identifies nothing more: the read
    /// named it.
    fn cast_identify(
        &mut self,
        cast: &Cast<'_>,
        on: Option<usize>,
        events: &mut Vec<Event>,
    ) -> bool {
        let Some(on) = on else {
            return false;
        };
        let Some(stack) = self.state.player().inventory.get(on) else {
            self.say(msg::magic::CARRY_NO_SUCH_THING);
            return false;
        };
        if self.lore().knows(stack) {
            let what = self.lore().phrase(&stack.single());
            self.say(Msg::new(msg::magic::ALREADY_KNOW).role("what", what));
            return false;
        }
        let before = self.state.player().inventory.len();
        if !self.pay_cast(cast) {
            return true;
        }
        // A scroll used up moves the stacks after it a place up.
        let on = match cast.pay {
            Pay::Scroll(item, _) if on == item => return true,
            Pay::Scroll(item, _) if on > item && self.state.player().inventory.len() < before => {
                on - 1
            }
            _ => on,
        };
        if matches!(self.identify(on), crate::world::Identified::Now(_)) {
            self.train_stat(crate::content::StatUse::Identified);
            events.push(Event::Identified { item: on });
        }
        self.spell_landed(cast, self.state.player, true);
        true
    }

    /// A heal: its dice back to the caster (self), or to the one it touches
    /// (a touch: the cell next to the caster, or their own); on an undead, harm (`heal_harm.rs`).
    fn cast_heal(&mut self, cast: &Cast<'_>, at: Option<Pos>, events: &mut Vec<Event>) -> bool {
        if cast.def.about_caster() {
            return self.cast_heal_about(cast, events);
        }
        let player = self.state.player;
        let target = match (cast.def.shape, at) {
            (Shape::Touch, Some(at)) if at != self.player_pos() => {
                if self.player_pos().chebyshev(at) > 1 {
                    self.say(msg::magic::TOUCH_NEXT_TO_YOU);
                    return false;
                }
                let level = self.state.current().record.id.clone();
                match self.state.actor_at(&level, at).map(|a| a.id) {
                    Some(id) => id,
                    None => {
                        self.say(msg::magic::NO_ONE_TO_TOUCH);
                        return false;
                    }
                }
            }
            _ => player,
        };
        if let Some(at) = at.filter(|_| self.heal_hurts(target)) {
            return self.heal_sears(cast, at, events);
        }
        let content = self.content.clone();
        let Some(actor) = self.state.actors.get(&target) else {
            return false;
        };
        if actor.hp >= actor.max_hp(&content) && self.cured_by_magic(target).is_empty() {
            let who = match target == player {
                true => self.you(),
                false => self.called_phrase(actor),
            };
            self.say(Msg::new(msg::magic::NOT_HURT).role("who", who));
            return false;
        }
        let Some(heal) = cast.roll else {
            return false;
        };
        if !self.pay_cast(cast) {
            return true;
        }
        let mut rng = draw!(
            self,
            "cast/heal/{}/{}",
            self.state.actors.key(cast.by),
            self.state.actors.key(target)
        );
        let back = heal.roll(&mut rng, cast.reroll).max(0);
        self.spell_heals(target, back, events);
        self.spell_landed(cast, target, back > 0);
        true
    }

    /// `target` gets `back` hit points of a heal by magic ([`World::heal_by_magic`]: its
    /// bleeding stops too), never past its maximum; said.
    pub(in crate::world) fn spell_heals(
        &mut self,
        target: ActorId,
        back: i32,
        events: &mut Vec<Event>,
    ) {
        if !self.state.actors.contains_key(&target) {
            return;
        }
        if target == self.state.player {
            self.say(msg::magic::WOUNDS_CLOSE);
        } else {
            let who = self.called_phrase(&self.state.actors[&target]);
            self.say(Msg::new(msg::magic::LOOKS_BETTER).role("who", who));
        }
        self.heal_by_magic(target, back, events);
    }

    /// A cleanse: the statuses it cures end, and with `diseases` every disease the player
    /// has, each said as it ends. Refused (said, `false`) when there is nothing to cure.
    fn cleanse(&mut self, cast: &Cast<'_>, events: &mut Vec<Event>) -> bool {
        let (cures, diseases) = (&cast.def.effect.cures, cast.def.effect.diseases);
        let player = self.state.player;
        let me = self.state.player();
        let ended: Vec<_> = (me.effects.iter())
            .filter(|e| cures.contains(&e.status))
            .copied()
            .collect();
        let sick: Vec<_> = if diseases {
            me.rare().diseases.iter().map(|i| i.disease).collect()
        } else {
            Vec::new()
        };
        if ended.is_empty() && sick.is_empty() {
            self.say(msg::magic::NOTHING_TO_CURE);
            return false;
        }
        if !self.pay_cast(cast) {
            return true;
        }
        self.say(msg::magic::CLEANSING_WARMTH);
        let from = events.len();
        for e in &ended {
            self.player_mut().effects.remove(e.status);
        }
        self.ended(player, &ended, events);
        for disease in sick {
            self.end_disease(player, disease, events);
        }
        let content = self.content.clone();
        // Lines of data, by their keys (`docs/dev/localization.md` "Lines of data").
        let said: Vec<String> = (events[from..].iter())
            .filter_map(|e| match *e {
                Event::Disease {
                    disease,
                    news: crate::action::DiseaseNews::Recovered,
                    ..
                } => Some(data_line::disease_recovered(&content.disease(disease).id)),
                Event::Status {
                    status,
                    began: false,
                    ..
                } => {
                    let def = content.status(status);
                    def.end.as_ref().map(|_| data_line::status_end(def))
                }
                _ => None,
            })
            .collect();
        for key in said {
            self.say(data_line::said(key));
        }
        self.spell_landed(cast, player, true);
        true
    }

    /// A hex: its status, at the degrees its ladder and hooks give, on the creature the player
    /// sees at `at` within reach, that means them harm.
    fn cast_hex(&mut self, cast: &Cast<'_>, at: Option<Pos>, events: &mut Vec<Event>) -> bool {
        if let (Some(at), Some(push)) = (at, cast.def.effect.push) {
            return self.cast_gale(cast, at, push, events);
        }
        if let (Some(at), Some(charm)) = (at, &cast.def.effect.charm) {
            return self.cast_charm(cast, charm, at);
        }
        if let (Some(at), Some(_)) = (at, cast.def.effect.zone) {
            let (range, radius) = (
                cast.reach.range.unwrap_or(1),
                cast.reach.radius.unwrap_or(1),
            );
            let done = self.cast_zone(cast, (at, range, radius), events);
            // A zone laid is its work done, whoever comes to it.
            let landed = Outcome {
                landed: done,
                ..cast.outcome.get()
            };
            cast.outcome.set(landed);
            return done;
        }
        if let (Some(at), true) = (at, cast.def.effect.web) {
            let done = self.cast_web(cast, at, events);
            // Webs laid are its work done, as a zone's (`world/levels/web.rs`).
            let landed = Outcome {
                landed: done,
                ..cast.outcome.get()
            };
            cast.outcome.set(landed);
            return done;
        }
        let (Some(at), Some((status, _)), Some(severity)) =
            (at, cast.def.effect.status, cast.degrees)
        else {
            return false;
        };
        if cast.def.shape == Shape::Burst {
            return self.cast_area_hex(cast, at, (status, severity), events);
        }
        let Some(target) = self.hex_target(at, cast.reach.range.unwrap_or(1)) else {
            return false;
        };
        let player = self.state.player;
        if !self.pay_cast(cast) {
            return true;
        }
        let fear = self.spell_fear(cast.def, (status, severity));
        let fright = self.lay_status(Some(player), target, (status, severity), fear, events);
        let who = self.called_phrase(&self.state.actors[&target]);
        if let Some(line) = self.hex_words(who, status, fright) {
            self.say(line);
        }
        self.spell_landed(cast, target, self.suffers(target, status));
        true
    }

    /// A hex over an area (Sleep, Bramble): it flies as a burst does and goes off around the
    /// first creature in its way or the cell aimed at, and its status, at its degrees, falls on
    /// everyone it reaches but the caster, friend or foe; each the player sees is
    /// named. It goes off whether or not it finds anyone.
    fn cast_area_hex(
        &mut self,
        cast: &Cast<'_>,
        at: Pos,
        (status, severity): (crate::content::StatusId, u16),
        events: &mut Vec<Event>,
    ) -> bool {
        let range = cast.reach.range.unwrap_or(1);
        if !self.can_loose_here() || !self.within_reach(at, range, crate::msg::combat::AIM_CAST) {
            return false;
        }
        let player = self.state.player;
        let here = self.player_pos();
        if !self.pay_cast(cast) {
            return true;
        }
        self.say_cast_message(cast.def);
        let center = self.burst_center(here, at, range);
        self.sound_at(cast.def.look.noise, center);
        let level = self.state.current();
        let opaque = |p: Pos| p != center && level.is_opaque(&self.content, p);
        let cells = burst_cells(center, cast.reach.radius.unwrap_or(1), opaque);
        // A hex of a type that flashes flashes too (`world/magic/flash.rs`).
        self.flash(cast.def.damage_type, here, &cells);
        if let Some(effect) = &cast.def.look.effect {
            events.push(Event::Spell {
                effect: effect.clone(),
                origin: here,
                shape: SpellShape::Burst {
                    center,
                    radius: cast.reach.radius.unwrap_or(1),
                },
                cells: cells.clone(),
                cast: None,
            });
        }
        let near = self.state.in_focus(&self.state.current_level);
        let caught: Vec<ActorId> = (self.state.actors.of(&near))
            .filter(|a| a.id != player && cells.contains(&a.pos))
            .filter(|a| self.is_of_tags(a, &cast.def.effect.only_tags))
            .filter(|a| self.stands_on(a.pos, cast.def.effect.only_terrain))
            .filter(|a| self.sees_flash(a, cast.def.effect.only_sighted))
            .map(|a| a.id)
            .collect();
        let fear = |w: &World| w.spell_fear(cast.def, (status, severity));
        for id in caught {
            let fright = self.lay_status(Some(player), id, (status, severity), fear(self), events);
            let pos = self.state.actors[&id].pos;
            if self.perception.sees_actors_at(pos) {
                let who = self.called_phrase(&self.state.actors[&id]);
                if let Some(line) = self.hex_words(who, status, fright) {
                    self.say(line);
                }
            }
            self.spell_landed(cast, id, self.suffers(id, status));
        }
        true
    }

    /// The fear spell `def` lays as `status` at `degrees`, by the fear rule (`fear.rs`): its
    /// `difficulty` and `takes_mindless`, whoever casts it (a caster, a scroll, a flask). `None`:
    /// no fear.
    pub(in crate::world) fn spell_fear(
        &self,
        def: &SpellData,
        laid: (StatusId, u16),
    ) -> Option<crate::world::health::fear::Fear> {
        let e = &def.effect;
        self.fear_of("spell", laid, e.difficulty, e.takes_mindless)
    }

    /// What the player is told of hex `status` laid on `who` (`fright`: how its fear took):
    /// "The kobold is asleep." (its `seen` word, else "hexed"); a fear its will held off, "The
    /// kobold's will holds."; nothing of one paid no heed.
    pub(in crate::world) fn hex_words(
        &self,
        who: crate::lang::Phrase,
        status: StatusId,
        fright: Option<Fright>,
    ) -> Option<Msg> {
        match fright {
            Some(Fright::NoHeed) => None,
            Some(Fright::Stands) => Some(Msg::new(msg::classes::WILL_HOLDS).role("who", who)),
            None | Some(Fright::Quails) => {
                let word =
                    (self.content.seen_phrase(status)).unwrap_or_else(|| fight::word("hexed"));
                Some(
                    Msg::new(msg::magic::IS_STATUS)
                        .role("who", who)
                        .role("status", word),
                )
            }
        }
    }

    /// Whether actor `id` suffers status `status` now (a hex that took on it).
    pub(in crate::world) fn suffers(&self, id: ActorId, status: StatusId) -> bool {
        (self.state.actors.get(&id)).is_some_and(|a| a.effects.get(status).is_some())
    }

    /// The creature a hex at `at` within `range` falls on: one the player sees there, that is
    /// not friendly to them. `None` (said) otherwise.
    pub(in crate::world) fn hex_target(&mut self, at: Pos, range: i32) -> Option<ActorId> {
        if !self.within_reach(at, range, crate::msg::combat::AIM_HEX) {
            return None;
        }
        let level = self.state.current().record.id.clone();
        let target = (self.state.actor_at(&level, at)).map(|a| a.id);
        let Some(target) = target.filter(|_| self.perception.sees_actors_at(at)) else {
            self.say(msg::magic::NO_ONE_TO_HEX);
            return None;
        };
        if !self.may_strike(self.state.player, target) {
            let who = self.called_phrase(&self.state.actors[&target]);
            self.say(Msg::new(msg::magic::MEANS_NO_HARM).role("who", who));
            return None;
        }
        Some(target)
    }

    /// Whether the player stands under the open sky: a place under the sky
    /// ([`crate::world::WorldState::here`]), and no roof over their cell (whatever the clouds and
    /// the hour).
    pub(super) fn under_open_sky(&self) -> bool {
        let level = self.state.current();
        let here = self.player_pos();
        self.state.here().kind.is_sky_exposed()
            && (level.terrain.get(here)).is_some_and(|t| !self.content.terrain(*t).roofed)
    }

    /// A damage spell at `at`, by its shape (module docs); everyone it harms who lives suffers
    /// its status too. A death of the player by it is put down to the spell.
    fn cast_damage(&mut self, cast: &Cast<'_>, at: Option<Pos>, events: &mut Vec<Event>) -> bool {
        let def = cast.def;
        // A burst about its caster goes off on their own cell (`range = 0`).
        let Some(at) = at.or(def.about_caster().then(|| self.player_pos())) else {
            return false;
        };
        let range = cast.reach.range.unwrap_or(1);
        if !self.can_loose_here() {
            return false;
        }
        if def.shape == Shape::Touch {
            if at == self.player_pos() || self.player_pos().chebyshev(at) > 1 {
                self.say(msg::magic::TOUCH_NEXT_TO_YOU);
                return false;
            }
            let level = self.state.current().record.id.clone();
            if self.state.actor_at(&level, at).is_none() {
                self.say(msg::magic::NO_ONE_TO_TOUCH);
                return false;
            }
        } else if !def.about_caster()
            && !(def.aims_corpse() && at == self.player_pos())
            && !self.within_reach(at, range, crate::msg::combat::AIM_CAST)
        {
            return false;
        }
        if def.open_sky && !self.under_open_sky() {
            self.say(msg::magic::OPEN_SKY);
            return false;
        }
        if def.aims_corpse() && self.corpse_in_sight(at).is_none() {
            self.say(msg::magic::NOTHING_TO_BURST);
            return false;
        }
        let player = self.state.player;
        if !self.pay_cast(cast) {
            return true;
        }
        let roll = cast.roll.unwrap_or_default();
        let reroll = cast.reroll;
        self.say_cast_message(def);
        let here = self.player_pos();
        // Before the cast: who stands in its way may fall (`zone.rs`).
        let radius = cast.reach.radius.unwrap_or(1);
        let zone = self.zone_cells(cast, (here, at, range), radius);
        let effect = def.look.effect.clone().unwrap_or_default();
        let mut made = Vec::new();
        let mut turned = None;
        let rolled = match def.shape {
            Shape::Burst => {
                let burst = Burst {
                    spell: effect,
                    radius: cast.reach.radius.unwrap_or(1),
                    damage: roll,
                    reroll,
                    kind: def.damage_type,
                    blast: def.look.blast,
                    ice: def.look.ice,
                };
                // A corpse burst goes off where the corpse lies: it flies nowhere.
                let (origin, center) = if def.aims_corpse() {
                    self.corpse_bursts(def, at);
                    (at, at)
                } else {
                    (here, self.burst_center(here, at, range))
                };
                self.sound_at(def.look.noise, center);
                let only = &def.effect.only_tags;
                let aim = (origin, center);
                self.cast_burst_at(Caster::Actor(player), aim, (&burst, only), &mut made)
            }
            Shape::Line => {
                let bolt = Bolt {
                    spell: effect,
                    length: range,
                    damage: roll,
                    reroll,
                    kind: def.damage_type,
                };
                let path = self.bolt_line(here, at, range);
                self.sound_at(def.look.noise, here);
                let rolled = self.cast_bolt(Caster::Actor(player), here, &path, &bolt, &mut made);
                self.spell_type_cell(def.damage_type, path.last().copied(), &mut made);
                rolled
            }
            Shape::Cone => {
                self.sound_at(def.look.noise, here);
                let caster = Caster::Actor(player);
                let cone = (&effect[..], roll, reroll, def.damage_type);
                self.cast_cone(caster, (here, at, range), cone, &mut made)
            }
            Shape::Ray | Shape::Bolt | Shape::Touch => {
                self.sound_at(def.look.noise, here);
                let own = matches!(cast.pay, Pay::Mana(_));
                let aim = (here, at, range);
                let by = (def, own.then_some(cast.skills));
                let rolled;
                let shot = (&effect[..], roll, reroll);
                (turned, rolled) = self.cast_single(player, aim, shot, by, &mut made);
                rolled
            }
            Shape::Myself => 0,
        };
        self.spell_type_spreads(player, (def, cast.reach.jumps), rolled, &mut made);
        self.spell_lands(player, (def, &cast.riders), made, Some(cast), events);
        self.lay_spell_zone(cast, zone, events);
        // Spell reflection: the spell a shield blocked goes back at its caster (`reflect.rs`),
        // its riders the caster's.
        if let Some(turned) = turned {
            let mut back = Vec::new();
            self.turn_back(&turned, &mut back);
            self.spell_lands(turned.reflector, (def, &cast.riders), back, None, events);
        }
        if let Some(death) = &mut self.state.death
            && !matches!(cast.pay, Pay::Scroll(..))
        {
            death.by = None;
            death.cause = Some(Cause::Spell(cast.spell));
        }
        true
    }

    /// Says what `by`'s cast `def` did (`made`, its events) and gives everyone it harmed who
    /// lives its status and the cast's `riders` (the rider hook; a status of both merged). The
    /// player's own `cast` then hears of each creature it struck at, harmed or missed, in the
    /// order struck (an area's in ascending actor id; [`World::spell_landed`]).
    pub(in crate::world) fn spell_lands(
        &mut self,
        by: ActorId,
        (def, riders): (&SpellData, &[(StatusId, u16)]),
        made: Vec<Event>,
        cast: Option<&Cast<'_>>,
        events: &mut Vec<Event>,
    ) {
        let struck: Vec<(ActorId, bool)> = (made.iter())
            .filter_map(|e| match *e {
                Event::Attacked {
                    attacker,
                    target,
                    kind: AttackKind::Spell,
                    strike: Some(strike),
                    ..
                } if attacker == by => Some((target, strike.is_hit())),
                _ => None,
            })
            .collect();
        let reached: Vec<ActorId> = (struck.iter())
            .filter(|&&(_, hit)| hit)
            .map(|&(id, _)| id)
            .collect();
        // A spell type's rule falls on those it harmed: not one that resisted it all.
        let harmed: Vec<ActorId> = (made.iter())
            .filter_map(|e| match *e {
                Event::Attacked {
                    attacker,
                    target,
                    kind: AttackKind::Spell,
                    strike: Some(Strike::Hit { .. }),
                    ..
                } if attacker == by => Some(target),
                _ => None,
            })
            .collect();
        self.say_spell(fight::Words::of_spell(def, &self.content), made, events);
        // Its own status at the cast's degrees (its ladder's, Flay's), else its base.
        let degrees = |base: u16| cast.and_then(|c| c.degrees).unwrap_or(base);
        let mut laid: Vec<(StatusId, u16)> = (def.effect.status.into_iter())
            .map(|(s, n)| (s, degrees(n)))
            .collect();
        for &(status, severity) in riders {
            merge_rider(&mut laid, status, severity);
        }
        for id in reached {
            for &(status, severity) in &laid {
                if self.state.actors.contains_key(&id) && self.state.death.is_none() {
                    // Fear by the fear rule (Rebuke's): its own difficulty, a rider's too.
                    let fear = self.spell_fear(def, (status, severity));
                    self.lay_status(Some(by), id, (status, severity), fear, events);
                }
            }
        }
        self.spell_type_lands(by, def.damage_type, &harmed, events);
        if let Some(cast) = cast {
            for (target, hit) in struck {
                self.spell_landed(cast, target, hit);
            }
        }
    }

    /// A ray, a bolt, or a touch from `here` toward `at` (`reach` cells at most): it flies to
    /// the first creature on its line (a touch: the one at `at`; a `seeking` one: the first at
    /// or past `at`, flying past those short of it), its effect drawn along the way, and
    /// strikes it as its resolution says: `auto` always, `attack` and `touch` by the
    /// attack roll against its Defence, aimed with its `aim` stat when it is the caster's own
    /// spell (`own`: the school and the style it is cast in), else (a scroll, a wand) with
    /// Dexterity. One that finds no one strikes
    /// nothing. An attack roll missed by the target's Shield may be turned back (Spell
    /// reflection, `reflect.rs`): what to cast back, if so, and the harm it rolled (0: it rolled
    /// none).
    pub(in crate::world) fn cast_single<'s>(
        &mut self,
        caster: ActorId,
        (here, at, reach): (Pos, Pos, i32),
        (effect, roll, reroll): (&'s str, Roll, u32),
        (def, own): (&'s SpellData, Option<AttackSkills>),
        made: &mut Vec<Event>,
    ) -> (Option<Turned<'s>>, i32) {
        let level = self.state.current_level.clone();
        // Its flight, and the cell of the one it strikes (if anyone).
        let (path, struck): (Vec<Pos>, Option<Pos>) = if def.shape == Shape::Touch {
            (vec![at], Some(at))
        } else {
            let line = self.bolt_line(here, at, reach);
            // A seeking one flies past everyone short of the cell aimed at; if a wall or its
            // reach stops it short of that cell, it passes everyone and strikes no one.
            let from = match def.seeking {
                true => line.iter().position(|&p| p == at).unwrap_or(line.len()),
                false => 0,
            };
            let end = (line.iter().enumerate().skip(from))
                .find(|&(_, &p)| self.state.actor_at(&level, p).is_some())
                .map(|(i, _)| i);
            match end {
                Some(i) => (line[..=i].to_vec(), Some(line[i])),
                None => (line, None),
            }
        };
        // A touch flashes on the one it touches; a flight along its way (`flash.rs`).
        self.flash(def.damage_type, here, &path);
        if !effect.is_empty() && !path.is_empty() && def.shape != Shape::Touch {
            made.push(Event::Spell {
                effect: effect.to_string(),
                origin: here,
                shape: SpellShape::Bolt { path: path.clone() },
                cells: path.clone(),
                cast: None,
            });
        }
        let last = path.last().copied();
        let target = struck.and_then(|p| self.state.actor_at(&level, p).map(|a| a.id));
        let Some(target) = target else {
            // Finding no one it flies on, but its nature falls where it was aimed, if it got
            // that far: Ray of frost builds a bridge a cell at a time.
            let cell = path.iter().copied().find(|&p| p == at).or(last);
            self.spell_type_cell(def.damage_type, cell, made);
            return (None, 0);
        };
        let me = &self.state.actors[&caster];
        // A creature aims as its blows do: its level's quarter on top (`creature_cast.rs`).
        let to_hit = if own.is_some() {
            me.spell_to_hit(&self.content, def) + self.creature_aim(caster)
        } else {
            me.item_spell_to_hit(&self.content)
        };
        // The spell's school and the caster style it is cast in: the caster's own spells that roll
        // to hit only, as its aim is.
        let skills = (own.filter(|_| def.rolls_to_hit())).unwrap_or_default();
        // Baleful's wider threat (`spell_threat`): an own cast only, as its aim.
        let threat = if own.is_some() {
            me.spell_threat(&self.content, def)
        } else {
            combat::DEFAULT_THREAT
        };
        let shot = Shot {
            def,
            effect,
            dice: roll,
            reroll,
            to_hit,
            threat,
            skills,
            share: 100,
        };
        let source = (here, def.shape != Shape::Touch);
        let first = self.state.actors[&target].pos;
        let (strike, rolled) = self.spell_attack(caster, target, source, shot, made);
        self.spell_type_cell(def.damage_type, last, made);
        // A unique staff's Fork (`fork.rs`): a harmful one leaps on to a second foe.
        if def.kind == SpellPurpose::Damage {
            self.fork(caster, (target, first), shot, made);
        }
        if strike
            != (Strike::Missed {
                by: Some(Category::Shield),
            })
        {
            return (None, rolled);
        }
        let turned = self.spell_blocked((target, caster), (&path, here), shot, made);
        (turned, rolled)
    }

    /// `by`'s single-target spell `shot` strikes `target` from `source` as its resolution says:
    /// `auto` always, `attack` and `touch` by the attack roll (`shot`'s to-hit) against its
    /// Defence. How it struck, and the harm it rolled, before what the target resists.
    pub(in crate::world) fn spell_attack(
        &mut self,
        by: ActorId,
        target: ActorId,
        source: (Pos, bool),
        shot: Shot<'_>,
        made: &mut Vec<Event>,
    ) -> (Strike, i32) {
        let def = shot.def;
        let (amount, strike, caught) = match def.resolution {
            Resolution::Attack | Resolution::Touch => {
                // From the dark at the lit (a Nightside unique, `nightside.rs`).
                let dark = self.out_of_the_dark(by, target);
                let attack = Attack {
                    damage: shot.dice,
                    to_hit: shot.to_hit + dark.unwrap_or(0),
                    threat: shot.threat,
                    crit: combat::DEFAULT_CRIT,
                    strength: None,
                    finesse: false,
                    kinds: Kinds::NONE,
                };
                let missile = def.shape != Shape::Touch;
                let skills = shot.skills;
                let here = source.0;
                let to = self.state.actors.get(&target).map_or(here, |a| a.pos);
                let spells = self.content.weapon_skills().spell_attacks();
                let benefit = (self.state.actors.get(&by))
                    .map(|a| {
                        let benefit = a.benefit_of(&self.content, skills);
                        // A spell cast in a caster style meets its ways (Way of far casting);
                        // a flask's splash is cast in none.
                        match skills.style {
                            Some(_) => a.on_its_way(
                                &self.content,
                                AttackKind::Spell,
                                skills,
                                None,
                                benefit,
                            ),
                            None => benefit,
                        }
                    })
                    .unwrap_or_default()
                    .at_distance(here.chebyshev(to), spells);
                // Caught unawares (`surprise.rs`): aware after the spell, no check; a sneak
                // attack within reach exactly as a shot's (`ambush.rs`): its multiplier.
                let unaware = self.unaware(target, by);
                let unseen = self.sneaks(by, target, unaware || dark.is_some(), missile);
                // How the spell found its target is told in its words (`surprise.rs`).
                let caught = self.caught_by(by, target, unaware);
                self.attack_noticed(by, target);
                let struck = self.target_against(target, missile);
                let struck = self.flat_footed(target, unaware, struck);
                let struck = World::caught_in_light(dark, struck);
                let against = combat::Target {
                    vitals_less: struck.vitals_less,
                    ..combat::Target::bare(struck.defence)
                };
                let profile = Profile {
                    reroll: shot.reroll,
                    ..Profile::bare(&attack).with(&benefit)
                };
                let profile = self.sneak_profile(by, (None, unseen), profile);
                let mut rng = draw!(
                    self,
                    "cast/strike/{}/{}",
                    self.state.actors.key(by),
                    self.state.actors.key(target)
                );
                let blow = combat::strike(&profile, &against, &mut rng);
                self.ambushed((by, target), unseen, Some(blow));
                self.armour_struck((by, target), blow.strike);
                self.spell_practised(target, skills, blow, made);
                let spell = (AttackKind::Spell, skills);
                self.sneak_trigger((by, target), spell, (unseen, Some(blow)), made);
                (blow.damage, blow.strike, caught)
            }
            Resolution::Auto | Resolution::Area => (
                shot.dice
                    .roll(
                        &mut draw!(
                            self,
                            "cast/auto/{}/{}",
                            self.state.actors.key(by),
                            self.state.actors.key(target)
                        ),
                        shot.reroll,
                    )
                    .max(0),
                Strike::Hit { critical: false },
                None,
            ),
        };
        // A fork's share of the harm (`fork.rs`).
        let amount = amount * i32::from(shot.share) / 100;
        let damage = Damage::new(amount, def.damage_type);
        let start = made.len();
        // Soulglass: a kill of this blow leaves crystals (`crystal.rs`).
        self.glassing = def.effect.crystal.then_some(target);
        let harm = self.spell_strikes(by, target, source, (damage, strike), def.shove, made);
        self.glassing = None;
        crate::world::combat::surprise::mark_caught(&mut made[start..], (by, target), caught);
        self.leech(by, def, harm, made);
        (strike, amount)
    }
}

impl World {
    /// The player's spell that rolls to hit came to `blow` against `target`, made with
    /// `skills`: the weapon abilities of `skills` fire on a hit and a critical (Spell guard). Its
    /// marks are the whole cast's ([`World::practise_cast`]).
    fn spell_practised(
        &mut self,
        target: ActorId,
        skills: AttackSkills,
        blow: combat::Blow,
        made: &mut Vec<Event>,
    ) {
        if skills.skill.is_none() && skills.style.is_none() {
            return;
        }
        let player = self.state.player;
        let kind = AttackKind::Spell;
        self.resolve_triggers((player, target), (kind, skills), Some(blow), made);
    }
}

/// Who pays for a cast.
#[derive(Clone, Copy, Debug)]
enum Pay {
    /// The caster's mana: what it gives [`World::spend_mana`].
    Mana(ManaPrice),
    /// The scroll read from this inventory stack, which casts at these rungs.
    Scroll(usize, u8),
    /// A charge of the wand in this inventory stack, which casts at these rungs.
    Wand(usize, u8),
    /// A creature's own spell (`creature_cast.rs`): its mana spent before the cast.
    Creature,
    /// A flask, thrown and shattered (`flask.rs`): gone before the cast.
    Flask,
    /// A unique's power, free (`unique_spell.rs`).
    Power,
}

impl Pay {
    /// Who casts a spell paid so, for its rung: its own cast, or a scroll's or wand's rungs.
    fn cast_by(self) -> CastBy {
        match self {
            Pay::Mana(_) | Pay::Creature | Pay::Flask | Pay::Power => CastBy::Own,
            Pay::Scroll(_, rungs) => CastBy::Scroll(rungs),
            Pay::Wand(_, rungs) => CastBy::Wand(rungs),
        }
    }
}

/// One cast's settled facts, handed to each kind's code.
pub(in crate::world) struct Cast<'c> {
    pub(in crate::world) spell: SpellId,
    pub(in crate::world) def: &'c SpellData,
    /// Who casts it: whose its blows, kills, and zone are (a flask's thrower).
    pub(in crate::world) by: ActorId,
    pay: Pay,
    pub(in crate::world) reach: Reach,
    /// The school and the caster style it is cast in (`cast_style.rs`), decided once before its
    /// kind runs: its marks, a rolling spell's attack and triggers.
    skills: AttackSkills,
    /// Its roll, harm, healing, or a summon's count, at the rung reached with the dice hook
    /// applied ([`Actor::spell_roll`]); `None` for a spell that rolls nothing.
    pub(in crate::world) roll: Option<Roll>,
    /// The roll hook: a die showing this or less is drawn once more.
    pub(in crate::world) reroll: u32,
    /// The rider hook: statuses laid on everyone its harm reaches.
    pub(in crate::world) riders: Vec<(StatusId, u16)>,
    /// A buff's or a hex's degrees, a summon's minutes ([`Actor::spell_degrees`]).
    pub(in crate::world) degrees: Option<u16>,
    /// A scroll read, once paid: its object, and whether Scroll savant kept it.
    read: Cell<Option<(ObjectId, bool)>>,
    /// What it came to, as its kind fills it ([`World::spell_landed`]), for its marks.
    outcome: Cell<Outcome>,
    /// The miscast its Spellcraft check drew as it was paid ([`World::check_cast`]), until
    /// [`World::after_cast`] takes it.
    pub(in crate::world) checked: Cell<Option<Miscast>>,
}

/// What a cast came to, for its school's marks ([`World::practise_cast`]): whether it landed on
/// anyone (a harm, a hex taken, a heal, a buff, a cure, an identify), and the level of the
/// strongest creature it struck at (`None`: no one, so the caster's own).
#[derive(Clone, Copy, Debug, Default)]
struct Outcome {
    landed: bool,
    level: Option<u32>,
}

impl<'c> Cast<'c> {
    /// Whether its Spellcraft check drew a fizzle ([`World::check_cast`]): it did not go off.
    pub(in crate::world) fn fizzled(&self) -> bool {
        let checked = self.checked.take();
        let fizzled = checked.as_ref().is_some_and(|m| m.fizzle);
        self.checked.set(checked);
        fizzled
    }

    /// The school and caster style it is cast in when paid in mana (the caster's own spell: its
    /// aim and triggers), else none (a scroll, a wand, a creature's, a flask's).
    pub(in crate::world) fn own_skills(&self) -> Option<AttackSkills> {
        matches!(self.pay, Pay::Mana(_)).then_some(self.skills)
    }

    /// Who casts it, for its rung: the caster's own cast, a scroll's, or a wand's.
    pub(in crate::world) fn cast_by(&self) -> CastBy {
        self.pay.cast_by()
    }

    /// Creature `caster`'s own cast of `spell` (`creature_cast.rs`): its
    /// reach, roll, and degrees at its own stats, as the player's own cast is at theirs; paid
    /// by the creature before it goes off.
    pub(in crate::world) fn by_creature(
        caster: &Actor,
        content: &Content,
        spell: (SpellId, &'c SpellData),
    ) -> Self {
        Self::settle(caster, content, spell, Pay::Creature)
    }

    /// The splash of `flask` thrown by `by` (`flask.rs`): the spell it names at its rung of
    /// each of the spell's ladders ([`Flask::splash`]), with no caster's stats, hooks, school,
    /// or style (glass, not skill).
    pub(in crate::world) fn by_flask(by: ActorId, content: &'c Content, flask: &Flask) -> Self {
        let def = content.spell(flask.spell);
        let splash = flask.splash(content);
        Cast {
            spell: flask.spell,
            def,
            by,
            pay: Pay::Flask,
            skills: AttackSkills::default(),
            reach: Reach {
                range: Some(flask.range),
                radius: splash.radius,
                jumps: def.effect.arcs.map(i32::from),
            },
            roll: splash.roll,
            reroll: 0,
            degrees: splash.degrees,
            riders: Vec::new(),
            read: Cell::new(None),
            outcome: Cell::new(Outcome::default()),
            checked: Cell::new(None),
        }
    }

    /// The free cast of a unique's Cast power by `by` (`unique_spell.rs`, #2095): the spell
    /// it names at the power's own reach and roll, with no caster's stats, hooks, school, or
    /// style (the item's fire, not the bearer's skill), as a flask's splash is.
    pub(in crate::world) fn by_power(
        by: ActorId,
        content: &'c Content,
        power: &crate::content::CastPower,
    ) -> Self {
        let def = content.spell(power.spell);
        Cast {
            spell: power.spell,
            def,
            by,
            pay: Pay::Power,
            skills: AttackSkills::default(),
            reach: Reach {
                range: Some(i32::from(power.length)),
                radius: None,
                jumps: def.effect.arcs.map(i32::from),
            },
            roll: Some(power.damage),
            reroll: 0,
            degrees: None,
            riders: Vec::new(),
            read: Cell::new(None),
            outcome: Cell::new(Outcome::default()),
            checked: Cell::new(None),
        }
    }

    /// `caster`'s cast of `def`, paid by `pay`: its hooks summed once with the caster style's
    /// ([`Actor::spell_mods_in_style_by`]: the caster's value counts for an own cast only), the
    /// roll at the rung of who casts it (its own, a scroll's, a wand's), the reach and the
    /// degrees the caster's own.
    fn settle(
        caster: &Actor,
        content: &Content,
        (spell, def): (SpellId, &'c SpellData),
        pay: Pay,
    ) -> Self {
        let by = pay.cast_by();
        let mods = caster.spell_mods_in_style_by(content, def, by);
        Cast {
            spell,
            def,
            by: caster.id,
            pay,
            skills: caster.spell_skills(content, def),
            reach: caster.spell_reach_with(content, def, &mods),
            roll: caster.spell_roll_with(content, def, by, &mods),
            reroll: mods.reroll,
            degrees: caster.spell_degrees_with(content, def, &mods),
            riders: mods.riders,
            read: Cell::new(None),
            outcome: Cell::new(Outcome::default()),
            checked: Cell::new(None),
        }
    }
}
