//! Gems: ten gems from smokestone to diamond, each with a size and a cut.
//!
//! A gem is a material of its own (`assets/data/materials/emerald.toml`) with a `gem` table: its
//! colour, what a plain one is worth in gold, and how often loot finds it ([`GemDef`]). What
//! every gem shares lives in `assets/data/gems.toml` ([`Gems`]): the object a loose gem is, the
//! sizes and cuts (ordered, each a value multiplier; sizes weigh
//! something, and both shift up with the item level in loot), and where items of each class are set with a
//! gem (an ornament: a part of the item, [`Ornament`]).
//!
//! A gem's worth is its `value` × its size's × its cut's multiplier ([`Gems::value`]); the plain
//! size and cut (`plain = true`, ×1 both) are what names leave unsaid ("a ruby", "a large fine
//! emerald") and what a placed gem is unless it says otherwise. A rough cut (`rough = true`:
//! uncut) is named before the size ("an uncut tiny garnet"), drawn duller, and never set in an
//! item.

use super::ContentError;
use super::item_class::{ItemClassDef, ItemClassId};
use super::object::{MAX_VALUE, ObjectDef, ObjectId};
use super::part::{PartDef, PartId};
use super::table::{Ref, Table};
use crate::color::Rgb;
use serde::Deserialize;

/// How much of its colour's saturation a rough (uncut) gem shows, in percent.
pub const ROUGH_SATURATION: u32 = 50;

/// What makes a material a gem: `gem = { color = "#2ea05a", value = 300, rarity = 5 }` in its
/// file.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GemDef {
    /// Its colour: a loose gem's glyph, and the glyph of an item that takes its gem's colour (a
    /// ring set with it).
    pub color: Rgb,
    /// What a plain one (of the plain size and cut) is worth, in gold coins ([`Gems::value`]
    /// clamps the worth of a gem to 1 to [`MAX_VALUE`]).
    pub value: u32,
    /// How often loot finds it among the gems: a weight (0: never found, but it may be placed).
    pub rarity: u32,
    /// "rubies"; the material's name plus `s` if absent.
    pub plural: Option<String>,
}

/// Index of a gem size in [`Gems::sizes`], smallest first. Stacks save sizes by id, so sizes
/// are not in the save fingerprint.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GemSizeId(pub u8);

/// Index of a cut in [`Gems::cuts`], roughest first. Stacks save cuts by id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CutId(pub u8);

/// A gem's size and cut: what a loose gem or an ornament is besides its gem.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Cutting {
    pub size: GemSizeId,
    pub cut: CutId,
}

super::table::record!(GemSize: GemSizeId = "gem size");
super::table::record!(Cut: CutId = "cut");

/// A gem size.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GemSize {
    pub id: String,
    /// As names write it: "large".
    pub name: String,
    /// What it multiplies a gem's value by, in percent.
    pub value: u32,
    /// What a loose gem of this size weighs, in grams.
    pub weight: u32,
    /// Its weight in loot at item level 1, and what each item level above adds.
    pub find: u32,
    pub per_level: u32,
}

/// A cut.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cut {
    pub id: String,
    /// As names write it: "fine", "uncut".
    pub name: String,
    /// What it multiplies a gem's value by, in percent.
    pub value: u32,
    /// Its weight in loot at item level 1, and what each item level above adds.
    pub find: u32,
    pub per_level: u32,
    /// Not cut at all: named before the size ("an uncut tiny garnet"), drawn duller, never set
    /// in an item.
    pub rough: bool,
}

/// Where the items of one class are set with a gem when loot ornaments them: the part it
/// becomes, and how often.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ornament {
    pub class: ItemClassId,
    /// The part the gem is set as (`pommel`, `setting`), unless the object names its own
    /// (`ornament` in its file).
    pub part: PartId,
    /// Percent of the class's loot set with a gem.
    pub chance: u8,
    /// The item takes its gem's colour (a ring).
    pub colour: bool,
}

