//! Reading scrolls, whoever reads ([`Plan::Read`]): the player by
//! [`Action::Read`](crate::Action::Read), a creature by its own choice of what it carries
//! (`world/creatures/carried.rs`).
//!
//! A reader reads one of a stack they carry whose object says what reading does (`read`,
//! [`Reading`]); it takes the `read` action's time and uses the scroll up. A reading of the
//! player's that cannot be done is refused, takes no time, and keeps the scroll: nothing to read,
//! a spell with no cell to aim at (or the player's own, or one out of range, or on the
//! overworld), identify with no stack to read it on or one there is nothing to learn about.
//!
//! **Scrolls of spells** cast a spell of `data/spells/` through the one cast path
//! ([`World::read_scroll`]) at the scroll's own rungs plus the reader's Scroll adept, free of mana:
//! a fireball flies and bursts, a lightning bolt runs through everyone on its line, as the spell's
//! shape says; its blows are the reader's, and a scroll that kills its reader is what killed them
//! ([`Cause::Scroll`]). The scrolls of light and identify too: the
//! scroll of identify casts Identify on one unidentified stack the player carries
//! ([`World::identify`]): "This is a Sharp long sword of the Bear!", or the type of a scroll still
//! under its label.
//!
//! **Who can read one** (`decipher.rs`): once nothing refuses a reading, a scroll of a spell
//! the reader knows reads at once; any other read is a check. A failure takes the read's time and keeps the scroll, its label unknown.
//!
//! **Unknown scrolls** ([`crate::scroll_label`]) read just as known ones do; the read names the
//! scroll by its label ("You read the scroll labelled ZUNBAR.") and identifies its type ("It is a
//! scroll of fireball."), the scroll of identify's own too.
//!
//! **Grimoires** (`learn.rs`) are read too, with no target: the reading is a study of the spell
//! the grimoire teaches; a read that teaches uses the grimoire up, a failed one by chance.
//!
//! **The scroll of restoration** casts no spell ([`Reading::Cleanse`], `restore.rs`): read on
//! oneself, it mends every point of stat damage and gives back every point drains took.
//!
//! **The scrolls that work on an item** (tempering, kindling, recasting, ennobling, quickening,
//! heightening; `rework.rs`, [`Reading::Rework`]) cast no spell either: read on an item the reader
//! carries. An unknown one is read with no item, makes itself known, and is kept.
//!
//! **A creature's reading** is all of this, by its own talents and check, and it trains nothing.
//! The player who sees the reader is told that it reads, and learns the scroll's type, as they
//! are told the name of a spell they see cast; or that it fails to make the writing out. Out of
//! sight they hear and see what the spell itself makes heard and seen.

use super::cast::{Cast, cast_aim};
use crate::action::{AttackKind, Event, ReadTarget, position_text};
use crate::content::StatUse;
use crate::content::{ActionKind, Reading, percent_of};
use crate::geom::Pos;
use crate::lang::{Arg, MessageId, Msg, Phrase};
use crate::msg;
use crate::object::Stack;
use crate::rng::draw;
use crate::skills::Use;
use crate::world::combat::fight::{
    End, Guard, Words, attack_message, creature, death_message, driven_message,
};
use crate::world::turn::plan::Plan;
use crate::world::{ActorId, Cause, Spent, World};

impl World {
    /// The kind of action reading inventory stack `item` is, as a status's `blocks` names it:
    /// `study` for a grimoire, else `read`.
    pub(in crate::world) fn read_kind(&self, item: usize) -> ActionKind {
        let pack = &self.state.player().inventory;
        match pack.get(item) {
            Some(s) if self.content.object(s.object).grimoire.is_some() => ActionKind::Study,
            _ => ActionKind::Read,
        }
    }

