//! Starting kits: what a new character carries, wields, and wears
//! at the start of a run. A class's `kit` (`data/classes/`) comes first, then the race's
//! (`data/races.toml`), then their birth sign's animal's and element's (`data/horoscope.toml`;
//! a hook, empty so far). [`crate::kit`] rolls one for a character.
//!
//! A kit is a list of lines, each one item (or a few of one, `"ration*2"`) as level files place
//! objects. A line is a string, an item carried, or a table:
//!
//! - `carry`, `wield`, or `wear` (exactly one): the item, carried in the pack, or wielded or
//!   readied (weapons, shields, missile weapons and missiles, tools) or worn (armour, cloaks,
//!   rings, amulets), each in the first free slot it fits;
//! - alternatives `"club|quarterstaff"`: one of them, rolled when the character is made;
//! - `trained`: only for a character whose class trained this weapon skill or fighting style (its
//!   fixed ranks, or the set of its choice that was picked): the berserker's great axe goes with
//!   axes, the thief's second dagger with Twin Blades;
//! - `trade`: only for a character whose class's `skill_choice` picked this skill: the
//!   commoner's knife goes with Woodcraft;
//! - `magic`: a base item made as loot makes it, its rarity rolled (`any`: perhaps magic,
//!   `magic`: magic or rare, `rare`), unidentified like any other;
//! - `prefer_trained`: among the alternatives, one of a weapon skill the character trains, if
//!   any (a background story's heirloom, `data/background/`);
//! - `fill`: a `wield` or `wear` line that only fills a slot still free once every other line
//!   of every kit is given, and is left out otherwise: a race's everyday clothes and shoes, worn
//!   unless the class's kit dressed the character already ([`crate::kit::roll`]).
//!
//! A class may add `random_scrolls = { count = "1d3", below_difficulty = 18 }`: that many spell
//! scrolls more, each drawn uniformly among the scrolls of the spells below that difficulty
//! ([`RandomScrolls`]).

use super::{Content, WeaponSkillId, object};
use crate::magic::LootGrade;
use crate::object::Stack;
use crate::skills::SkillId;
use serde::de::{self, MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use std::fmt;

/// How a kit item (or a creature's gear, [`super::gear`]) is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Keep {
    /// In the pack.
    Carry,
    /// Wielded or readied: in a hand, the missile weapon or missiles slot, or the Tool slot.
    Wield,
    /// Worn.
    Wear,
}

impl Keep {
    /// The field it is written with: `carry`, `wield`, or `wear`.
    pub const fn id(self) -> &'static str {
        match self {
            Keep::Carry => "carry",
            Keep::Wield => "wield",
            Keep::Wear => "wear",
        }
    }
}

/// One line of a kit as written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KitLineSpec {
    keep: Keep,
    /// Placements, `|` between alternatives.
    items: String,
    trained: Option<String>,
    trade: Option<String>,
    magic: Option<LootGrade>,
    prefer_trained: bool,
    fill: bool,
}

/// A line written as a table.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KitTable {
    carry: Option<String>,
    wield: Option<String>,
    wear: Option<String>,
    trained: Option<String>,
    trade: Option<String>,
    magic: Option<LootGrade>,
    #[serde(default)]
    prefer_trained: bool,
    #[serde(default)]
    fill: bool,
}

impl<'de> Deserialize<'de> for KitLineSpec {
    /// A string (an item carried) or a table.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Line;
        impl<'de> Visitor<'de> for Line {
            type Value = KitLineSpec;

            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str(
                    "an item carried (`\"ration*2\"`) or a table (`{ wield = \"dagger\" }`)",
                )
            }

            fn visit_str<E: de::Error>(self, items: &str) -> Result<KitLineSpec, E> {
                Ok(KitLineSpec {
                    keep: Keep::Carry,
                    items: items.to_string(),
                    trained: None,
                    trade: None,
                    magic: None,
                    prefer_trained: false,
                    fill: false,
                })
            }

            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<KitLineSpec, A::Error> {
                let t = KitTable::deserialize(de::value::MapAccessDeserializer::new(map))?;
                let kept = [
                    (Keep::Carry, t.carry),
                    (Keep::Wield, t.wield),
                    (Keep::Wear, t.wear),
                ];
                let mut given = kept.into_iter().filter_map(|(k, i)| Some((k, i?)));
                let (Some((keep, items)), None) = (given.next(), given.next()) else {
                    return Err(de::Error::custom(
                        "a kit line names its item once, with `carry`, `wield`, or `wear`",
                    ));
                };
                Ok(KitLineSpec {
                    keep,
                    items,
                    trained: t.trained,
                    trade: t.trade,
                    magic: t.magic,
                    prefer_trained: t.prefer_trained,
                    fill: t.fill,
                })
            }
        }
        deserializer.deserialize_any(Line)
    }
}

