//! Making out a scroll (the skill uses design §6.6): whether the
//! reading asked for, with nothing left to refuse it, goes ahead, whoever reads.
//!
//! A scroll of a spell the reader knows reads at once: no draw, and [`Use::Decipher`] still marks
//! (a trained skill only, as any mark; a scroll they wrote themselves too). Every other read is a
//! check, never a refusal (the trained reader's free read retired with the learning, the spell
//! difficulty design §4): 2d12 + the Intelligence modifier + what
//! talents add to its checks + Decipher script's points ([`Effect::Decipher`]; an untrained
//! reader has none, whatever they wear that raises the skill), against
//! [`DecipherRules::difficulty`](crate::content::DecipherRules::difficulty) (a scroll with no
//! spell behind it reads as difficulty `no_spell`, `data/rules/decipher.toml`). Two draws of the
//! gameplay stream, only when asked, and [`Use::Decipher`] marks whatever comes of it.
//!
//! Failed: "The writing swims before your eyes." The caller spends the read's time and stops
//! there: the scroll stays in the pack and a label stays unknown, with no draw for Scroll savant
//! and no Intelligence mark for a read (`use_up` has both). Made: the scroll reads as any other.
//!
//! The Decipher ability (design §6.6 D2; [`Action::Decipher`](crate::action::Action::Decipher),
//! `decipher:b`): the same check on a scroll of a type not yet identified ([`undeciphered`]),
//! without reading it. `data/rules/decipher.toml`'s `seconds` of turns of the `decipher` action
//! ([`World::work`], as a forage); a creature coming into view or a blow stops it and nothing comes
//! of it. Done, the check is [`World::make_out_scroll`] with the scroll's spell and difficulty;
//! made, the type is learned (every scroll of it shows by its name from now on) and the scroll is
//! kept, unread. Failed, the time is gone and the scroll stays a label: try again (no limit). The mark is
//! the check's own. Refused, no time, with a stack that is not such a scroll.
//!
//! Only reading asks. Studying a scroll has its own check (`learn.rs`), writing one reads
//! nothing (`scribe.rs`), and casting a spell one knows needs no scroll.

use crate::action::Event;
use crate::content::{ActionKind, Content, Reading};
use crate::lang::Msg;
use crate::msg;
use crate::object::Stack;
use crate::rng::draw;
use crate::scroll_label::Lore;
use crate::skills::{Effect, Use};
use crate::stats::Stat;
use crate::world::crafting::work::{Job, Task, Work};
use crate::world::{Actor, ActorId, Spent, World};

impl World {
    /// What actor `me` adds to its check to make out a scroll of `reading`, and the difficulty it
    /// is made against; `None`: it knows the spell, and reads it with no check (module docs).
    pub(in crate::world) fn makes_out_by(
        &self,
        me: &Actor,
        reading: &Reading,
    ) -> Option<(i32, i32)> {
        let content = &self.content;
        if (reading.spell()).is_some_and(|s| me.knows_spell(content, s)) {
            return None;
        }
        // Untrained, the skill does nothing: not even what an item adds to it.
        let skill = match me.skills.trains_effect(content, Effect::Decipher) {
            true => me.skill_effect(content, Effect::Decipher),
            false => 0,
        };
        let bonus = me.check_modifier(content, Stat::Intelligence) + skill;
        let difficulty = content.decipher().difficulty(reading.difficulty(content));
        Some((bonus, difficulty))
    }

    /// Actor `by` tries to make out a scroll of `reading`: a check, unless they know its spell,
    /// which trains the player's Decipher script (module docs). Whether they did; the player is
    /// told when they did not.
    pub(super) fn make_out_scroll(&mut self, by: ActorId, reading: &Reading) -> bool {
        let made = match self.makes_out_by(&self.state.actors[&by], reading) {
            None => true,
            Some((bonus, difficulty)) => {
                let key = self.state.actors.key(by);
                crate::check::check(&mut draw!(self, "decipher/{key}"), bonus, difficulty)
            }
        };
        if by == self.state.player {
            self.train(Use::Decipher);
            if !made {
                self.say(msg::magic::WRITING_SWIMS);
            }
        }
        made
    }
}

/// One try at making out a scroll: which stack of the pack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Deciphering {
    pub item: usize,
}

impl Job for Deciphering {
    fn kind(&self) -> ActionKind {
        ActionKind::Decipher
    }

    fn item(&mut self) -> Option<&mut usize> {
        Some(&mut self.item)
    }

    fn leave(&self) -> crate::lang::Msg {
        msg::magic::PUT_SCROLL_AWAY.into()
    }

    fn nothing_left(&self) -> crate::lang::Msg {
        msg::magic::NOTHING_LEFT_TO_MAKE_OUT.into()
    }

    fn stat(&self, _: &World) -> Option<Stat> {
        Some(Stat::Intelligence)
    }

    fn done(&self, w: &mut World, _: &mut Vec<Event>) {
        w.deciphered(self.item);
    }
}

/// Whether `stack` is a scroll of a type the player has not identified (the Decipher ability's
/// list): it has a label still.
pub fn undeciphered(content: &Content, lore: &Lore<'_>, stack: &Stack) -> bool {
    content.object(stack.object).read.is_some() && lore.label(stack.object).is_some()
}

impl World {
    /// The player sets to making out a scroll of the pack (module docs); refused, taking no
    /// time, for a stack that is not an unidentified scroll.
    pub(in crate::world) fn start_decipher(&mut self, item: usize) -> Spent {
        let content = self.content.clone();
        let rules = content.decipher();
        let Some(stack) = self.state.player().inventory.get(item) else {
            return self.refuse(msg::magic::CARRY_NO_SUCH_THING);
        };
        if !undeciphered(&content, &self.lore(), stack) {
            return self.refuse(msg::magic::NOTHING_TO_MAKE_OUT);
        }
        self.say(msg::magic::PORE_OVER_WRITING);
        // No Quick hands: making out is no craft.
        Work::spent(Task::Decipher(Deciphering { item }), rules.seconds)
    }

    /// The time is up: the check, and the type learned if it was made.
    fn deciphered(&mut self, item: usize) {
        let content = self.content.clone();
        let Some(stack) = self.state.player().inventory.get(item) else {
            return;
        };
        let object = stack.object;
        if !undeciphered(&content, &self.lore(), stack) {
            self.say(msg::magic::NOTHING_LEFT_TO_MAKE_OUT);
            return;
        }
        let Some(reading) = &content.object(object).read else {
            return;
        };
        if !self.make_out_scroll(self.state.player, reading) {
            return;
        }
        self.learn_scroll(object);
        let what = self.lore().object_phrase(object).count(1);
        self.say(Msg::new(msg::magic::MAKE_OUT_WRITING).role("what", what));
    }
}
