//! What each god takes on its altar and what offends it (`offerings` and `offences` rows of
//! `piety.toml`'s `[side.*]` and of each faith's `[faith.piety]`; the sacrifice,
//! `world/faith/sacrifice.rs`). A row names
//! one key:
//!
//! - `class`: an item class (`item_classes.toml`), never a corpse;
//! - `object`: one object, over its class's row;
//! - `corpse`: the corpse of a creature carrying a tag, or of any creature (`"any"`);
//! - `living`: a creature standing on the altar carrying a tag, or any (`"any"`).
//!
//! A faith's rows are merged over its side's ([`PietyRules::table`]): a row of the same key
//! replaces the base's, and a `worth` (an offence's `strain`) of 0 cancels it. A corpse or a
//! creature matched by several rows (several of its tags, and `"any"`) counts the greatest.
//!
//! [`PietyRules::table`]: super::PietyRules::table

use super::table::Ref;
use super::{Content, CreatureId, ItemClassDef, ItemClassId, ObjectDef, ObjectId, OutcomeTier};
use crate::object::Stack;
use serde::Deserialize;
use std::collections::BTreeMap;

/// The tag a `corpse` or `living` row names to match every creature.
pub const ANY: &str = "any";

/// One row of what a god takes (`offerings = [{ class = "coins" }, { corpse = "any", worth =
/// 200 }]`): its key (module docs), and `worth`, the percent of a thing's worth in gold it counts
/// for (100 if not said).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OfferingRow {
    #[serde(default, deserialize_with = "Ref::<ItemClassDef>::name")]
    pub class: Option<String>,
    #[serde(default, deserialize_with = "Ref::<ObjectDef>::name")]
    pub object: Option<String>,
    #[serde(default)]
    pub corpse: Option<String>,
    #[serde(default)]
    pub living: Option<String>,
    #[serde(default = "super::de::n_u16::<100>")]
    pub worth: u16,
}

impl Default for OfferingRow {
    /// No key, at its whole worth.
    fn default() -> Self {
        Self {
            class: None,
            object: None,
            corpse: None,
            living: None,
            worth: 100,
        }
    }
}

/// One row of what offends a god (`offences = [{ corpse = "spider", strain = 200 }]`): its key
/// (module docs), the `strain` it adds, and the least tier of the wrath it brings
/// (`least_wrath`, `"minor"` if not said: the strain alone picks it).
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OffenceRow {
    #[serde(default, deserialize_with = "Ref::<ItemClassDef>::name")]
    pub class: Option<String>,
    #[serde(default, deserialize_with = "Ref::<ObjectDef>::name")]
    pub object: Option<String>,
    #[serde(default)]
    pub corpse: Option<String>,
    #[serde(default)]
    pub living: Option<String>,
    pub strain: u16,
    #[serde(default)]
    pub least_wrath: Option<OutcomeTier>,
}

/// An offence merged: the strain it adds and the least tier of its wrath. The gravest of several
/// is the one of the most strain.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Offence {
    pub strain: u16,
    pub least: OutcomeTier,
}

/// What a row names.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Key {
    Class(ItemClassId),
    Object(ObjectId),
    Corpse(String),
    Living(String),
}

/// The rows of one god of one kind merged, by key: the percent each thing counts for
/// ([`Offerings`]) or the offence each is ([`Offences`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rows<V> {
    pub classes: BTreeMap<ItemClassId, V>,
    pub objects: BTreeMap<ObjectId, V>,
    /// By tag, or [`ANY`].
    pub corpses: BTreeMap<String, V>,
    /// By tag, or [`ANY`].
    pub living: BTreeMap<String, V>,
}

impl<V> Default for Rows<V> {
    fn default() -> Self {
        Self {
            classes: BTreeMap::new(),
            objects: BTreeMap::new(),
            corpses: BTreeMap::new(),
            living: BTreeMap::new(),
        }
    }
}

/// What one god takes: the percent of its worth each thing counts for.
pub type Offerings = Rows<u16>;

/// What offends one god.
pub type Offences = Rows<Offence>;

impl<V: Copy + Ord> Rows<V> {
    /// What `stack` is to the god, if a row matches: its object's row, else a corpse's by its
    /// creature's tags (the greatest), else its class's (a corpse never by its class). Uniques
    /// and quest things are the sacrifice's to leave (`world/faith/sacrifice.rs`).
    pub fn for_stack(&self, content: &Content, stack: &Stack) -> Option<V> {
        if let Some(&v) = self.objects.get(&stack.object) {
            return Some(v);
        }
        let def = content.object(stack.object);
        match def.corpse {
            Some(creature) => by_tags(&self.corpses, content, creature),
            None => self.classes.get(&def.class).copied(),
        }
    }

