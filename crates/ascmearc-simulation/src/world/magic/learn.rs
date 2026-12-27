//! Learning spells (the magic design §4, the spell scaling design §5.4): reading
//! a grimoire ([`Action::Read`](crate::Action::Read) of one, `read.rs`).
//!
//! A character knows a set of spells for good: their class abilities' (talents) and those
//! learned from grimoires ([`Actor::spells`], saved). A grimoire ([`crate::content::grimoire`])
//! teaches the spell of its scroll, and is known on sight (no label):
//!
//! - **Refusals** (no time): a spell known at the skills' [`MAX_VALUE`] ("You know all there
//!   is of Frost."),
//!   no mana at all ("You have no gift for magic."), no training in Decipher script
//!   ([`UNTRAINED`]), and whatever a status blocks (Raging blocks `study`).
//! - **Who may study** ([`Actor::can_study`]): one trained in the skill with the `study` benefit
//!   (Decipher script). A character not trained in it cannot learn at all, cantrips
//!   included; an item's or a talent's bonus alone trains nobody.
//!   Reading a scroll to cast it, and the spells a class grants, need none of this.
//! - **Time**: turn after turn of the `study` action ([`World::keep_at`], like a meal),
//!   `turns` of them by the spell's difficulty (`data/study.toml`), Quick study's `percent`
//!   less. It stops early as a rest does (a creature that disturbs a rest comes into view, a
//!   message is said: a blow, a status); then the time is lost.
//! - **The check** at the end (the spell difficulty design §5): one 2d12 check ([`check::roll`])
//!   with the bonuses (Intelligence's modifier, the skills' `study` benefit (Decipher script),
//!   the skill of the spell's school (`school.rs`), Quick study) against the spell's difficulty. No sure
//!   ends: within 2 of the bonus it cannot fail. Made: learned.
//! - **Failure**: a mishap (`data/mishaps/`), one draw by weight among the band's and the lucky
//!   ones ([`crate::content::Band`], by how far the check missed, [`StudyRules::band`]), then
//!   its effect, through the code the
//!   game has: a status ([`World::afflict`]), the spell going off on the reader (its burst around
//!   them; a death by it is [`Cause::Scroll`], the grimoire's), mana lost, a teleport (the trap's),
//!   a stat training mark lost or won, a drain ([`World::drain`]: a Willpower check), a hostile
//!   summoned next to the reader, or the spell learned anyway.
//! - **The grimoire crumbles** ([`World::crumble`]): a read that teaches uses it up,
//!   one of its stack ("The grimoire crumbles to dust."): a spell learned (the "learned anyway"
//!   mishap too) or a deepening made, so one grimoire gives at most one step. A failed read uses it
//!   up by [`StudyRules::crumble`] percent, one draw; else it may be read again at once (no
//!   limit but the time). A refusal or an interrupted study keeps it.
//! - **Deepening** (`spell_value.rs`): the grimoire of a spell already known, below
//!   [`MAX_VALUE`], is read again. The same reading, longer and harder by the value held
//!   ([`StudyRules::deepening`]: one more reading of the book and `per_rank` harder for each 10
//!   points, level from value 90), and the same check. Made: "The words settle deeper.", the
//!   spell gains the study rules' `marks` ([`World::mark_spell`]) and at once one free roll
//!   ([`World::roll_skill`], the level-up roll's own: "Your Frost improves."). Failed: "The
//!   words add nothing new.", the time gone, no mishap, and the grimoire crumbles by chance as
//!   above. A spell a class gives is deepened like any other.
//!
//! Determinism: the check's two draws, the mishap's one draw only on
//! a failure, then the effect's own (a backfire's damage roll, a drain's, a teleport's hash),
//! then the crumbling's one draw (`learn/crumble/player`) on a failure the reader survives that
//! taught nothing. A deepening made draws the marks' count from the `training` stream and its
//! roll from the `levels` stream, each its own.
//! Training: the `study` use (Decipher script, Intelligence, the spell's school skill) at the
//! end, whatever comes of it;
//! casting, not learning, trains Spellcraft.

use super::spell::Caster;
use crate::action::Event;
use crate::check;
use crate::content::{
    ActionKind, Band, Content, CreatureSpawn, Drain, Mishap, MishapEffect, ObjectId, School,
    SpellId, StudyRules, data_line,
};
use crate::damage::share;
use crate::geom::Dir;
use crate::lang::{Arg, MessageId, Msg, Phrase};
use crate::msg;
use crate::rng::draw;
use crate::skills::{Effect, MAX_VALUE, Trained, Use};
use crate::stats::Stat;
use crate::world::{Actor, Cause, Ended, SkillRef, Spent, World};
use std::cell::Cell;

