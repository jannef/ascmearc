//! A spell's components (the spell components design §3, §4): what casting it needs of the
//! caster. Each spell file names its own (`components = ["verbal", "somatic"]`, required), and a
//! status names the ones it refuses while it lasts (`denies = ["verbal"]`: Silenced). A spell
//! needing a denied component is refused, the player's and a creature's alike
//! ([`crate::status::Effects::denying`]). A spell may also name a material (`material = { gem =
//! 300 }` or `{ herbs = 2 }`; §9), used up when its caster's own cast goes off
//! (`world/magic/material.rs`).

use serde::Deserialize;

/// One thing casting a spell needs: a voice (verbal) or a gesture (somatic). Material is not
/// one of these: it carries values of its own, and a corpse spell's corpse is its material
/// ([`super::SpellData::aims_corpse`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Component {
    /// Words: a voice is needed (Silenced and Engulfed deny it).
    Verbal,
    /// A gesture: arms free to make it (Webbed denies it).
    Somatic,
}

impl Component {
    /// Every component, in the order they are shown (`V S`).
    pub const ALL: [Component; 2] = [Component::Verbal, Component::Somatic];
}

/// What a spell uses up as it goes off (the spell components design §9): the least valuable
/// loose gem worth at least this many gold coins, or this many herbs (`herbs.toml`'s), the most
/// plentiful first. A corpse spell's corpse is its material too, but by its own rule
/// ([`super::SpellData::aims_corpse`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpellMaterial {
    /// A loose gem whose value (its gem's × its size's × its cut's) is at least this.
    Gem(u32),
    /// This many herbs, of any kinds.
    Herbs(u8),
}

/// `material = { ... }` as written: exactly one of its fields.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct MaterialSpec {
    gem: Option<u32>,
    herbs: Option<u8>,
}

/// `spec` checked: exactly one of `gem` and `herbs`, above 0, and none on a spell aimed at a
/// corpse (`corpse`: the corpse is its material).
pub(super) fn material(spec: MaterialSpec, corpse: bool) -> Result<SpellMaterial, String> {
    if corpse {
        return Err(
            "a spell aimed at a corpse has the corpse as its material: no `material`".into(),
        );
    }
    match (spec.gem, spec.herbs) {
        (Some(gem), None) if gem > 0 => Ok(SpellMaterial::Gem(gem)),
        (None, Some(herbs)) if herbs > 0 => Ok(SpellMaterial::Herbs(herbs)),
        _ => Err("`material` names one of `gem` and `herbs`, above 0".into()),
    }
}

/// `list` checked: no component twice, and with `required`, at least one; sorted in
/// [`Component::ALL`]'s order.
pub(super) fn checked(
    mut list: Vec<Component>,
    field: &str,
    required: bool,
) -> Result<Vec<Component>, String> {
    if required && list.is_empty() {
        return Err(format!(
            "`{field}` names at least one of `verbal` and `somatic`"
        ));
    }
    list.sort();
    if list.windows(2).any(|w| w[0] == w[1]) {
        return Err(format!("`{field}` names a component twice"));
    }
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_is_sorted_and_checked() {
        use Component::{Somatic, Verbal};
        assert_eq!(
            checked(vec![Somatic, Verbal], "c", true),
            Ok(vec![Verbal, Somatic])
        );
        assert_eq!(checked(vec![], "denies", false), Ok(vec![]));
        let empty = checked(vec![], "components", true).expect_err("empty");
        assert!(empty.contains("at least one"), "{empty}");
        let twice = checked(vec![Verbal, Verbal], "components", true).expect_err("twice");
        assert!(twice.contains("twice"), "{twice}");
    }

    #[test]
    fn a_material_names_one_thing_above_0_and_never_beside_a_corpse() {
        let spec = |gem, herbs| MaterialSpec { gem, herbs };
        assert_eq!(
            material(spec(Some(300), None), false),
            Ok(SpellMaterial::Gem(300))
        );
        assert_eq!(
            material(spec(None, Some(2)), false),
            Ok(SpellMaterial::Herbs(2))
        );
        for wrong in [
            spec(None, None),
            spec(Some(300), Some(2)),
            spec(Some(0), None),
        ] {
            let error = material(wrong, false).expect_err("refused");
            assert!(error.contains("one of"), "{error}");
        }
        let corpse = material(spec(Some(300), None), true).expect_err("refused");
        assert!(corpse.contains("corpse"), "{corpse}");
    }
}