    /// The player reads one of inventory stack `item` at `target` (module docs).
    pub(in crate::world) fn read(
        &mut self,
        item: usize,
        target: Option<ReadTarget>,
        events: &mut Vec<Event>,
    ) -> Spent {
        let content = self.content.clone();
        let Some(stack) = self.state.player().inventory.get(item) else {
            return self.refuse(msg::magic::CARRY_NO_SUCH_THING);
        };
        let def = content.object(stack.object);
        // A blank scroll is paper, until a wizard writes on it (`scribe.rs`).
        if content.blank_scroll() == Some(stack.object) {
            return self.refuse(msg::magic::NOTHING_WRITTEN);
        }
        if (def.grimoire.is_some() || def.read.is_some())
            && let Some(dead) = self.dead_in_hand(item)
        {
            return self.refuse(dead);
        }
        // A grimoire's reading is a study of its spell (`learn.rs`).
        if let Some(spell) = def.grimoire {
            if target.is_some() {
                return self.refuse(msg::magic::GRIMOIRE_NOT_AIMED);
            }
            return self.start_study(item, spell);
        }
        let Some(reading) = &def.read else {
            let what = self.lore().phrase(&stack.single());
            return self.refuse(Msg::new(msg::magic::CANNOT_READ).role("what", what));
        };
        match self.may_read(item, reading, target) {
            Err(why) => self.refuse(why),
            Ok(at) => {
                let plan = Plan::Read { item, at };
                let price = self.carry_out(self.state.player, plan, events);
                // The time passes once the player has picked a result (`rework.rs`).
                match self.state.offered {
                    Some(_) => Spent::NoTime,
                    None => Spent::Turn(price),
                }
            }
        }
    }

    /// Where the player's reading of inventory stack `item`, a scroll of `reading`, at `target`
    /// goes, or what they are told of why it cannot (module docs).
    fn may_read(
        &self,
        item: usize,
        reading: &Reading,
        target: Option<ReadTarget>,
    ) -> Result<ReadTarget, Msg> {
        let (content, me) = (&self.content, self.state.player());
        let scroll = match (reading, target) {
            (&Reading::Rework(work), target) => return self.may_read_work(item, work, target),
            (Reading::Cleanse(_), Some(_)) => return Err(msg::magic::READ_ON_YOURSELF.into()),
            (&Reading::Cleanse(cleansing), None) => {
                return match self.needs_cleansing(me.id, cleansing) {
                    true => Ok(ReadTarget::Cell(me.pos)),
                    false => Err(msg::magic::NOTHING_TO_RESTORE.into()),
                };
            }
            (Reading::Cast(scroll), Some(ReadTarget::Cell(_)) | None) if scroll.on_item => {
                return Err(msg::magic::READ_IT_ON_WHAT.into());
            }
            (Reading::Cast(scroll), Some(ReadTarget::Item(_))) if !scroll.on_item => {
                return Err(msg::magic::READ_IT_AT_WHAT.into());
            }
            (Reading::Cast(scroll), _) => scroll,
        };
        let usage = format!("read:{}", position_text(item));
        let at = cast_aim(content.spell(scroll.spell), target, &usage, me.pos)?;
        self.may_go_off(&Cast::of_scroll(me, content, scroll), at)?;
        Ok(at)
    }

    /// Actor `by` reads one of stack `item` of its pack at `at` (`Plan::Read`, module docs).
    /// Returns the price, set as the reading begins, with the scroll still in the pack.
    pub(in crate::world) fn read_scroll(
        &mut self,
        by: ActorId,
        item: usize,
        at: ReadTarget,
        events: &mut Vec<Event>,
    ) -> i64 {
        let content = self.content.clone();
        let price = self.read_price(by);
        let me = &self.state.actors[&by];
        let Some(scroll) = me.inventory.get(item).map(Stack::single) else {
            return price;
        };
        let Some(reading) = &content.object(scroll.object).read else {
            return price;
        };
        let cast = (reading.scroll()).map(|s| Cast::of_scroll(me, &content, s));
        let cell = self.aimed_cell(by, at);
        let on = (self.state.actor_at(&self.state.current_level, cell)).map(|a| a.id);
        self.aside_if_far([Some(by), on], |w| {
            if !w.make_out_scroll(by, reading) {
                w.say_cannot_make_out(by, &scroll);
                return;
            }
            if reading.rework().is_some() && !matches!(at, ReadTarget::Item(_)) {
                w.learn_work(by, item, &scroll, events);
                return;
            }
            let own = by == w.state.player;
            let stacks = w.state.actors[&by].inventory.len();
            let kept = w.use_up(by, item);
            let last = w.state.actors[&by].inventory.len() < stacks;
            w.learn_by_use(by, &scroll, (msg::magic::READ_THE, msg::magic::READS));
            // The last of its stack is gone, and the stacks after it moved a place up. One read
            // on its own stack identifies nothing more: the read named it.
            let at = match at {
                ReadTarget::Item(on) if on == item => None,
                ReadTarget::Item(on) if on > item && last => Some(ReadTarget::Item(on - 1)),
                at => Some(at),
            };
            match (reading, &cast, at) {
                (&Reading::Cleanse(cleansing), ..) => {
                    w.restore(by, cleansing, events);
                }
                (&Reading::Rework(work), _, Some(ReadTarget::Item(on))) => w.rework(work, on),
                (_, Some(cast), Some(at)) => w.goes_off(cast, at, events),
                _ => {}
            }
            if own {
                if kept && w.state.death.is_none() {
                    w.say(msg::magic::WRITING_DOES_NOT_FADE);
                }
                w.died_undealt(Cause::Scroll(scroll.object));
            }
        });
        price
    }