/// What a character not trained in Decipher script is told when they would read a grimoire.
pub const UNTRAINED: MessageId = msg::magic::UNTRAINED_DECIPHER;

/// A study under way: the grimoire read (its position and object as the study began), the
/// spell it teaches, whether it deepens a spell known (else it teaches it), and the turns it
/// takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::world) struct Lesson {
    pub(super) item: usize,
    pub(super) object: ObjectId,
    pub(super) spell: SpellId,
    pub(super) deepens: bool,
    pub(super) turns: u32,
}

/// How a study of a spell would go: whether it would deepen a spell known (else teach it), and
/// its check's bonus and difficulty.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Odds {
    /// A deepening of a spell known; `false` for one to learn.
    pub deepens: bool,
    /// The check's bonus and difficulty.
    pub check: (i32, i32),
}

impl Odds {
    /// The ways of the 144 the study succeeds.
    pub fn ways(&self) -> u32 {
        check::ways(self.check.0, self.check.1)
    }
}

impl Actor {
    /// Whether it knows `spell`: learned, or its class abilities give it,
    /// and not forgotten (value 0 in [`Actor::spells`], `spell_value.rs`).
    pub fn knows_spell(&self, content: &Content, spell: SpellId) -> bool {
        match self.spells.get(&spell) {
            Some(t) => t.value > 0,
            None => self.talent_mods(content).magic.has_spell(spell),
        }
    }

    /// The spells it knows, in no order that means anything: its own, then what its talents give.
    pub(in crate::world) fn spells_known<'a>(
        &'a self,
        content: &'a Content,
    ) -> impl Iterator<Item = SpellId> + 'a {
        let own = self.spells.iter().filter(|(_, t)| t.value > 0);
        let given = &self.talent_mods(content).magic.spells;
        (own.map(|(&s, _)| s))
            .chain((given.iter().copied()).filter(|s| !self.spells.contains_key(s)))
    }

    /// How it knows `spell`, if a reading of its grimoire would deepen it: known below
    /// [`MAX_VALUE`]; `None` for one not known (a reading would teach it) or at the top
    /// (nothing to read for).
    fn deepenable(&self, content: &Content, spell: SpellId) -> Option<Trained> {
        (self.spell_value(content, spell)).filter(|t| u16::from(t.value) < MAX_VALUE)
    }

    /// The spells it knows that the content has, in menu order (by difficulty, then path
    /// order).
    pub fn known_spells(&self, content: &Content) -> Vec<SpellId> {
        (content.spells_by_difficulty().into_iter())
            .filter(|&s| self.knows_spell(content, s))
            .collect()
    }

    /// Whether it may learn from a grimoire (module docs): trained in the skill with the `study`
    /// benefit (Decipher script), whatever its value.
    pub fn can_study(&self, content: &Content) -> bool {
        self.skills.trains_effect(content, Effect::Study)
    }
}

/// How `actor` would study `spell` (module docs): to learn it, or, knowing
/// it, to deepen it; `None` when it cannot learn from a grimoire ([`Actor::can_study`]), knows
/// the spell at [`MAX_VALUE`], or without the study rules or the spell's file.
pub fn study_odds(actor: &Actor, content: &Content, spell: SpellId) -> Option<Odds> {
    let (study, def) = (content.study_rules(), content.spell_of(spell)?);
    if !actor.can_study(content) {
        return None;
    }
    let held = if actor.knows_spell(content, spell) {
        Some(actor.deepenable(content, spell)?)
    } else {
        None
    };
    let bonus = study_bonus(actor, content, def.school);
    let harder = held.map_or(0, |t| study.deepening(t.value).1);
    Some(Odds {
        deepens: held.is_some(),
        check: (bonus, i32::from(def.difficulty) + harder),
    })
}

/// The study check's bonus for `actor` on a spell of `school` (module docs): the
/// Intelligence modifier, the skills' `study` benefit (Decipher script), the school's skill, and
/// Quick study's bonus. A scribing's check asks the same (`scribe.rs`).
pub fn study_bonus(actor: &Actor, content: &Content, school: School) -> i32 {
    (actor.effective_stats().modifier(Stat::Intelligence))
        + actor.skill_effect(content, Effect::Study)
        + actor.school_bonus(content, school)
        + actor.talent_mods(content).magic.study_bonus
}

