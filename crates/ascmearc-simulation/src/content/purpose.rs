//! What an ability is good for ([`Tag`]): the abilities menu places it by its tags ([`SECTIONS`]),
//! and a creature's mind chooses by them. Every ability has at least one
//! ([`crate::ability::Ability::purpose`]).

use crate::lang::MessageId;
use crate::msg;
use serde::Deserialize;

/// One thing an ability is good for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tag {
    /// Harm to a foe beside the user, or a pace or two off.
    Melee,
    /// Harm to a foe at a distance.
    Ranged,
    /// It takes in several at once.
    Area,
    /// Made by magic.
    Magic,
    /// Hit points back, or an ailment ended.
    Heal,
    /// Harder to harm for a while.
    Guard,
    /// Better at something for a while.
    Strengthen,
    /// A foe worse off without a wound: held, slowed, frightened, put to sleep.
    Hinder,
    /// Getting away, or past what is in the way.
    Flee,
    /// Others called to the user's side.
    Summon,
    /// Finding out, and getting through: doors, locks, traps, what a thing is.
    Explore,
    /// Making and mending things.
    Craft,
    /// Dealings: with allies, strangers, and gods.
    Dealings,
}

/// A set of [`Tag`]s: `tags = ["melee", "area"]`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(from = "Vec<Tag>")]
pub struct Tags(u16);

impl Tags {
    pub const fn of(tags: &[Tag]) -> Self {
        let (mut bits, mut i) = (0, 0);
        while i < tags.len() {
            bits |= 1 << tags[i] as u16;
            i += 1;
        }
        Self(bits)
    }

    pub const fn with(self, tag: Tag) -> Self {
        Self(self.0 | 1 << tag as u16)
    }

    pub const fn has(self, tag: Tag) -> bool {
        self.0 & 1 << tag as u16 != 0
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Where the abilities menu places an ability with these, an index into [`SECTIONS`]; `None`
    /// for tags that say no more than how.
    pub fn section(self) -> Option<usize> {
        SECTIONS.iter().position(|s| s.tags.0 & self.0 != 0)
    }
}

impl From<Vec<Tag>> for Tags {
    fn from(tags: Vec<Tag>) -> Self {
        Self::of(&tags)
    }
}

/// A section of the abilities menu: the abilities with one of its tags.
#[derive(Debug)]
pub struct MenuSection {
    /// Its id in dumps.
    pub id: &'static str,
    /// Its heading (`messages/words.toml`).
    pub name: MessageId,
    tags: Tags,
}

const fn section(id: &'static str, name: MessageId, tags: &[Tag]) -> MenuSection {
    let tags = Tags::of(tags);
    MenuSection { id, name, tags }
}

/// The abilities menu's sections, in order. An ability stands in the first that has a tag of its:
/// [`Tag::Area`] and [`Tag::Magic`] say how it does what it is for, so they head none.
pub const SECTIONS: [MenuSection; 10] = [
    section("strike", msg::words::SECTION_STRIKE, &[Tag::Melee]),
    section("afar", msg::words::SECTION_AFAR, &[Tag::Ranged]),
    section("hinder", msg::words::SECTION_HINDER, &[Tag::Hinder]),
    section("heal", msg::words::SECTION_HEAL, &[Tag::Heal]),
    section(
        "ready",
        msg::words::SECTION_READY,
        &[Tag::Guard, Tag::Strengthen],
    ),
    section("flee", msg::words::SECTION_FLEE, &[Tag::Flee]),
    section("summon", msg::words::SECTION_SUMMON, &[Tag::Summon]),
    section("explore", msg::words::SECTION_EXPLORE, &[Tag::Explore]),
    section("craft", msg::words::SECTION_CRAFT, &[Tag::Craft]),
    section("dealings", msg::words::SECTION_DEALINGS, &[Tag::Dealings]),
];

/// What an ability of the data is good for, as its file says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Purpose {
    pub tags: Tags,
    /// Why no creature ever considers it, if none does (`player_only = "..."`).
    pub player_only: Option<String>,
}

impl Purpose {
    /// `tags` and `player_only`, or what is wrong with them.
    pub(super) fn new(tags: Tags, player_only: Option<String>) -> Result<Self, &'static str> {
        if tags.section().is_none() {
            return Err("`tags` say what it is good for: at least one besides `area` and `magic`");
        }
        if player_only
            .as_ref()
            .is_some_and(|why| why.trim().is_empty())
        {
            return Err("`player_only` says why");
        }
        Ok(Self { tags, player_only })
    }
}
