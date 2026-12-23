//! Skills (`assets/data/skills/`, one file per skill): what can be trained, how
//! it trains, and what it gives. Adding a skill is one file and its place in a group; what an
//! actor has of them is [`crate::skills::Skills`].
//!
//! `assets/data/skills.toml` holds how skills grow at level-up: the ladder of dice their
//! marks set ([`Ladder`], `[ladder]`) and the rolls' rules ([`RollRules`], `[rolls]`),
//! and the headings the screens list the skills under ([`SkillGroup`], `[[group]]`).

use super::ContentError;
use super::table::{Keyed, Table};
use crate::dice::Dice;
use crate::skills::{
    Benefit, BenefitSpec, Effect, Ladder, MarkRule, RollRules, SkillId, SkillKind,
};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

/// `{ chance = 30, dice = "2d4" }`: a skill a new character may start with, by a class's or a
/// race's `optional_skills` (one table, one parser: [`optional_skills`]).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct OptionalSpec {
    chance: u8,
    dice: Dice,
}

/// A skill a new character of a class or a race may start with (ADOM-like):
/// rolled once when the character is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OptionalSkill {
    pub skill: SkillId,
    /// The chance, in percent, that a new character starts with it trained.
    pub chance: u8,
    /// Its starting value, rolled when it comes.
    pub dice: Dice,
}

/// `optional_skills` as a class or a race writes them, in skill order.
pub(super) fn optional_skills(specs: Keyed<SkillDef, OptionalSpec>) -> Vec<OptionalSkill> {
    let mut out: Vec<_> = (specs.0.into_iter())
        .map(|(skill, o)| OptionalSkill {
            skill,
            chance: o.chance,
            dice: o.dice,
        })
        .collect();
    out.sort_by_key(|o| o.skill);
    out
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SkillFile {
    ladder: Option<Ladder>,
    rolls: Option<RollRules>,
    #[serde(default)]
    group: Vec<GroupSpec>,
    #[serde(default)]
    skill: Vec<SkillSpec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GroupSpec {
    id: String,
    name: String,
    skills: Vec<String>,
    #[serde(default)]
    under: BTreeMap<String, Vec<String>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SkillSpec {
    id: String,
    name: String,
    description: String,
    kind: SkillKind,
    #[serde(default)]
    mark: Vec<MarkRule>,
    #[serde(default)]
    benefit: Vec<BenefitSpec>,
}

/// A skill, in file order (by [`SkillId`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkillDef {
    pub id: String,
    /// Its name, as the Skills screen shows it ("Open lock").
    pub name: String,
    /// One line: what it is about.
    pub description: String,
    pub kind: SkillKind,
    /// When it earns training marks.
    pub marks: Vec<MarkRule>,
    /// Its passive effects, by its value.
    pub benefits: Vec<Benefit>,
}

super::table::record!(SkillDef: SkillId = "skill");

impl SkillDef {
    /// Whether it has an active use: it is used as an action (`kind = "action"`), so the
    /// abilities menu lists it. Passive skills and those rules read have none.
    pub fn is_active(&self) -> bool {
        self.kind == SkillKind::Action
    }
}

/// A heading the screens list skills under, for looks only.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkillGroup {
    pub id: String,
    pub name: String,
    /// Its skills in the order listed, each with the skill it stands under, if any.
    pub skills: Vec<(SkillId, Option<SkillId>)>,
}

super::table::record!(SkillGroup = "skill group");

/// Every skill, and how they grow at level-up.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SkillBook {
    pub list: Table<SkillDef>,
    /// The headings, in order: every skill is under exactly one.
    pub groups: Table<SkillGroup>,
    /// The dice a level-up roll throws, by the skill's marks.
    pub ladder: Ladder,
    /// How many rolls Intelligence adds, and what a roll costs.
    pub rolls: RollRules,
}

impl SkillBook {
    /// Parses one file's `text` as the whole skill table (tests).
    #[cfg(test)]
    pub(super) fn parse(file: &str, text: &str) -> Result<Self, ContentError> {
        Self::parse_table([(file, text)])
    }