/// How many turns studying a spell of `difficulty` takes with Quick study's `percent`, at least
/// 1: `turns` at the difficulty, scaled.
pub fn study_turns(rules: &StudyRules, difficulty: u8, percent: i32) -> u32 {
    let turns = u64::try_from(rules.turns.at(difficulty)).unwrap_or(0);
    let scaled = turns * u64::try_from((100 + percent).max(0)).unwrap_or(0) / 100;
    u32::try_from(scaled).unwrap_or(u32::MAX).max(1)
}

impl World {
    /// The odds of the player studying `spell` now.
    pub(crate) fn player_study_odds(&self, spell: SpellId) -> Option<Odds> {
        study_odds(self.state.player(), &self.content, spell)
    }

    /// The player begins to read grimoire stack `item`, which teaches `spell` (module docs), or
    /// is refused.
    pub(super) fn start_study(&mut self, item: usize, spell: SpellId) -> Spent {
        let (lesson, title) = match self.lesson(item, spell) {
            Ok(begun) => begun,
            Err(why) => return self.refuse(why),
        };
        self.say(Msg::new(msg::magic::BEGIN_TO_READ).role("what", title));
        Spent::Study(lesson)
    }

    /// The study of `spell` in grimoire stack `item` and the grimoire's title, else why the
    /// player may not study it (module docs).
    fn lesson(&self, item: usize, spell: SpellId) -> Result<(Lesson, Phrase), Msg> {
        let content = &self.content;
        let me = self.state.player();
        let Some(stack) = me.inventory.get(item) else {
            return Err(msg::magic::CARRY_NO_SUCH_THING.into());
        };
        // A spell known is read to deepen it; at the top there is nothing to read for.
        let held = me.deepenable(content, spell);
        if me.knows_spell(content, spell) && held.is_none() {
            return Err(match content.spell_of(spell) {
                Some(def) => {
                    Msg::new(msg::magic::KNOW_ALL_OF).role("spell", content.spell_phrase(def))
                }
                None => msg::magic::KNOW_ALL_OF_THIS_SPELL.into(),
            });
        }
        if me.max_mana() <= 0 {
            return Err(msg::magic::NO_GIFT_FOR_MAGIC.into());
        }
        if !me.can_study(content) {
            return Err(UNTRAINED.into());
        }
        let rules = content.study_rules();
        let Some(def) = content.spell_of(spell) else {
            return Err(msg::magic::CANNOT_MAKE_SENSE.into());
        };
        let percent = me.talent_mods(content).magic.study_percent;
        // A deepening reads the whole book over, more times the more is known.
        let times = held.map_or(1, |t| rules.deepening(t.value).0);
        let turns = study_turns(rules, def.difficulty, percent) * times;
        let lesson = Lesson {
            item,
            object: stack.object,
            spell,
            deepens: held.is_some(),
            turns,
        };
        Ok((lesson, self.lore().title_phrase(&stack.single())))
    }

    /// Studies turn after turn until the lesson is done or something interrupts (module docs).
    pub(in crate::world) fn study(&mut self, lesson: Lesson, events: &mut Vec<Event>) {
        let left = Cell::new(lesson.turns);
        let ended = self.keep_at(
            events,
            |_| left.get() > 0,
            |w, _| {
                left.set(left.get() - 1);
                w.price_of(w.state.player, ActionKind::Study)
            },
        );
        match ended {
            Ended::Died => {}
            _ if left.get() == 0 => self.end_seen(events, |w, e| w.finish_study(lesson, e)),
            Ended::Came(came) => {
                let came = self.came_msg(came);
                self.say(Msg::new(msg::magic::READ_BROKEN_BY).role("came", came));
            }
            Ended::Said | Ended::Done => self.say(msg::magic::STOP_READING),
        }
    }

