//! An old altar's great boons and banes (the design's §7.4, #407):
//! the hooks of the outcome fields `gift`, `wrath`, `levels`, `talent`, and `flaw`
//! (`world/fixtures/outcome.rs` calls them; the relic is `loot` with a `rarity` floor, the horde a
//! `summon`).
//!
//! - **Gift of the forgotten** ([`World::gift_stat`]): a random stat's score and potential rise
//!   by the roll, for good (a Toughness rise brings its hit points at once).
//! - **Wrath of the forgotten** ([`World::wrath_stat`]): a random stat's potential and score fall
//!   by the roll, for good, never below [`DRAIN_FLOOR`]; stat damage and hit points are kept
//!   within what is left.
//! - **Exalted** ([`World::gain_level`]): experience to the next level's threshold, exactly (no
//!   talent scales it), with all the level brings.
//! - **Unmade** ([`World::lose_level`]): experience to the start of the level below; the hit
//!   points and mana the lost level gave are taken back (never the last hit point), and its
//!   choices still due are dropped. Choices already made stay, so [`Progress::peak`] remembers
//!   the level: gained again, it gives its hit points and mana back but no choices and no stat
//!   checks.
//! - **Chosen** ([`World::bestow_talent`]): one of the talents the player may take now and does
//!   not hold (by id and choice, [`talent::offers`]), drawn, given with what it hands
//!   out, and recorded in [`Actor::boons`](crate::world::Actor): never a level's pick.
//! - **Forsaken** ([`World::bestow_flaw`]): one of the flaw talents (a birth sign's `flaw`) the
//!   player lacks, drawn, given likewise, and recorded in `Actor::boons`, which a restored run
//!   puts back beside the race's and the sign's gifts (`world/character/stars.rs`).
//!
//! Each returns whether it did anything (an outcome's `otherwise` line is said when none did)
//! and calls `found` first. The draws are from the gameplay stream.
//!
//! [`Progress::peak`]: crate::world::Progress
//! [`DRAIN_FLOOR`]: crate::stats::DRAIN_FLOOR

use crate::dice::Dice;
use crate::lang::Msg;
use crate::msg;
use crate::rng::draw;
use crate::stats::{DRAIN_FLOOR, Stat};
use crate::talent::{self, Taken};
use crate::world::{ActorId, World, classes::class};

impl World {
    /// Gift of the forgotten: a random stat's score and potential rise by `dice`, for good.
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

    /// Wrath of the forgotten: a random stat's potential and score fall by `dice`, for good,
    /// never below [`DRAIN_FLOOR`]. Whether anything fell.
    pub(super) fn wrath_stat(&mut self, dice: Dice) -> bool {
        let content = self.content.clone();
        let mut rng = draw!(self, "boons/wrath_stat/player");
        let stat = Stat::ALL[rng.index(Stat::ALL.len())];
        let points = u8::try_from(dice.roll(&mut rng).max(1)).unwrap_or(u8::MAX);
        let me = self.player_mut();
        let fell = me.edit(&content).stats.lessen(stat, points, DRAIN_FLOOR);
        let score = me.stats.score(stat);
        me.edit(&content).rare().damage.take(stat, 0, score);
        let id = self.state.player;
        self.keep_hp_within_max(id);
        fell
    }

    /// Exalted: the player gains the experience to the next level's threshold, and the level.
    /// Nothing at the highest level.
    pub(super) fn gain_level(&mut self) -> bool {
        let rules = self.content.experience();
        let level = self.player_level();
        if level >= rules.max_level() {
            return false;
        }
        let factor = self.experience_factor();
        let needed = rules
            .threshold_for(level + 1, factor)
            .saturating_sub(self.state.experience);
        self.add_xp(needed.max(1));
        true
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
        let mods = self.state.player().talent_mods(&content).into_owned();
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
        (self.news).push(Msg::new(msg::fixtures::LEVEL_AGAIN).role("level", i64::from(below)));
        true
    }

    /// Chosen: a talent the player may take now and does not hold, drawn, given for life.
    /// Whether one was; `found` first.
    pub(super) fn bestow_talent(&mut self, found: impl FnOnce(&mut Self)) -> bool {
        let content = self.content.clone();
        let me = self.state.player();
        let ways: Vec<(String, Option<String>)> = (talent::offers(&content, &self.candidate()))
            .into_iter()
            .flat_map(|(id, choices)| {
                let id = content.talents().get(id).id.clone();
                choices.into_iter().map(move |c| (id.clone(), c))
            })
            .filter(|(id, c)| !me.rare().talents.holds(id, c.as_deref()))
            .collect();
        if ways.is_empty() {
            return false;
        }
        found(self);
        let (id, choice) = ways[draw!(self, "boons/talent/player").index(ways.len())].clone();
        self.bestow(self.state.player, &id, choice.as_deref());
        let talent = content.talents().id(&id).expect("offered");
        let name = content.talent_arg(talent, choice.as_deref());
        self.say(Msg::new(msg::fixtures::GAIN_TALENT).role("talent", name));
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
    /// template, `world/character/template.rs`): the player's granted talents are put back in the
    /// order a restored run gives them; a creature holds it as its own. A template whose `needs`
    /// the body lacks, or that one held excludes, is refused. Whether it was given.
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
        me.take_talent(&content, id, choice);
        class::hand_out(&content, me, def, level);
        me.rare_mut().boons.push(Taken {
            id: id.to_string(),
            choice: choice.map(str::to_string),
        });
        if player {
            // Put in the order a restored run gives them (a flaw among the granted talents).
            let character = self.state.character.clone();
            let stripped = std::mem::take(&mut self.state.progress.stripped);
            let me = self.player_mut();
            let boons = std::mem::take(&mut me.rare_mut().boons);
            let slotted = me.slotted(&content);
            crate::world::character::stars::grant(
                &content,
                character.as_ref(),
                &boons,
                &stripped,
                (slotted, &mut me.edit(&content).rare().talents),
            );
            me.rare_mut().boons = boons;
            self.state.progress.stripped = stripped;
            self.take_up_skills(def.effects.iter().cloned());
        }
        self.train_skills(actor, &def.effects);
        self.template_taken(actor, talent);
        true
    }
}

#[cfg(test)]
#[path = "boons_tests.rs"]
mod tests;