/// One line of a kit: one of its alternatives, kept so, if its conditions hold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KitItem {
    pub keep: Keep,
    /// The alternatives, one rolled when there are several; each the stacks its placement makes
    /// (one, but for several of a thing that does not stack, which are only carried).
    pub one_of: Vec<Vec<Stack>>,
    /// Only for a character whose class trained this weapon skill or fighting style.
    pub trained: Option<WeaponSkillId>,
    /// Only for a character whose class's `skill_choice` picked this skill.
    pub trade: Option<SkillId>,
    /// A base item made magic as loot is, at least this rare.
    pub magic: Option<LootGrade>,
    /// Among the alternatives, one of a weapon skill in `trained` if there is any.
    pub prefer_trained: bool,
    /// Only into a slot still free once every other line is given (`fill`), else left out.
    pub fill: bool,
}

impl KitItem {
    /// Whether it comes to a character whose class trained `trained` and picked them `trade`.
    pub fn applies(&self, trained: &[WeaponSkillId], trade: Option<SkillId>) -> bool {
        self.trained.is_none_or(|t| trained.contains(&t))
            && (self.trade.is_none() || self.trade == trade)
    }

    /// Which alternative a character trained in `trained` gets: one draw from `rng` when there
    /// is a choice (none for a single one). With `prefer_trained`, the choice is among the
    /// alternatives of a weapon skill in `trained`, when there are any.
    pub fn pick(
        &self,
        content: &Content,
        rng: &mut crate::rng::Rng,
        trained: &[WeaponSkillId],
    ) -> usize {
        let fits = |stacks: &Vec<Stack>| {
            (stacks.iter()).any(|s| {
                content
                    .object(s.object)
                    .skill
                    .is_some_and(|k| trained.contains(&k))
            })
        };
        let preferred: Vec<usize> = match self.prefer_trained {
            true => (0..self.one_of.len())
                .filter(|&i| fits(&self.one_of[i]))
                .collect(),
            false => Vec::new(),
        };
        match (preferred.len(), self.one_of.len()) {
            (0, 0 | 1) => 0,
            (0, n) => rng.index(n),
            (1, _) => preferred[0],
            (n, _) => preferred[rng.index(n)],
        }
    }
}

/// A starting kit: its lines in order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Kit(pub Vec<KitItem>);

impl Kit {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn items(&self) -> &[KitItem] {
        &self.0
    }
}

/// A class's `random_scrolls` as written.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RandomScrollsSpec {
    /// How many, rolled when the character is made.
    count: crate::dice::Dice,
    /// Only scrolls of spells of a difficulty below this one.
    below_difficulty: u8,
}

/// Random spell scrolls a class's kit adds (the casters'): `count` of them, each one of
/// `scrolls`, drawn uniformly.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RandomScrolls {
    pub count: crate::dice::Dice,
    /// The scroll objects that may come, one per spell below the difficulty, in spell order.
    pub scrolls: Vec<super::ObjectId>,
}

/// Resolves a class's `random_scrolls` against `content`: the scroll of each spell of a
/// difficulty below `below_difficulty` ([`Content::scroll_of`]), in spell order.
pub(super) fn resolve_scrolls(
    spec: &RandomScrollsSpec,
    content: &Content,
) -> Result<RandomScrolls, String> {
    let scrolls: Vec<super::ObjectId> = (0..content.spells().len())
        .map(|i| super::SpellId(u16::try_from(i).expect("spell ids fit")))
        .filter(|&spell| content.spell(spell).difficulty < spec.below_difficulty)
        .filter_map(|spell| content.scroll_of(spell))
        .collect();
    // The draw indexes the list.
    if scrolls.is_empty() {
        return Err(format!(
            "`random_scrolls`: no spell scroll of a spell below difficulty {}",
            spec.below_difficulty
        ));
    }
    Ok(RandomScrolls {
        count: spec.count,
        scrolls,
    })
}

#[cfg(test)]
impl Content {
    /// The kit lines `specs` resolved against the content's objects and weapon skills.
    pub(crate) fn kit_lines(&self, specs: &[KitLineSpec]) -> Result<Kit, String> {
        resolve(specs, self)
    }
}

