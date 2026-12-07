//! Experience: the player's XP total and level. Kills the player makes
//! with their own attacks (melee, shots, throws) are worth the creature type's XP scaled by the
//! difference in levels ([`Experience::kill_xp`](crate::content::Experience::kill_xp)); kills by
//! traps or by other creatures are worth nothing. The level follows from the total and the
//! character's experience factor (thresholds in `data/experience.toml`, times their race's
//! `experience`), so only the total is saved. Each level gained, up to the file's
//! `hp_level`, adds `max(1, race hp ÷ 2 + the Toughness modifier)` to the player's maximum hit
//! points and to their current ones, and each up to `mana_level` adds mana (`world/magic/mana.rs`).
//!
//! **Discovery** (`[discovery]`): the player's first kill of each creature type is worth the
//! type's XP once more, unscaled ("You learn something of kobolds."), and their first arrival on
//! a level `arrival` × its danger ([`Content::floor_danger`], read directly, never the depth;
//! #2086: "You gain 20 experience for finding your way here."); the level a run starts on, the
//! overworld, local areas, and every level without a danger (a town, a crypt) give none. Neither draws anything at
//! random. The creature types are remembered in [`Progress`]; a level is new when this arrival
//! made its state.

use crate::content::StatUse;
use crate::content::{Content, CreatureId, Factor, LevelKind, parse_local_area};
use crate::lang::Msg;
use crate::msg;
use crate::stats::Stat;
use crate::talent::TalentMods;
use crate::world::combat::fight;
use crate::world::{Due, Spent, World};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The player's progression beyond the XP total: what they
/// have discovered, and what their levels still ask them to choose. Left out of the saved state
/// while empty.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Progress {
    #[serde(default, skip_serializing_if = "Discovered::is_empty")]
    pub(crate) discovered: Discovered,
    /// The choices levels still ask for, the lowest level's first (`world/character/talent.rs`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) due: Vec<Due>,
    /// The highest level the player has lost (Unmade,
    /// `World::lose_level`): a level up to it, gained again, gives back its hit points and mana
    /// but not its choices, which were made the first time. 0: none lost.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub(crate) peak: u8,
    /// The highest danger of any place the player arrived on, as arrival paid for it
    /// ([`World::discover_level`]): the score's danger term (`perception/score.rs`). A
    /// player-scaled area's danger at arrival is kept here, since read again at the end it
    /// would follow the player's final level. 0: none.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub(crate) peak_danger: u32,
    /// The creature types (by id) of animal factions a Beast-friend has attacked, which stand
    /// toward them as their faction does again (`world/allies/beast_friend.rs`).
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub(crate) empathy_broken: BTreeSet<String>,
    /// What may happen once in a life and has (`risen`, the Phoenix's
    /// rising; `world/character/stars.rs`).
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub(crate) once: BTreeSet<String>,
    /// The unique creature types (by id) a population has brought, never again
    /// (`world/creatures/spawn.rs`).
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub(crate) uniques: BTreeSet<String>,
    /// The creature types (by id) with a first-sight line the player has seen, whose line was
    /// said (`world/creatures/first_sight.rs`).
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub(crate) sighted: BTreeSet<String>,
    /// The strain of the priest's prayers (`world/faith/pray.rs`), once they have prayed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) prayer: Option<crate::world::faith::pray::Strain>,
    /// How many times divine wrath has been rolled in the run (`world/faith/wrath.rs`): the
    /// count its draws are keyed by.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub(crate) wrath: u32,
    /// How often the player has broken each of the two laws (`world/character/laws.rs`).
    #[serde(default, skip_serializing_if = "super::laws::Broken::is_empty")]
    pub(crate) laws: super::laws::Broken,
    /// The talents (by id) the ratfolk craving has taken for good (`world/character/craving.rs`):
    /// never granted, picked, or given again.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub(crate) stripped: BTreeSet<String>,
    /// The player's oath kills, one running total across all their oaths (`world/character/oath.rs`).
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub(crate) oath_kills: u32,
    /// What each god thinks of the player, by faith (`world/faith/piety.rs`): an entry once a
    /// god has an opinion.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) piety: BTreeMap<crate::content::FaithId, crate::piety::Piety>,
    /// The player's last worship that counted, and how many counted that day
    /// (`world/faith/worship.rs`); `None` before the first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) worship: Option<crate::world::faith::worship::Worshipped>,
    /// The factions turned against the player for the rest of the run: an outraged town's
    /// (`world/people/town_outrage.rs`).
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub(crate) turned_factions: BTreeSet<crate::content::FactionId>,
}

