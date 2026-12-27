//! The one cast path (the magic design §5): a spell of `data/spells/` cast by the player
//! ([`Action::Cast`], `use:arcane_bolt:12,5`) or a creature (`creature_cast.rs`), from its cost to
//! what it does ([`World::cast_at`]).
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
//!   water (less the farther it runs) and by arcs (`world/magic/spell_arc.rs`).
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
//! - **Time**: the caster's `cast` for each of the spell's `casts` ([`World::cast_price`]).
//!
//! - **Noise**: a cast paid in mana whose spell has words is chanted where its caster stands, as
//!   loud as [`crate::noise::SPELL_NOISE`], fizzled or not, and heard once the spell is done, the
//!   bargain's echo with it and before a miscast. One that lays a sleep is heard before it goes
//!   off instead: its own words wake no one it lulls. A spell of gestures alone makes none.
//!
//! - **Miscasts**: a cast paid in mana makes its Spellcraft check as it is paid
//!   ([`World::pay_cast`]), and a failure rolls on the miscast table (`miscast.rs`): a
//!   fizzle stops the spell there, its mana and time spent; any other entry follows the
//!   spell, which goes off in full, never weakened.
//!
//! What a buff, a heal, a hex, or a damage spell does once it goes off is every caster's alike
//! (`goes_off.rs`); this file is the way to it, what the player is refused in front of it, and
//! the kinds only they cast.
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

