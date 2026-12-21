//! `[somatic]` of `data/spells.toml` (the spell components design §5): how the armour a
//! caster wears hinders a spell's gestures. Every worn piece of an armour class hinders by its
//! weight; the hindrance raises a somatic spell's mana cost and miscast difficulty
//! (`world/magic/hindrance.rs`), and from `grip_at` puts every spell in the armoured grip.

use super::table::Ref;
use super::{Content, ContentError, ItemClassDef, ItemClassId, ObjectDef};
use serde::Deserialize;

#[derive(Deserialize)]
struct File {
    somatic: Option<Spec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Spec {
    classes: Vec<Ref<ItemClassDef>>,
    per_kg: u32,
    grip_at: u32,
}

/// The armour hindrance's rules (`[somatic]`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Somatic {
    /// The item classes that are armour: a worn piece of one hinders by its weight.
    pub classes: Vec<ItemClassId>,
    /// Tenths of a percent of hindrance per kilogram worn.
    pub per_kg: u32,
    /// The hindrance, in whole percent before any ease, from which every spell is cast in the
    /// armoured grip.
    pub grip_at: u32,
}

impl Somatic {
    /// Whether a worn `def` hinders casting: it is of an armour class.
    pub fn hinders(&self, def: &ObjectDef) -> bool {
        self.classes.contains(&def.class)
    }

    /// A piece of `grams`' share of the hindrance, in tenths of a percent.
    pub fn share(&self, grams: u64) -> u64 {
        grams * u64::from(self.per_kg) / 1000
    }
}

/// Reads and checks `[somatic]` of `data/spells.toml` (none: nothing hinders): every class one
/// content has, none twice, and `per_kg` above 0.
pub(super) fn parse(
    path: &str,
    text: &str,
    content: &Content,
) -> Result<Option<Somatic>, ContentError> {
    let err = |m: String| ContentError::new(path, format!("somatic: {m}"));
    let file: File = toml::from_str(text).map_err(|e| ContentError::new(path, e.to_string()))?;
    let Some(spec) = file.somatic else {
        return Ok(None);
    };
    if spec.per_kg == 0 {
        return Err(err("`per_kg` must be at least 1".into()));
    }
    let mut classes = Vec::new();
    for class in spec.classes.iter().map(|c| c.id()) {
        let name = &content.item_class(class).id;
        if classes.contains(&class) {
            return Err(err(format!("`{name}` is named twice")));
        }
        classes.push(class);
    }
    Ok(Some(Somatic {
        classes,
        per_kg: spec.per_kg,
        grip_at: spec.grip_at,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHIPPED: &str = include_str!("../../../../assets/data/spells.toml");

    #[test]
    fn a_bad_table_is_refused() {
        let content = crate::test_support::builtin();
        for (from, to, why) in [
            ("per_kg = 20", "per_kg = 0", "at least 1"),
            ("\"boots\"", "\"socks\"", "unknown item class `socks`"),
            ("\"boots\"", "\"helmets\"", "`helmets` is named twice"),
            (
                "grip_at = 10",
                "grip_at = 10\nfrom = 1",
                "unknown field `from`",
            ),
        ] {
            let text = SHIPPED.replace(from, to);
            assert_ne!(text, SHIPPED, "{from}");
            let in_load = super::super::table::tests::in_builtin;
            let e = in_load(|| parse("x", &text, &content)).expect_err(why);
            assert!(e.message.contains(why), "{why}: {}", e.message);
        }
    }
}
