//! Skill rolls at level-up: every level gives the player a number
//! of rolls ([`roll_count`]: everyone's base (`[rolls] base`), the race's, one more for every `intelligence_every`
//! points of Intelligence from `intelligence_from`, and the talents'), kept in the level's `Due`
//! until spent. Each is spent with `advance:SKILL` ([`crate::action::Action::Advance`]) on a
//! trained skill of the player's choice, any number on one skill: the dice are [`skill_roll`]'s,
//! the die its marks, as they count at its value, set on the ladder (`[ladder]` in `data/skills.toml`). Half the marks are spent by the roll, so the next roll on
//! the same skill is smaller. Rolls draw from the `levels` stream, never the gameplay stream, and
//! only when the player chooses the skill.
//!
//! **The cap** ([`crate::skills::RollRules::most`]) is one for all of them: what stands there takes
//! no roll ([`Actor::raisable`]), and rolls nothing can take are passed over
//! ([`World::settle_due`]).
//!
//! **Diminishing returns** have one rule, the same for every skill, weapon skill, style, and
//! spell: every so many points of value halve what the marks count for
//! ([`crate::skills::RollRules::counted`], `[rolls] halving`); with no marks a roll adds
//! exactly 1. How fast a skill grows against another is set by how it gathers its marks alone,
//! never here. What differs is the character: their **affinity** for the skill ([`affinity`]), which
//! puts the halvings further apart, or closer.
//!
//! No skill rolls by itself: marks gather to 255 ([`crate::skills::MOST_MARKS`]) and
//! stay there until a spent roll drains them ([`World::mark_skill`], where every mark is added).
//!
//! Weapon skills and styles grow the same way ([`SkillRef::Weapon`]): a level's roll may
//! be spent on one the player holds (`advance:long_blades`), its marks on the same scale and
//! the same ladder ([`World::mark_weapon`], where every weapon mark is added; a first mark adds
//! the skill at value 1).
//!
//! Spells grow the same way ([`SkillRef::Spell`]): a level's roll may be spent on a spell
//! the player knows (`advance:fireball`), its marks on the same scale and the same ladder
//! ([`World::mark_spell`]), with the affinity of its school, up to the cap. A deepening
//! made (`world/magic/learn.rs`) gives the spell one free roll at once, the same roll
//! ([`World::roll_skill`]), no roll of the level's spent.
//!
//! The level-up screen shows all three (the owner, 2026-10-27: numbers on that screen): each skill's
//! dice and what set them, and where the level's rolls came from. [`roll_count`] and
//! [`skill_roll`] are the one place each is computed, for the rule and the screen alike. The
//! message is still words: "Your stealth improves.", never the number rolled.
//!
//! A level whose player is trained in nothing (a scenario without a character) gives no rolls:
//! nothing could be rolled on.

use crate::character::Character;
use crate::content::{AFFINITY, Content, SkillRef, SpellId, WeaponSkillId};
use crate::dice::Dice;
use crate::lang::{Arg, Msg};
use crate::msg;
use crate::rng::Rng;
use crate::skills::{SkillId, Trained};
use crate::stats::Stat;
use crate::talent::TalentMods;
use crate::world::{Actor, Spent, World};

/// Where a level's skill rolls come from ([`roll_count`]): what the level-up screen names.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RollCount {
    /// Everyone's base rolls (`[rolls] base` in `data/skills.toml`): the same for every
    /// class.
    pub base: u8,
    /// The race's `rolls`.
    pub race: u8,
    /// Intelligence's: one from `intelligence_from`, one more every `intelligence_every` points.
    pub intelligence: u8,
    /// The talents' (Quick learner).
    pub talents: u8,
}

impl RollCount {
    /// What a level gives `actor`: everyone's base, their people's, Intelligence's (the score as
    /// the character screen shows it without status effects), and their talents' (Quick learner).
    pub(super) fn of(content: &Content, actor: &Actor) -> Self {
        let rules = content.skill_rolls();
        let talents = actor.talent_mods(content).growth.skill_rolls;
        Self {
            base: rules.base,
            race: actor.own_people(content).rolls,
            intelligence: rules.for_intelligence(actor.raised_stats().score(Stat::Intelligence)),
            talents: u8::try_from(talents.max(0)).unwrap_or(0),
        }
    }

    /// The rolls a level gives.
    pub fn total(&self) -> u8 {
        (self.base)
            .saturating_add(self.race)
            .saturating_add(self.intelligence)
            .saturating_add(self.talents)
    }
}

/// The skill rolls a level gives `player` ([`RollCount::of`]); none while they are trained in no
/// skill.
pub fn roll_count(content: &Content, player: &Actor) -> RollCount {
    match player.skills.is_empty() {
        true => RollCount::default(),
        false => RollCount::of(content, player),
    }
}

/// How easily a character learns a skill ([`affinity`]), by what gives it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Affinity {
    pub class: i32,
    /// The race's, with a template's teaching.
    pub race: i32,
    /// The birth sign's, of the animal and the element.
    pub sign: i32,
}

