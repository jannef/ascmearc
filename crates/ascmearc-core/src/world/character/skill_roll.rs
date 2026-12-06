//! Skill rolls at level-up: every level gives the player a number
//! of rolls ([`roll_count`]: everyone's base (`[rolls] base`), the race's, one more for every `intelligence_every`
//! points of Intelligence from `intelligence_from`, and the talents'), kept in the level's `Due`
//! until spent. Each is spent with `advance:SKILL` ([`crate::action::Action::Advance`]) on a
//! trained skill of the player's choice, any number on one skill: the dice are [`skill_roll`]'s,
//! the die the skill's training marks set on the ladder (`[ladder]` in `data/skills.toml`), one
//! step up for a skill the class is known for, and the roll adds 1 for any other skill the class
//! trains or a skill the race trains. Half the marks are spent by the roll, so the next roll on
//! the same skill is smaller: the shrinking dice are the only brake. Rolls draw from the
//! `levels` stream, never the gameplay stream, and only when the player chooses the skill.
//!
//! A skill also rolls by itself, mid-game, when its marks reach `[rolls] auto_at`
//! ([`World::mark_skill`], where every mark is added): the same roll, on the same stream, with
//! the same words, and in addition to the level's rolls (#1328).
//!
//! Weapon skills and styles grow the same way (#2840, [`SkillRef::Weapon`]): a level's roll may
//! be spent on one the player holds (`advance:long_blades`), and one whose marks reach its own
//! `auto_at` (a curve over its value, `data/weapon_skills.toml`) rolls by itself
//! ([`World::mark_weapon`], where every weapon mark is added; a first mark adds the skill at
//! value 1). The ladder's marks are read in percent of the skill's `auto_at`, a step up for a
//! weapon the class is `known_for`, +1 for one the class or the race starts in, and its value
//! gains the result divided by the weapon table's `gain`.
//!
//! The level-up screen shows both (the owner, 2026-10-27: numbers on that screen): each skill's
//! dice and what set them, and where the level's rolls came from. [`roll_count`] and
//! [`skill_roll`] are the one place each is computed, for the rule and the screen alike. The
//! message is still words: "Your stealth improves.", never the number rolled.
//!
//! A level whose player is trained in nothing (a scenario without a character) gives no rolls:
//! nothing could be rolled on.

use crate::character::Character;
use crate::content::{Content, WeaponSkillId};
use crate::dice::Dice;
use crate::lang::{Arg, Msg};
use crate::msg;
use crate::rng::Rng;
use crate::skills::{Effect, SkillId, Trained};
use crate::stats::Stat;
use crate::world::{Actor, Spent, World, class_school};

/// Where a level's skill rolls come from ([`roll_count`]): what the level-up screen names.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RollCount {
    /// Everyone's base rolls (`[rolls] base` in `data/skills.toml`): the same for every
    /// class (#2807).
    pub base: u8,
    /// The race's `rolls`.
    pub race: u8,
    /// Intelligence's: one from `intelligence_from`, one more every `intelligence_every` points.
    pub intelligence: u8,
    /// The talents' (Quick learner).
    pub talents: u8,
}

impl RollCount {
    /// The rolls a level gives.
    pub fn total(&self) -> u8 {
        (self.base)
            .saturating_add(self.race)
            .saturating_add(self.intelligence)
            .saturating_add(self.talents)
    }
}

/// The skill rolls a level gives `player` (of `character`): everyone's base, their race's, Intelligence's (the
/// score as the character screen shows it without status effects), and their talents' (Quick
/// learner); none while they are trained in no skill.
pub fn roll_count(content: &Content, player: &Actor, character: Option<&Character>) -> RollCount {
    if player.skills.is_empty() {
        return RollCount::default();
    }
    let (base, race) = match character {
        Some(c) => (
            content.skill_rolls().base,
            c.table(content).map_or(0, |race| race.rolls),
        ),
        None => (0, 0),
    };
    let score = player.raised_stats(content).score(Stat::Intelligence);
    RollCount {
        base,
        race,
        intelligence: content.skill_rolls().for_intelligence(score),
        talents: u8::try_from(player.talent_mods(content).growth.skill_rolls.max(0)).unwrap_or(0),
    }
}

/// Why a roll on a skill adds 1 ([`SkillRoll::bonus`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RollBonus {
    /// The class trains the skill (one it is not known for).
    Class,
    /// The race trains it.
    Race,
}

/// A skill a roll is made on: a regular skill or a weapon skill or style (#2840), the one
/// path of both ([`skill_roll`], `World::roll_skill`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkillRef {
    Skill(SkillId),
    Weapon(WeaponSkillId),
}

/// A level-up roll on a trained skill ([`skill_roll`]): the dice and what set them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SkillRoll {
    /// The skill's training marks.
    pub marks: u32,
    /// The die the marks set on the ladder.
    pub practice: Dice,
    /// Whether the class is known for the skill, or it is a trade of the player's (the Crafts
    /// talents): one step up the ladder, never two.
    pub known: bool,
    /// Whether the step is the trade's alone (the class is not known for the skill).
    pub trade: bool,
    /// The die rolled: `practice`, a step up when `known`.
    pub die: Dice,
    /// Why the roll adds 1, if it does.
    pub bonus: Option<RollBonus>,
    /// What the result is divided by at the skill's value, rounded up (`gain`; 1: whole).
    pub divisor: u16,
    /// The value that divisor starts from (0 when whole).
    pub divided_from: u16,
}

