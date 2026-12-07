//! The growth talents (#1495): what a talent does to how the holder grows: experience, skill rolls,
//! talent picks, weapon ranks, and skills. [`GrowthEffect`] is the data (a talent's `[[effect]]` of
//! one of [`GrowthEffect::KINDS`]), [`GrowthMods`] the sum every rule reads (`TalentMods::growth`).
//! A new effect of the area is a variant here, its field and its arm in [`GrowthMods::add`] here,
//! its wiki text in `xtask/src/wiki/talents/growth.rs`, and its one read.

use crate::content::Content;
use crate::skills::SkillId;
use serde::Deserialize;

/// What a talent of the area does, one typed effect, read by one rule each.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum GrowthEffect {
    /// Experience gained, this percent more.
    XpPercent { value: i32 },
    /// Skill rolls every level, this many more (Quick learner).
    SkillRolls { value: i32 },
    /// One more talent pick at character level `level` (1: at creation; Versatile).
    ExtraPick { level: u8 },
    /// A free pick of talent `talent` (an id of `data/talents/`, one with a choice, taken for
    /// a choice the holder makes) at each character level of `levels` (1: at creation), on top
    /// of the level's other picks (the dwarves' Old grudges: a Sworn foe).
    FreePick { talent: String, levels: Vec<u8> },
    /// Handed out once, as the talent is taken or given: every weapon skill and style of
    /// `skills` (none named: every row of `weapon_skills.toml` but the
    /// hidden styles, whatever the content holds) held below value `to` rises to it (Travelled
    /// hands; `WeaponSkills::raise_to`). `news` is said when a class table gives it.
    WeaponValues {
        to: u16,
        #[serde(default)]
        skills: Vec<String>,
        #[serde(default)]
        news: Option<String>,
    },
    /// Handed out once, as the talent is taken or given: every skill of `skills/` the holder
    /// is not trained in, but those `except` names, is trained at `dice`, rolled from the
    /// `levels` stream, whatever skills the content holds (Jack of all trades;
    /// `world/classes/jack.rs`). `news` is said when a class table gives it.
    TakeUpSkills {
        dice: crate::dice::Dice,
        #[serde(default)]
        except: Vec<String>,
        #[serde(default)]
        news: Option<String>,
    },
    /// Handed out once, as the talent is given (a template's; `World::bestow`): skill `skill`
    /// trained at `dice` unless it is already that high, rolled from the stream
    /// `talent/trains/<holder>/<skill>` (`world/character/template.rs`). The skill is then
    /// taught: a level-up roll on it adds 1, as on a race's skill (`GrowthMods::trains`).
    Trains {
        skill: String,
        dice: crate::dice::Dice,
    },
    /// A skill counts this much higher wherever its value is read (an untrained one from 0):
    /// `skill`, or left out the chosen one (Skill focus; the talent takes a `skill` choice).
    Skill {
        #[serde(default)]
        skill: Option<String>,
        value: i32,
    },
    /// Every skill it is trained in counts this much higher (Master of none).
    TrainedSkills { value: i32 },
    /// The training marks of a school's skill (one with the `school` benefit), this percent
    /// more, added to the race's `skill_marks_percent` in `World::mark_skill` (Arcane training;
    /// the skills' twin of the weapon skills' `weapon_marks`); with `skill`, that one skill's
    /// instead (Haggler's Appraise, #2806).
    SchoolMarks {
        #[serde(default)]
        skill: Option<String>,
        value: i32,
    },
}

impl GrowthEffect {
    /// The `kind`s of the data that are effects of the area, one a variant (`TalentEffect`'s
    /// deserializer hands these to [`GrowthEffect`]).
    pub const KINDS: [&'static str; 10] = [
        "extra_pick",
        "free_pick",
        "school_marks",
        "skill",
        "skill_rolls",
        "take_up_skills",
        "trained_skills",
        "trains",
        "weapon_values",
        "xp_percent",
    ];
}