impl Affinity {
    /// The parts' sum, held within [`AFFINITY`].
    pub fn total(&self) -> i32 {
        (self.sum()).clamp(*AFFINITY.start(), *AFFINITY.end())
    }

    /// The parts' sum, before it is held.
    pub fn sum(&self) -> i32 {
        self.class + self.race + self.sign
    }
}

/// How easily `player` of `character` with talents `mods` learns `skill`: the affinities of
/// their class (a creature's calling), race, and birth sign, and what a template teaches.
pub fn affinity(
    content: &Content,
    (player, character): (&Actor, Option<&Character>),
    mods: &TalentMods,
    skill: SkillRef,
) -> Affinity {
    let class = (character.and_then(|c| c.spec.class(content).ok()))
        .or_else(|| content.calling_of(content.creature(player.true_type())));
    let race = player.own_people(content);
    let sign = character.and_then(|c| content.horoscope().parts(c.sign.as_ref()?));
    let rules = content.skill_rolls();
    let given = |skills: &[SkillId], by: i32| match skill {
        SkillRef::Skill(id) if skills.contains(&id) => by,
        _ => 0,
    };
    Affinity {
        class: class.map_or(0, |c| c.affinity.of(content, skill)),
        race: race.affinity.of(content, skill) + given(&mods.growth.trains, rules.taught),
        sign: sign.map_or(0, |(animal, element)| {
            animal.affinity.of(content, skill) + element.affinity.of(content, skill)
        }),
    }
}

/// A level-up roll on a trained skill ([`skill_roll`]): the dice and what set them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SkillRoll {
    /// The skill's training marks.
    pub marks: u8,
    /// What they count for at the skill's value ([`crate::skills::RollRules::counted`]).
    pub counted: u8,
    pub affinity: Affinity,
    /// The die `counted` sets on the ladder; a plain 1 with no marks.
    pub dice: Dice,
}

/// The level-up roll on a skill trained as `trained` that its player learns by `affinity`: the
/// die its marks, as they count at its value, set on the ladder, or exactly 1 with none.
pub fn skill_roll(content: &Content, affinity: Affinity, trained: Trained) -> SkillRoll {
    let counted = (content.skill_rolls()).counted(trained.marks, trained.value, affinity.total());
    let ladder = content.ladder();
    SkillRoll {
        marks: trained.marks,
        counted,
        affinity,
        dice: match counted {
            0 => Dice::fixed(1),
            _ => ladder.die(ladder.step(counted)),
        },
    }
}

impl Actor {
    /// What a level-up roll may go to: its skills, then its weapon skills and styles, then its
    /// spells, those below the cap.
    pub fn raisable<'a>(&'a self, content: &'a Content) -> impl Iterator<Item = SkillRef> + 'a {
        let most = content.skill_rolls().most;
        let skills = (self.skills.iter()).map(|(id, t)| (SkillRef::Skill(id), t));
        let weapons = (self.weapon_skills.trained()).map(|(id, t)| (SkillRef::Weapon(id), t));
        let spells = (self.spells_known(content))
            .filter_map(|id| Some((SkillRef::Spell(id), self.spell_value(content, id)?)));
        (skills.chain(weapons).chain(spells))
            .filter(move |(_, t)| t.value < most)
            .map(|(id, _)| id)
    }
}

impl World {
    /// The skill rolls a level gives the player ([`roll_count`]).
    pub(super) fn level_rolls(&self) -> u8 {
        roll_count(&self.content, self.state.player()).total()
    }

    /// `advance:SKILL` ([`crate::action::Action::Advance`]): one of the level's skill rolls on
    /// trained skill `skill`, a regular skill, a weapon skill or style the player
    /// holds, or a spell they know, below the cap, if a roll is due; else why
    /// not, and nothing changes. Takes no time.
    pub(in crate::world) fn advance_skill(&mut self, skill: &str) -> Spent {
        let content = self.content.clone();
        let named = (content.skill_id(skill).map(SkillRef::Skill))
            .or_else(|| (content.weapon_skills().id(skill)).map(SkillRef::Weapon))
            .or_else(|| content.spell_id(skill).map(SkillRef::Spell));
        let Some(id) = named else {
            return self.refuse(Msg::new(msg::character::NO_SKILL).role("id", Arg::id(skill)));
        };
        let Some(at) = (self.state.progress.due.iter()).position(|d| d.rolls > 0) else {
            return self.refuse(msg::character::NO_SKILL_ROLLS);
        };
        let name = || match id {
            SkillRef::Skill(id) => content.skill_phrase(id),
            SkillRef::Weapon(id) => content.weapon_skill_phrase(id),
            SkillRef::Spell(id) => content.spell_phrase(content.spell(id)),
        };
        let Some(trained) = self.trained(id) else {
            return self.refuse(Msg::new(msg::character::NOT_TRAINED_IN).role("skill", name()));
        };
        if trained.value >= content.skill_rolls().most {
            return self.refuse(match id {
                SkillRef::Spell(_) => Msg::new(msg::magic::KNOW_ALL_OF).role("spell", name()),
                _ => Msg::new(msg::character::SKILL_AT_CAP).role("skill", name()),
            });
        }
        self.roll_skill(id, trained);
        let due = &mut self.state.progress.due[at];
        due.rolls -= 1;
        if due.is_spent() {
            self.state.progress.due.remove(at);
        }
        self.settle_due();
        // A weapon skill's words wait in the news (`World::ranks_news`), and those of rolls
        // passed over: said now.
        self.say_news();
        Spent::NoTime
    }

