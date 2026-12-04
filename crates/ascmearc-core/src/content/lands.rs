//! The lands of the overworld's local areas (`assets/data/lands.toml`; docs/dev/overworld.md):
//! for each [`Landscape`] with a local area of its own, the generator that grows it and its
//! numbers: its levels of the world fields (where woods, pines, rock, and pools stand), the chances of a pond, a brook, and ruins, the deer, the
//! wild beast, and the glade kept clear around the middle. `mapgen/local/` builds by them.
//!
//! Every land has a table, and only lands: a road cell is made as the land of most of its
//! neighbors, and river and lake cells have no local area. Without the file the lands are
//! [`Lands::default`], the numbers the file held when it was made.

use super::{ContentError, Landscape};
use serde::Deserialize;
use std::collections::BTreeMap;

/// The landscapes that are land, each with its table.
const LANDS: [Landscape; 6] = [
    Landscape::Plains,
    Landscape::Grassland,
    Landscape::Forest,
    Landscape::DenseForest,
    Landscape::Hills,
    Landscape::Swamp,
];

/// The landscapes that are not land: they get no table.
const NOT_LANDS: [Landscape; 3] = [Landscape::Road, Landscape::River, Landscape::Lake];

/// How a land's local areas are grown: today one cover function per land (`cover.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LandKind {
    /// Dry grass with greener hollows, tall grass, a copse or a lone tree, bushes, boulders.
    Plains,
    /// Green meadows of tall grass and flowers, copses, lone trees.
    Grassland,
    /// Woods of leafy trees and stands of pines, with grassy clearings.
    Forest,
    /// Thick woods, mostly pines, crossed by game trails.
    DenseForest,
    /// Rocky slopes, crags with fallen boulders, a few pines, a standing stone.
    Hills,
    /// Marsh with pools fringed with reeds, hummocks, willows, dead trees.
    Swamp,
}

/// A land's wild beast and how many roam (as the deer graze).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Beast {
    /// The creature's id (checked against `data/creatures/` when the file loads).
    pub creature: String,
    /// How many, least and most.
    pub count: (i32, i32),
}

/// A land's level of each world field (`mapgen/local/noise.rs`, docs/design/level-generators.md
/// §7.2), from 0 to 1000: where the field rises above it, the class it stands for (1000: never).
/// Near a side the levels blend halfway towards the neighbor's, so the classes run on across.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldLevels {
    /// Woods above it.
    pub canopy: i32,
    /// Young stands of pines above it (leafy trees below).
    pub age: i32,
    /// Rock (crags) above it.
    pub height: i32,
    /// Standing water (pools) above it.
    pub wetness: i32,
}

impl FieldLevels {
    /// Each level `f` of `self` and `other`'s together, in a field-by-field fold.
    pub fn zip(self, other: Self, f: impl Fn(i32, i32) -> i32) -> Self {
        Self {
            canopy: f(self.canopy, other.canopy),
            age: f(self.age, other.age),
            height: f(self.height, other.height),
            wetness: f(self.wetness, other.wetness),
        }
    }
}

/// One land: its generator and its numbers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LandDef {
    pub kind: LandKind,
    /// Its levels of the world fields.
    pub levels: FieldLevels,
    /// Percent chance of a pond.
    pub pond: u32,
    /// Percent chance of a brook, where no river runs beside the area.
    pub brook: u32,
    /// Percent chance of ruins (an outdoor vault).
    pub ruins: u32,
    /// How many deer graze, least and most.
    pub deer: (i32, i32),
    pub beast: Option<Beast>,
    /// Half-width of the glade kept clear around the middle, in columns, least and most.
    pub glade: (i32, i32),
}

/// Every land's [`LandDef`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lands {
    lands: BTreeMap<Landscape, LandDef>,
}

impl Lands {
    /// The land of `landscape`; `None` for a road, a river, or a lake.
    pub fn get(&self, landscape: Landscape) -> Option<&LandDef> {
        self.lands.get(&landscape)
    }
}