impl SkillRoll {
    /// The dice rolled, the bonus added (before any halving).
    pub fn dice(&self) -> Dice {
        self.die.plus(i32::from(self.bonus.is_some()))
    }
}

/// The level-up roll on `skill`, trained as `trained`, of a player of `character` whose trades
/// are `trades` (`CraftMods::trades`): the die the skill's marks set on the ladder (in percent of
/// its `auto_at`), one step up for a skill the class is known for or a trade (the step is one,
/// whatever gives it), +1 for any other skill the class trains or a skill the race trains or a
/// held talent teaches (`taught`, `GrowthMods::trains`: the half-elf template's Spot; for a
/// weapon skill or style, one either starts in), divided by its `gain` at its value. `school` is
/// the school the class trains by its raced row ([`crate::world::class_school`], #3113), a skill
/// the class trains like its own.
pub fn skill_roll(
    content: &Content,
    character: Option<&Character>,
    (trades, taught, school): (&[SkillId], &[SkillId], Option<SkillId>),
    skill: SkillRef,
    trained: Trained,
) -> SkillRoll {
    let class = character.and_then(|c| c.spec.class(content).ok());
    let race = character.and_then(|c| c.table(content));
    let rules = content.skill_rolls();
    let (classes, trade, trains, racial, auto_at, gain) = match skill {
        SkillRef::Skill(id) => {
            let classes = class.is_some_and(|c| c.is_known_for(id));
            (
                classes,
                !classes && trades.contains(&id),
                class.is_some_and(|c| c.trains(id)) || school == Some(id),
                race.is_some_and(|r| r.teaches(id)) || taught.contains(&id),
                rules.auto_at,
                &rules.gain,
            )
        }
        SkillRef::Weapon(id) => {
            let table = content.weapon_skills();
            (
                class.is_some_and(|c| c.is_known_for_weapon(id)),
                false,
                class.is_some_and(|c| c.starts_in(id)),
                race.is_some_and(|r| r.starts_in(id)),
                table.auto_at(id, trained.value),
                table.gain(),
            )
        }
    };
    let known = classes || trade;
    let trains = trains && !classes;
    let bonus = match (trains, racial) {
        (true, _) => Some(RollBonus::Class),
        (false, true) => Some(RollBonus::Race),
        (false, false) => None,
    };
    let ladder = content.ladder();
    let step = ladder.step_of(trained.marks, auto_at);
    SkillRoll {
        marks: trained.marks,
        practice: ladder.die(step),
        known,
        trade,
        die: ladder.die(step + usize::from(known)),
        bonus,
        divisor: gain.divisor(trained.value),
        divided_from: gain.from(trained.value),
    }
}

impl World {
    /// The skill rolls a level gives the player ([`roll_count`]).
    pub(super) fn level_rolls(&self) -> u8 {
        let character = self.state.character.as_ref();
        roll_count(&self.content, self.state.player(), character).total()
    }

    /// `advance:SKILL` ([`crate::action::Action::Advance`]): one of the level's skill rolls on
    /// trained skill `skill`, a regular skill or a weapon skill or style the player holds
    /// (#2840), if a roll is due; else why not, and nothing changes. Takes no time.
    pub(in crate::world) fn advance_skill(&mut self, skill: &str) -> Spent {
        let content = self.content.clone();
        let named = (content.skill_id(skill).map(SkillRef::Skill))
            .or_else(|| (content.weapon_skills().id(skill)).map(SkillRef::Weapon));
        let Some(id) = named else {
            self.say(Msg::new(msg::character::NO_SKILL).role("id", Arg::id(skill)));
            return Spent::Nothing;
        };
        let Some(at) = (self.state.progress.due.iter()).position(|d| d.rolls > 0) else {
            self.say(msg::character::NO_SKILL_ROLLS);
            return Spent::Nothing;
        };
        let Some(trained) = self.trained(id) else {
            let skill = match id {
                SkillRef::Skill(id) => content.skill_phrase(id),
                SkillRef::Weapon(id) => content.weapon_skill_phrase(id),
            };
            self.say(Msg::new(msg::character::NOT_TRAINED_IN).role("skill", skill));
            return Spent::Nothing;
        };
        self.roll_skill(id, trained);
        // A weapon skill's words wait in the news (`World::ranks_news`): said now.
        self.say_news();
        let due = &mut self.state.progress.due[at];
        due.rolls -= 1;
        if due.is_spent() {
            self.state.progress.due.remove(at);
        }
        self.settle_due();
        Spent::NoTime
    }

    /// The player's skill `id` as trained, if they hold it (a weapon skill at 1 or more).
    fn trained(&self, id: SkillRef) -> Option<Trained> {
        let me = self.state.player();
        match id {
            SkillRef::Skill(id) => me.skills.get(id),
            SkillRef::Weapon(id) => me.weapon_skills.holds(id).then(|| me.weapon_skills.get(id)),
        }
    }