    /// The last turn of a study is done: the check, and the spell learned or a mishap (a
    /// deepening: its marks and free roll, or nothing); then the grimoire crumbles, or may.
    fn finish_study(&mut self, lesson: Lesson, events: &mut Vec<Event>) {
        let pack = &self.state.player().inventory;
        let at = match pack.get(lesson.item) {
            Some(s) if s.object == lesson.object => Some(lesson.item),
            _ => pack.iter().position(|s| s.object == lesson.object),
        };
        if at.is_none() {
            self.say(msg::magic::GRIMOIRE_GONE);
            return;
        }
        if self.trains(Use::Study) {
            self.train(Use::Study);
        }
        if let Some(def) = self.content.spell_of(lesson.spell) {
            self.train_school(Use::Study, def.school);
        }
        // Without odds (the rules gone, say) the study teaches, as it did with no check.
        let checked = match self.player_study_odds(lesson.spell) {
            None => check::Checked::Made,
            Some(Odds {
                check: (bonus, difficulty),
                ..
            }) => check::roll(&mut draw!(self, "learn/study/player"), bonus, difficulty),
        };
        let learned = checked == check::Checked::Made;
        if lesson.deepens {
            if learned {
                self.deepen_spell(lesson.spell);
            } else {
                self.say(msg::magic::WORDS_ADD_NOTHING);
            }
            self.crumble(lesson, learned);
            return;
        }
        if learned {
            self.learn_spell(lesson.spell);
            self.crumble(lesson, true);
            return;
        }
        self.say(msg::magic::WORDS_TWIST_AWAY);
        let margin = match checked {
            check::Checked::Failed { by } => -by,
            check::Checked::Made => 0,
        };
        let band = self.content.study_rules().band(margin);
        if let Some(mishap) = self.draw_mishap(band) {
            self.mishap(&mishap, lesson, events);
        }
        // Learned anyway, it taught all the same.
        let taught = (self.state.player()).knows_spell(&self.content, lesson.spell);
        self.crumble(lesson, taught);
    }

    /// The grimoire of `lesson` is used up when its read `taught`, else by the study rules'
    /// `crumble` chance (one draw): one of its stack goes, "The grimoire crumbles to dust."
    /// Nothing happens to a dead reader's, or to one no longer carried (module docs).
    fn crumble(&mut self, lesson: Lesson, taught: bool) {
        if self.state.death.is_some() {
            return;
        }
        let pack = &self.state.player().inventory;
        let Some(at) = (match pack.get(lesson.item) {
            Some(s) if s.object == lesson.object => Some(lesson.item),
            _ => pack.iter().position(|s| s.object == lesson.object),
        }) else {
            return;
        };
        if !taught {
            let chance = self.content.study_rules().crumble;
            if !draw!(self, "learn/crumble/player").chance(u32::from(chance)) {
                return;
            }
        }
        let content = self.content.clone();
        self.player_mut()
            .edit(&content)
            .inventory
            .spend(at, 1, &content);
        self.say(msg::magic::GRIMOIRE_CRUMBLES);
    }

    /// `spell` by its name (`spell:<id>`); nothing for a spell the content lacks.
    fn spell_name(&self, spell: SpellId) -> Arg {
        (self.content.spell_of(spell))
            .map_or_else(Arg::empty, |d| self.content.spell_phrase(d).into())
    }

    /// A deepening of `spell` made (module docs: "Deepening"): the study rules' `marks`, then
    /// one free roll on the spell at once.
    fn deepen_spell(&mut self, spell: SpellId) {
        self.say(msg::magic::WORDS_SETTLE_DEEPER);
        let marks = self.content.study_rules().marks;
        self.mark_spell(spell, u32::from(marks));
        if let Some(trained) = self.state.player().spell_value(&self.content, spell) {
            self.roll_skill(SkillRef::Spell(spell), trained);
        }
    }

    /// The player learns `spell` for good, at value 10 (a spell known already keeps its
    /// value). A forgotten spell (`spell_value.rs`) is learned again as if for the first time,
    /// no marks, its experience paid again: there is no guard against it.
    pub(super) fn learn_spell(&mut self, spell: SpellId) {
        let name = self.spell_name(spell);
        let new = !self.state.player().knows_spell(&self.content, spell);
        if new {
            let learned = Trained::at(super::spell_value::LEARNED);
            self.player_mut().set_spell(spell, learned);
        }
        self.say(Msg::new(msg::magic::LEARNED_SPELL).role("spell", name.clone()));
        // A spell learned by one's own effort pays each time it is learned: once, unless a
        // miscast made the caster forget it.
        let difficulty = self.content.spell_of(spell).map_or(0, |d| d.difficulty);
        let xp = self.content.experience().spell_xp(difficulty);
        if new && xp > 0 {
            let gain = Msg::new(msg::magic::GAIN_EXPERIENCE_FOR_LEARNING)
                .role("xp", i64::from(xp))
                .role("spell", name);
            self.action.news.push(gain);
            self.grant_xp(xp);
        }
    }

    /// One draw by weight among the mishaps of `band` and the lucky ones, if there are any.
    pub(super) fn draw_mishap(&mut self, band: Band) -> Option<Mishap> {
        let content = self.content.clone();
        let among: Vec<&Mishap> = crate::content::drawn_among(content.mishaps(), band).collect();
        (draw!(self, "learn/mishap/player").weighted(&among, |m| u32::from(m.weight)))
            .map(|&m| m.clone())
    }