    /// The player who sees creature `by` fail to make out `scroll` is told so; their own failure
    /// they were told ([`World::make_out_scroll`]).
    fn say_cannot_make_out(&mut self, by: ActorId, scroll: &Stack) {
        let who = self.seen_phrase(&self.state.actors[&by]);
        if let Some(who) = who.filter(|_| by != self.state.player) {
            let title = self.lore().title_phrase(scroll);
            let line = Msg::new(msg::magic::CANNOT_MAKE_OUT).role("who", who);
            self.say(line.role("what", title));
        }
    }

    /// Says that actor `by` used `item`, a scroll read, a wand or a rod zapped, by what the
    /// player knew it as ("You read the scroll labelled ZUNBAR."): in the first line if they did,
    /// else in the second, if they see it. That identifies its type, and if they did not know it,
    /// they are told ("It is a scroll of fireball.").
    pub(super) fn learn_by_use(
        &mut self,
        by: ActorId,
        item: &Stack,
        (own, others): (MessageId, MessageId),
    ) {
        let title = self.lore().title_phrase(item);
        let line = if by == self.state.player {
            Msg::new(own)
        } else if let Some(who) = self.seen_phrase(&self.state.actors[&by]) {
            Msg::new(others).role("who", who)
        } else {
            return;
        };
        self.say(line.role("what", title));
        if self.learn_scroll(item.object) {
            let what = Phrase::id(format!("object:{}", self.content.object(item.object).id));
            self.say(Msg::new(msg::magic::IT_IS).role("what", what.count(1)));
        }
    }

    /// Where a burst read from `from` at `at` goes off (module docs): the first cell on the
    /// line through `at` someone stands on, the last before an opaque cell, or `at`.
    pub(in crate::world) fn burst_center(&self, from: Pos, at: Pos, range: i32) -> Pos {
        let level = self.state.current();
        let mut center = from;
        let steps = from.chebyshev(at).clamp(0, range.max(0)) as usize;
        for cell in from.ray(at).take(steps) {
            // A frozen chunk of a world stops it as a wall does (§5.4).
            if level.is_opaque(&self.content, cell) || !level.in_focus(cell) {
                break;
            }
            center = cell;
            if cell == at || self.state.actor_at(level.id(), cell).is_some() {
                break;
            }
        }
        center
    }

    /// The cells a bolt read from `from` at `at` runs over: the line through `at` and on, after
    /// `from`, at most `length` cells, cut short before the first opaque cell.
    pub(in crate::world) fn bolt_line(&self, from: Pos, at: Pos, length: i32) -> Vec<Pos> {
        let level = self.state.current();
        // A frozen chunk of a world stops it as a wall does (`docs/design/continuous-world.md`
        // §5.4).
        (from.ray(at).take(length.max(1) as usize))
            .take_while(|&p| !level.is_opaque(&self.content, p) && level.in_focus(p))
            .collect()
    }