    /// The player's skill `id` as trained, if they hold it (a weapon skill at 1 or more, a
    /// spell they know).
    fn trained(&self, id: SkillRef) -> Option<Trained> {
        let me = self.state.player();
        match id {
            SkillRef::Skill(id) => me.skills.get(id),
            SkillRef::Weapon(id) => me.weapon_skills.holds(id).then(|| me.weapon_skills.get(id)),
            SkillRef::Spell(id) => me.spell_value(&self.content, id),
        }
    }

    /// One skill roll on the player's skill `id`, trained as `trained`: [`skill_roll`]'s dice
    /// on the `levels` stream, the value grown and the marks spent ([`crate::skills::Trained::grow`]),
    /// and the words, never the number: a regular skill's said at once, a weapon skill's with
    /// the weapon abilities its value teaches put in the news ([`World::ranks_news`]). The one
    /// path of a level-up roll, and of the free roll a deepening gives a spell
    /// (`world/magic/learn.rs`).
    pub(in crate::world) fn roll_skill(&mut self, id: SkillRef, trained: Trained) {
        let content = self.content.clone();
        let mods = self.state.player().talent_mods(&content);
        let affinity = affinity(
            &content,
            (self.state.player(), self.state.character.as_ref()),
            mods,
            id,
        );
        let roll = skill_roll(&content, affinity, trained);
        let seed = self.state.seed;
        let rng = (self.state.levels_rng).get_or_insert_with(|| Rng::levels(seed));
        let rolled = roll.dice.roll(rng);
        match id {
            SkillRef::Skill(id) => {
                self.player_mut()
                    .edit(&content)
                    .skills
                    .roll(id, rolled, content.skill_rolls());
                let name = content.skill_phrase(id);
                self.say(Msg::new(msg::character::SKILL_IMPROVES).role("skill", name));
            }
            SkillRef::Weapon(id) => {
                let before = self.state.player().weapon_abilities(&content);
                (self.player_mut().weapon_skills).roll(id, rolled, content.skill_rolls());
                self.ranks_news(id, &before);
            }
            SkillRef::Spell(spell) => {
                let mut grown = trained;
                grown.grow(rolled, content.skill_rolls());
                self.player_mut().set_spell(spell, grown);
                let name = content.spell_phrase(content.spell(spell));
                self.say(Msg::new(msg::magic::SPELL_IMPROVES).role("spell", name));
            }
        }
    }

    /// `by` training marks for the player's skill `id`, if trained: the one place marks are
    /// added (`World::train`, and any other gift of marks). The marks stop at 255
    /// ([`crate::skills::MOST_MARKS`]); nothing rolls by itself. Returns whether the skill was
    /// trained.
    pub(in crate::world) fn mark_skill(&mut self, id: SkillId, by: u32) -> bool {
        if self.state.player().skills.get(id).is_none() {
            return false;
        }
        let content = self.content.clone();
        self.player_mut().edit(&content).skills.add_marks(id, by)
    }

    /// `by` training marks for the player's spell `spell`, if they know it, stopping at 255. A
    /// class's spell never trained gains its entry, at value 10.
    pub(in crate::world) fn mark_spell(&mut self, spell: SpellId, by: u32) {
        let content = self.content.clone();
        let Some(mut known) = self.state.player().spell_value(&content, spell) else {
            return;
        };
        if by > 0 {
            known.add_marks(by);
            self.player_mut().set_spell(spell, known);
        }
    }

    /// `by` marks for the player's weapon skill or style `id`: the one place weapon marks are
    /// added (`World::practise_at`, a background story's gift). One not held is added at value 1
    /// with them. The marks stop at 255 ([`crate::skills::MOST_MARKS`]); nothing rolls
    /// by itself.
    pub(in crate::world) fn mark_weapon(&mut self, id: WeaponSkillId, by: u32) {
        self.player_mut().weapon_skills.add_marks(id, by);
    }

    /// The dev action `levelup:auto`'s part for skill rolls: every roll due on the player's
    /// first trained skill a roll may go to ([`Actor::raisable`]).
    pub(in crate::world) fn advance_auto(&mut self) {
        let content = self.content.clone();
        while self.state.progress.due.iter().any(|d| d.rolls > 0) {
            let id = match self.state.player().raisable(&content).next() {
                Some(SkillRef::Skill(id)) => content.skill(id).id.clone(),
                Some(SkillRef::Weapon(id)) => content.weapon_skills().skill(id).id.clone(),
                Some(SkillRef::Spell(id)) => content.spell(id).id.clone(),
                None => break,
            };
            if self.advance_skill(&id) == Spent::Nothing {
                break;
            }
        }
    }
}
