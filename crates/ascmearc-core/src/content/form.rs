//! Forms (docs/design/polymorph.md §1, §7; `world/health/form.rs`): a status's `form` names the
//! creature type whose body its bearer takes while it lasts, and `data/rules/polymorph.toml`
//! `[beast]` the actions a beast's body cannot take. Every body takes the stairs: `stairs` is
//! refused in a form's `blocks` and in the beast's.

use super::action::ActionKind;
use super::{Content, ContentError};
use serde::Deserialize;

/// The tag a body's type carries to be a person's, not a beast's (`[beast]`).
pub const SAPIENT: &str = "sapient";

/// `[beast]` of `data/rules/polymorph.toml` as written.
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct BeastSpec {
    #[serde(default)]
    blocks: Vec<String>,
}

const PATH: &str = "data/rules/polymorph.toml";

impl Content {
    /// The actions a beast's body cannot take (`[beast] blocks`): a body whose type is not
    /// [`SAPIENT`]. None without `data/rules/polymorph.toml`.
    pub fn beast_blocks(&self) -> &[ActionKind] {
        &self.beast_blocks
    }

    /// Resolves `[beast]`'s action ids, refusing `stairs`.
    pub(super) fn load_beast(&mut self, spec: &BeastSpec) -> Result<(), ContentError> {
        let err = |m: String| ContentError::new(PATH, format!("`beast`: {m}"));
        let blocks = super::status::blocks(&spec.blocks).map_err(err)?;
        if blocks.contains(&ActionKind::Stairs) {
            return Err(err(never_stairs()));
        }
        self.beast_blocks = blocks;
        Ok(())
    }

    /// Resolves each status's `form` to its creature type, once the creatures are known; a
    /// form's `blocks` never hold `stairs`.
    pub(super) fn resolve_forms(&mut self) -> Result<(), ContentError> {
        let mut forms = Vec::new();
        for (i, def) in self.statuses.iter().enumerate() {
            let Some(name) = &def.form_spec else {
                continue;
            };
            let err =
                |m: String| ContentError::new("data/status/", format!("status `{}`: {m}", def.id));
            let creature = (self.creature_id(name))
                .ok_or_else(|| err(format!("form: unknown creature `{name}`")))?;
            if def.blocks.contains(&ActionKind::Stairs) {
                return Err(err(never_stairs()));
            }
            forms.push((i, creature));
        }
        for (i, creature) in forms {
            self.statuses[i].form = Some(creature);
        }
        Ok(())
    }
}

fn never_stairs() -> String {
    "blocks: every body takes the stairs, so a form never blocks `stairs`".into()
}