/// Resolves the lines `specs` against `content` (its objects and weapon skills).
pub(super) fn resolve(specs: &[KitLineSpec], content: &Content) -> Result<Kit, String> {
    let mut kit = Vec::new();
    for spec in specs {
        let at = |m: String| format!("kit `{}`: {m}", spec.items);
        let one_of = (spec.items.split('|'))
            .map(|placed| object::parse_stacks(&[placed.trim().to_string()], content))
            .collect::<Result<Vec<_>, _>>()
            .map_err(at)?;
        let trained =
            match &spec.trained {
                None => None,
                Some(name) => Some((content.weapon_skills().id(name)).ok_or_else(|| {
                    at(format!("`trained`: unknown weapon skill or style `{name}`"))
                })?),
            };
        let skill = |name| {
            let id = content.skill_id(name);
            id.ok_or_else(|| at(format!("`trade`: unknown skill `{name}`")))
        };
        let trade = spec.trade.as_deref().map(skill).transpose()?;
        kit.push(KitItem {
            keep: spec.keep,
            one_of,
            trained,
            trade,
            magic: spec.magic,
            prefer_trained: spec.prefer_trained,
            fill: spec.fill,
        });
    }
    Ok(Kit(kit))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::CONTENT;

    #[derive(Deserialize)]
    struct Lines {
        kit: Vec<KitLineSpec>,
    }

    /// The kit written in `text` (`kit = [...]`), resolved.
    fn kit(text: &str) -> Result<Kit, String> {
        let lines: Lines = toml::from_str(text).map_err(|e| e.to_string())?;
        resolve(&lines.kit, &CONTENT)
    }

    #[test]
    fn lines_are_items_carried_or_tables() {
        let kit = kit(r#"kit = [
                "ration*2",
                { wield = "dagger", trained = "twin_blades" },
                { wear = "gold_ring", magic = "magic" },
                "club|quarterstaff",
                { carry = "dagger*2" },
                { wear = "leather_boots", fill = true },
                { wield = "club|dagger", prefer_trained = true },
            ]"#)
        .expect("valid");
        let [ration, dagger, ring, stick, daggers, boots, preferred] = kit.items() else {
            panic!("{kit:?}");
        };
        assert_eq!((ration.keep, ration.one_of.len()), (Keep::Carry, 1));
        assert_eq!(ration.one_of[0][0].count, 2);
        assert_eq!(dagger.keep, Keep::Wield);
        assert_eq!(dagger.trained, CONTENT.weapon_skills().id("twin_blades"));
        assert_eq!(ring.keep, Keep::Wear);
        assert_eq!(ring.magic, Some(LootGrade::Magic));
        assert_eq!(stick.one_of.len(), 2);
        // Two of what does not stack: two stacks, carried.
        assert_eq!(daggers.one_of[0].len(), 2);
        assert!(boots.fill && !dagger.fill);
        assert!(preferred.prefer_trained && !stick.prefer_trained);
        let twin = CONTENT.weapon_skills().id("twin_blades").unwrap();
        assert!(dagger.applies(&[twin], None) && !dagger.applies(&[], None));
        assert!(ring.applies(&[], None));
    }

    #[test]
    fn bad_lines_are_refused() {
        for (line, why) in [
            (
                r#"{ wield = "dagger", wear = "dagger" }"#,
                "names its item once",
            ),
            (r#"{ trained = "axes" }"#, "names its item once"),
            (r#"{ wield = "dagger", colour = "red" }"#, "unknown field"),
            (
                r#"{ wield = "dagger", gender = "female" }"#,
                "unknown field",
            ),
            (r#""spork""#, "unknown object `spork`"),
            (r#""dagger|spork""#, "unknown object `spork`"),
            (r#""kobold_corpse""#, "corpse"),
            (
                r#"{ carry = "dagger", magic = "legendary" }"#,
                "unknown variant",
            ),
            (
                r#"{ carry = "dagger", trained = "lances" }"#,
                "unknown weapon skill",
            ),
            (r#"12"#, "an item carried"),
        ] {
            let err = kit(&format!("kit = [{line}]")).expect_err(line);
            assert!(err.contains(why), "{line}: {err}");
        }
    }

    #[test]
    fn every_class_and_race_has_a_kit() {
        assert!(CONTENT.classes().iter().all(|c| !c.kit.is_empty()));
        assert!(CONTENT.races().offered().all(|r| !r.kit.is_empty()));
    }
}