    /// What a living creature of type `creature` on the altar is to the god, if a row matches.
    pub fn for_living(&self, content: &Content, creature: CreatureId) -> Option<V> {
        by_tags(&self.living, content, creature)
    }

    fn set(&mut self, key: Key, value: Option<V>) {
        match (key, value) {
            (Key::Class(c), Some(v)) => _ = self.classes.insert(c, v),
            (Key::Class(c), None) => _ = self.classes.remove(&c),
            (Key::Object(o), Some(v)) => _ = self.objects.insert(o, v),
            (Key::Object(o), None) => _ = self.objects.remove(&o),
            (Key::Corpse(t), Some(v)) => _ = self.corpses.insert(t, v),
            (Key::Corpse(t), None) => _ = self.corpses.remove(&t),
            (Key::Living(t), Some(v)) => _ = self.living.insert(t, v),
            (Key::Living(t), None) => _ = self.living.remove(&t),
        }
    }
}

/// The greatest of `rows` that names a tag `creature` carries, or [`ANY`].
fn by_tags<V: Copy + Ord>(
    rows: &BTreeMap<String, V>,
    content: &Content,
    creature: CreatureId,
) -> Option<V> {
    (rows.iter())
        .filter(|(t, _)| *t == ANY || content.kind_is(creature, t))
        .map(|(_, v)| *v)
        .max()
}

/// The key of a row of `class`, `object`, `corpse`, and `living`: exactly one, known (a tag some
/// creature carries, or [`ANY`]).
fn key(
    content: &Content,
    class: &Option<String>,
    object: &Option<String>,
    corpse: &Option<String>,
    living: &Option<String>,
) -> Result<Key, String> {
    let tag = |t: &String| match t == ANY || content.trait_id(t).is_some() {
        true => Ok(t.clone()),
        false => Err(format!("no trait `{t}` in data/traits/")),
    };
    match (class, object, corpse, living) {
        // A `Ref` read the class or the object.
        (Some(class), None, None, None) => {
            Ok(Key::Class(content.item_class_id(class).expect(class)))
        }
        (None, Some(object), None, None) => {
            Ok(Key::Object(content.object_id(object).expect(object)))
        }
        (None, None, Some(t), None) => tag(t).map(Key::Corpse),
        (None, None, None, Some(t)) => tag(t).map(Key::Living),
        _ => Err("a row names one `class`, `object`, `corpse`, or `living`".into()),
    }
}

fn offering_key(content: &Content, row: &OfferingRow) -> Result<Key, String> {
    key(content, &row.class, &row.object, &row.corpse, &row.living)
}

fn offence_key(content: &Content, row: &OffenceRow) -> Result<Key, String> {
    key(content, &row.class, &row.object, &row.corpse, &row.living)
}

/// The most a row's `worth` or `strain` may be.
const MOST: u16 = 1000;

/// Checks rows of `offerings` and `offences`: each of one known key, each number 0 to 1000;
/// `living` offerings only where `living` allows them (the dark gods'; the design §2.2).
pub(super) fn check(
    content: &Content,
    offerings: &[OfferingRow],
    offences: &[OffenceRow],
    living: bool,
) -> Result<(), String> {
    for row in offerings {
        let key = offering_key(content, row).map_err(|m| format!("offerings: {m}"))?;
        if row.worth > MOST {
            return Err(format!("offerings: every `worth` is 0 to {MOST}"));
        }
        if matches!(key, Key::Living(_)) && !living {
            return Err("offerings: only a god of the wicked side takes the living".into());
        }
    }
    for row in offences {
        offence_key(content, row).map_err(|m| format!("offences: {m}"))?;
        if row.strain > MOST {
            return Err(format!("offences: every `strain` is 0 to {MOST}"));
        }
    }
    Ok(())
}

/// The offerings of `rows`, a later row over an earlier one of the same key, 0 cancelling it.
pub(super) fn offerings(content: &Content, rows: &[OfferingRow]) -> Offerings {
    let mut out = Offerings::default();
    for row in rows {
        if let Ok(key) = offering_key(content, row) {
            out.set(key, (row.worth > 0).then_some(row.worth));
        }
    }
    out
}

