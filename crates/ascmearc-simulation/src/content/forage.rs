//! Foraging (`assets/data/forage.toml`): how long a forage takes,
//! and for each landscape of the wild its chance of finding food, what it finds, and how much.
//!
//! The rule itself lives in `world/skills/forage.rs`: who forages (anyone trained in a skill with the
//! `forage` benefit, Survival), where (the overworld and its local areas, on land with a row
//! here, never in water), and what comes of it.

use super::table::Ref;
use super::{Landscape, ObjectDef, ObjectId};
use crate::dice::Dice;
use serde::Deserialize;

/// The rules of foraging that live in data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ForageRules {
    /// How long a forage takes, in seconds of game time.
    pub seconds: u32,
    /// The grounds, in file order: at most one per landscape.
    pub grounds: Vec<ForageGround>,
}

/// What foraging on one landscape gives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ForageGround {
    pub landscape: Landscape,
    /// Percent of finding something, before what Survival adds.
    pub chance: u8,
    /// How many of the find.
    pub count: Dice,
    /// What may be found, each with its weight, in file order.
    pub finds: Vec<(ObjectId, u32)>,
    /// What a herbalist may find besides, each with its weight, in file order (none
    /// without a list).
    pub herbs: Vec<(ObjectId, u32)>,
}

impl ForageRules {
    /// The ground of `landscape`, if it can be foraged.
    pub fn ground(&self, landscape: Landscape) -> Option<&ForageGround> {
        self.grounds.iter().find(|g| g.landscape == landscape)
    }
}

impl ForageGround {
    /// The sum of the finds' weights.
    pub fn total_weight(&self) -> u32 {
        self.finds.iter().map(|(_, w)| *w).sum()
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ForageFile {
    seconds: u32,
    #[serde(default)]
    ground: Vec<GroundSpec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GroundSpec {
    landscape: Landscape,
    chance: u8,
    count: Dice,
    finds: Vec<FindSpec>,
    #[serde(default)]
    herbs: Vec<FindSpec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FindSpec {
    object: Ref<ObjectDef>,
    weight: u32,
}

impl super::table::Rules for ForageRules {
    const PATH: &'static str = "data/forage.toml";
    type File = ForageFile;

    fn resolve(parsed: ForageFile, _: &super::Content) -> Result<Self, String> {
        if parsed.seconds == 0 {
            return Err("`seconds` must be at least 1".into());
        }
        let mut grounds: Vec<ForageGround> = Vec::new();
        for spec in parsed.ground {
            if grounds.iter().any(|g| g.landscape == spec.landscape) {
                let name = spec.landscape.id();
                return Err(format!("ground `{name}` is listed twice"));
            }
            let objects = |list: Vec<FindSpec>| -> Vec<_> {
                list.into_iter()
                    .map(|f| (f.object.id(), f.weight))
                    .collect()
            };
            grounds.push(ForageGround {
                landscape: spec.landscape,
                chance: spec.chance,
                count: spec.count,
                finds: objects(spec.finds),
                herbs: objects(spec.herbs),
            });
        }
        Ok(Self {
            seconds: parsed.seconds,
            grounds,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::ForageRules;
    use crate::content::Landscape;
    use crate::content::table::tests::refused_rules;

    #[test]
    fn the_wild_gives_food_by_landscape() {
        let content = crate::test_support::builtin();
        let rules = content.forage();
        // Every land landscape has a row; roads and water none.
        for landscape in [
            Landscape::Plains,
            Landscape::Grassland,
            Landscape::Forest,
            Landscape::DenseForest,
            Landscape::Hills,
            Landscape::Swamp,
            Landscape::Farmland,
        ] {
            let ground = rules.ground(landscape).expect("a row");
            assert!(ground.total_weight() > 0, "{landscape:?}");
            for (object, _) in &ground.finds {
                assert!(content.object(*object).food.is_some());
            }
        }
        for landscape in [Landscape::Road, Landscape::River, Landscape::Lake] {
            assert!(rules.ground(landscape).is_none());
        }
        // A herbalist's extra find: glowcap and mandrake are the dungeon's.
        let id = |name| content.object_id(name).expect(name);
        for ground in &rules.grounds {
            for (herb, _) in &ground.herbs {
                assert!(![id("glowcap"), id("mandrake")].contains(herb));
            }
        }
    }

    #[test]
    fn bad_rows_are_refused() {
        refused_rules::<ForageRules>(&[
            ("\"berries\"", "\"nothing\"", "unknown object `nothing`"),
            (
                "\"grassland\"",
                "\"plains\"",
                "ground `plains` is listed twice",
            ),
            ("seconds = 600", "seconds = 0", "`seconds` must be"),
        ]);
    }
}
