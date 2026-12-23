//! Gathering herbs (`assets/data/herbs.toml`: Herbalism): what the
//! glowing fungus gives, how long a gather takes, and how many herbs it finds.
//!
//! The rule itself lives in `world/skills/gather.rs`.

use super::table::Ref;
use super::{ObjectDef, ObjectId, SkillDef, TerrainDef, TerrainId};
use crate::dice::Dice;
use crate::skills::SkillId;
use serde::Deserialize;

/// The rules of gathering that live in data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HerbRules {
    /// The terrain herbs are gathered from (the glowing fungus).
    pub terrain: TerrainId,
    /// The terrain a cell of it becomes once gathered from (picked-over fungus): it gives nothing
    /// more.
    pub picked: TerrainId,
    /// How long a gather takes, in seconds of game time.
    pub seconds: u32,
    /// How many herbs a trained gatherer finds, before Herbalism.
    pub count: Dice,
    /// Herbalism's value that gives one more.
    pub value_per_count: u16,
    /// The skill a gatherer must be trained in, whose value gives more (Herbalism).
    pub skill: SkillId,
    /// The herbs, in file order.
    pub herbs: Vec<Herb>,
}

/// One herb of the table: its weight at each item level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Herb {
    /// The object it is.
    pub object: ObjectId,
    /// Its weight at item level 1.
    pub find: u32,
    /// Added to the weight for each item level past the first (it may be negative).
    pub deeper: i32,
    /// The first item level it is found on.
    pub level: u8,
}

impl Herb {
    /// Its weight at item level `level`: 0 below its own level, else `find` plus `deeper` for
    /// each level past the first, never below 0.
    pub fn weight_at(&self, level: u8) -> u32 {
        let level = level.max(1);
        if level < self.level {
            return 0;
        }
        let weight = i64::from(self.find) + i64::from(self.deeper) * i64::from(level - 1);
        u32::try_from(weight.max(0)).unwrap_or(u32::MAX)
    }
}

impl HerbRules {
    /// The table at item level `level`: every herb with a weight above 0 there, in file order.
    pub fn at(&self, level: u8) -> Vec<(ObjectId, u32)> {
        (self.herbs.iter())
            .map(|h| (h.object, h.weight_at(level)))
            .filter(|&(_, w)| w > 0)
            .collect()
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct HerbsFile {
    terrain: Ref<TerrainDef>,
    picked: Ref<TerrainDef>,
    seconds: u32,
    count: Dice,
    value_per_count: u16,
    skill: Ref<SkillDef>,
    herb: Vec<HerbSpec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HerbSpec {
    object: Ref<ObjectDef>,
    find: u32,
    #[serde(default)]
    deeper: i32,
    #[serde(default = "super::de::n_u8::<1>")]
    level: u8,
}

impl super::table::Rules for HerbRules {
    const PATH: &'static str = "data/herbs.toml";
    type File = HerbsFile;

    fn resolve(parsed: HerbsFile, content: &super::Content) -> Result<Self, String> {
        let (terrain, picked) = (parsed.terrain.id(), parsed.picked.id());
        if picked == terrain {
            return Err("`picked` must be another terrain than `terrain`".into());
        }
        if content.terrain(terrain).walkable && !content.terrain(picked).walkable {
            return Err("`picked` must be walkable, as `terrain` is".into());
        }
        let skill = parsed.skill.id();
        if parsed.seconds == 0 {
            return Err("`seconds` must be at least 1".into());
        }
        if parsed.value_per_count == 0 {
            return Err("`value_per_count` must be 1 or more".into());
        }
        let mut herbs: Vec<Herb> = Vec::new();
        for spec in parsed.herb {
            let object = spec.object.id();
            let name = &content.object(object).id;
            if !content.object(object).stackable {
                return Err(format!("herb `{name}` must be stackable"));
            }
            if herbs.iter().any(|h| h.object == object) {
                return Err(format!("herb `{name}` is listed twice"));
            }
            if spec.find == 0 {
                return Err(format!("herb `{name}`: `find` must be above 0"));
            }
            if spec.level == 0 {
                return Err(format!("herb `{name}`: `level` must be 1 or more"));
            }
            herbs.push(Herb {
                object,
                find: spec.find,
                deeper: spec.deeper,
                level: spec.level,
            });
        }
        if herbs.is_empty() {
            return Err("there must be at least one `[[herb]]`".into());
        }
        Ok(HerbRules {
            terrain,
            picked,
            seconds: parsed.seconds,
            count: parsed.count,
            value_per_count: parsed.value_per_count,
            skill,
            herbs,
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::content::{Content, ContentFiles};

    #[test]
    fn every_herb_is_a_stackable_material() {
        let content = crate::test_support::builtin();
        let rules = content.herbs();
        // Every herb is a known stackable material.
        for herb in &rules.herbs {
            assert!(content.object(herb.object).stackable);
        }
    }

    #[test]
    fn bad_files_are_refused_and_the_file_is_optional() {
        let text = include_str!("../../../../assets/data/herbs.toml");
        for (from, to, says) in [
            ("seconds = 300", "seconds = 0", "`seconds`"),
            (
                "skill = \"herbalism\"",
                "skill = \"nothing\"",
                "unknown skill",
            ),
            (
                "terrain = \"fungus\"",
                "terrain = \"moss\"",
                "unknown terrain",
            ),
            (
                "picked = \"picked_fungus\"",
                "picked = \"moss\"",
                "unknown terrain",
            ),
            (
                "picked = \"picked_fungus\"",
                "picked = \"fungus\"",
                "another terrain",
            ),
            (
                "picked = \"picked_fungus\"",
                "picked = \"wall\"",
                "walkable",
            ),
            (
                "object = \"glowcap\"",
                "object = \"nothing\"",
                "unknown object",
            ),
            (
                "object = \"glowcap\"",
                "object = \"long_sword\"",
                "stackable",
            ),
            ("object = \"comfrey\"", "object = \"glowcap\"", "twice"),
            ("find = 40", "find = 0", "`find`"),
            ("level = 6", "level = 0", "`level`"),
            (
                "value_per_count = 50",
                "value_per_count = 0",
                "`value_per_count`",
            ),
        ] {
            let bad = text.replace(from, to);
            assert_ne!(bad, text, "{from}");
            let mut files = ContentFiles::builtin();
            files.insert("data/herbs.toml", &bad);
            let error = Content::load(&files).expect_err(from).to_string();
            assert!(error.contains(says), "{from}: {error}");
        }
    }
}
