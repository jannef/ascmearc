//! A hidden cave's fields (docs/design/level-generators.md §4; `mapgen/hidden_cave.rs`): `cave`
//! (what the placing step lays inside: finds, veins in its walls, fungus, light crystals) and
//! `dwellers` (the dead who wait there: a count and a weighted list of creature types). Such an
//! effect is `sealed = "dig"`, and no generator draws it for a room: only the hidden cave step
//! makes one.

use super::CreatureId;
use serde::Deserialize;

/// What a hidden cave holds besides its dead (`cave = { finds = [1, 2], ... }`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cave {
    /// Loot cells per pocket, `[least, most]`: the first pocket's a grade better than the
    /// floor's (magic at least), each further pocket's a grade better again.
    pub finds: [u8; 2],
    /// Veins of ore started in the walls of each cave, `[least, most]`, besides the one that
    /// leads to its breach.
    pub veins: [u8; 2],
    /// Those veins' ore is drawn this many dangers deeper than the floor's: richer.
    pub richer: u8,
    /// Percent of its floor laid as glowing fungus.
    pub fungus: u8,
    /// Light crystals standing at the dead ends of its passages, `[least, most]`.
    pub crystals: [u8; 2],
}

impl Cave {
    pub(super) fn check(&self) -> Result<(), String> {
        let ranges = [self.finds, self.veins, self.crystals];
        if ranges.iter().any(|[least, most]| least > most) {
            Err("cave: `finds`, `veins`, and `crystals` are [least, most]".into())
        } else if self.fungus > 100 {
            Err("cave: `fungus` is a percent".into())
        } else {
            Ok(())
        }
    }
}

/// `dwellers = { count = [1, 3], types = [["skeleton", 6], ["ghost", 2]] }`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct DwellersSpec {
    count: [u8; 2],
    types: Vec<(String, u32)>,
}

/// The dead a hidden cave holds: `count` of them, `[least, most]`, each drawn by weight among
/// `types` at or under the floor's danger. The placing step sets them on its floor; they are the
/// one kind of creature ever placed in a sealed room besides a mimic in a chest's stead.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dwellers {
    pub count: [u8; 2],
    /// The types and their weights, resolved once the creatures load
    /// (`RoomEffects::resolve_populations`).
    pub types: Vec<(CreatureId, u32)>,
    /// `types` as data names them, until resolved.
    pub(super) names: Vec<(String, u32)>,
}

impl DwellersSpec {
    pub(super) fn resolve(self) -> Result<Dwellers, String> {
        let [least, most] = self.count;
        if least > most {
            return Err("dwellers: `count` is [least, most]".into());
        }
        if self.types.is_empty() || self.types.iter().all(|(_, w)| *w == 0) {
            return Err("dwellers: `types` weighs something".into());
        }
        Ok(Dwellers {
            count: self.count,
            types: Vec::new(),
            names: self.types,
        })
    }
}
