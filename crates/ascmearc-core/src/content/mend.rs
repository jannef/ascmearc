//! The numbers of mending in the field and of the field forge (`assets/data/rules/mend.toml`;
//! #3126): Make do and mend (`world/crafting/make_do.rs`), anyone's trained in the profession of
//! the thing's material, and Field forge (`world/crafting/field_forge.rs`), anyone's trained in
//! the file's `skill` (Metalcraft). The file is optional: without it nobody mends in the field or
//! sets a makeshift anvil.

use super::{Content, ContentError, SkillId};
use serde::Deserialize;

/// The numbers of a mend in the field and of a field forge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MendRules {
    /// How long a mend takes, in seconds of game time.
    pub seconds: u32,
    /// What a mend's check must reach, before the material's `work`.
    pub difficulty: i32,
    /// How long setting a makeshift anvil takes, in seconds of game time.
    pub forge_seconds: u32,
    /// The skill one must be trained in to set a makeshift anvil (Metalcraft).
    pub forge_skill: SkillId,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MendFile {
    mend: Mend,
    field_forge: Forge,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Mend {
    seconds: u32,
    difficulty: i32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Forge {
    seconds: u32,
    skill: String,
}

impl MendRules {
    fn parse(file: &str, text: &str, content: &Content) -> Result<Self, ContentError> {
        let err = |m: String| ContentError::new(file, m);
        let parsed: MendFile = toml::from_str(text).map_err(|e| err(e.to_string()))?;
        // No time would pass.
        if parsed.mend.seconds == 0 || parsed.field_forge.seconds == 0 {
            return Err(err("`seconds` must be at least 1".into()));
        }
        let skill = &parsed.field_forge.skill;
        let forge_skill =
            (content.skill_id(skill)).ok_or_else(|| err(format!("no skill `{skill}`")))?;
        Ok(Self {
            seconds: parsed.mend.seconds,
            difficulty: parsed.mend.difficulty,
            forge_seconds: parsed.field_forge.seconds,
            forge_skill,
        })
    }
}

impl super::RulesFile for MendRules {
    const PATH: &'static str = "data/rules/mend.toml";

    fn parse(path: &str, text: &str, content: &Content) -> Result<Self, ContentError> {
        Self::parse(path, text, content)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faults_are_refused() {
        let content = crate::test_support::builtin();
        let bad = |text: &str| MendRules::parse("m.toml", text, &content).is_err();
        let forge = "[field_forge]\nseconds = 3600\nskill = \"metalcraft\"\n";
        assert!(!bad(&format!(
            "[mend]\nseconds = 600\ndifficulty = 10\n{forge}"
        )));
        assert!(bad(&format!(
            "[mend]\nseconds = 0\ndifficulty = 10\n{forge}"
        )));
        assert!(bad(
            "[mend]\nseconds = 600\ndifficulty = 10\n[field_forge]\nseconds = 0\nskill = \"metalcraft\"\n"
        ));
        assert!(bad(
            "[mend]\nseconds = 600\ndifficulty = 10\n[field_forge]\nseconds = 3600\nskill = \"nothing\"\n"
        ));
    }
}