/// The offences of `rows`, a later row over an earlier one of the same key, a strain of 0
/// cancelling it.
pub(super) fn offences(content: &Content, rows: &[OffenceRow]) -> Offences {
    let mut out = Offences::default();
    for row in rows {
        if let Ok(key) = offence_key(content, row) {
            let offence = Offence {
                strain: row.strain,
                least: row.least_wrath.unwrap_or(OutcomeTier::Minor),
            };
            out.set(key, (row.strain > 0).then_some(offence));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::builtin as content;

    fn class(c: &str) -> OfferingRow {
        OfferingRow {
            class: Some(c.into()),
            ..OfferingRow::default()
        }
    }

    #[test]
    fn a_later_row_replaces_an_earlier_and_zero_cancels() {
        let content = content();
        let class_id = |c: &str| content.item_class_id(c).expect("a class");
        let rows = [
            class("coins"),
            class("food"),
            OfferingRow {
                worth: 0,
                ..class("coins")
            },
            OfferingRow {
                object: Some("gold_coin".into()),
                worth: 300,
                ..OfferingRow::default()
            },
        ];
        let merged = offerings(&content, &rows);
        assert!(!merged.classes.contains_key(&class_id("coins")));
        let stack = |o: &str, n| Stack::new(content.object_id(o).expect(o), n);
        assert_eq!(
            merged.for_stack(&content, &stack("gold_coin", 1)),
            Some(300)
        );
        assert_eq!(merged.for_stack(&content, &stack("copper_coin", 1)), None);
        assert_eq!(merged.for_stack(&content, &stack("apple", 1)), Some(100));
        // A corpse is food, but never taken by its class.
        let corpse = content.object_id("kobold_corpse").expect("a corpse");
        assert_eq!(content.object(corpse).class, class_id("food"));
        assert_eq!(merged.for_stack(&content, &Stack::new(corpse, 1)), None);
    }

    #[test]
    fn a_corpse_and_the_living_count_the_greatest_row_of_their_tags() {
        let content = content();
        let row = |corpse: Option<&str>, living: Option<&str>, worth| OfferingRow {
            corpse: corpse.map(Into::into),
            living: living.map(Into::into),
            worth,
            ..OfferingRow::default()
        };
        let rows = [
            row(Some(ANY), None, 50),
            row(Some("sapient"), None, 100),
            row(None, Some("kobold"), 150),
        ];
        let merged = offerings(&content, &rows);
        let kobold = content.creature_id("kobold").expect("a kobold");
        let rat = content.creature_id("rat").expect("a rat");
        let corpse = |of| Stack::new(content.corpse_of(of).expect("a corpse"), 1);
        assert_eq!(merged.for_stack(&content, &corpse(kobold)), Some(100));
        assert_eq!(merged.for_stack(&content, &corpse(rat)), Some(50), "any");
        assert_eq!(merged.for_living(&content, kobold), Some(150));
        assert_eq!(merged.for_living(&content, rat), None, "no row for a rat");
    }

    #[test]
    fn rows_of_no_key_two_keys_unknown_names_or_past_the_scale_are_refused() {
        let content = content();
        let one_key = "a row names one `class`, `object`, `corpse`, or `living`";
        let any = OfferingRow {
            living: Some(ANY.into()),
            ..OfferingRow::default()
        };
        let object = OfferingRow {
            object: Some("gold_coin".into()),
            ..class("coins")
        };
        let corpse = OfferingRow {
            corpse: Some("unicorn".into()),
            ..OfferingRow::default()
        };
        let worth = OfferingRow {
            worth: 1001,
            ..class("coins")
        };
        for (row, dark, message) in [
            (OfferingRow::default(), true, one_key),
            (object, true, one_key),
            (corpse, true, "no trait `unicorn`"),
            (worth, true, "every `worth` is 0 to 1000"),
            (any.clone(), false, "only a god of the wicked side"),
        ] {
            let said = check(&content, &[row], &[], dark).expect_err(message);
            assert!(said.contains(message), "{said}");
        }
        assert_eq!(check(&content, &[any], &[], true), Ok(()));
        let offence = |strain| OffenceRow {
            corpse: Some("spider".into()),
            strain,
            ..OffenceRow::default()
        };
        assert_eq!(check(&content, &[], &[offence(1000)], false), Ok(()));
        let said = check(&content, &[], &[offence(1001)], false).expect_err("past the scale");
        assert!(said.contains("every `strain` is 0 to 1000"), "{said}");
    }
}
