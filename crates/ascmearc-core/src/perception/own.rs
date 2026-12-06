//! What the player knows of themselves: their skills, resources, talents, needs, and experience.

use crate::content::{Choice, ResourceId, TalentId, TreeId, WeaponSkillId};
use crate::skills::SkillId;
use serde::Serialize;

/// One of the player's own trained skills, as they know it: its value and a
/// coarse sense of how near its next point is. Never its marks or what it gives. (Its active use,
/// if it has one, is an ability: [`PerceptionView::abilities`].)
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct OwnSkill {
    pub skill: SkillId,
    pub value: u16,
    /// How practised it is, its marks' step on the skill ladder in quarters: 0 (no marks, or
    /// just spent) to 4 (the top dice): how big its next level-up roll is, coarsely.
    pub progress: u8,
}

/// One of the player's own weapon skills or fighting styles, held (#2841): its value and how
/// practised it is, as an [`OwnSkill`]'s. Never its marks or what it gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct OwnWeaponSkill {
    pub skill: WeaponSkillId,
    pub value: u16,
    /// Its marks' step on the skill ladder, read in percent of its `auto_at`, in quarters (0 to
    /// 4): how big its next roll is, coarsely.
    pub progress: u8,
}

/// What the player's unique boots have gathered, as the status bar shows it (#2116, #2128;
/// `world/combat/gather.rs`): Lēohtfōt's momentum in words, Fǣgerfōt's misses as a count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnGathered {
    /// One step, or two, of momentum.
    Steps(u8),
    /// Momentum at its most.
    FullTilt,
    /// Misses gathered into Dodge, one a miss.
    Dodge(u16),
}

/// One of the player's own alternative resources, as the status bar and
/// the character screen show it: what it holds and its maximum. Never its pace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnResource {
    pub resource: ResourceId,
    pub value: u16,
    pub max: u16,
}

/// A grimoire the player could learn from: one teaching a spell
/// they do not know, or one of a spell they know below its last rank (a deepening, "Ranks"),
/// with the chance in words ("easy", "a struggle", "far beyond you", or "certain"). Never the
/// number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnStudy {
    /// The inventory stack, by position.
    pub item: usize,
    pub spell: crate::content::SpellId,
    /// The rank reading it would bring the spell to; `None` for a spell to learn.
    pub rank: Option<u8>,
    pub chance: crate::lang::MessageId,
}

/// A spell the player could write a scroll of (the wizard's Scribe), as the
/// scribe list shows it: what it costs them in mana (they know their own costs) and how long it
/// takes at a normal pace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnScribe {
    pub spell: crate::content::SpellId,
    pub mana: i32,
    pub time: crate::time::Duration,
}

/// One of the player's own talents, as the Talents page and the character
/// screen list it: its name for its choice and what it does in the
/// game's words. Never a rule's number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnTalent {
    pub id: TalentId,
    /// "Hardy", "Weapon focus (long blades)".
    pub name: String,
    pub tree: TreeId,
    /// The choice it was taken for, by id.
    pub choice: Option<String>,
    pub description: String,
    /// Given, not picked: a birth sign's gift or a race's.
    pub granted: bool,
    /// Their race gives it (the humans' Versatile), a granted talent of the
    /// racial tree; `granted` too.
    pub race: bool,
    /// A birth sign's flaw.
    pub flaw: bool,
    /// Their class gives it: a class ability, or a talent their
    /// class's table hands out at their level or below.
    pub class: bool,
    /// What it gives once in a life has been given (Rise from the ashes,
    /// risen): "(spent)".
    pub spent: bool,
    /// An old altar gave it (Chosen, Forsaken).
    pub boon: bool,
    /// The background story gave it: "(story)", "(story, flaw)".
    pub story: bool,
    /// A profane gift, of this kind (docs/design/profane-gifts.md §11): "(profane)", "(profane,
    /// bane)" in the dump; never an altar's or a story's.
    pub profane: Option<crate::content::GiftKind>,
    /// A row of the ratfolk craving gave it (docs/dev/craving.md): "(craving)"; never an
    /// altar's.
    pub craving: bool,
    /// A band of the dwarves' oath table gave it (docs/dev/oaths.md): "(oath)"; never an altar's.
    pub oath: bool,
    /// A template (the half-elf's, docs/design/polymorph.md §3): "(template)"; never an altar's.
    pub template: bool,
}

/// How fresh food smells to those who can tell (Hound's nose): a word,
/// never its age.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Freshness {
    Fresh,
    /// Old: still fine to eat.
    Turning,
    Rotten,
}

impl Freshness {
    /// The word (`health.food_*`): fresh, turning, rotten.
    pub const fn word(self) -> crate::lang::MessageId {
        match self {
            Freshness::Fresh => crate::msg::health::FOOD_FRESH,
            Freshness::Turning => crate::msg::health::FOOD_TURNING,
            Freshness::Rotten => crate::msg::health::FOOD_ROTTEN,
        }
    }
}

/// A talent as the Talents page and the level-up screen list it: whether
/// the player holds it, what it asks and whether each part holds, and the choices it may be
/// taken for now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TalentView {
    pub id: TalentId,
    pub name: String,
    pub tree: TreeId,
    pub choice: Option<Choice>,
    /// Whether the player holds it, for any choice.
    pub held: bool,
    /// Given, never picked.
    pub granted: bool,
    pub description: String,
    /// What it asks, in words, each with whether it holds now.
    pub needs: Vec<NeedView>,
    /// The ways it may be taken now: `[None]` for a talent without a choice, the choice ids
    /// for one with a choice; empty when it may not be taken now.
    pub openings: Vec<Option<String>>,
}

/// One prerequisite as shown: "Toughness 14" (a `character.talent_needs_*` message), met or not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NeedView {
    pub words: crate::lang::Msg,
    pub met: bool,
}

/// The player's experience, all of which they are shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Progress {
    pub level: u8,
    /// The experience total.
    pub xp: u32,
    /// The total at which the next level comes; none at the highest level.
    pub next: Option<u32>,
}