/// What every gem shares (`data/gems.toml`).
#[derive(Clone, Debug)]
pub struct Gems {
    /// The object a loose gem is: what it is made of is its gem, with a size and cut.
    pub object: ObjectId,
    sizes: Table<GemSize>,
    cuts: Table<Cut>,
    plain: Cutting,
    ornaments: Vec<Ornament>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GemsFile {
    object: Ref<ObjectDef>,
    size: Vec<SizeSpec>,
    cut: Vec<CutSpec>,
    #[serde(default)]
    ornament: Vec<OrnamentSpec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SizeSpec {
    id: String,
    name: String,
    value: u32,
    weight: u32,
    find: u32,
    #[serde(default)]
    per_level: u32,
    #[serde(default)]
    plain: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CutSpec {
    id: String,
    name: String,
    value: u32,
    find: u32,
    #[serde(default)]
    per_level: u32,
    #[serde(default)]
    plain: bool,
    #[serde(default)]
    rough: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OrnamentSpec {
    class: Ref<ItemClassDef>,
    part: Ref<PartDef>,
    chance: u8,
    #[serde(default)]
    colour: bool,
}

/// The one entry of `plain` that is true, as an index: names leave it unsaid.
fn the_plain(what: &str, plain: impl Iterator<Item = bool>) -> Result<u8, String> {
    let marked: Vec<usize> = (plain.enumerate())
        .filter_map(|(i, p)| p.then_some(i))
        .collect();
    match marked.as_slice() {
        [one] => Ok(*one as u8),
        _ => Err(format!(
            "exactly one {what} is `plain = true`: the one names leave unsaid"
        )),
    }
}

impl Gems {
    /// Parses `data/gems.toml`.
    pub(super) fn parse(
        file: &str,
        text: &str,
        objects: &[ObjectDef],
        classes: &[ItemClassDef],
    ) -> Result<Self, ContentError> {
        let err = |m: String| ContentError::new(file, m);
        let parsed: GemsFile = toml::from_str(text).map_err(|e| err(e.to_string()))?;
        let object = parsed.object.id();
        let def = &objects[usize::from(object.0)];
        if def.kind.is_some() || def.food.is_some() || def.slot.is_some() {
            return Err(err(format!(
                "`object = \"{}\"`: a loose gem is no magic item, food, or equipment",
                def.id
            )));
        }
        let mut sizes = Table::default();
        for s in &parsed.size {
            let size = GemSize {
                id: s.id.clone(),
                name: s.name.clone(),
                value: s.value,
                weight: s.weight,
                find: s.find,
                per_level: s.per_level,
            };
            sizes.push(file, size)?;
        }
        let mut cuts = Table::default();
        for c in &parsed.cut {
            let cut = Cut {
                id: c.id.clone(),
                name: c.name.clone(),
                value: c.value,
                find: c.find,
                per_level: c.per_level,
                rough: c.rough,
            };
            cuts.push(file, cut)?;
        }
        let plain = Cutting {
            size: GemSizeId(the_plain("size", parsed.size.iter().map(|s| s.plain)).map_err(err)?),
            cut: CutId(the_plain("cut", parsed.cut.iter().map(|c| c.plain)).map_err(err)?),
        };
        let mut ornaments: Vec<Ornament> = Vec::with_capacity(parsed.ornament.len());
        for o in &parsed.ornament {
            let class = o.class.id();
            if ornaments.iter().any(|x| x.class == class) {
                let class = &classes[usize::from(class.0)].id;
                return Err(err(format!(
                    "ornament of `{class}`: one ornament per class"
                )));
            }
            ornaments.push(Ornament {
                class,
                part: o.part.id(),
                chance: o.chance,
                colour: o.colour,
            });
        }
        for def in objects {
            let placed = ornaments.iter().any(|o| o.class == def.class);
            if !placed && def.ornament.is_some() {
                return Err(err(format!(
                    "object `{}` names its `ornament`, but its class has no `[[ornament]]` here",
                    def.id
                )));
            }
        }
        Ok(Self {
            object,
            sizes,
            cuts,
            plain,
            ornaments,
        })
    }

    /// The sizes, smallest first.
    pub fn sizes(&self) -> &[GemSize] {
        &self.sizes
    }

    /// The cuts, roughest first.
    pub fn cuts(&self) -> &[Cut] {
        &self.cuts
    }

    pub fn size(&self, id: GemSizeId) -> &GemSize {
        &self.sizes[usize::from(id.0)]
    }

    pub fn cut(&self, id: CutId) -> &Cut {
        &self.cuts[usize::from(id.0)]
    }

    pub fn size_id(&self, name: &str) -> Option<GemSizeId> {
        self.sizes.id(name)
    }

    pub fn cut_id(&self, name: &str) -> Option<CutId> {
        self.cuts.id(name)
    }

    /// The plain size and cut: what names leave unsaid, and what a placed gem is unless it says
    /// otherwise.
    pub fn plain(&self) -> Cutting {
        self.plain
    }

    /// Where the items of `class` are set with a gem, if loot ever sets them.
    pub fn ornament(&self, class: ItemClassId) -> Option<&Ornament> {
        self.ornaments.iter().find(|o| o.class == class)
    }

    /// Every class's ornament, in file order.
    pub fn ornaments(&self) -> &[Ornament] {
        &self.ornaments
    }

    /// What `gem` cut as `cutting` is worth, in gold coins: its value × its size's × its cut's
    /// multiplier, rounded to the nearest coin; at least 1, at most [`MAX_VALUE`].
    pub fn value(&self, gem: &GemDef, cutting: Cutting) -> u32 {
        let percent =
            u64::from(self.size(cutting.size).value) * u64::from(self.cut(cutting.cut).value);
        let value = (u64::from(gem.value) * percent + 5_000) / 10_000;
        u32::try_from(value.clamp(1, u64::from(MAX_VALUE))).unwrap_or(MAX_VALUE)
    }

    /// The sizes by their weight in loot at item level `level`, smallest first.
    pub fn size_weights(&self, level: u8) -> Vec<(GemSizeId, u32)> {
        let above = u32::from(level.max(1) - 1);
        (self.sizes.iter().enumerate())
            .map(|(i, s)| (GemSizeId(i as u8), s.find + s.per_level * above))
            .collect()
    }

    /// The cuts by their weight in loot at item level `level`, roughest first; `set`: only those
    /// an item may be set with (not rough).
    pub fn cut_weights(&self, level: u8, set: bool) -> Vec<(CutId, u32)> {
        let above = u32::from(level.max(1) - 1);
        (self.cuts.iter().enumerate())
            .filter(|(_, c)| !(set && c.rough))
            .map(|(i, c)| (CutId(i as u8), c.find + c.per_level * above))
            .collect()
    }
}

/// `color` as a rough gem shows it: [`ROUGH_SATURATION`] of its saturation, toward its own
/// grey (integer luma).
pub fn dull(color: Rgb) -> Rgb {
    let grey =
        (u32::from(color.r) * 299 + u32::from(color.g) * 587 + u32::from(color.b) * 114) / 1000;
    let mix = |c: u8| {
        let c = u32::from(c);
        let v = (c * ROUGH_SATURATION + grey * (100 - ROUGH_SATURATION) + 50) / 100;
        u8::try_from(v.min(255)).unwrap_or(255)
    };
    Rgb::new(mix(color.r), mix(color.g), mix(color.b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rough_gems_are_duller_but_keep_their_brightness() {
        let luma = |c: Rgb| {
            (f64::from(c.r) * 299.0 + f64::from(c.g) * 587.0 + f64::from(c.b) * 114.0) / 1000.0
        };
        let spread = |c: Rgb| c.r.max(c.g).max(c.b) - c.r.min(c.g).min(c.b);
        let ruby = Rgb::new(0xd3, 0x21, 0x3b);
        let sapphire = Rgb::new(0x21, 0x3b, 0xd3);
        for color in [ruby, sapphire] {
            let dulled = dull(color);
            assert!(spread(dulled) < spread(color), "{dulled:?}");
            assert!((luma(dulled) - luma(color)).abs() <= 1.0, "{dulled:?}");
        }
        let grey = Rgb::new(120, 120, 120);
        assert_eq!(dull(grey), grey);
    }
}