    /// One skill roll on the player's skill `id`, trained as `trained`: [`skill_roll`]'s dice
    /// on the `levels` stream, the value grown and the marks spent ([`crate::skills::Trained::grow`]),
    /// and the words, never the number: a regular skill's said at once, a weapon skill's with
    /// the weapon abilities its value teaches put in the news ([`World::ranks_news`]). The one
    /// path of a level-up roll and an automatic one.
    fn roll_skill(&mut self, id: SkillRef, trained: Trained) {
        let content = self.content.clone();
        let mods = self.state.player().talent_mods(&content);
        let (trades, taught) = (mods.craft.trades.clone(), mods.growth.trains.clone());
        let character = self.state.character.as_ref();
        let school = character.and_then(|c| class_school(&content, c, self.state.player()));
        let roll = skill_roll(&content, character, (&trades, &taught, school), id, trained);
        let seed = self.state.seed;
        let rng = (self.state.levels_rng).get_or_insert_with(|| Rng::levels(seed));
        let rolled = roll.dice().roll(rng);
        match id {
            SkillRef::Skill(id) => {
                self.player_mut()
                    .skills
                    .roll(id, rolled, content.skill_rolls());
                let name = content.skill_phrase(id);
                self.say(Msg::new(msg::character::SKILL_IMPROVES).role("skill", name));
            }
            SkillRef::Weapon(id) => {
                let before = self.state.player().weapon_abilities(&content);
                let gain = content.weapon_skills().gain();
                (self.player_mut().weapon_skills).roll(id, rolled, gain, content.skill_rolls());
                self.ranks_news(id, &before);
            }
        }
    }

    /// `by` training marks for the player's skill `id`, if trained: the one place marks are
    /// added (`World::train`, and any other gift of marks), counted by the race's
    /// `skill_marks_percent` (`World::counted_marks`: humans' and half-orcs' 125, a mark
    /// counting twice one time in four), with a school's skill its talents' `school_marks`
    /// percent added (Arcane training). A skill whose marks reach `[rolls]
    /// auto_at` rolls at once, by itself ([`crate::skills::RollRules::auto_at`]), the same
    /// roll a level-up's
    /// would be, and again while its spent marks are still at the threshold. Whatever level-up
    /// is due, its rolls are untouched. Returns whether the skill was trained.
    pub(in crate::world) fn mark_skill(&mut self, id: SkillId, by: u32) -> bool {
        if self.state.player().skills.get(id).is_none() {
            return false;
        }
        let content = self.content.clone();
        let race = self.player_race().map_or(100, |r| r.skill_marks_percent);
        let percent = match (content.skill(id).benefits.iter()).any(|b| b.effect == Effect::School)
        {
            true => {
                let more = self
                    .state
                    .player()
                    .talent_mods(&content)
                    .growth
                    .school_marks;
                u16::try_from((i32::from(race) + more).max(0)).unwrap_or(u16::MAX)
            }
            false => race,
        };
        let by = self.counted_marks(percent, by);
        self.player_mut().skills.add_marks(id, by);
        let rules = content.skill_rolls();
        while let Some(trained) = self.state.player().skills.get(id) {
            if rules.auto_at == 0
                || trained.marks < rules.auto_at
                || rules.spent(trained.marks) == 0
            {
                break;
            }
            self.roll_skill(SkillRef::Skill(id), trained);
        }
        true
    }

    /// `by` marks for the player's weapon skill or style `id`: the one place weapon marks are
    /// added (`World::practise_at`, a background story's gift). One not held is added at value 1
    /// with them (#2840). A skill whose marks reach its `auto_at` (a curve over its value) rolls
    /// at once, by itself, the roll a level-up's would be ([`World::roll_skill`]), and again
    /// while its spent marks are still at it. The race's `skill_marks_percent` does not count
    /// here. Returns whether it rolled.
    pub(in crate::world) fn mark_weapon(&mut self, id: WeaponSkillId, by: u32) -> bool {
        self.player_mut().weapon_skills.add_marks(id, by);
        let content = self.content.clone();
        let (table, rules) = (content.weapon_skills(), content.skill_rolls());
        let mut rolled = false;
        loop {
            let trained = self.state.player().weapon_skills.get(id);
            if trained.marks < table.auto_at(id, trained.value) || rules.spent(trained.marks) == 0 {
                return rolled;
            }
            self.roll_skill(SkillRef::Weapon(id), trained);
            rolled = true;
        }
    }

    /// The dev action `levelup:auto`'s part for skill rolls: every roll due on the player's
    /// first trained skill, in skill order.
    pub(in crate::world) fn advance_auto(&mut self) {
        let content = self.content.clone();
        while self.state.progress.due.iter().any(|d| d.rolls > 0) {
            let Some((first, _)) = self.state.player().skills.iter().next() else {
                break;
            };
            let id = content.skill(first).id.clone();
            if self.advance_skill(&id) == Spent::Nothing {
                break;
            }
        }
    }
}
