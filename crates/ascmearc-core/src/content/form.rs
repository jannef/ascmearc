//! Forms (docs/design/polymorph.md §1, §7; `world/health/form.rs`): a status's `form` names the
//! creature type whose body its bearer takes while it lasts, `data/rules/polymorph.toml`
//! `[beast]` the actions a beast's body cannot take, and `[temporary]` those no temporary form
//! can (its gear melded, it has no pack). Every body takes the stairs: `stairs` is refused in a
//! form's `blocks`, the beast's, and the temporary form's.

use crate::content::Trait;
use super::action::ActionKind;
use super::{Content, ContentError};
use serde::Deserialize;

/// `[beast]` or `[temporary]` of `data/rules/polymorph.toml` as written.
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct BlocksSpec {
    #[serde(default)]
    blocks: Vec<String>,
}

const PATH: &str = "data/rules/polymorph.toml";

impl Content {
    /// The actions a beast's body cannot take (`[beast] blocks`): a body whose type is not
    /// `sapient`. None without `data/rules/polymorph.toml`.
    pub fn beast_blocks(&self) -> &[ActionKind] {
        &self.beast_blocks
    }

    /// The actions no temporary form can take (`[temporary] blocks`): its bearer's gear is
    /// melded and it has no pack. None without `data/rules/polymorph.toml`.
    pub fn temporary_blocks(&self) -> &[ActionKind] {
        &self.temporary_blocks
    }

    /// Resolves `[beast]`'s and `[temporary]`'s action ids, refusing `stairs`.
    pub(super) fn load_blocks(
        &mut self,
        beast: &BlocksSpec,
        temporary: &BlocksSpec,
    ) -> Result<(), ContentError> {
        self.beast_blocks = blocks("beast", beast)?;
        self.temporary_blocks = blocks("temporary", temporary)?;
        Ok(())
    }

    /// Resolves each status's `form` to its creature type, once the creatures are known; a
    /// form's `blocks` never hold `stairs`, and its type is never `rooted`.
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
            // A form's bearer may be the player, whom the rules of the rooted never weigh.
            if self.kind_has(creature, super::Trait::Rooted) {
                return Err(err(format!("form: `{name}` is `rooted`")));
            }
            forms.push((i, creature));
        }
        for (i, creature) in forms {
            self.statuses[i].form = Some(creature);
        }
        Ok(())
    }
}

/// Table `table`'s action ids, resolved; never `stairs`.
fn blocks(table: &str, spec: &BlocksSpec) -> Result<Vec<ActionKind>, ContentError> {
    let err = |m: String| ContentError::new(PATH, format!("`{table}`: {m}"));
    let blocks = super::status::blocks(&spec.blocks).map_err(err)?;
    if blocks.contains(&ActionKind::Stairs) {
        return Err(err(never_stairs()));
    }
    Ok(blocks)
}

fn never_stairs() -> String {
    "blocks: every body takes the stairs, so a form never blocks `stairs`".into()
}
