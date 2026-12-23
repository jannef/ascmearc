//! Item classes (`assets/data/item_classes.toml`), ADOM-like:
//! what kind of thing an object is (melee weapons, body armour, food, ...), in the order every
//! item list groups by. Shops sell and buy by class.
//!
//! Every object names its class (`class` in `data/objects/`). A class lists the magic item kinds
//! its objects may be (`kinds`, [`ItemKind`]), and each kind belongs to one class at most, so an
//! object's class and its kind cannot say different things. Corpses are of the class that
//! takes them (`corpses = true`). A class may belong to a `group` (`armour`, `jewellery`), a word
//! a vault's loot cell names several classes by (`magic/loot.rs`, [`super::Content::cell_classes`]).

use super::ContentError;
use super::affix::ItemKind;
use super::table::Table;
use serde::Deserialize;
use std::collections::BTreeSet;

/// Index of a class in [`super::Content::item_classes`], in list order. Classes are not saved
/// (what an object is comes from its definition), so they are not in the save fingerprint.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ItemClassId(pub u8);

/// The most classes there may be: [`ItemClassId`] is a `u8`.
pub const MAX_ITEM_CLASSES: usize = 256;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ItemClassFile {
    class: Vec<ItemClassDef>,
}

/// A resolved class.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemClassDef {
    /// What objects and shops name it by: `melee_weapons`.
    pub id: String,
    /// The header item lists show: "Melee weapons".
    pub name: String,
    /// The magic item kinds its objects may be; an object of one of these kinds is of this class.
    #[serde(default)]
    pub kinds: Vec<ItemKind>,
    /// Corpses are of this class.
    #[serde(default)]
    pub corpses: bool,
    /// The word a vault's loot cell names it by with its fellows: `armour`, never a class's id.
    #[serde(default)]
    pub group: Option<String>,
}

super::table::record!(ItemClassDef: ItemClassId = "item class");

/// Parses `data/item_classes.toml`.
pub(super) fn parse(file: &str, text: &str) -> Result<Table<ItemClassDef>, ContentError> {
    let err = |m: String| ContentError::new(file, m);
    let parsed: ItemClassFile = toml::from_str(text).map_err(|e| err(e.to_string()))?;
    if parsed.class.len() > MAX_ITEM_CLASSES {
        return Err(err(format!("at most {MAX_ITEM_CLASSES} classes")));
    }
    let mut kinds = BTreeSet::new();
    let mut defs = Table::default();
    for spec in parsed.class {
        let bad = |m: &str| err(format!("class `{}`: {m}", spec.id));
        if let Some(kind) = spec.kinds.iter().find(|k| !kinds.insert(**k)) {
            return Err(bad(&format!(
                "kind `{}` belongs to another class already: each kind is of one class",
                kind.id()
            )));
        }
        defs.push(file, spec)?;
    }
    if defs.iter().filter(|d| d.corpses).count() > 1 {
        return Err(err(
            "only one class may take corpses (`corpses = true`)".into()
        ));
    }
    Ok(defs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_magic_kind_has_its_class() {
        let content = crate::test_support::builtin();
        let classes = content.item_classes();
        for kind in ItemKind::ALL {
            assert!(
                classes.iter().any(|c| c.kinds.contains(kind)),
                "{}",
                kind.id()
            );
        }
    }

    #[test]
    fn corpses_need_a_class_that_takes_them() {
        crate::test_support::refused(&[(
            "data/item_classes.toml",
            "corpses = true\n",
            "",
            "`corpses = true`",
        )]);
    }

    #[test]
    fn bad_classes_are_refused() {
        crate::test_support::refused_by(
            |text| parse("item_classes.toml", text),
            &[
                (
                    "[[class]]\nid = \"a\"\nname = \"A\"\n[[class]]\nid = \"a\"\nname = \"B\"\n",
                    "duplicate item class id `a`",
                ),
                (
                    "[[class]]\nid = \"a\"\nname = \"A\"\nkinds = [\"ring\"]\n\
                 [[class]]\nid = \"b\"\nname = \"B\"\nkinds = [\"amulet\", \"ring\"]\n",
                    "kind `ring` belongs to another class",
                ),
                (
                    "[[class]]\nid = \"a\"\nname = \"A\"\ncorpses = true\n\
                 [[class]]\nid = \"b\"\nname = \"B\"\ncorpses = true\n",
                    "only one class",
                ),
            ],
        );
    }
}