    /// Parses the skill table (`data/skills.toml`, the ladder and the rolls, then a file per
    /// skill in `data/skills/`; `ContentFiles::table`), the skills in the table's order.
    /// `[ladder]` and `[rolls]` are each set in at most one file. Every skill has one place in
    /// the groups.
    pub(super) fn parse_table<'a>(
        files: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> Result<Self, ContentError> {
        let mut ladder: Option<(&str, Ladder)> = None;
        let mut rolls: Option<(&str, RollRules)> = None;
        let mut list: Table<SkillDef> = Table::default();
        let mut groups = Vec::new();
        for (file, text) in files {
            let err = |m: String| ContentError::new(file, m);
            let parsed: SkillFile = toml::from_str(text).map_err(|e| err(e.to_string()))?;
            if let Some(l) = parsed.ladder {
                l.check().map_err(err)?;
                if let Some((first, _)) = ladder {
                    return Err(err(format!("`[ladder]` is set in {first} too")));
                }
                ladder = Some((file, l));
            }
            if let Some(r) = parsed.rolls {
                r.check().map_err(err)?;
                if let Some((first, _)) = rolls {
                    return Err(err(format!("`[rolls]` is set in {first} too")));
                }
                rolls = Some((file, r));
            }
            groups.extend(parsed.group.into_iter().map(|g| (file, g)));
            for spec in parsed.skill {
                let id = &spec.id;
                let benefits = (spec.benefit.into_iter())
                    .map(BenefitSpec::resolve)
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|m| err(format!("skill `{id}`: {m}")))?;
                // A school skill's school is the one its id names (`world/magic/school.rs`).
                let school = super::spell_def::School::ALL.iter().any(|s| s.id() == id);
                if !school && benefits.iter().any(|b| b.effect == Effect::School) {
                    return Err(err(format!(
                        "skill `{id}`: a `school` benefit is for a skill whose id is a school's"
                    )));
                }
                let def = SkillDef {
                    id: spec.id,
                    name: spec.name,
                    description: spec.description,
                    kind: spec.kind,
                    marks: spec.mark,
                    benefits,
                };
                list.push(file, def)?;
            }
        }
        let groups = placed(&list, groups)?;
        Ok(Self {
            list,
            groups,
            ladder: ladder.map(|(_, l)| l).unwrap_or_default(),
            rolls: rolls.map(|(_, r)| r).unwrap_or_default(),
        })
    }

    /// The skill with data id `id`.
    pub fn id(&self, id: &str) -> Option<SkillId> {
        self.list.id(id)
    }
}

