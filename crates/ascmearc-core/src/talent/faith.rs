//! The faith talents (#1495): what a talent does for the holy and the unholy: altars, temples, the
//! paladin's healing and smite. The prayer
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
    /// An answered prayer's price in piety is `percent` of what it would be, rounded up
    /// (Ordained, the priest's; `world/faith/pray.rs`).
    PrayerPrice { percent: u16 },
    /// Every piety gain is `percent` more, rounded down; a loss stays whole (Anointed, the
    /// paladin's; `world/faith/piety.rs`).
    PietyGain { percent: u16 },
    /// The class active Lay on hands: it spends all the mana held and heals `heal_per_mana` hit
    /// points a point spent. `shield_seconds` is how long its overheal's shield is to last (read
    /// by the shield, #3121).
    LayOnHands {
        heal_per_mana: u8,
        shield_seconds: u16,
    },
    /// The class active Smite: a melee blow in a direction that spends `mana_percent` % of the
    /// mana held (rounded down) beside its talent's `resource` (Stamina), with one die of `sides`
    /// more damage per `per_mana` mana spent, `unholy` dice more against an unholy foe
    /// (`data/rules/smite.toml`), and the smiter's modifier in `aim` added to hit
    /// (`world/classes/smite.rs`).
    Smite {
        mana_percent: u8,
        per_mana: u8,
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
}

impl FaithEffect {
    /// The `kind`s of the data that are effects of the area, one a variant (`TalentEffect`'s
    /// deserializer hands these to [`FaithEffect`]).
    pub const KINDS: [&'static str; 6] = [
        "holy_wrath",
        "lay_on_hands",
        "piety_gain",
        "pilgrim",
        "prayer_price",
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
    /// An answered prayer's price, this percent of it (Ordained; the lowest of several); `None`
    /// without it.
    pub prayer_price: Option<u16>,
    /// Every piety gain, this percent more (Anointed; summed).
    pub piety_gain: u16,
    /// The active Lay on hands, if it has it.
    pub lay_on_hands: Option<LayOnHands>,
    /// The active Smite, if it has it.
    pub smite: Option<Smite>,
    /// The active Holy wrath (`world/classes/holy_wrath.rs`), if it has it.
    pub holy_wrath: Option<HolyWrath>,
}

impl FaithMods {
    /// Adds what `effect` does.
    pub(crate) fn add(&mut self, content: &crate::content::Content, effect: FaithEffect) {
        match effect {
            FaithEffect::Pilgrim => self.services = true,
            FaithEffect::PrayerPrice { percent } => {
                self.prayer_price = Some(self.prayer_price.map_or(percent, |p| p.min(percent)));
            }
            FaithEffect::PietyGain { percent } => {
                self.piety_gain = self.piety_gain.saturating_add(percent);
            }
            FaithEffect::LayOnHands {
                heal_per_mana,
                shield_seconds,
            } => {
                self.lay_on_hands = Some(LayOnHands {
                    heal_per_mana,
                    shield_seconds,
                });
            }
            FaithEffect::Smite {
                mana_percent,
                per_mana,
                sides,
                aim,
                unholy,
            } => {
                self.smite = Some(Smite {
                    mana_percent,
                    per_mana,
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

/// The active Lay on hands: it spends all the mana held, and heals `heal_per_mana` hit points a
/// point; its overheal is to be a shield for `shield_seconds` (#3121).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayOnHands {
    pub heal_per_mana: u8,
    pub shield_seconds: u16,
}

/// The active Smite (`world/classes/smite.rs`): paid for by its talent's `resource` (Stamina)
/// and part of the mana held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Smite {
    /// The share of the mana held a smite spends, in percent (rounded down).
    pub mana_percent: u8,
    /// Mana spent for each die more.
    pub per_mana: u8,
    pub sides: u8,
    /// The stat whose modifier is added to the smite's to-hit (Presence).
    pub aim: Option<Stat>,
    /// Dice more against an unholy foe (`Content::unholy`).
    pub unholy: u8,
}

impl Smite {
    /// The mana a smite spends with `held` mana: `mana_percent` % of it, rounded down, or none
    /// when that is too little for a die (#3122: "too little mana: none spent").
    pub fn mana_of(self, held: i32) -> i32 {
        let share = held.max(0).saturating_mul(i32::from(self.mana_percent)) / 100;
        if share < i32::from(self.per_mana.max(1)) {
            0
        } else {
            share
        }
    }

    /// The extra dice for `spent` mana: one die per `per_mana` mana (rounded down), and `unholy`
    /// more against an unholy foe; `None` when that is no die at all.
    pub fn dice(self, spent: i32, unholy: bool) -> Option<crate::dice::Dice> {
        let by_mana = u32::try_from(spent.max(0)).unwrap_or(0) / u32::from(self.per_mana.max(1));
        let more = if unholy { u32::from(self.unholy) } else { 0 };
        let count = (by_mana + more).min(crate::dice::MAX_COUNT);
        (count > 0).then(|| crate::dice::Dice::of(count, u32::from(self.sides)))
    }
}
