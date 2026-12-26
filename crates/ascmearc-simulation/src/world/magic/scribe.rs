//! Writing scrolls (#2801 §2): scribing, anyone's,
//! [`Action::Scribe`](crate::Action::Scribe) (`scribe:fireball`), from the abilities menu's
//! Skills group ([`crate::ability::Ability::Scribe`]) through the scribe list.
//!
//! Whoever knows a spell (learned, or a class row) writes a scroll of it on the first blank
//! scroll they carry ([`Content::blank_scroll`]); no talent or skill is asked. What they write is
//! the ordinary scroll of that spell ([`Content::scroll_of`]), at its own `rungs` (the magic is
//! the item's: Scroll adept adds his rung when it is read, as to any scroll):
//!
//! - **Refusals** (no time, nothing spent): a spell they do not know or no scroll holds, no blank
//!   scroll ("You have nothing to write on."), a status that blocks casting (Raging), and too
//!   little mana for the price ("You lack the mana to write it."). Nothing about light or place:
//!   a scroll is read in the dark, and written the same.
//! - **The price** ([`Actor::scribe_base`]): the spell's mana before Frugal caster
//!   ([`Actor::spell_base`]: the cost table, the armour worn, School focus, Brimming) times the
//!   study rules' `[scribe] mana_times` (`data/study.toml`), spent through
//!   [`World::spend_mana`] (Frugal caster's cut, the Willpower and Concentration marks) **at the
//!   end**.
//! - **Time** ([`scribe_turns`]): turn after turn of the `scribe` action ([`World::keep_at`], as
//!   a study), as many as a study of the spell takes (`data/study.toml`), Quick study's cut not
//!   applied. It stops early as a study does (a creature coming into view, a message said);
//!   then the time is lost and the blank and the mana kept.
//! - **The end** ([`World::finish_scribe`]): the mana spent, then the check ([`scribe_odds`]):
//!   2d12 and the study's bonus, as a first learning's (Intelligence, Decipher script's `study` benefit,
//!   the school's skill, Quick study's bonus) against the spell's difficulty and `[scribe]
//!   offset`. Made: one blank used up, the scroll put in the pack (the equipment's letters
//!   followed), its type known ([`World::learn_scroll`]). Failed: nothing written and the blank
//!   kept; failed by `spoil_by` or more, the blank is spoiled too (used up). Never a mishap.
//!   Whatever comes of it, Decipher script's `study` marks and an Intelligence mark (`scribe`,
//!   [`StatUse::Scribe`]).
//!
//! Determinism: one draw, the check's (`scribe/check/player`), at the end; the spend's and the
//! marks' training chances are the training stream's.

use crate::ability::{Ability, Fit};
use crate::action::Event;
use crate::check::{self, Checked};
use crate::content::{ActionKind, Content, ObjectId, SpellData, SpellId, StatUse};
use crate::lang::{Arg, Msg, Phrase};
use crate::msg;
use crate::object::Stack;
use crate::rng::draw;
use crate::skills::Use;
use crate::talent::ManaPrice;
use crate::world::{Actor, Ended, Spent, World};
use std::cell::Cell;

/// A scroll being written: the spell, the scroll object it makes, and the turns it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::world) struct Writing {
    pub(super) spell: SpellId,
    pub(super) scroll: ObjectId,
    pub(super) turns: u32,
}

/// How many turns of the `scribe` action writing a scroll of `spell` takes: a study's
/// (`data/study.toml`), without Quick study's cut.
pub fn scribe_turns(content: &Content, spell: &SpellData) -> u32 {
    crate::world::study_turns(content.study_rules(), spell.difficulty, 0)
}

/// The check at the end of `actor`'s writing a scroll of `spell` (module docs): the study's bonus
/// as a first learning's ([`crate::world::study_bonus`]) against the spell's difficulty and the rules'
/// `offset`.
pub fn scribe_odds(actor: &Actor, content: &Content, spell: &SpellData) -> (i32, i32) {
    let rules = content.study_rules();
    let bonus = crate::world::study_bonus(actor, content, spell.school);
    (bonus, i32::from(spell.difficulty) + rules.scribe.offset)
}

impl Actor {
    /// What writing a scroll of `spell` asks of it before Frugal caster: the spell's mana
    /// ([`Actor::spell_base`]) times the study rules' `[scribe] mana_times`.
    pub fn scribe_base(&self, content: &Content, spell: &SpellData) -> ManaPrice {
        let times = i32::from(content.study_rules().scribe.mana_times);
        let ManaPrice { full, asked } = self.spell_base(content, spell);
        ManaPrice {
            full: full.saturating_mul(times),
            asked: asked.saturating_mul(times),
        }
    }

    /// What writing a scroll of `spell` costs it in mana: [`Actor::scribe_base`] through
    /// [`Actor::mana_cost`], what the end of the writing spends.
    pub fn scribe_cost(&self, content: &Content, spell: &SpellData) -> i32 {
        self.mana_cost(content, self.scribe_base(content, spell))
    }
}

