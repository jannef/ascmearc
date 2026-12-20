//! Damage types (`assets/data/damage_types.toml`): what kind of harm a
//! blow, a missile, a trap, or a spell does, as data names them: the physical subtypes
//! (slashing, piercing, bludgeoning) and the elements (fire, cold, electricity, acid, poison).
//!
//! The list is ordered: a [`DamageTypeId`] is an index into it, in the content fingerprint, so
//! a new type is a new `[[type]]` entry (never a reordering). Every type has an `id`, a `name`
//! (as the player reads it: "fire"), whether it is `physical` (Protection soaks only physical
//! damage), and the verbs its blows are said with (`verb` "burns", `you` "burn"). Exactly one
//! type may be marked `unarmed = true`: bare hands, kicks, and shield bashes do that kind.
//! Presentation reads two more: whether its harm draws `blood` (default yes;
//! fire sears), and the `char` it leaves where it burns, a light and a heavy colour (none: it
//! leaves none).

use super::table::Table;
use super::ContentError;
use crate::color::Rgb;
use serde::{Deserialize, Serialize};

/// Index of a damage type in [`super::Content::damage_types`], in file order (in the content
/// fingerprint).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct DamageTypeId(pub u8);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DamageTypeFile {
    #[serde(rename = "type")]
    types: Vec<DamageTypeDef>,
}

/// The char a type leaves on what it burns (`data/damage_types.toml` `char`): its colour where
/// a little has burned (soot), and where the cell is charred through; between, mixed by amount
/// ([`crate::scorch`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CharColors {
    pub light: Rgb,
    pub heavy: Rgb,
}

/// A damage type, in file order.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DamageTypeDef {
    pub id: String,
    /// As the player reads it: "slashing", "fire".
    pub name: String,
    /// Whether Protection soaks it (the physical subtypes); elements ignore armour.
    #[serde(default)]
    pub physical: bool,
    /// What a blow of it does to its target: "slashes", "burns" ("The kobold slashes you.").
    pub verb: String,
    /// The same in the player's person: "slash", "burn" ("You slash the kobold.").
    pub you: String,
    /// Whether bare hands, kicks, and shield bashes do this kind (one type at most).
    #[serde(default)]
    pub unarmed: bool,
    /// Whether its harm draws blood: a blow of two kinds draws it if the kind
    /// that struck does. Fire sears instead.
    #[serde(default = "super::de::yes")]
    pub blood: bool,
    /// The char it leaves on floors and walls where it burns (fire's), if any.
    pub char: Option<CharColors>,
}

super::table::record!(DamageTypeDef: DamageTypeId = "damage type");

/// Parses `data/damage_types.toml`: at most one type is `unarmed` (the one bare hands do).
pub(super) fn parse(file: &str, text: &str) -> Result<Table<DamageTypeDef>, ContentError> {
    let err = |m: String| ContentError::new(file, m);
    let parsed: DamageTypeFile = toml::from_str(text).map_err(|e| err(e.to_string()))?;
    let types = Table::new(parsed.types.into_iter().map(|t| (file, t)))?;
    if types.iter().filter(|t| t.unarmed).count() > 1 {
        return Err(err("only one damage type is `unarmed`".into()));
    }
    Ok(types)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn types_parse_in_order_with_their_words() {
        let text = "[[type]]\nid = \"slashing\"\nname = \"slashing\"\nphysical = true\n\
                    verb = \"slashes\"\nyou = \"slash\"\n\
                    [[type]]\nid = \"fire\"\nname = \"fire\"\nverb = \"burns\"\nyou = \"burn\"\n\
                    [[type]]\nid = \"bludgeoning\"\nname = \"bludgeoning\"\nphysical = true\n\
                    verb = \"strikes\"\nyou = \"strike\"\nunarmed = true\n";
        let types = parse("t.toml", text).expect("parses");
        assert_eq!(types.len(), 3);
        assert!(types[0].physical && !types[1].physical);
        assert_eq!(
            (types[1].verb.as_str(), types[1].you.as_str()),
            ("burns", "burn")
        );
        assert!(types[2].unarmed && !types[0].unarmed);
    }

    #[test]
    fn bad_type_files_are_refused() {
        let one = "[[type]]\nid = \"fire\"\nname = \"fire\"\nverb = \"burns\"\nyou = \"burn\"\n";
        for (bad, why) in [
            (format!("{one}{one}"), "duplicate damage type id `fire`"),
            (
                format!(
                    "{one}[[type]]\nid = \"cold\"\nname = \"cold\"\nverb = \"chills\"\n\
                     you = \"chill\"\nunarmed = true\n[[type]]\nid = \"acid\"\nname = \"acid\"\n\
                     verb = \"burns\"\nyou = \"burn\"\nunarmed = true\n"
                ),
                "only one damage type is `unarmed`",
            ),
        ] {
            let error = parse("t.toml", &bad).expect_err(why);
            assert!(error.message.contains(why), "{error}");
        }
    }
}
