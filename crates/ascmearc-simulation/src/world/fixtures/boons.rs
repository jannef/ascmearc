//! What an outcome does for good: the hooks of the outcome fields `gift`, `level_lost`, `flaw`,
//! and `bargain` (`world/fixtures/outcome.rs` calls them).
//!
//! - **A bargain** ([`World::strike_bargain`]), an old altar's: a talent of the `bargain` tree,
//!   kept for life among [`Actor::boons`](crate::world::Actor). What it does is its talent effects,
//!   each read where the game decides the thing it changes; Death's debtor's rising is here
//!   ([`World::rise_indebted`]), and the Follower sets out as it is struck.
//! - **A spring's gift** ([`World::gift_stat`]): a random stat's score and potential rise
//!   by the roll, for good (a Toughness rise brings its hit points at once).
//! - **Unmade** ([`World::lose_level`]): experience to the start of the level below; the hit
//!   points and mana the lost level gave are taken back (never the last hit point), and its
//!   choices still due are dropped. Choices already made stay, so [`Progress::peak`] remembers
//!   the level: gained again, it gives its hit points and mana back but no choices and no stat
//!   checks.
//! - **Forsaken** ([`World::bestow_flaw`]): one of the flaw talents (a birth sign's `flaw`) the
//!   player lacks, drawn, given with what it hands out, recorded in `Actor::boons`, and held among
//!   the race's and the sign's gifts (`world/character/stars.rs`).
//!
//! The draws are from the gameplay stream.
//!
//! [`Progress::peak`]: crate::world::Progress

use crate::action::Event;
use crate::content::{Content, TalentDef, TalentEffect, TalentId};
use crate::dice::Dice;
use crate::lang::Msg;
use crate::msg;
use crate::rng::draw;
use crate::stats::Stat;
use crate::talent::{FortuneEffect, Taken};
use crate::time::Duration;
use crate::world::{Actor, ActorId, World, classes::class};

impl World {
    /// The player strikes `bargain`, a talent they do not hold (`World::may_befall`): theirs for
    /// life.
    pub(in crate::world) fn strike_bargain(&mut self, bargain: TalentId, events: &mut Vec<Event>) {
        let content = self.content.clone();
        let def = content.talents().get(bargain);
        self.bestow(self.state.player, &def.id, None);
        for effect in &def.effects {
            if let TalentEffect::Fortune(FortuneEffect::Pursued { creature, minutes }) = effect {
                self.sets_out(creature.id(), Duration::minutes(*minutes));
            }
        }
        let name = content.talent_phrase(bargain);
        self.say(Msg::new(msg::fixtures::BARGAIN_STRUCK).role("talent", name));
        self.shed_magic(events);
    }

    /// Death's debtor: the player, about to die, rises instead, and their maximum hit points are a
    /// share of what they were for good ([`VigourMods::indebted`]). Refused once 1 is all they have
    /// left. Bleeding stops, as at any rising. Whether they rose.
    ///
    /// [`VigourMods::indebted`]: crate::talent::VigourMods::indebted
    pub(in crate::world) fn rise_indebted(&mut self, events: &mut Vec<Event>) -> bool {
        let content = self.content.clone();
        let me = self.player_mut();
        if me.talent_mods(&content).vigour.death_debt.is_none() || me.max_hp() <= 1 {
            return false;
        }
        me.edit(&content).rare().deaths_owed += 1;
        me.hp = me.max_hp();
        self.say(msg::fixtures::RISE_INDEBTED);
        self.cure_by_magic(self.state.player, events);
        true
    }

    /// A random stat's score and potential rise by `dice`, for good.
    pub(super) fn gift_stat(&mut self, dice: Dice) {
        let content = self.content.clone();
        let mut rng = draw!(self, "boons/gift_stat/player");
        let stat = Stat::ALL[rng.index(Stat::ALL.len())];
        let points = dice.roll(&mut rng).max(1);
        let me = self.player_mut();
        let before = me.max_hp();
        me.edit(&content).stats.gift(stat, points);
        let grown = me.max_hp() - before;
        if grown > 0 {
            me.hp += grown;
        }
    }