    /// What `mishap` does to the player who failed to learn `lesson`'s spell (module docs).
    pub(super) fn mishap(&mut self, mishap: &Mishap, lesson: Lesson, events: &mut Vec<Event>) {
        // A line of data, by its key (`docs/dev/localization.md` "Lines of data").
        self.say(data_line::said(data_line::mishap_message(&mishap.id)));
        let player = self.state.player;
        match mishap.effect {
            MishapEffect::Nothing => {}
            MishapEffect::Status {
                status,
                severity,
                difficulty,
            } => {
                let fear = self.fear_of("mishap", (status, severity), difficulty, false);
                self.lay_status(None, player, (status, severity), fear, events);
            }
            MishapEffect::Backfire { .. } => self.backfire(lesson, events),
            MishapEffect::Mana { percent } => {
                let me = self.player_mut();
                super::mana::drain(me, share(me.mana, percent.into()));
            }
            MishapEffect::Teleport => {
                self.teleport_away(player, events);
            }
            MishapEffect::LoseMark => {
                let marked: Vec<Stat> = (Stat::ALL.iter().copied())
                    .filter(|&s| self.state.player().rare().stat_marks[s] > 0)
                    .collect();
                if !marked.is_empty() {
                    let i =
                        draw!(self, "learn/lose_mark/player").below(marked.len() as u32) as usize;
                    let marks = &mut self.player_mut().rare_mut().stat_marks[marked[i]];
                    *marks -= 1;
                }
            }
            MishapEffect::Mark { stat } => self.gain_stat_marks(stat, 1),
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
                    self.drain(player, drain, None, events);
                }
            }
            MishapEffect::Summon { creature } => self.summon(creature),
            MishapEffect::Learn => self.learn_spell(lesson.spell),
            // The miscast's only (`world/magic/miscast.rs`): the loader keeps them off the study's table.
            MishapEffect::Harm { .. }
            | MishapEffect::StatDamage { .. }
            | MishapEffect::ValueLoss { .. }
            | MishapEffect::Forget { .. }
            | MishapEffect::Refund
            | MishapEffect::Twice
            | MishapEffect::Swap
            | MishapEffect::Boon { .. }
            | MishapEffect::Noise { .. }
            | MishapEffect::Zone { .. }
            | MishapEffect::Portal { .. } => {}
        }
    }

    /// The spell of the grimoire read goes off on its reader (`backfire_spell`). A death by it
    /// is the grimoire's.
    fn backfire(&mut self, lesson: Lesson, events: &mut Vec<Event>) {
        self.backfire_spell(lesson.spell, lesson.object, events);
    }

    /// Spell `spell`, of the grimoire `object`, backfires: a damage spell goes off as a burst
    /// around the reader (its own radius, else 1) at the spell's base, no rung and no hooks (the
    /// spell scaling design §7.5); a spell of any other kind only fizzles (the mishap's message
    /// is all).
    pub(super) fn backfire_spell(
        &mut self,
        spell: SpellId,
        object: ObjectId,
        events: &mut Vec<Event>,
    ) {
        let content = self.content.clone();
        let def = content.spell(spell);
        let Some(damage) = def.damage else {
            return;
        };
        let burst = crate::content::Burst {
            spell: def.look.effect.clone().unwrap_or_default(),
            radius: def.radius.map_or(1, i32::from),
            damage,
            reroll: 0,
            kind: def.damage_type,
            blast: 0,
            ice: None,
        };
        let player = self.state.player;
        let here = self.player_pos();
        let mut made = Vec::new();
        self.sound_at(def.look.noise, here);
        self.cast_burst(Caster::Actor(player), (here, here), &burst, &mut made);
        self.spell_lands(player, (def, &[]), made, None, events);
        self.died_undealt(Cause::Scroll(object));
    }

    /// A hostile `creature` comes to the first free cell next to the player, if there is one.
    fn summon(&mut self, creature: crate::content::CreatureId) {
        let level = self.state.current();
        let here = self.player_pos();
        let free = (Dir::ALL.iter().map(|&d| here.step(d))).find(|&p| {
            level.is_walkable(&self.content, p) && self.state.actor_at(level.id(), p).is_none()
        });
        let Some(pos) = free else {
            return;
        };
        let id = *level.id();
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
        self.player_summoned(creature);
    }
}