impl Default for Lands {
    fn default() -> Self {
        let land =
            |kind, [canopy, age, height, wetness]: [i32; 4], (pond, brook, ruins), deer, glade| {
                LandDef {
                    kind,
                    levels: FieldLevels {
                        canopy,
                        age,
                        height,
                        wetness,
                    },
                    pond,
                    brook,
                    ruins,
                    deer,
                    beast: None,
                    glade,
                }
            };
        let beast = |creature: &str| {
            Some(Beast {
                creature: creature.to_string(),
                count: (0, 1),
            })
        };
        let lands = [
            land(
                LandKind::Plains,
                [810, 675, 880, 1000],
                (25, 10, 15),
                (0, 1),
                (4, 6),
            ),
            land(
                LandKind::Grassland,
                [720, 715, 920, 1000],
                (45, 25, 15),
                (1, 2),
                (4, 6),
            ),
            LandDef {
                beast: beast("boar"),
                ..land(
                    LandKind::Forest,
                    [405, 590, 900, 1000],
                    (25, 35, 15),
                    (0, 2),
                    (7, 10),
                )
            },
            LandDef {
                beast: beast("lynx"),
                ..land(
                    LandKind::DenseForest,
                    [320, 445, 900, 1000],
                    (15, 25, 10),
                    (0, 1),
                    (6, 8),
                )
            },
            LandDef {
                beast: beast("badger"),
                ..land(
                    LandKind::Hills,
                    [770, 410, 730, 1000],
                    (15, 25, 30),
                    (0, 0),
                    (4, 6),
                )
            },
            land(
                LandKind::Swamp,
                [740, 1000, 1000, 605],
                (0, 0, 10),
                (0, 0),
                (4, 6),
            ),
        ];
        Self {
            lands: LANDS.into_iter().zip(lands).collect(),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LandSpec {
    generator: GeneratorSpec,
    levels: FieldLevels,
    pond: u32,
    brook: u32,
    ruins: u32,
    deer: (i32, i32),
    #[serde(default)]
    beast: Option<BeastSpec>,
    glade: (i32, i32),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GeneratorSpec {
    kind: LandKind,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BeastSpec {
    creature: String,
    count: (i32, i32),
}

impl Lands {
    /// Parses `data/lands.toml`: a table for every land and none for a road, a river, or a lake;
    /// shares in permille and chances in percent; ranges least first; beasts that are known
    /// creatures.
    fn parse(file: &str, text: &str, content: &super::Content) -> Result<Self, ContentError> {
        let err = |m: String| ContentError::new(file, m);
        let parsed: BTreeMap<String, LandSpec> =
            toml::from_str(text).map_err(|e| err(e.to_string()))?;
        let mut lands = BTreeMap::new();
        for (id, spec) in parsed {
            if let Some(not) = NOT_LANDS.iter().find(|l| l.id() == id) {
                return Err(err(format!(
                    "`[{id}]`: a {} has no local area of its own, so no table",
                    not.id()
                )));
            }
            let Some(landscape) = LANDS.into_iter().find(|l| l.id() == id) else {
                return Err(err(format!("`[{id}]`: no such landscape")));
            };
            let range = |key: &str, (lo, hi): (i32, i32)| {
                if lo < 0 || lo > hi {
                    return Err(err(format!(
                        "`{id}.{key}`: [{lo}, {hi}] must be least then most, from 0"
                    )));
                }
                Ok((lo, hi))
            };
            let percent = |key: &str, n: u32| {
                if n > 100 {
                    return Err(err(format!("`{id}.{key}`: {n} is over 100 percent")));
                }
                Ok(n)
            };
            let l = spec.levels;
            for (key, n) in [
                ("canopy", l.canopy),
                ("age", l.age),
                ("height", l.height),
                ("wetness", l.wetness),
            ] {
                if !(0..=1000).contains(&n) {
                    return Err(err(format!(
                        "`{id}.levels.{key}`: {n} is not a level from 0 to 1000"
                    )));
                }
            }
            let beast = match spec.beast {
                Some(b) => {
                    if content.creature_id(&b.creature).is_none() {
                        let c = &b.creature;
                        return Err(err(format!(
                            "`{id}.beast.creature`: unknown creature `{c}`"
                        )));
                    }
                    Some(Beast {
                        count: range("beast.count", b.count)?,
                        creature: b.creature,
                    })
                }
                None => None,
            };
            let def = LandDef {
                kind: spec.generator.kind,
                levels: spec.levels,
                pond: percent("pond", spec.pond)?,
                brook: percent("brook", spec.brook)?,
                ruins: percent("ruins", spec.ruins)?,
                deer: range("deer", spec.deer)?,
                beast,
                glade: range("glade", spec.glade)?,
            };
            lands.insert(landscape, def);
        }
        if let Some(missing) = LANDS.iter().find(|l| !lands.contains_key(l)) {
            let id = missing.id();
            return Err(err(format!(
                "`[{id}]` is missing: every land needs a table"
            )));
        }
        Ok(Self { lands })
    }
}

impl super::RulesFile for Lands {
    const PATH: &'static str = "data/lands.toml";

    fn parse(path: &str, text: &str, content: &super::Content) -> Result<Self, ContentError> {
        Self::parse(path, text, content)
    }
}

#[cfg(test)]
mod tests {
    use super::{LandKind, Lands};
    use crate::content::{Content, ContentFiles, Landscape};

    #[test]
    fn the_file_holds_what_the_default_does() {
        // The default repeats the numbers the file held when it was made (docs/dev/content.md).
        let content = crate::test_support::builtin();
        assert_eq!(content.lands(), &Lands::default());
        let forest = content.lands().get(Landscape::Forest).expect("forest");
        assert_eq!(forest.kind, LandKind::Forest);
        assert_eq!(
            forest.beast.as_ref().map(|b| b.creature.as_str()),
            Some("boar")
        );
        for landscape in [Landscape::Road, Landscape::River, Landscape::Lake] {
            assert!(content.lands().get(landscape).is_none());
        }
    }

    #[test]
    fn bad_files_are_refused_and_the_file_is_optional() {
        let builtin = ContentFiles::builtin();
        let text = builtin
            .get("data/lands.toml")
            .expect("lands.toml")
            .to_string();
        let road = "[road]\ngenerator = { kind = \"plains\" }\npond = 0\n\
                    brook = 0\nruins = 0\ndeer = [0, 0]\nglade = [4, 6]\n\
                    levels = { canopy = 0, age = 0, height = 0, wetness = 0 }\n";
        let cut = |land: &str| {
            let start = text.find(&format!("\n[{land}]\n")).expect(land);
            let end = text[start + 2..]
                .find("\n[")
                .map_or(text.len(), |i| start + 2 + i);
            format!("{}{}", &text[..start], &text[end..])
        };
        for (bad, why) in [
            (cut("hills"), "`[hills]` is missing"),
            (
                format!("{text}\n{road}"),
                "`[road]`: a road has no local area",
            ),
            (
                format!("{text}\n{}", road.replace("[road]", "[river]")),
                "`[river]`: a river",
            ),
            (
                format!("{text}\n{}", road.replace("[road]", "[lake]")),
                "`[lake]`: a lake",
            ),
            (
                text.replacen("pond = 25", "pond = 250", 1),
                "`plains.pond`: 250 is over 100",
            ),
            (
                text.replacen("creature = \"boar\"", "creature = \"nobody\"", 1),
                "`forest.beast.creature`: unknown creature `nobody`",
            ),
            (
                text.replacen("glade = [4, 6]", "glade = [6, 4]", 1),
                "`plains.glade`",
            ),
            (
                text.replacen("canopy = 810", "canopy = 1810", 1),
                "`plains.levels.canopy`: 1810 is not a level",
            ),
        ] {
            let mut files = ContentFiles::builtin();
            files.insert("data/lands.toml", &bad);
            let err = Content::load(&files).expect_err(why);
            assert!(err.message.contains(why), "{why}: {}", err.message);
            assert!(err.file.contains("data/lands.toml"), "{}", err.file);
        }
        let mut files = ContentFiles::builtin();
        files.remove("data/lands.toml");
        let content = Content::load(&files).expect("the lands' file is optional");
        assert_eq!(content.lands(), &Lands::default());
    }
}
