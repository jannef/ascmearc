//! The numbers of mending in the field and of the field forge (`assets/data/rules/mend.toml`;
//! #3126): Make do and mend (`world/crafting/make_do.rs`), anyone's trained in the profession of
//! the thing's material, and Field forge (`world/crafting/field_forge.rs`), anyone's trained in
//! the file's `skill` (Metalcraft).

use super::{Ref, SkillDef, SkillId};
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
pub(super) struct MendFile {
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
    skill: Ref<SkillDef>,
}

impl super::table::Rules for MendRules {
    const PATH: &'static str = "data/rules/mend.toml";
    type File = MendFile;

    fn resolve(parsed: MendFile, _: &super::Content) -> Result<Self, String> {
        // No time would pass.
        if parsed.mend.seconds == 0 || parsed.field_forge.seconds == 0 {
            return Err("`seconds` must be at least 1".into());
        }
        Ok(Self {
            seconds: parsed.mend.seconds,
            difficulty: parsed.mend.difficulty,
            forge_seconds: parsed.field_forge.seconds,
            forge_skill: parsed.field_forge.skill.id(),
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn faults_are_refused() {
        let seconds = "`seconds` must be at least 1";
        crate::test_support::refused(&[
            ("rules/mend", "seconds = 600", "seconds = 0", seconds),
            ("rules/mend", "seconds = 3600", "seconds = 0", seconds),
            (
                "rules/mend",
                "\"metalcraft\"",
                "\"nothing\"",
                "unknown skill `nothing`",
            ),
        ]);
    }
}