impl Progress {
    pub fn is_empty(&self) -> bool {
        self.discovered.is_empty()
            && self.due.is_empty()
            && self.peak == 0
            && self.peak_danger == 0
            && self.empathy_broken.is_empty()
            && self.once.is_empty()
            && self.uniques.is_empty()
            && self.sighted.is_empty()
            && self.prayer.is_none()
            && self.laws.is_empty()
            && self.stripped.is_empty()
            && self.oath_kills == 0
            && self.piety.is_empty()
            && self.worship.is_none()
            && self.turned_factions.is_empty()
    }

    /// Whether `what` has happened, of what may happen once in a life.
    pub fn happened(&self, what: &str) -> bool {
        self.once.contains(what)
    }
}

fn is_zero(n: &u8) -> bool {
    *n == 0
}

fn is_zero_u32(n: &u32) -> bool {
    *n == 0
}

/// What the player has been rewarded for discovering.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Discovered {
    /// The creature types (by id) whose first kill has paid.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub(crate) kills: BTreeSet<String>,
}

impl Discovered {
    pub fn is_empty(&self) -> bool {
        self.kills.is_empty()
    }
}

impl World {
    /// The player's level, off the curve.
    pub fn player_level(&self) -> u8 {
        let factor = self.experience_factor();
        (self.content.experience()).level_for(self.state.experience, factor)
    }

    /// The player's experience total.
    pub fn player_xp(&self) -> u32 {
        self.state.experience
    }

    /// The player's experience factor: their race's (100 % without a character).
    pub(in crate::world) fn experience_factor(&self) -> Factor {
        let spec = self.state.character.as_ref().map(|c| &c.spec);
        Factor::of(&self.content, spec)
    }

    /// The player has killed a creature of type `creature` by their own attack: gains its XP,
    /// and its XP once more the first time they kill one of its type, and any levels that
    /// earns. The messages wait in `news` until the attack's own are said.
    #[cfg(test)]
    pub(in crate::world) fn earn_kill(&mut self, creature: CreatureId) {
        self.earn_kill_at(creature, 100);
    }

    /// [`World::earn_kill`] at `percent` of what the player's own blow would have paid (the
    /// first-kill bonus and the level scaling included): an ally's kill.
    pub(in crate::world) fn earn_kill_at(&mut self, creature: CreatureId, percent: u8) {
        let content = self.content.clone();
        let def = content.creature(creature);
        let rules = content.experience();
        let xp = def.kill_xp();
        let mut gain = rules.kill_xp(xp, def.level, self.player_level());
        let first = rules.first_kill_xp(xp);
        // A family (animated blades) is learnt of once, whichever member fell.
        let key = content.family_key(creature);
        let discovered = &mut self.state.progress.discovered.kills;
        if first > 0 && !discovered.contains(key) {
            discovered.insert(key.to_string());
            let what = fight::creature(def);
            (self.news).push(Msg::new(msg::character::LEARN_SOMETHING_OF).role("what", what));
            gain = gain.saturating_add(first);
            self.train_stat(StatUse::Discovered);
            self.discovered();
        }
        let gain = u32::try_from(u64::from(gain) * u64::from(percent) / 100).unwrap_or(u32::MAX);
        self.grant_xp(gain);
    }

    /// The player has arrived on level `id` for the first time: it is worth `arrival` × its
    /// danger for a player of their level ([`Content::floor_danger`]: still rising on an endless
    /// branch); a level without a danger, the overworld, and its local areas nothing. Said after
    /// the arrival's own messages, as the turn is perceived.
    pub(in crate::world) fn discover_level(&mut self, id: &str) {
        let overworld =
            self.state.levels.get(id).map(|l| l.record.kind) == Some(LevelKind::Overworld);
        if overworld || parse_local_area(id).is_some() {
            return;
        }
        let danger = self.content.floor_danger(id, self.player_level());
        // The score's danger reached (`perception/score.rs`): the danger as arrival read it.
        let peak = &mut self.state.progress.peak_danger;
        *peak = (*peak).max(danger);
        let gain = (self.content.experience()).arrival_xp(danger);
        if gain == 0 {
            return;
        }
        let xp = i64::from(gain);
        (self.news).push(Msg::new(msg::character::GAIN_XP_FOR_FINDING).role("xp", xp));
        self.train_stat(StatUse::Explored);
        self.discovered();
        self.grant_xp(gain);
    }

