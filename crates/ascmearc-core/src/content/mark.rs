//! Marking (`assets/data/rules/mark.toml`: Mark; #3146): the numbers of Survival's Mark, a foe
//! singled out for the hunt.
//!
//! The rule itself lives in `world/skills/mark.rs`: who can (anyone with the file's `skill` at
//! its `from`), at whom (a hostile creature they see), what a mark gives (the `bonus` rung to hit
//! and to damage, to the marker and, from the `allies` skill's rung, to their allies), what it
//! takes (the `cost` rung of energy), and how many are held (the `count` rung).
//!
//! The file is optional: without it nobody marks.

use super::{Content, ContentError, StatusId};
use crate::skills::SkillId;
use serde::Deserialize;

/// A ladder of `(skill value, what it gives)` rungs, the highest reached.
pub type Rungs = Vec<(u16, i32)>;

/// The rules of marking that live in data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarkingRules {
    /// The skill whose use it is (Survival).
    pub skill: SkillId,
    /// The least of it that marks.
    pub from: u16,
    /// What a marked creature carries.
    pub status: StatusId,
    /// To hit and to damage against a mark, by the marker's skill.
    pub bonus: Rungs,
    /// The energy a mark takes, by the marker's skill.
    pub cost: Rungs,
    /// How many marks are held at once, by the marker's skill.
    pub count: Rungs,
    /// The skill, and the least of it, from which the marker's allies share the bonus.
    pub allies: (SkillId, u16),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MarkFile {
    skill: String,
    from: u16,
    status: String,
    bonus: Rungs,
    cost: Rungs,
    count: Rungs,
    allies: AlliesSpec,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AlliesSpec {
    skill: String,
    from: u16,
}

/// The rung of `rungs` reached at `value`; `None` below the first.
fn rung(rungs: &Rungs, value: u16) -> Option<i32> {
    (rungs.iter())
        .take_while(|&&(at, _)| at <= value)
        .last()
        .map(|&(_, v)| v)
}

impl MarkingRules {
    /// Parses `data/rules/mark.toml`: the skills and the status must be known, and each ladder
    /// starts at `from` and rises in value.
    pub(super) fn parse(file: &str, text: &str, content: &Content) -> Result<Self, ContentError> {
        let err = |m: String| ContentError::new(file, m);
        let parsed: MarkFile = toml::from_str(text).map_err(|e| err(e.to_string()))?;
        let skill_of =
            |id: &str| (content.skill_id(id)).ok_or_else(|| err(format!("unknown skill `{id}`")));
        let skill = skill_of(&parsed.skill)?;
        let allies = (skill_of(&parsed.allies.skill)?, parsed.allies.from);
        let status = (content.status_id(&parsed.status))
            .ok_or_else(|| err(format!("unknown status `{}`", parsed.status)))?;
        for (name, rungs) in [
            ("bonus", &parsed.bonus),
            ("cost", &parsed.cost),
            ("count", &parsed.count),
        ] {
            if rungs.first().map(|r| r.0) != Some(parsed.from)
                || !rungs.windows(2).all(|w| w[0].0 < w[1].0)
            {
                return Err(err(format!(
                    "`{name}`: [value, amount] rungs, the first at `from`, the values rising"
                )));
            }
        }
        if parsed.cost.iter().any(|r| r.1 < 0) || parsed.count.iter().any(|r| r.1 < 1) {
            return Err(err("a `cost` is 0 or more, a `count` 1 or more".into()));
        }
        Ok(Self {
            skill,
            from: parsed.from,
            status,
            bonus: parsed.bonus,
            cost: parsed.cost,
            count: parsed.count,
            allies,
        })
    }

    /// To hit and to damage against a mark made by someone of skill `value`: the first rung
    /// below `from` (a mark a bow made).
    pub fn bonus_at(&self, value: u16) -> i32 {
        rung(&self.bonus, value).unwrap_or(self.bonus[0].1)
    }

    /// The energy a mark takes at skill `value` (at least `from`).
    pub fn cost_at(&self, value: u16) -> u32 {
        u32::try_from(rung(&self.cost, value).unwrap_or(self.cost[0].1)).unwrap_or_default()
    }

    /// How many marks are held at once at skill `value`: none below `from`.
    pub fn count_at(&self, value: u16) -> usize {
        rung(&self.count, value).map_or(0, |n| n as usize)
    }
}

impl super::RulesFile for MarkingRules {
    const PATH: &'static str = "data/rules/mark.toml";

    fn parse(path: &str, text: &str, content: &Content) -> Result<Self, ContentError> {
        Self::parse(path, text, content)
    }
}

#[cfg(test)]
mod tests {
    use crate::content::{Content, ContentFiles};

    const PATH: &str = "data/rules/mark.toml";

    #[test]
    fn a_ladder_that_starts_off_from_is_refused() {
        let text = "skill = \"survival\"\nfrom = 30\nstatus = \"marked\"\n\
                    bonus = [[20, 1]]\ncost = [[30, 1000]]\ncount = [[30, 1]]\n\
                    allies = { skill = \"handle_animal\", from = 40 }\n";
        let mut files = ContentFiles::builtin();
        files.insert(PATH, text);
        let err = Content::load(&files).expect_err("bonus starts at 20");
        assert!(err.message.contains("`bonus`"), "{}", err.message);
    }

    #[test]
    fn without_the_file_nobody_marks() {
        let mut files = ContentFiles::builtin();
        files.remove(PATH);
        let content = Content::load(&files).expect("marking is optional");
        assert!(content.mark().is_none());
        let every = crate::ability::Ability::every(&content);
        assert!(!every.contains(&crate::ability::Ability::Mark));
    }
}