impl World {
    /// `scribe:SPELL`: the player begins to write a scroll of the spell of id `name` (module
    /// docs), or is refused.
    pub(in crate::world) fn start_scribe(&mut self, name: &str) -> Spent {
        let writing = match self.writing(name) {
            Ok(writing) => writing,
            Err(why) => return self.refuse(why),
        };
        self.say(msg::magic::BEGIN_TO_WRITE);
        Spent::Scribe(writing)
    }

    /// The writing of a scroll of the spell of id `name`, else why the player may not write it
    /// (module docs).
    fn writing(&self, name: &str) -> Result<Writing, Msg> {
        let content = &self.content;
        let Some(spell) = content.spell_id(name) else {
            return Err(Msg::new(msg::magic::NO_SPELL_NAMED).role("id", Arg::id(name)));
        };
        let me = self.state.player();
        if !me.knows_spell(content, spell) {
            return Err(msg::magic::DO_NOT_KNOW_SPELL.into());
        }
        if let Fit::Blocked(why) = Ability::Scribe.fit(me, content) {
            return Err(self.unavailable_msg(why));
        }
        let def = content.spell(spell);
        let Some(scroll) = content.scroll_of(spell) else {
            let spell = content.spell_phrase(def);
            return Err(Msg::new(msg::magic::NO_SCROLL_CAN_HOLD).role("spell", spell));
        };
        let blank = content.blank_scroll();
        if !(me.inventory.iter()).any(|s| Some(s.object) == blank) {
            return Err(msg::magic::NOTHING_TO_WRITE_ON.into());
        }
        if me.mana < me.scribe_cost(content, def) {
            return Err(msg::magic::LACK_MANA_TO_WRITE.into());
        }
        Ok(Writing {
            spell,
            scroll,
            turns: scribe_turns(content, def),
        })
    }

    /// Writes turn after turn until the scroll is done or something interrupts (module docs).
    pub(in crate::world) fn scribe(&mut self, writing: Writing, events: &mut Vec<Event>) {
        let left = Cell::new(writing.turns);
        let ended = self.keep_at(
            events,
            |_| left.get() > 0,
            |w, _| {
                left.set(left.get() - 1);
                w.price_of(w.state.player, ActionKind::Scribe)
            },
        );
        match ended {
            Ended::Died => {}
            _ if left.get() == 0 => self.finish_scribe(writing),
            Ended::Came(came) => {
                let came = self.came_msg(came);
                self.say(Msg::new(msg::magic::WRITE_BROKEN_BY).role("came", came));
            }
            Ended::Said | Ended::Done => self.say(msg::magic::STOP_WRITING),
        }
    }

    /// The last turn of a writing is done: the mana spent, the check, and a blank used up and the
    /// scroll made, or not (module docs). A blank gone or the mana short by then leaves nothing
    /// written, and asks no check.
    fn finish_scribe(&mut self, writing: Writing) {
        let content = self.content.clone();
        let player = self.state.player;
        let blank = content.blank_scroll();
        let me = self.state.player();
        let Some(at) = (me.inventory.iter()).position(|s| Some(s.object) == blank) else {
            self.say(msg::magic::BLANK_SCROLL_GONE);
            return;
        };
        let def = content.spell(writing.spell);
        let base = me.scribe_base(&content, def);
        if !self.spend_mana(player, base) {
            self.say(msg::magic::LACK_MANA_TO_WRITE);
            return;
        }
        let (bonus, difficulty) = scribe_odds(self.state.player(), &content, def);
        let checked = check::roll(&mut draw!(self, "scribe/check/player"), bonus, difficulty);
        self.mark_uses(Use::Study, None);
        self.train_stat(StatUse::Scribe);
        let spoil_by = content.study_rules().scribe.spoil_by;
        match checked {
            Checked::Made => {}
            Checked::Failed { by } if by >= spoil_by => {
                self.use_up_blank(at);
                self.say(msg::magic::SCROLL_SPOILED);
                return;
            }
            Checked::Failed { .. } => {
                self.say(msg::magic::WORDS_WILL_NOT_TAKE);
                return;
            }
        }
        self.use_up_blank(at);
        self.edit_player()
            .inventory
            .add(Stack::one(writing.scroll), &content);
        self.learn_scroll(writing.scroll);
        let what = Phrase::id(format!("object:{}", content.object(writing.scroll).id));
        self.say(Msg::new(msg::magic::YOU_WRITE).role("what", what.count(1)));
    }

    /// One blank scroll of the player's stack `at` used up (the equipment's letters followed).
    fn use_up_blank(&mut self, at: usize) {
        let content = self.content.clone();
        self.player_mut()
            .edit(&content)
            .inventory
            .spend(at, 1, &content);
    }
}