    /// Unmade (module docs): the player loses a level, back to its start's experience below
    /// it. At level 1 the experience toward level 2 is lost. Whether anything was.
    pub fn lose_level(&mut self) -> bool {
        let content = self.content.clone();
        let rules = content.experience();
        let level = self.player_level();
        let factor = self.experience_factor();
        if level <= 1 {
            let had = self.state.experience > 0;
            self.state.experience = 0;
            return had;
        }
        let below = level - 1;
        let progress = &mut self.state.progress;
        progress.peak = progress.peak.max(level);
        progress.due.retain(|d| d.level < level);
        // What the level gave: its own hit points and mana, and the talents' growth.
        let mods = self.state.player().talent_mods(&content).clone();
        let mut hp = mods.vigour.hp_at(level) - mods.vigour.hp_at(below);
        if level <= rules.hp_level() {
            hp += self.level_hp(&content);
        }
        let mut mana = mods.magic.mana_at(level) - mods.magic.mana_at(below);
        if level <= rules.mana_level() {
            mana += self.level_mana(&content);
        }
        self.state.experience = rules.threshold_for(below, factor);
        let me = self.player_mut();
        me.edit(&content).hp_base = (me.hp_base - hp).max(1);
        me.edit(&content).mana_base = (me.mana_base - mana).max(0);
        let (max_hp, max_mana) = (me.max_hp(), me.max_mana());
        me.hp = me.hp.min(max_hp).max(1);
        me.mana = me.mana.min(max_mana).max(0);
        (self.action.news)
            .push(Msg::new(msg::fixtures::LEVEL_AGAIN).role("level", i64::from(below)));
        true
    }

    /// Forsaken: a flaw talent the player lacks, drawn, given for life. Whether one was;
    /// `found` first.
    pub(super) fn bestow_flaw(&mut self, found: impl FnOnce(&mut Self)) -> bool {
        let content = self.content.clone();
        let me = self.state.player();
        let mut flaws: Vec<String> = (content.talents().by_tree())
            .filter(|(_, def)| def.flaw && !me.rare().talents.has(&def.id))
            // A profane bane comes of a meal, never of an altar.
            .filter(|(id, _)| content.profane().gift(*id).is_none())
            .map(|(_, def)| def.id.clone())
            .collect();
        flaws.sort();
        if flaws.is_empty() {
            return false;
        }
        found(self);
        let id = flaws[draw!(self, "boons/flaw/player").index(flaws.len())].clone();
        self.bestow(self.state.player, &id, None);
        let flaw = content.talent_phrase(content.talents().id(&id).expect("a flaw"));
        self.say(Msg::new(msg::fixtures::BEAR_THE_MARK).role("talent", flaw));
        true
    }

    /// Talent `id` for `choice` is given to `actor` for life, with what it hands out, and kept
    /// among its boons (an altar's, a story's talent and flaw, `world/character/background.rs`; a
    /// template, `world/character/template.rs`): the player's granted talents are put back in
    /// grant order (`World::regrant`); a creature holds it as its own. A template whose `needs`
    /// the body lacks, or whose layer one held fills, is refused. Whether it was given.
    pub(in crate::world) fn bestow(
        &mut self,
        actor: ActorId,
        id: &str,
        choice: Option<&str>,
    ) -> bool {
        let content = self.content.clone();
        let Some(talent) = content.talents().id(id) else {
            return false;
        };
        let player = actor == self.state.player;
        // Taken for good by the ratfolk craving (`craving.rs`): never given again.
        if player && self.state.progress.stripped.contains(id) {
            return false;
        }
        if !self.may_bear(actor, talent) {
            return false;
        }
        self.replace_templates(actor, talent);
        let def = content.talents().get(talent);
        let level = u8::try_from(self.level_of(actor)).unwrap_or(u8::MAX);
        let Some(me) = self.state.actors.get_mut(&actor) else {
            return false;
        };
        me.hold_for_life(&content, def, choice, level);
        if player {
            // A flaw goes among the granted talents.
            self.regrant();
            self.take_up_skills(def.effects.iter().cloned());
        }
        self.train_skills(actor, &def.effects);
        self.template_taken(actor, talent);
        true
    }
}

impl Actor {
    /// Talent `def` for `choice`, held for life among its boons, with what it hands out at character
    /// level `level`: what [`World::bestow`] does to its bearer, and a creature made of a template
    /// comes with (`travel::make_creature`).
    pub(in crate::world) fn hold_for_life(
        &mut self,
        content: &Content,
        def: &TalentDef,
        choice: Option<&str>,
        level: u8,
    ) {
        self.take_talent(content, &def.id, choice);
        class::hand_out(content, self, def, level);
        self.rare_mut().boons.push(Taken {
            id: def.id.clone(),
            choice: choice.map(str::to_string),
        });
    }
}

#[cfg(test)]
#[path = "boons_tests.rs"]
mod tests;