    /// The dev action `xp:N` ([`crate::action::Action::GrantXp`]): the player gains `xp`
    /// experience, and any levels that earns. Takes no time.
    pub(in crate::world) fn grant_xp_dev(&mut self, xp: u32) -> Spent {
        self.say(Msg::new(msg::character::GAIN_XP_DEV).role("xp", i64::from(xp)));
        self.grant_xp(xp);
        Spent::NoTime
    }

    /// The player gains `gain` experience (more by the talents that teach quicker: Good learner),
    /// and any levels that earns, each handing out what it brings ([`World::level_up`]).
    pub(in crate::world) fn grant_xp(&mut self, gain: u32) {
        let content = self.content.clone();
        if gain == 0 {
            return;
        }
        let percent = self.state.player().talent_mods(&content).growth.xp_percent;
        let gain = TalentMods::scaled(u64::from(gain), percent);
        let gain = u32::try_from(gain).unwrap_or(u32::MAX).max(1);
        self.add_xp(gain);
    }

    /// The player gains exactly `gain` experience, and any levels that earns (no talent
    /// scales it: [`World::grant_xp`] has).
    pub(in crate::world) fn add_xp(&mut self, gain: u32) {
        let before = self.player_level();
        self.state.experience = self.state.experience.saturating_add(gain);
        self.rise_from(before);
    }

    /// The player was at level `before` and their experience or their cap has changed: every
    /// level they have now reached beyond it comes, with its hit points (up to `hp_level`, each
    /// [`World::level_hp`]), its mana, its news, and what the level hands out
    /// ([`World::level_up`]). Nothing when they are still at `before`.
    pub(in crate::world) fn rise_from(&mut self, before: u8) {
        let content = self.content.clone();
        let rules = content.experience();
        let after = self.player_level();
        if after <= before {
            return;
        }
        let hp: i32 = (before + 1..=after)
            .filter(|&l| l <= rules.hp_level())
            .map(|_| self.level_hp(&content))
            .sum();
        if let Some(player) = self.state.actors.get_mut(&self.state.player) {
            player.hp_base += hp;
            player.hp += hp;
        }
        self.level_up_mana(before, after);
        self.news.push(msg::character::FEEL_MORE_EXPERIENCED.into());
        let level = i64::from(after);
        (self.news).push(Msg::new(msg::character::WELCOME_TO_LEVEL).role("level", level));
        self.level_up(before, after);
        self.grow_stipend(before, after);
        self.restock_shops();
    }

    /// What a level adds to the player's hit points: half the hit points of their race (the
    /// scenario's `hp` without a character; a class adds none, #2807) plus the Toughness
    /// modifier, at least 1.
    pub(in crate::world) fn level_hp(&self, content: &Content) -> i32 {
        let race_hp = match &self.state.character {
            Some(c) => c.table(content).map_or(0, |race| race.hp),
            None => content
                .scenario(&self.state.scenario)
                .map_or(0, |s| i32::from(s.hp)),
        };
        // Toughness as what the player wears raises it, but not as a status effect lowers it:
        // the penalty passes, these hit points stay.
        let toughness = (self.state.player().raised_stats(content)).modifier(Stat::Toughness);
        (race_hp / 2 + toughness).max(1)
    }

    /// Says what the player's kills earned them, after the attack's own messages, then the
    /// notes the action earned (an alignment band crossed), which do not stop a rest.
    pub(in crate::world) fn say_news(&mut self) {
        for text in std::mem::take(&mut self.news) {
            self.say(text);
        }
        // In a free blow the news is held for after that turn's reports, and so are the notes.
        if self.held.is_none() {
            for text in std::mem::take(&mut self.notes) {
                self.note(text);
            }
        }
    }
}
