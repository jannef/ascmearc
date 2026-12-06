//! The faith talents (#1495): what a talent does for the holy and the unholy: altars, temples, the
//! paladin's healing and smite, and the priest's rites. The prayer
//! itself is no talent's: everyone's, by the standing (`world/faith/pray.rs`, `data/prayer.toml`).
//! [`FaithEffect`] is the data (a talent's `[[effect]]` of one of [`FaithEffect::KINDS`]),
//! [`FaithMods`] the sum every rule reads (`TalentMods::faith`). A new effect of the area is a
//! variant here, its field and its arm in [`FaithMods::add`] here, its wiki text in
//! `xtask/src/wiki/talents/faith.rs`, and its one read.

use crate::dice::Dice;
use crate::stats::Stat;
use serde::Deserialize;

/// What a talent of the area does, one typed effect, read by one rule each.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum FaithEffect {
    /// Temple services cost it half, and a cure also mends a point of each damaged stat
    /// (Pious; `world/people/service.rs`).
    Pilgrim,
    /// The class active Lay on hands: `per_level` hit points per character level back at once
    /// (what it costs is the talent's `resource`: Zeal).
    LayOnHands { per_level: u8 },
    /// The class active Smite: a melee blow in a direction with one die of `sides` more damage
    /// per `per_levels` character levels (at least one), `unholy` dice more against an unholy
    /// foe (`data/rules/smite.toml`), and the smiter's modifier in `aim` added to hit (what it
    /// costs is the talent's `resource`: Zeal; `world/classes/smite.rs`).
    Smite {
        per_levels: u8,
        sides: u8,
        #[serde(default)]
        aim: Option<Stat>,
        #[serde(default)]
        unholy: u8,
    },
    /// The class active Holy wrath, a toggle (`world/classes/holy_wrath.rs`): while its `status`
    /// lasts, every turn takes `stamina` stamina and `mana` mana (it ends when either cannot be
    /// paid), every melee swing strikes all the hostiles beside, and every blow, shot, or throw
    /// that hits an unholy target (`Content::unholy`) rolls `dice` more, after the blow's own
    /// damage, of its kind, resisted but never soaked (`world/classes/smite.rs`).
    HolyWrath {
        dice: Dice,
        stamina: u16,
        mana: i32,
        status: String,
    },
    /// The class active Consecrate: `time` (a duration) of prayer, for `mana` mana, lifts an
    /// unholy special room (or a whole level's unholy effect) for good (`world/classes/consecrate.rs`).
    Consecrate { mana: i32, time: String },
    /// The class active Defile, Consecrate's wicked mirror (`world/classes/defile.rs`, the
    /// design `docs/design/defile.md`): `time` of a dark rite, for `mana` mana, gives an altar
    /// to the player's wicked faith.
    Defile { mana: i32, time: String },
    /// The class active Sanctuary: `time` (a duration) of a kneeling rite, for `mana` mana,
    /// hallows the ground within `radius` of the player for `lasts`: no hostile sets foot in it,
    /// and those in it heal and regain mana `regen` percent as fast (`world/classes/sanctuary.rs`).
    Sanctuary {
        mana: i32,
        time: String,
        radius: u8,
        lasts: String,
        regen: u16,
    },
}

impl FaithEffect {
    /// The `kind`s of the data that are effects of the area, one a variant (`TalentEffect`'s
    /// deserializer hands these to [`FaithEffect`]).
    pub const KINDS: [&'static str; 7] = [
        "consecrate",
        "defile",
        "holy_wrath",
        "lay_on_hands",
        "pilgrim",
        "sanctuary",
        "smite",
    ];
}

