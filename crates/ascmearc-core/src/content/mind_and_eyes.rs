//! Minds and eyes (`assets/data/rules/mind_and_eyes.toml`, #2580): which creature types have a
//! mind to fear, fool, or charm, and which have eyes to meet a gaze or be dazzled.
//!
//! The one reader of each is [`Content::has_mind`] and [`Content::has_eyes`]: a type's own `mind`
//! or `eyes` (`CreatureDef::mind`, `CreatureDef::eyes`) wins; else a tag of the file's `mindless`
//! or `eyeless` list takes it away; an animated object never has a mind. Vitals are a separate
//! fact (`Content::has_vitals`: criticals and sneak attacks only). The file is optional: without
//! it the tags take nothing away (fixtures).

use super::{Content, ContentError, CreatureId};
use serde::Deserialize;

/// The tags that take a mind or eyes away.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MindEyesRules {
    /// The tags of the types with no mind: immune to fear, feints, and charms.
    pub mindless: Vec<String>,
    /// The tags of the types with no eyes: never gazed at, never dazzled, never fooled by
    /// invisibility.
    pub eyeless: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MindEyesFile {
    mindless: Vec<String>,
    eyeless: Vec<String>,
}

impl super::RulesFile for MindEyesRules {
    const PATH: &'static str = "data/rules/mind_and_eyes.toml";

    /// Parses the file: each tag of the tag form.
    fn parse(path: &str, text: &str, _content: &Content) -> Result<Self, ContentError> {
        let err = |m: String| ContentError::new(path, m);
        let parsed: MindEyesFile = toml::from_str(text).map_err(|e| err(e.to_string()))?;
        for (list, tags) in [("mindless", &parsed.mindless), ("eyeless", &parsed.eyeless)] {
            for tag in tags {
                super::tag::check(tag).map_err(|m| err(format!("`{list}`: {m}")))?;
            }
        }
        Ok(Self {
            mindless: parsed.mindless,
            eyeless: parsed.eyeless,
        })
    }
}

impl Content {
    /// Whether creature type `id` has a mind (module docs): what fear (Intimidate, War cry, a
    /// roar), a feint, and a charm need.
    pub fn has_mind(&self, id: CreatureId) -> bool {
        let def = self.creature(id);
        def.mind.unwrap_or_else(|| {
            def.animated.is_none()
                && !(self.mind_and_eyes().mindless.iter()).any(|t| self.has_tag(id, t))
        })
    }

    /// Whether creature type `id` has eyes (module docs): what a gaze and a flash need, and what
    /// invisibility fools.
    pub fn has_eyes(&self, id: CreatureId) -> bool {
        let def = self.creature(id);
        def.eyes
            .unwrap_or_else(|| !(self.mind_and_eyes().eyeless.iter()).any(|t| self.has_tag(id, t)))
    }
}

#[cfg(test)]
mod tests {
    use crate::content::{Content, ContentFiles};

    const PATH: &str = "data/rules/mind_and_eyes.toml";

    fn id(content: &Content, creature: &str) -> crate::content::CreatureId {
        content.creature_id(creature).expect(creature)
    }

    /// The tags, the overrides, and the animated: rats and the undead have no mind, elementals
    /// do; the thinking undead (a lich, a vampire, a ghost) have one by their own word, as the
    /// black pudding has none; a skeleton has eyes, a grave worm not.
    #[test]
    fn who_has_a_mind_and_who_has_eyes() {
        let content = crate::test_support::builtin();
        for (creature, mind, eyes) in [
            ("kobold", true, true),
            ("rat", false, true),
            ("skeleton", false, true),
            ("zombie", false, true),
            ("ghast", false, true),
            ("lich", true, true),
            ("vampire", true, true),
            ("ghost", true, true),
            ("fire_elemental", true, true),
            ("black_pudding", false, false),
            ("grave_worm", false, false),
            ("canoloth", true, false),
        ] {
            let c = id(&content, creature);
            assert_eq!(content.has_mind(c), mind, "{creature}: mind");
            assert_eq!(content.has_eyes(c), eyes, "{creature}: eyes");
        }
        let animated = (0..content.creature_defs().len() as u16)
            .map(crate::content::CreatureId)
            .find(|&c| content.creature(c).animated.is_some())
            .expect("an animated type");
        assert!(!content.has_mind(animated));
    }

    #[test]
    fn a_bad_tag_is_refused_and_without_the_file_the_tags_take_nothing() {
        let good = ContentFiles::builtin()
            .get(PATH)
            .expect("shipped")
            .to_string();
        let mut files = ContentFiles::builtin();
        files.insert(PATH, &good.replacen("\"vermin\"", "\"ver min\"", 1));
        let err = Content::load(&files).expect_err("a bad tag");
        assert!(err.message.contains("`mindless`"), "{}", err.message);
        let mut files = ContentFiles::builtin();
        files.remove(PATH);
        let content = Content::load(&files).expect("the file is optional");
        assert!(content.has_mind(id(&content, "rat")));
        assert!(content.has_eyes(id(&content, "grave_worm")));
        assert!(!content.has_mind(id(&content, "black_pudding")));
    }
}