/// What an actor's talents of the area do, summed: one field per effect kind, read by one
/// rule each.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GrowthMods {
    /// Percent more experience.
    pub xp_percent: i32,
    /// More skill rolls every level.
    pub skill_rolls: i32,
    /// The character levels that bring one more talent pick, once for each (1: at creation).
    pub extra_picks: Vec<u8>,
    /// The free picks: `(talent id, character level)`, one each (1: at creation).
    pub free_picks: Vec<(String, u8)>,
    /// How much higher some skills count, by skill.
    pub skills: Vec<(SkillId, i32)>,
    /// How much higher every skill it is trained in counts (Master of none).
    pub trained_skills: i32,
    /// Percent more training marks in a school's skill (Arcane training).
    pub school_marks: i32,
    /// Percent more training marks in some skills, by skill (Haggler's Appraise).
    pub skill_marks: Vec<(SkillId, i32)>,
    /// The skills its `trains` effects teach: a level-up roll on one adds 1, as on a race's.
    pub trains: Vec<SkillId>,
}

impl GrowthMods {
    /// Adds what `effect` does.
    pub(crate) fn add(&mut self, content: &Content, effect: GrowthEffect, choice: Option<&str>) {
        match effect {
            GrowthEffect::XpPercent { value } => self.xp_percent += value,
            GrowthEffect::SkillRolls { value } => self.skill_rolls += value,
            GrowthEffect::ExtraPick { level } => self.extra_picks.push(level),
            GrowthEffect::FreePick { talent, levels } => {
                (self.free_picks).extend(levels.into_iter().map(|l| (talent.clone(), l)));
            }
            // Handed out as the talent is taken (`World::take_talent`), never read after.
            GrowthEffect::WeaponValues { .. } | GrowthEffect::TakeUpSkills { .. } => {}
            GrowthEffect::Skill { skill, value } => {
                if let Some(id) = skill
                    .as_deref()
                    .or(choice)
                    .and_then(|s| content.skill_id(s))
                {
                    match self.skills.iter_mut().find(|(s, _)| *s == id) {
                        Some((_, v)) => *v += value,
                        None => self.skills.push((id, value)),
                    }
                }
            }
            GrowthEffect::TrainedSkills { value } => self.trained_skills += value,
            GrowthEffect::SchoolMarks { skill: None, value } => self.school_marks += value,
            GrowthEffect::SchoolMarks {
                skill: Some(skill),
                value,
            } => {
                if let Some(id) = content.skill_id(&skill) {
                    match self.skill_marks.iter_mut().find(|(s, _)| *s == id) {
                        Some((_, v)) => *v += value,
                        None => self.skill_marks.push((id, value)),
                    }
                }
            }
            // Its value is handed out as it is given (`World::train_skills`); the skill stays
            // taught.
            GrowthEffect::Trains { skill, .. } => {
                if let Some(id) = content
                    .skill_id(&skill)
                    .filter(|id| !self.trains.contains(id))
                {
                    self.trains.push(id);
                }
            }
        }
    }

    /// Percent more training marks in skill `id`, a school's skill being `school`: Arcane
    /// training's for a school's, and those its talents name it for.
    pub fn marks_percent(&self, id: SkillId, school: bool) -> i32 {
        let named = self.skill_marks.iter().filter(|(s, _)| *s == id);
        named.map(|(_, v)| v).sum::<i32>() + if school { self.school_marks } else { 0 }
    }

    /// The talent picks more that character `level` brings (Versatile's; 1: at creation).
    pub fn extra_picks_at(&self, level: u8) -> u8 {
        let n = self.extra_picks.iter().filter(|&&l| l == level).count();
        u8::try_from(n).unwrap_or(u8::MAX)
    }

    /// The free picks character `level` brings (the dwarves' Sworn foe; 1: at creation).
    pub fn free_picks_at(&self, level: u8) -> u8 {
        let n = self.free_picks.iter().filter(|(_, l)| *l == level).count();
        u8::try_from(n).unwrap_or(u8::MAX)
    }

    /// The talents (by id) a free pick of character `level` may be spent on, in data order.
    pub fn free_talents_at(&self, level: u8) -> Vec<&str> {
        let mut ids: Vec<&str> = (self.free_picks.iter())
            .filter(|(_, l)| *l == level)
            .map(|(t, _)| t.as_str())
            .collect();
        ids.dedup();
        ids
    }
}