/// What an actor's talents of the area do, summed: one field per effect kind, read by one
/// rule each.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FaithMods {
    /// Temple services cost it half, and a cure also mends a point of each damaged stat
    /// (Pious).
    pub services: bool,
    /// The active Lay on hands, if it has it.
    pub lay_on_hands: Option<LayOnHands>,
    /// The active Smite, if it has it.
    pub smite: Option<Smite>,
    /// The active Holy wrath (`world/classes/holy_wrath.rs`), if it has it.
    pub holy_wrath: Option<HolyWrath>,
    /// The active Consecrate, if it has it.
    pub consecrate: Option<Rite>,
    /// The active Defile, if it has it.
    pub defile: Option<Rite>,
    /// The active Sanctuary, if it has it.
    pub sanctuary: Option<Sanctuary>,
}

impl FaithMods {
    /// Adds what `effect` does.
    pub(crate) fn add(&mut self, content: &crate::content::Content, effect: FaithEffect) {
        match effect {
            FaithEffect::Pilgrim => self.services = true,
            FaithEffect::LayOnHands { per_level } => {
                self.lay_on_hands = Some(LayOnHands { per_level });
            }
            FaithEffect::Smite {
                per_levels,
                sides,
                aim,
                unholy,
            } => {
                self.smite = Some(Smite {
                    per_levels,
                    sides,
                    aim,
                    unholy,
                });
            }
            FaithEffect::HolyWrath {
                dice,
                stamina,
                mana,
                status,
            } => {
                if let Some(status) = content.status_id(&status) {
                    self.holy_wrath = Some(HolyWrath {
                        dice,
                        stamina,
                        mana,
                        status,
                    });
                }
            }
            FaithEffect::Consecrate { mana, time } => {
                if let Ok(time) = time.parse() {
                    self.consecrate = Some(Rite { mana, time });
                }
            }
            FaithEffect::Defile { mana, time } => {
                if let Ok(time) = time.parse() {
                    self.defile = Some(Rite { mana, time });
                }
            }
            FaithEffect::Sanctuary {
                mana,
                time,
                radius,
                lasts,
                regen,
            } => {
                if let (Ok(time), Ok(lasts)) = (time.parse(), lasts.parse()) {
                    self.sanctuary = Some(Sanctuary {
                        mana,
                        time,
                        radius,
                        lasts,
                        regen,
                    });
                }
            }
        }
    }
}

/// The active Holy wrath (`world/classes/holy_wrath.rs`): its status, what each turn of it
/// takes, and its die against the unholy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HolyWrath {
    pub dice: Dice,
    /// Stamina a turn.
    pub stamina: u16,
    /// Mana a turn.
    pub mana: i32,
    /// The status it is on while the player suffers (Holy wrath).
    pub status: crate::content::StatusId,
}

/// A rite's cost (the actives Consecrate and Defile, `world/classes/rite.rs`): its mana and how
/// long the rite takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rite {
    pub mana: i32,
    pub time: crate::time::Duration,
}

/// The active Sanctuary (`world/classes/sanctuary.rs`):
/// its mana, how long the rite takes, and the hallow it lays: its radius, how long it lasts,
/// and the healing and mana pace inside it, in percent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sanctuary {
    pub mana: i32,
    pub time: crate::time::Duration,
    pub radius: u8,
    pub lasts: crate::time::Duration,
    pub regen: u16,
}

/// The active Lay on hands: hit points a character level; paid for
/// by its talent's `resource` (Zeal).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayOnHands {
    pub per_level: u8,
}

/// The active Smite (`world/classes/smite.rs`): paid for by its talent's
/// `resource` (Zeal).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Smite {
    pub per_levels: u8,
    pub sides: u8,
    /// The stat whose modifier is added to the smite's to-hit (Presence).
    pub aim: Option<Stat>,
    /// Dice more against an unholy foe (`Content::unholy`).
    pub unholy: u8,
}

impl Smite {
    /// The extra dice at character `level`: one die per `per_levels` levels, at least one, and
    /// `unholy` more against an unholy foe.
    pub fn dice_at(self, level: u8, unholy: bool) -> crate::dice::Dice {
        let count = (u32::from(level) / u32::from(self.per_levels.max(1))).max(1);
        let more = if unholy { u32::from(self.unholy) } else { 0 };
        crate::dice::Dice::of(count + more, u32::from(self.sides))
    }
}