    /// Says what the reader's spell did, by what the player sees as it happens (their own blows
    /// are said at once, as their shots are): each blow on someone they see or themselves, and
    /// the deaths of those they saw; then any news it brought (a level gained). Its events go to
    /// presentation the same way: the spell's own, and the blows and deaths seen. The player's
    /// own death is said as the turn is perceived. `words` say the spell's blows ("the
    /// fireball burns"): a spell's ([`Words::of_spell`]), a birth sign's breath or Blaze
    /// (`sign_noun:<active>`), a damage type's (`damage_type:<id>`), a creature's breath or burst.
    pub(in crate::world) fn say_spell(
        &mut self,
        words: Words,
        made: Vec<Event>,
        events: &mut Vec<Event>,
    ) {
        let content = self.content.clone();
        let player = self.state.player;
        let noun = words.noun().clone();
        let mut said: Vec<Msg> = Vec::new();
        // Whom the last blow struck, as the player saw them (if they did).
        let mut seen: Option<(End, Arg)> = None;
        // Another's blows among them (the death throes of one it killed) were said with their own.
        let by = made.iter().find_map(|e| match *e {
            Event::Attacked { attacker, .. } => Some(attacker),
            _ => None,
        });
        for event in made {
            match event {
                Event::Attacked {
                    attacker,
                    target,
                    to,
                    strike,
                    caught,
                    ..
                } if Some(attacker) == by => {
                    let fallen = self.actor_or_fallen(target);
                    let def = fallen.map(|a| content.creature(a.creature));
                    let guard = Guard::of(fallen, &content);
                    let end = match def {
                        _ if target == player => End::You(self.you()),
                        Some(d) if self.sees_doer(target, to) => End::Seen(creature(d)),
                        _ => End::Unseen,
                    };
                    // How the spell found the one it struck at, in its words (`surprise.rs`).
                    let caught = crate::world::combat::surprise::caught_word(&content, caught);
                    let struck_at = end.clone().caught(caught);
                    let caster = End::Trap(noun.clone());
                    let kind = AttackKind::Spell;
                    said.extend(attack_message(
                        &caster, &struck_at, &words, kind, strike, &guard,
                    ));
                    seen = (!end.is_unseen()).then(|| {
                        (
                            end,
                            def.map_or_else(|| msg::combat::VERB_DIES.into(), |d| d.dies_arg()),
                        )
                    });
                    if seen.is_some() {
                        events.push(event);
                    }
                }
                // A force spell's shove (`spell_type.rs`), of the one it just struck.
                Event::ActorMoved { .. } => {
                    if let Some((end, _)) = &seen {
                        said.push(driven_message(end));
                    }
                    events.push(event);
                }
                // A force blast's (`spell_type.rs`).
                Event::DoorBroken { pos, .. } => {
                    if self.perception.is_visible(pos) {
                        said.push(msg::doors::CRASHES_OPEN.into());
                    }
                    events.push(event);
                }
                Event::Died { actor, .. } if !self.action.told.contains(&actor) => {
                    if let Some((end, dies)) = &seen {
                        said.push(death_message(end, dies.clone()));
                        self.action.told.push(actor);
                        events.push(event);
                    }
                }
                other => events.push(other),
            }
        }
        for text in said {
            self.say(text);
        }
        self.say_news();
    }

    /// What reading a scroll costs actor `by`: the `read` action's price, scaled by its
    /// talents (Scroll savant: half; the wizard's Scroll adept: half), never below a quarter
    /// (the `[read]` floor of `data/rules/tuning.toml`: both together), at least 1.
    pub(super) fn read_price(&self, by: ActorId) -> i64 {
        let price = self.price_of(by, ActionKind::Read);
        let mods = self.state.actors[&by].talent_mods(&self.content);
        match mods.magic.read_percent {
            0 => price,
            more => {
                let floor = self.content.tuning().read.least_percent;
                let percent = u32::try_from((100 + more).max(floor)).unwrap_or(0);
                percent_of(price, percent).max(1)
            }
        }
    }

    /// Takes one of stack `item` from actor `by`'s pack (the last empties it, and what was worn
    /// follows its letters); returns whether it was kept instead: with Scroll savant a read
    /// keeps its scroll by the talent's chance, one draw of the gameplay stream a read (none
    /// without it). The player's read marks Intelligence and the skills that mark on `read`
    /// (Decipher script).
    fn use_up(&mut self, by: ActorId, item: usize) -> bool {
        if by == self.state.player {
            self.train_stat(StatUse::Read);
            self.train(Use::Read);
        }
        let keep = (self.state.actors[&by].talent_mods(&self.content).magic).scroll_kept;
        let key = self.state.actors.key(by);
        if keep > 0 && draw!(self, "read/kept/{key}").chance(u32::from(keep)) {
            return true;
        }
        self.spend_one(by, Some(item));
        false
    }
}