/// The groups `specs` write (each with its file) of the skills of `list`, each in one place.
fn placed(
    list: &Table<SkillDef>,
    specs: Vec<(&str, GroupSpec)>,
) -> Result<Table<SkillGroup>, ContentError> {
    let mut groups = Table::default();
    let mut seen = BTreeSet::new();
    for (file, mut spec) in specs {
        let err = |m: String| ContentError::new(file, format!("skill group `{}`: {m}", spec.id));
        let mut skills = Vec::new();
        let mut place = |name: &str, parent| {
            let id = (list.id(name)).ok_or_else(|| err(format!("unknown skill `{name}`")))?;
            if !seen.insert(id) {
                return Err(err(format!("skill `{name}` already has a place")));
            }
            skills.push((id, parent));
            Ok(id)
        };
        for name in &spec.skills {
            let parent = place(name, None)?;
            for child in spec.under.remove(name).unwrap_or_default() {
                place(&child, Some(parent))?;
            }
        }
        if let Some(parent) = spec.under.keys().next() {
            return Err(err(format!("`under.{parent}` is not one of its `skills`")));
        }
        let group = SkillGroup {
            id: spec.id,
            name: spec.name,
            skills,
        };
        groups.push(file, group)?;
    }
    match list.ids().find(|(id, _)| !seen.contains(id)) {
        Some((_, def)) => Err(list.err(&def.id, "it is in no `[[group]]` (data/skills.toml)")),
        None => Ok(groups),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skills::{Effect, Use};

    const ONE: &str = "[[group]]\nid = \"thievery\"\nname = \"Thievery\"\nskills = [\"stealth\"]\n\
                       [[skill]]\nid = \"stealth\"\nname = \"Stealth\"\n\
                       description = \"Moving unheard.\"\nkind = \"passive\"\n";

    fn parse(text: &str) -> Result<SkillBook, ContentError> {
        SkillBook::parse("skills.toml", text)
    }

    #[test]
    fn skills_read_their_marks_and_benefits() {
        let book = parse(&format!(
            "[ladder]\ndice = [1, \"1d3\"]\nmarks = [0, 4]\n\
             [rolls]\nbase = 2\nintelligence_from = 12\nintelligence_every = 3\nspend = 40\nhalving = 30\naffinity = 2\ntrade = 1\ntaught = 1\n{ONE}\
             mark = [{{ on = \"sneak\", chance = 20 }}]\n\
             benefit = [{{ effect = \"quiet\", curve = [[0, 0], [100, 16]] }}]\n"
        ))
        .expect("valid");
        assert_eq!(book.ladder.die(book.ladder.step(4)).to_string(), "1d3");
        assert_eq!(book.rolls.for_intelligence(15), 2);
        assert_eq!(book.rolls.spent(10), 4);
        let stealth = &book.list[0];
        assert_eq!(stealth.kind, SkillKind::Passive);
        assert_eq!(
            stealth.marks,
            [MarkRule {
                on: Use::Sneak,
                chance: 20
            }]
        );
        assert_eq!(stealth.benefits[0].effect, Effect::Quiet);
        assert_eq!(stealth.benefits[0].at(50), 8);
        assert_eq!(book.id("stealth"), Some(SkillId(0)));
        assert_eq!(book.id("listen"), None);
        // Speed (Athletics): a percent, up to the cap on speed.
        let speed =
            format!("{ONE}benefit = [{{ effect = \"speed\", curve = [[0, 0], [100, 50]] }}]\n");
        let speed = parse(&speed).expect("valid");
        assert_eq!(speed.list[0].benefits[0].effect, Effect::Speed);
        assert_eq!(speed.list[0].benefits[0].at(200), 50);
        // Without `[ladder]` and `[rolls]`, ADOM's ladder and the default rules.
        let plain = parse(ONE).expect("valid");
        assert_eq!(
            (plain.ladder, plain.rolls),
            (Ladder::default(), RollRules::default())
        );
    }

    /// A school skill's school is the one its id names (the spell difficulty design §7).
    #[test]
    fn the_school_effect_on_steal_is_refused() {
        let text = "[[skill]]\nid = \"steal\"\nname = \"Steal\"\ndescription = \"Taking.\"\n\
                    kind = \"action\"\nbenefit = [{ effect = \"school\", curve = [[0, 0], [100, 8]] }]\n";
        let e = parse(text).expect_err("refused");
        assert!(e.message.contains("skill `steal`"), "{}", e.message);
    }

    #[test]
    fn bad_skills_are_refused() {
        crate::test_support::refused_by(
            parse,
            &[
                (format!("{ONE}{ONE}"), "duplicate skill id `stealth`"),
                (ONE.replace("passive", "magic"), "unknown variant `magic`"),
                (
                    format!("{ONE}mark = [{{ on = \"whistle\", chance = 5 }}]\n"),
                    "unknown variant `whistle`",
                ),
                (
                    format!("{ONE}benefit = [{{ effect = \"dodge\" }}]\n"),
                    "skill `stealth`: a benefit needs",
                ),
                (
                    format!("[ladder]\ndice = [1]\nmarks = [0, 3]\n{ONE}"),
                    "one entry per step",
                ),
                (
                    format!(
                        "[rolls]\nbase = 2\nintelligence_from = 14\nintelligence_every = 4\nspend = 50\n\
                         halving = 8\naffinity = 2\ntrade = 2\ntaught = 1\n{ONE}"
                    ),
                    "`halving` must stay above 0 at the worst affinity",
                ),
                (
                    format!("[increase]\nmarks = 4\n{ONE}"),
                    "unknown field `increase`",
                ),
                (
                    ONE.replace("[\"stealth\"]", "[]"),
                    "skill `stealth`: it is in no `[[group]]`",
                ),
                (
                    ONE.replace("[\"stealth\"]", "[\"stealth\", \"stealth\"]"),
                    "skill `stealth` already has a place",
                ),
                (
                    ONE.replace("[\"stealth\"]", "[\"stealth\", \"listen\"]"),
                    "skill group `thievery`: unknown skill `listen`",
                ),
                (
                    ONE.replace("[\"stealth\"]", "[]\nunder.stealth = []"),
                    "`under.stealth` is not one of its `skills`",
                ),
                (format!("{ONE}level = 3\n"), "unknown field `level`"),
                (
                    format!(
                        "{ONE}benefit = [{{ effect = \"speed\", curve = [[0, 0], [100, 51]] }}]\n"
                    ),
                    "a `speed` benefit must stay within 0 to 50",
                ),
            ],
        );
    }
}
