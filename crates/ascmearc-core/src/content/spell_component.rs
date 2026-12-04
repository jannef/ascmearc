//! A spell's components (the spell components design §3, §4): what casting it needs of the
//! caster. Each spell file names its own (`components = ["verbal", "somatic"]`, required), and a
//! status names the ones it refuses while it lasts (`denies = ["verbal"]`: Silenced). A spell
//! needing a denied component is refused, the player's and a creature's alike
//! ([`crate::status::Effects::denying`]).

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
}
