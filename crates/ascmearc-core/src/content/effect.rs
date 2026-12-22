//! Spell effects (`assets/data/effects.toml`): the names of what spells, breaths, traps, and gifts
//! are seen as, and the shape of each. What each looks like is the client's, by its name
//! (`data/looks/effects.toml`).

use super::ContentError;
use super::table::Table;
use serde::Deserialize;

/// What an effect covers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EffectShape {
    /// A ball over the cells around a center (a fireball): [`crate::SpellShape::Burst`].
    #[default]
    Burst,
    /// A line along a path (a lightning bolt): [`crate::SpellShape::Bolt`].
    Bolt,
}

super::table::record!(EffectDef = "spell effect");

/// One spell effect.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EffectDef {
    pub id: String,
    pub shape: EffectShape,
    /// Bursts: the radius of the dev action's burst (traps and spells give their own).
    #[serde(default = "super::de::n_i32::<1>")]
    pub radius: i32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EffectFile {
    effect: Vec<EffectDef>,
}

/// Parses and checks `data/effects.toml`: the effects in file order, each id one that action
/// text can name.
pub(super) fn parse(file: &str, text: &str) -> Result<Table<EffectDef>, ContentError> {
    let parsed: EffectFile =
        toml::from_str(text).map_err(|e| ContentError::new(file, e.to_string()))?;
    let bad = |c: char| matches!(c, ':' | '@' | '>') || c.is_whitespace();
    if let Some(e) = parsed.effect.iter().find(|e| e.id.contains(bad)) {
        let m = format!(
            "effect `{}`: an id is a word without `:`, `@`, `>`, or spaces",
            e.id
        );
        return Err(ContentError::new(file, m));
    }
    Table::new(parsed.effect.into_iter().map(|e| (file, e)))
}
