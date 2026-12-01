//! Cell masks (docs/design/particles.md §3.2, "Masks"): one bit a cell, set only on cells the
//! player sees now. The built-in ones are the client's, made from perception; the content adds up
//! to eight of its own, each a list of terrains (`[[mask]]`).

use crate::content::TerrainId;
use serde::Deserialize;

/// The built-in masks, by the name data writes: their bits are the mask texture's first byte.
const BUILT_IN: [(&str, MaskSet); 5] = [
    ("seen", MaskSet::SEEN),
    ("sky", MaskSet::SKY),
    ("ground", MaskSet::GROUND),
    ("still_water", MaskSet::STILL_WATER),
    ("roofed", MaskSet::ROOFED),
];

/// The mask the client sets itself and data never writes.
const MARKED: &str = "marked";

/// The most masks the content may add: the bits of the mask texture's second byte.
pub const CONTENT_MASKS: usize = 8;

/// A set of masks: the built-in ones in the low byte, the content's in the high one, in their
/// order in the data.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct MaskSet(u16);

impl MaskSet {
    pub const NONE: MaskSet = MaskSet(0);
    /// The cell is in sight.
    pub const SEEN: MaskSet = MaskSet(1);
    /// Under the open sky: not roofed, and not a building's wall or door beside a known roof.
    pub const SKY: MaskSet = MaskSet(1 << 1);
    /// Open ground: walkable, see-through, not water.
    pub const GROUND: MaskSet = MaskSet(1 << 2);
    /// Still water.
    pub const STILL_WATER: MaskSet = MaskSet(1 << 3);
    /// Under a roof.
    pub const ROOFED: MaskSet = MaskSet(1 << 4);
    /// Not in sight, but a running spell effect or a burning missile was seen over it. Set by
    /// the client, never written in data.
    pub const MARKED: MaskSet = MaskSet(1 << 5);

    /// The content mask with index `index` in the data's order.
    pub const fn content(index: usize) -> MaskSet {
        MaskSet(1 << (8 + index))
    }

    /// The bits as the mask texture and the rows hold them.
    pub const fn bits(self) -> u16 {
        self.0
    }

    pub const fn union(self, other: MaskSet) -> MaskSet {
        MaskSet(self.0 | other.0)
    }

    /// Whether every mask of `other` is in this set.
    pub const fn contains(self, other: MaskSet) -> bool {
        self.0 & other.0 == other.0
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }
}

/// A mask of the content's: the cells that have one of its terrains (and are in sight).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContentMask {
    pub id: String,
    /// The terrains' ids, as written.
    #[serde(rename = "terrain")]
    pub terrain_names: Vec<String>,
    /// The terrains, once the terrain table is loaded.
    #[serde(skip)]
    pub terrain: Vec<TerrainId>,
}

impl ContentMask {
    /// What is wrong with it by itself, if anything.
    pub(super) fn check(&self) -> Result<(), String> {
        if self.id == MARKED || BUILT_IN.iter().any(|(name, _)| *name == self.id) {
            return Err(format!(
                "mask `{}`: the game has a mask of that name",
                self.id
            ));
        }
        if self.terrain_names.is_empty() {
            return Err(format!("mask `{}`: it lists no terrain", self.id));
        }
        Ok(())
    }
}

/// The names of the content's masks, in order: what a kind's `over` and a placement's `where`
/// are read against.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct MaskNames(pub(super) Vec<String>);

impl MaskNames {
    /// The set `names` writes for `field`; an unknown name, or the client's `marked`, is refused.
    pub(super) fn set(&self, field: &str, names: &[String]) -> Result<MaskSet, String> {
        let mut set = MaskSet::NONE;
        for name in names {
            if name == MARKED {
                return Err(format!(
                    "`{field}`: the mask `marked` is set by the game, not written in data"
                ));
            }
            let built_in = (BUILT_IN.iter()).find_map(|(n, bit)| (n == name).then_some(*bit));
            let content = || {
                let index = self.0.iter().position(|n| n == name)?;
                Some(MaskSet::content(index))
            };
            let bit = built_in
                .or_else(content)
                .ok_or_else(|| format!("`{field}`: no mask `{name}`"))?;
            set = set.union(bit);
        }
        Ok(set)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_become_bits() {
        let names = MaskNames(vec!["grass".into(), "moss".into()]);
        let set = |list: &[&str]| {
            let list: Vec<String> = list.iter().map(|s| s.to_string()).collect();
            names.set("where", &list)
        };
        assert_eq!(set(&[]), Ok(MaskSet::NONE));
        assert_eq!(set(&["seen"]), Ok(MaskSet::SEEN));
        let both = set(&["sky", "moss"]).unwrap();
        assert_eq!(
            both.bits(),
            0b10_0000_0010,
            "the content's in the high byte"
        );
        assert!(both.contains(MaskSet::SKY) && !both.contains(MaskSet::GROUND));
        assert_eq!(set(&["fog"]).unwrap_err(), "`where`: no mask `fog`");
        assert_eq!(
            set(&["marked"]).unwrap_err(),
            "`where`: the mask `marked` is set by the game, not written in data"
        );
    }

    #[test]
    fn a_content_mask_has_its_own_name_and_terrains() {
        let mask = |id: &str, terrain: &[&str]| ContentMask {
            id: id.into(),
            terrain_names: terrain.iter().map(|s| s.to_string()).collect(),
            terrain: Vec::new(),
        };
        assert_eq!(mask("grass", &["grass"]).check(), Ok(()));
        assert_eq!(
            mask("sky", &["grass"]).check().unwrap_err(),
            "mask `sky`: the game has a mask of that name"
        );
        assert_eq!(
            mask("marked", &["grass"]).check().unwrap_err(),
            "mask `marked`: the game has a mask of that name"
        );
        assert_eq!(
            mask("grass", &[]).check().unwrap_err(),
            "mask `grass`: it lists no terrain"
        );
    }
}
