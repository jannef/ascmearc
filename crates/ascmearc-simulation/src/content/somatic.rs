//! `[somatic]` of `data/spells.toml` (the spell components design §5): how the armour a
//! caster wears hinders a spell's gestures. Every worn piece of an armour class hinders by its
//! weight; the hindrance raises a somatic spell's mana cost and miscast difficulty
//! (`world/magic/hindrance.rs`), and from `grip_at` puts every spell in the armoured grip.

use super::table::Ref;
use super::{ContentError, ItemClassDef, ItemClassId, ObjectDef};
use serde::Deserialize;

#[derive(Deserialize)]
struct File {
    somatic: Option<Spec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Spec {
    #[serde(deserialize_with = "Ref::<ItemClassDef>::once")]
    classes: Vec<ItemClassId>,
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
pub(super) fn parse(path: &str, text: &str) -> Result<Option<Somatic>, ContentError> {
    let err = |m: String| ContentError::new(path, format!("somatic: {m}"));
    let file: File = toml::from_str(text).map_err(|e| ContentError::new(path, e.to_string()))?;
    let Some(spec) = file.somatic else {
        return Ok(None);
    };
    if spec.per_kg == 0 {
        return Err(err("`per_kg` must be at least 1".into()));
    }
    Ok(Some(Somatic {
        classes: spec.classes,
        per_kg: spec.per_kg,
        grip_at: spec.grip_at,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHIPPED: &str = include_str!("../../../../assets/data/spells.toml");

    #[test]
    fn a_piece_hinders_by_its_weight_in_whole_tenths_of_a_percent() {
        let rules = Somatic {
            classes: Vec::new(),
            per_kg: 20,
            grip_at: 10,
        };
        let shares = [250, 499, 1250, 22_000].map(|grams| rules.share(grams));
        assert_eq!(shares, [5, 9, 25, 440]);
    }

    #[test]
    fn a_bad_table_is_refused() {
        for (from, to, why) in [
            ("per_kg = 20", "per_kg = 0", "at least 1"),
            ("\"boots\"", "\"socks\"", "unknown item class `socks`"),
            ("\"boots\"", "\"helmets\"", "`helmets` is listed twice"),
            (
                "grip_at = 10",
                "grip_at = 10\nfrom = 1",
                "unknown field `from`",
            ),
        ] {
            let text = SHIPPED.replace(from, to);
            assert_ne!(text, SHIPPED, "{from}");
            let in_load = super::super::table::tests::in_builtin;
            let e = in_load(|| parse("x", &text)).expect_err(why);
            assert!(e.message.contains(why), "{why}: {}", e.message);
        }
    }
}