use super::spell::mark_cast;
use super::spell_rung::CastBy;
use crate::ability::{Ability, Fit, Unavailable};
use crate::action::position_text;
use crate::action::{AttackKind, Event, ReadTarget, SpellCast, SpellShape};
use crate::combat::{self, Attack, Category, Profile, Strike};
use crate::content::{
    Component, Content, DiseaseId, Flask, Miscast, Resolution, Shape, SpellData, SpellPurpose,
    StatusId, Trait, TrapNoise, harms_an_area, merge_rider,
};
use crate::content::{ObjectId, SpellId};
use crate::damage::{Damage, Kinds};
use crate::dice::Roll;
use crate::geom::Pos;
use crate::lang::{Arg, Msg};
use crate::msg;
use crate::noise::{Act, SoundKind};
use crate::rng::draw;
use crate::talent::{MagicMods, ManaPrice};
use crate::world::combat::blow::Made;
use crate::world::combat::fight;
use crate::world::combat::reflect::{Shot, Turned};
use crate::world::health::fear::Fright;
use crate::world::turn::plan::Plan;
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
    /// what the cap of every cut is counted from. What a cast gives
    /// [`World::spend_mana`], which takes [`Actor::mana_cost`] (Frugal caster) off it.
    pub fn spell_base(&self, content: &Content, spell: &SpellData) -> ManaPrice {
        let rules = content.spell_rules();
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
    /// `use:ID[:X,Y]` ([`crate::action::Action::Cast`]) and `use:ID:c`
    /// ([`crate::action::Action::CastOn`]): the player casts the spell of id `name`, at the cell
    /// or on the stack `target` if it asks for one (module docs), once what only they are
    /// refused in words is settled: it is carried out as anyone's is ([`World::cast_at`]).
    pub(in crate::world) fn cast_spell(
        &mut self,
        name: &str,
        target: Option<ReadTarget>,
        events: &mut Vec<Event>,
    ) -> Spent {
        match self.may_cast(name, target) {
            Err(why) => self.refuse(why),
            Ok((spell, at)) => {
                Spent::Turn(self.carry_out(self.state.player, Plan::Cast { spell, at }, events))
            }
        }
    }

    /// The spell of id `name` and where it goes, if the player may cast it at `target`; else what
    /// they are told of why not.
    fn may_cast(
        &self,
        name: &str,
        target: Option<ReadTarget>,
    ) -> Result<(SpellId, ReadTarget), Msg> {
        let (content, me) = (&self.content, self.state.player());
        let spell = content.spell_id(name).ok_or(msg::magic::NO_SUCH_ABILITY)?;
        let def = content.spell(spell);
        match Ability::Spell(spell).fit(me, content) {
            Fit::Ready => {}
            Fit::No => return Err(msg::magic::NO_SUCH_ABILITY.into()),
            Fit::Blocked(why) => {
                return Err(match why {
                    // Said of the spell: a status may deny only some (Silenced the spoken ones).
                    Unavailable::While(status) => Msg::new(msg::magic::CANNOT_CAST_WHILE)
                        .role("spell", content.spell_phrase(def))
                        .role("status", content.status_phrase(status)),
                    // Said of the spell: only a gestured one needs the hand (`free_hand.rs`).
                    Unavailable::NoFreeHand => {
                        Msg::new(msg::magic::HANDS_FULL).role("spell", content.spell_phrase(def))
                    }
                    Unavailable::NoMana => msg::magic::TOO_LITTLE_MANA.into(),
                    other => {
                        Msg::new(msg::magic::CANNOT_REASON).role("reason", other.reason(content))
                    }
                });
            }
        }
        let mana = me.spell_base(content, def);
        let at = cast_aim(def, target, &format!("use:{name}"), me.pos)?;
        let cast = Cast::settle(me, content, (spell, def), Pay::Mana(mana));
        self.may_go_off(&cast, at)?;
        Ok((spell, at))
    }

    /// Actor `id` casts `spell` of its own at `at` (`Plan::Cast`), for its mana: its Spellcraft
    /// check is made as it is paid (`miscast.rs`), the spell goes off unless it fizzled, and the
    /// miscast it drew, if any, comes in its place or after it. Returns the price, set as the
    /// cast begins.
    pub(in crate::world) fn cast_at(
        &mut self,
        id: ActorId,
        (spell, at): (SpellId, ReadTarget),
        events: &mut Vec<Event>,
    ) -> i64 {
        let content = self.content.clone();
        let def = content.spell(spell);
        let me = &self.state.actors[&id];
        let cooldown = content.creature(me.creature).area_cooldown;
        let mana = Pay::Mana(me.spell_base(&content, def));
        let cast = Cast::settle(me, &content, (spell, def), mana);
        let players = id == self.state.player;
        let price = self.cast_price(id, def);
        let goes_off = self.pay_cast(&cast);
        // What paces the AI's choice of an area spell (`creature_cast.rs`).
        if let Some((_, status, degrees)) = cooldown.filter(|_| !players && harms_an_area(def)) {
            self.afflict(id, status, degrees, None, events);
        }
        // Whom it is cast at, before it goes off: they may fall or move by it.
        let (here, cell) = (self.state.actors[&id].pos, self.aimed_cell(id, at));
        let on = (self.state.actor_at(&self.state.current_level, cell)).map(|a| a.id);
        let spoken = def.components.contains(&Component::Verbal);
        let lulls = (def.effect.laid()).is_some_and(|(status, _)| content.status(status).sleeps);
        self.aside_if_far([Some(id), on], |w| {
            if !players {
                w.say_cast(id, def, on);
            }
            if spoken && lulls {
                w.make_noise(id, Act::Attack(AttackKind::Spell));
            }
            if goes_off {
                let from = events.len();
                w.goes_off(&cast, at, events);
                let school = def.school;
                mark_cast(&mut events[from..], here, SpellCast { by: id, school });
            }
            if players {
                w.learns_by_cast(&cast, goes_off, events);
            }
            // Its words, fizzled or not, once the spell is done: no sleeper it strikes is woken
            // by them first.
            if spoken && !lulls {
                w.make_noise(id, Act::Attack(AttackKind::Spell));
            }
            w.after_cast(id, &cast, at, events);
        });
        price
    }

    /// What the player learns by casting `cast`, and its echo (`echo.rs`): a gesture made in
    /// armour teaches the armour, fizzled or not (`armour_skill.rs`), and one that `went_off` the
    /// spell, its school, and its style.
    fn learns_by_cast(&mut self, cast: &Cast<'_>, went_off: bool, events: &mut Vec<Event>) {
        self.armour_gestured(cast.def);
        if !went_off {
            return;
        }
        self.train_spell(cast.def);
        self.train_school(crate::skills::Use::Cast, cast.def.school);
        self.practise_cast(cast);
        // The spell's own marks, after its school's and its style's.
        let marks = self.content.spell_rules().cast_marks;
        self.mark_spell(cast.spell, u32::from(marks));
        self.echo_cast(cast, events);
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
        let def = content.spell(spell);
        let usage = format!("read:{}", position_text(item));
        let at = match cast_aim(def, target, &usage, self.player_pos()) {
            Ok(at) => at,
            Err(why) => {
                self.say(why);
                return false;
            }
        };
        let pay = Pay::Scroll(item, rungs);
        let cast = Cast::settle(self.state.player(), &content, (spell, def), pay);
        self.perform(&cast, at, events)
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
        let def = content.spell(spell);
        let pay = Pay::Wand(item, rungs);
        let cast = Cast::settle(self.state.player(), &content, (spell, def), pay);
        self.perform(&cast, ReadTarget::Cell(at), events)
    }

    /// The player casts `cast` at `target`, once nothing refuses it ([`World::may_go_off`]): it
    /// is paid for, said, and does what its kind does. Whether it was cast; else it is said why
    /// not, and nothing is spent. A scroll read is said kept by Scroll savant afterwards, and a
    /// death by it is put down to the scroll.
    pub(super) fn perform(
        &mut self,
        cast: &Cast<'_>,
        target: ReadTarget,
        events: &mut Vec<Event>,
    ) -> bool {
        if let Err(why) = self.may_go_off(cast, target) {
            self.say(why);
            return false;
        }
        if self.pay_cast(cast) {
            self.goes_off(cast, target, events);
        }
        if let Some(read) = cast.read.get() {
            if read.kept && self.state.death.is_none() {
                self.say(msg::magic::WRITING_DOES_NOT_FADE);
            }
            self.died_undealt(Cause::Scroll(read.object));
        }
        true
    }

    /// The cell `by`'s cast at `target` goes to: its own for one on a stack.
    fn aimed_cell(&self, by: ActorId, target: ReadTarget) -> Pos {
        match target {
            ReadTarget::Cell(at) => at,
            ReadTarget::Item(_) => self.state.actors[&by].pos,
        }
    }

    /// Whether the player's `cast` may go off at `target`, by its kind (module docs), or what
    /// they are told of why not. Asked before anything is paid; it changes nothing.
    fn may_go_off(&self, cast: &Cast<'_>, target: ReadTarget) -> Result<(), Msg> {
        let (def, at) = (cast.def, self.aimed_cell(cast.by, target));
        match def.kind {
            SpellPurpose::Buff => Ok(()),
            SpellPurpose::Heal if def.aims_corpse() => self.may_feast(def, at),
            SpellPurpose::Heal if def.about_caster() => self.may_heal_about(cast),
            SpellPurpose::Heal => self.may_heal(at),
            SpellPurpose::Cleanse => self.may_cleanse(def),
            SpellPurpose::Hex => self.may_hex(cast, at),
            SpellPurpose::Damage => self.may_harm(cast, at),
            SpellPurpose::Utility if def.effect.identify => self.may_identify(target),
            SpellPurpose::Utility if def.effect.unlock => self.may_knock(at),
            SpellPurpose::Utility if def.effect.blink.is_some() => self.may_blink(def),
            SpellPurpose::Utility if def.effect.weather.is_some() => self.may_call_down(def),
            SpellPurpose::Utility => self.may_rite(def),
            SpellPurpose::Summon if def.effect.rise.is_some() => self.may_raise(cast, at),
            SpellPurpose::Summon if def.effect.familiar.is_some() => self.may_call_familiar(def),
            SpellPurpose::Summon => self.may_summon(cast),
        }
    }

    /// `cast`, paid for and not fizzled, does what its kind does at `target`: what every caster's
    /// does (`goes_off.rs`), or what only the player casts (`castable` keeps the rest from
    /// creatures). The player is told their spell's message first.
    pub(super) fn goes_off(
        &mut self,
        cast: &Cast<'_>,
        target: ReadTarget,
        events: &mut Vec<Event>,
    ) {
        let (def, effect, at) = (cast.def, &cast.def.effect, self.aimed_cell(cast.by, target));
        let players = cast.by == self.state.player;
        // A corpse that rises berserk is told instead (`corpse_spell.rs`).
        if players && effect.rise.is_none() {
            self.say_cast_message(def);
        }
        match def.kind {
            SpellPurpose::Heal if def.aims_corpse() => self.cast_feast(cast, at, events),
            SpellPurpose::Heal if def.about_caster() => self.cast_heal_about(cast, events),
            SpellPurpose::Cleanse => self.cleanse(cast, events),
            SpellPurpose::Hex if effect.push.is_some() => self.cast_gale(cast, at, events),
            SpellPurpose::Hex if effect.charm.is_some() => self.cast_charm(cast, at),
            SpellPurpose::Utility if effect.identify => self.cast_identify(cast, target, events),
            SpellPurpose::Utility if effect.unlock => self.cast_knock(cast, at, events),
            SpellPurpose::Utility if effect.blink.is_some() => self.cast_blink(cast, events),
            SpellPurpose::Utility if effect.weather.is_some() => self.cast_weather(cast, events),
            SpellPurpose::Utility => self.cast_rite(cast),
            SpellPurpose::Summon if effect.rise.is_some() => self.cast_rise(cast, at, events),
            SpellPurpose::Summon if effect.familiar.is_some() => self.cast_familiar(cast, events),
            SpellPurpose::Summon => self.cast_summon(cast, events),
            SpellPurpose::Buff | SpellPurpose::Heal | SpellPurpose::Hex | SpellPurpose::Damage => {
                self.cast_shared(cast, at, events);
            }
        }
    }

    /// Pays for `cast` as nothing refuses it any more: the caster's mana, then its Spellcraft
    /// check (`miscast.rs`), or the scroll read (used up, unless Scroll savant keeps it, said
    /// as read, and its type learned), or the wand's charge; what came of the check and the
    /// reading is kept on the cast. Whether it goes off: a cast that fizzles does not, nor a
    /// scroll the reader fails to make out (`decipher.rs`), and the caller ends the cast there,
    /// its time spent and nothing else.
    #[must_use]
    pub(in crate::world) fn pay_cast(&mut self, cast: &Cast<'_>) -> bool {
        match cast.pay {
            Pay::Mana(mana) => {
                if !self.spend_mana(cast.by, mana) || self.check_cast(cast.by, cast) {
                    return false;
                }
                // Its material, once it is sure to go off (`material.rs`).
                if let Some(material) = cast.def.material {
                    self.spend_material(cast.by, material);
                }
            }
            Pay::Scroll(item, _) => {
                let spell = self.content.spell_id(&cast.def.id);
                if !self.make_out_scroll(spell, Some(cast.def.difficulty)) {
                    return false;
                }
                let stacks = self.state.player().inventory.len();
                let Some((scroll, kept)) = self.use_up(item) else {
                    return false;
                };
                self.learn_by_use(&scroll, msg::magic::READ_THE);
                cast.read.set(Some(ScrollRead {
                    object: scroll.object,
                    kept,
                    last: self.state.player().inventory.len() < stacks,
                }));
            }
            Pay::Wand(item, _) => self.use_charge(item),
            // The flask broke as it landed (`flask.rs`).
            Pay::Flask | Pay::Power | Pay::Echo => {}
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
        let level = outcome
            .level
            .unwrap_or_else(|| self.level_of(player).into());
        for skill in [cast.skills.skill, cast.skills.style].into_iter().flatten() {
            self.practise(skill, outcome.landed, level);
        }
    }

    /// `cast` reached creature `other`: its [`Outcome`] weighs
    /// the strongest creature struck at, and `landed` (a harm done, a hex taken, a heal given,
    /// a buff or a cure or a utility's work done) makes it a success. The one place every kind
    /// reports a landing.
    pub(in crate::world) fn spell_landed(&self, cast: &Cast<'_>, other: ActorId, landed: bool) {
        let mut outcome = cast.outcome.get();
        let level = u32::from(self.level_of(other));
        outcome.level = Some(outcome.level.map_or(level, |l| l.max(level)));
        outcome.landed |= landed;
        cast.outcome.set(outcome);
    }

    /// `cast`, of a kind every caster casts, goes off at `at` (`goes_off.rs`), from its caster's
    /// cell or its corpse's. A death of the player by it is put down to the spell.
    fn cast_shared(&mut self, cast: &Cast<'_>, at: Pos, events: &mut Vec<Event>) {
        let mut from = self.state.actors[&cast.by].pos;
        if cast.def.aims_corpse() {
            self.corpse_bursts(cast.def, at);
            from = at;
        }
        self.spell_goes_off(cast, (from, at), events);
        if cast.by == self.state.player && !matches!(cast.pay, Pay::Scroll(..)) {
            self.died_undealt(Cause::Spell(cast.spell));
        }
    }

    /// Identify asks for a stack the player carries whose truth they do not know.
    fn may_identify(&self, target: ReadTarget) -> Result<(), Msg> {
        let stack = match target {
            ReadTarget::Item(on) => self.state.player().inventory.get(on),
            ReadTarget::Cell(_) => None,
        };
        let stack = stack.ok_or(msg::magic::CARRY_NO_SUCH_THING)?;
        if self.lore().knows(stack) {
            let what = self.lore().phrase(&stack.single());
            return Err(Msg::new(msg::magic::ALREADY_KNOW).role("what", what));
        }
        Ok(())
    }

    /// Identify: the truth of the inventory stack `target`, as the scroll of identify told it
    /// ([`World::identify`]). A scroll read on its own stack identifies nothing more: the read
    /// named it.
    fn cast_identify(&mut self, cast: &Cast<'_>, target: ReadTarget, events: &mut Vec<Event>) {
        let ReadTarget::Item(on) = target else {
            return;
        };
        let on = match (cast.pay, cast.read.get()) {
            (Pay::Scroll(item, _), _) if on == item => return,
            (Pay::Scroll(item, _), Some(read)) if on > item && read.last => on - 1,
            _ => on,
        };
        if matches!(self.identify(on), crate::world::Identified::Now(_)) {
            self.train_stat(crate::content::StatUse::Identified);
            events.push(Event::Identified { item: on });
        }
        self.spell_landed(cast, self.state.player, true);
    }

    /// A heal by touch asks for someone on `at`, the player's own cell or one next to it: an
    /// undead, or one it has something to mend of.
    fn may_heal(&self, at: Pos) -> Result<(), Msg> {
        let me = self.state.player();
        if me.pos.chebyshev(at) > 1 {
            return Err(msg::magic::TOUCH_NEXT_TO_YOU.into());
        }
        let them = (self.state.actor_at(&self.state.current_level, at))
            .ok_or(msg::magic::NO_ONE_TO_TOUCH)?;
        if them.is(Trait::Undead) {
            return self.may_loose_here();
        }
        if them.hp >= them.max_hp() && self.cured_by_magic(them.id).is_empty() {
            let who = match them.id == me.id {
                true => self.you(),
                false => self.called_phrase(them),
            };
            return Err(Msg::new(msg::magic::NOT_HURT).role("who", who));
        }
        Ok(())
    }

    /// `target` gets `back` hit points of a heal by magic ([`World::heal_by_magic`]: its
    /// bleeding stops too), never past its maximum; said, a creature's only where it is seen.
    pub(super) fn spell_heals(
        &mut self,
        cast: &Cast<'_>,
        target: ActorId,
        back: i32,
        events: &mut Vec<Event>,
    ) {
        if !self.state.actors.contains_key(&target) {
            return;
        }
        if target == self.state.player {
            if !self.healing_wounds(target) {
                self.say(msg::magic::WOUNDS_CLOSE);
            }
        } else {
            let them = &self.state.actors[&target];
            // The player's own touch is told whatever they see of whom it heals.
            let told = match cast.by == self.state.player {
                true => Some((msg::magic::LOOKS_BETTER, self.called_phrase(them))),
                false => (self.seen_phrase(them)).map(|who| (msg::creatures::LOOKS_BETTER, who)),
            };
            if let Some((line, who)) = told {
                self.say(Msg::new(line).role("who", who));
            }
        }
        self.heal_by_magic(target, back, events);
    }

    /// What cleanse `def` would end of the player's: the statuses it cures, and with `diseases`
    /// every disease they have.
    fn cleansed(&self, def: &SpellData) -> (Vec<StatusId>, Vec<DiseaseId>) {
        let me = self.state.player();
        let cures = &def.effect.cures;
        let cured = (me.effects.iter().map(|e| e.status))
            .filter(|&s| cures.iter().any(|c| c.id() == s))
            .collect();
        let sick = (me.rare().diseases.iter().map(|i| i.disease))
            .filter(|_| def.effect.diseases)
            .collect();
        (cured, sick)
    }

    /// A cleanse asks for something to cure.
    fn may_cleanse(&self, def: &SpellData) -> Result<(), Msg> {
        let (cured, sick) = self.cleansed(def);
        match cured.is_empty() && sick.is_empty() {
            true => Err(msg::magic::NOTHING_TO_CURE.into()),
            false => Ok(()),
        }
    }

    /// A cleanse: what it cures of the player's ends ([`World::cleansed`]).
    fn cleanse(&mut self, cast: &Cast<'_>, events: &mut Vec<Event>) {
        let player = self.state.player;
        let (cured, sick) = self.cleansed(cast.def);
        self.say(msg::magic::CLEANSING_WARMTH);
        self.end_statuses(player, &cured, events);
        for disease in sick {
            self.end_disease(player, disease, events);
        }
        self.spell_landed(cast, player, true);
    }

    /// A hex at `at`: a wind, one of an area, or one that lays a zone flies as a burst or a line
    /// does and goes off whether or not it finds anyone; any other falls on the creature the
    /// player sees there, within reach, that means them harm.
    fn may_hex(&self, cast: &Cast<'_>, at: Pos) -> Result<(), Msg> {
        let (effect, range) = (&cast.def.effect, cast.reach.range.unwrap_or(1));
        if effect.charm.is_some() {
            return self.may_charm(at, range);
        }
        if effect.push.is_some() || cast.def.shape == Shape::Burst || effect.zone.is_some() {
            self.may_loose_here()?;
            return self.may_reach(self.player_pos(), at, range, crate::msg::combat::AIM_CAST);
        }
        self.hex_target(at, range).map(|_| ())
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

    /// What the player is told of `cast`'s hex `status` laid on `who` (`fright`: how its fear took):
    /// "The kobold is asleep." (its `seen` word, else "hexed"); a fear its will held off, "The
    /// kobold's will holds."; nothing of one paid no heed.
    pub(super) fn hex_words(
        &self,
        cast: &Cast<'_>,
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
                let line = match cast.pay {
                    Pay::Flask => msg::health::IS_STATUS,
                    Pay::Power => msg::creatures::IS_STATUS,
                    _ if cast.by != self.state.player => msg::creatures::IS_STATUS,
                    _ => msg::magic::IS_STATUS,
                };
                Some(Msg::new(line).role("who", who).role("status", word))
            }
        }
    }

    /// Whether actor `id` suffers status `status` now (a hex that took on it).
    pub(in crate::world) fn suffers(&self, id: ActorId, status: StatusId) -> bool {
        (self.state.actors.get(&id)).is_some_and(|a| a.effects.get(status).is_some())
    }

    /// The creature a hex at `at` within `range` falls on: one the player sees there, that is
    /// not friendly to them; else why not.
    pub(in crate::world) fn hex_target(&self, at: Pos, range: i32) -> Result<&Actor, Msg> {
        self.may_reach(self.player_pos(), at, range, crate::msg::combat::AIM_HEX)?;
        let target = (self.state.actor_at(&self.state.current_level, at))
            .filter(|_| self.perception.sees_actors_at(at))
            .ok_or(msg::magic::NO_ONE_TO_HEX)?;
        if !self.may_strike(self.state.player, target.id) {
            let who = self.called_phrase(target);
            return Err(Msg::new(msg::magic::MEANS_NO_HARM).role("who", who));
        }
        Ok(target)
    }

    /// Whether the player stands under the open sky: a place under the sky
    /// ([`crate::world::WorldState::here`]), and no roof over their cell (whatever the clouds and
    /// the hour).
    pub(super) fn under_open_sky(&self) -> bool {
        let level = self.state.current();
        let here = self.player_pos();
        self.state.here().kind.is_sky_exposed() && !level.roofed_at(&self.content, here)
    }

    /// A damage spell asks, by its shape (module docs), for a cell in reach or someone to touch,
    /// and for the open sky or a corpse if its data does.
    fn may_harm(&self, cast: &Cast<'_>, at: Pos) -> Result<(), Msg> {
        let (def, here) = (cast.def, self.player_pos());
        self.may_loose_here()?;
        if def.shape == Shape::Touch {
            if at == here || here.chebyshev(at) > 1 {
                return Err(msg::magic::TOUCH_NEXT_TO_YOU.into());
            }
            if (self.state.actor_at(&self.state.current_level, at)).is_none() {
                return Err(msg::magic::NO_ONE_TO_TOUCH.into());
            }
        } else if !def.about_caster() && !(def.aims_corpse() && at == here) {
            let range = cast.reach.range.unwrap_or(1);
            self.may_reach(self.player_pos(), at, range, crate::msg::combat::AIM_CAST)?;
        }
        if def.open_sky && !self.under_open_sky() {
            return Err(msg::magic::OPEN_SKY.into());
        }
        if def.aims_corpse() && self.corpse_in_sight(at).is_none() {
            return Err(msg::magic::NOTHING_TO_BURST.into());
        }
        Ok(())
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
            .filter(|&&(id, hit)| hit && !self.untouched(id))
            .map(|&(id, _)| id)
            .collect();
        // A spell type's rule falls on those it harmed: not one that resisted it all.
        let harmed = harmed_by(by, &made);
        self.say_spell(fight::Words::of_spell(def, &self.content), made, events);
        // Its own status at the cast's degrees (its ladder's, Flay's), else its base.
        let degrees = |base: u16| cast.and_then(|c| c.degrees).unwrap_or(base);
        let mut laid: Vec<(StatusId, u16)> = (def.effect.laid().into_iter())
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
    /// none). What the spell did goes to `made`; what the fighters' powers did at it, which is told
    /// in its own words, to `answers`.
    pub(in crate::world) fn cast_single<'s>(
        &mut self,
        caster: ActorId,
        (here, at, reach): (Pos, Pos, i32),
        (effect, roll, reroll): (&'s str, Roll, u32),
        (def, own): (&'s SpellData, Option<AttackSkills>),
        made: &mut Vec<Event>,
        answers: &mut Vec<Event>,
    ) -> (Option<Turned<'s>>, i32) {
        let level = self.state.current_level.clone();
        // Its flight, and the cell of the one it strikes (if anyone).
        let (path, struck): (Vec<Pos>, Option<Pos>) = if def.shape == Shape::Touch {
            (vec![at], Some(at))
        } else {
            let line = self.bolt_line(here, at, reach);
            let stands = |p| self.state.actor_at(&level, p).is_some();
            flight(line, def.seeking.then_some(at), stands)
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
            me.item_spell_to_hit()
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
        let (strike, rolled) = self.spell_attack(caster, target, source, shot, made, answers);
        self.spell_type_cell(def.damage_type, last, made);
        // A unique staff's Fork (`fork.rs`): a harmful one leaps on to a second foe.
        if def.kind == SpellPurpose::Damage {
            self.fork(caster, (target, first), shot, made, answers);
        }
        if strike
            != (Strike::Missed {
                by: Some(Category::Shield),
            })
        {
            return (None, rolled);
        }
        let turned = self.spell_blocked((target, caster), (&path, here), shot, answers);
        (turned, rolled)
    }

    /// `by`'s single-target spell `shot` strikes `target` from `source` as its resolution says:
    /// `auto` always, `attack` and `touch` by the attack roll (`shot`'s to-hit) against its
    /// Defence. How it struck, and the harm it rolled, before what the target resists.
    /// `made` and `answers` are [`World::cast_single`]'s.
    pub(in crate::world) fn spell_attack(
        &mut self,
        by: ActorId,
        target: ActorId,
        source: (Pos, bool),
        shot: Shot<'_>,
        made: &mut Vec<Event>,
        answers: &mut Vec<Event>,
    ) -> (Strike, i32) {
        let def = shot.def;
        let (amount, strike, caught) = match def.resolution {
            Resolution::Attack | Resolution::Touch => {
                // No blow, but an attack all the same (`approach.rs`).
                self.spend_approach(by, AttackKind::Spell);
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
                self.ambushed((by, target), unseen, blow);
                self.armour_struck((by, target), blow.strike);
                let spell = Made::handless(AttackKind::Spell, skills);
                self.resolve_triggers((by, target), (spell, None), blow, answers);
                self.sneak_trigger((by, target), (spell, None), (unseen, blow), answers);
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
        self.blow.glassing = def.effect.crystal.then_some(target);
        let harm = self.spell_strikes(by, target, source, (damage, strike), def.shove, made);
        self.blow.glassing = None;
        crate::world::combat::surprise::mark_caught(&mut made[start..], (by, target), caught);
        self.leech(by, def, harm, made);
        (strike, amount)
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
    /// A flask, thrown and shattered (`flask.rs`): gone before the cast.
    Flask,
    /// A power of the data, free (`free_spell.rs`).
    Power,
    /// Its caster's own spell again, by a miscast (`miscast.rs`) or the bargain Echo (`echo.rs`):
    /// paid for already.
    Echo,
}

impl Pay {
    /// Who casts a spell paid so, for its rung: its own cast, or a scroll's or wand's rungs.
    fn cast_by(self) -> CastBy {
        match self {
            Pay::Mana(_) | Pay::Flask | Pay::Power | Pay::Echo => CastBy::Own,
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
    /// The scroll read, once paid.
    read: Cell<Option<ScrollRead>>,
    /// What it came to, as its kind fills it ([`World::spell_landed`]), for its marks.
    outcome: Cell<Outcome>,
    /// The miscast its Spellcraft check drew as it was paid ([`World::check_cast`]), until
    /// [`World::after_cast`] takes it.
    pub(in crate::world) checked: Cell<Option<Miscast>>,
}

/// A scroll read as its cast was paid.
#[derive(Clone, Copy, Debug)]
struct ScrollRead {
    object: ObjectId,
    /// Whether Scroll savant kept it.
    kept: bool,
    /// Whether it was the last of its stack: the stacks after it moved a place up.
    last: bool,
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
    /// The school and caster style of a spell that is its caster's own, which its attack roll is
    /// aimed and triggers with: none in particular for a unique's power. `None`
    /// for one aimed as an item is, by Dexterity: a scroll and a wand.
    pub(in crate::world) fn own_skills(&self) -> Option<AttackSkills> {
        match self.pay {
            Pay::Mana(_) | Pay::Echo => Some(self.skills),
            Pay::Power => Some(AttackSkills::default()),
            Pay::Scroll(..) | Pay::Wand(..) | Pay::Flask => None,
        }
    }

    /// Whether it goes off as a burst: a flask's splash does whatever its spell's shape.
    pub(super) fn bursts(&self) -> bool {
        self.def.shape == Shape::Burst || matches!(self.pay, Pay::Flask)
    }

    /// What is heard of it where it goes off: of a flask, its breaking alone (`flask.rs`), and of
    /// a cast paid in mana no chant, which its caster's words are ([`World::cast_at`]).
    pub(in crate::world) fn noise(&self) -> Option<TrapNoise> {
        (self.def.look.noise).filter(|n| match self.pay {
            Pay::Flask => false,
            Pay::Mana(_) => n.sound != SoundKind::Chanting,
            Pay::Scroll(..) | Pay::Wand(..) | Pay::Power | Pay::Echo => true,
        })
    }

    /// What it laid is its work done, whoever comes to it.
    pub(super) fn work_done(&self) {
        let outcome = self.outcome.get();
        self.outcome.set(Outcome {
            landed: true,
            ..outcome
        });
    }

    /// Who casts it, for its rung: the caster's own cast, a scroll's, or a wand's.
    pub(in crate::world) fn cast_by(&self) -> CastBy {
        self.pay.cast_by()
    }

    /// `caster`'s own spell once more, by its miscast (`miscast.rs`) or its bargain (`echo.rs`).
    pub(in crate::world) fn echo(
        caster: &Actor,
        content: &Content,
        spell: (SpellId, &'c SpellData),
    ) -> Self {
        Self::settle(caster, content, spell, Pay::Echo)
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
                radius: splash.radius.or(Some(0)),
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

    /// The free cast of a power of the data by `by` (`free_spell.rs`): `spell` at the power's
    /// own reach and roll, a burst of the spell's own radius, with no caster's stats, hooks, school,
    /// or style (the item's fire, not the bearer's skill), as a flask's splash is.
    pub(in crate::world) fn by_power(
        by: ActorId,
        content: &'c Content,
        (spell, length, damage): (SpellId, u8, Roll),
    ) -> Self {
        let def = content.spell(spell);
        Cast {
            spell,
            def,
            by,
            pay: Pay::Power,
            skills: AttackSkills::default(),
            reach: Reach {
                range: Some(i32::from(length)),
                radius: def.radius.map(i32::from),
                jumps: def.effect.arcs.map(i32::from),
            },
            roll: Some(damage),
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
            roll: caster.spell_roll_with(def, by, &mods),
            reroll: mods.reroll,
            degrees: caster.spell_degrees_with(def, &mods),
            riders: mods.riders,
            read: Cell::new(None),
            outcome: Cell::new(Outcome::default()),
            checked: Cell::new(None),
        }
    }
}

/// Where a cast of `def` goes from the cell `here`: there for a spell on oneself, else the
/// `target` it was given: a cell for an aimed one, a stack for one on a stack. For one without
/// what it asks, why not (`usage`: the action text that would name one).
fn cast_aim(
    def: &SpellData,
    target: Option<ReadTarget>,
    usage: &str,
    here: Pos,
) -> Result<ReadTarget, Msg> {
    let asks = match (def.aims_item(), def.aimed(), target) {
        (true, _, Some(on @ ReadTarget::Item(_))) => return Ok(on),
        (false, true, Some(at @ ReadTarget::Cell(_))) => return Ok(at),
        (false, false, _) => return Ok(ReadTarget::Cell(here)),
        (true, _, _) => msg::magic::CAST_IT_ON_WHAT,
        (false, true, _) => msg::magic::CAST_IT_WHERE,
    };
    Err(Msg::new(asks).role("usage", Arg::id(usage)))
}

/// Whom `by`'s spell harmed, by its events `made`, in the order struck: not one it missed, nor
/// one that resisted or soaked it all.
pub(in crate::world) fn harmed_by(by: ActorId, made: &[Event]) -> Vec<ActorId> {
    (made.iter())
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
        .collect()
}

/// How far a bolt flies along `line`, and the cell of the one it strikes: the first where
/// someone `stands`. A `seeking` one flies past everyone short of the cell it was aimed at; if
/// `line` ends short of that cell, it passes everyone and strikes no one.
pub(super) fn flight(
    mut line: Vec<Pos>,
    seeking: Option<Pos>,
    stands: impl Fn(Pos) -> bool,
) -> (Vec<Pos>, Option<Pos>) {
    let from = seeking.map_or(0, |at| {
        line.iter().position(|&p| p == at).unwrap_or(line.len())
    });
    let struck = (from..line.len()).find(|&i| stands(line[i]));
    let end = struck.map(|i| line[i]);
    if let Some(i) = struck {
        line.truncate(i + 1);
    }
    (line, end)
}
