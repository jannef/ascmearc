//! What actions cost (`assets/data/actions.toml`).
//!
//! Every action that takes time has a cost in energy, [`NORMAL_COST`] (1000) for a normal action.
//! How long it takes an actor follows from the cost, the action's base time, and the actor's
//! speed: `cost / 1000 × 1000 / speed × base`, the base being [`BASE_TURN`] (6 s) for every
//! action but a step on the overworld, whose base is the terrain's `travel_minutes`. A normal
//! action takes a creature of normal speed 6 seconds, one of cost 1400 8.4 seconds, and a
//! normal action at speed 1111 about 5.4 seconds. The scheduler (`world/turn/schedule.rs`) turns a
//! cost into an energy [`price`].
//!
//! The file maps action ids to costs (`wait = 1000`); an action it leaves out costs 1000, and so
//! does every action without the file. Creature types may give their attacks a cost of their own
//! (`attack_cost` in `data/creatures.toml`).

use super::{ContentError, MAX_SPEED};
use crate::time::Duration;
use serde::Deserialize;
use std::ops::RangeInclusive;

/// The cost of a normal action, in energy.
pub const NORMAL_COST: u32 = 1000;
/// The costs the rules bring an action to: a talent's cut stops at a tenth of a normal action
/// ([`crate::magic`]); data is not held to it.
pub const COSTS: RangeInclusive<u32> = 100..=10_000;
/// How long a normal action takes at normal speed: the base time of every action but a step on
/// the overworld.
pub const BASE_TURN: Duration = Duration::seconds(6);

// A cost of 1000 at speed 1000 takes exactly the base time, so an action's energy price is its
// cost times its base in seconds (an actor gains its speed in energy each second).
const _: () = assert!(NORMAL_COST == super::NORMAL_SPEED);

/// The actions that take time, as far as their cost goes. Their ids (`data/actions.toml`) are
/// [`ActionKind::id`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ActionKind {
    /// A step onto terrain of `move_cost` 100. A step costs this scaled by the terrain's
    /// `move_cost` percent; on the overworld it costs this over the terrain's `travel_minutes`.
    Step,
    Wait,
    /// Holding back for one's own sake in a fight: a fighting ability that strikes no foe (Shield
    /// wall, Veteran's wind, Second wind, Step of the wind, Stillness). Raging blocks it.
    HoldBack,
    OpenDoor,
    CloseDoor,
    /// Lifting the lid of a shut chest; a locked one's key costs `unlock` on
    /// top.
    OpenChest,
    /// Unlocking a locked door with a key: part of opening it, so it costs this plus `open_door`.
    Unlock,
    /// A try at picking a lock without a key: it takes this whatever comes of
    /// it, and a picked lock's door then opens on top of it (`open_door`).
    PickLock,
    /// A kick (`K`): at a door, to break it, or at a creature, an unarmed blow.
    Kick,
    /// Lighting or dousing a light ready in the Tool slot (a lantern).
    Light,
    /// Lowering a lantern's hood.
    Hood,
    /// Taking stairs: also entering a location or a local area from the overworld, and walking
    /// off the edge of a local area back to it.
    Stairs,
    PickUp,
    Drop,
    /// A melee attack: the player moving into a hostile creature, or a creature's.
    Melee,
    /// A shot from a missile weapon (the player's `f`, a creature's ranged attack).
    Shoot,
    /// Throwing a throwing weapon (`t`).
    Throw,
    /// Reloading a missile weapon that needs it after every shot (a crossbow): part of each of
    /// its shots.
    Reload,
    /// A creature's spell.
    Cast,
    /// Wielding a thing in a hand, or putting it away (`data/slots.toml` names each slot's
    /// action).
    Wield,
    /// Putting on or taking off a helmet, cloak, gloves, boots, a ring, or an amulet.
    Wear,
    /// Putting on or taking off body armor: it takes a while to strap on.
    BodyArmor,
    /// Readying a missile weapon, missiles, or a tool, or putting them away.
    Ready,
    /// A turn of eating: a meal takes as many as the food's `turns`.
    Eat,
    /// Reading a scroll: casting its spell, or identifying an item.
    Read,
    /// A turn of studying a spell from a scroll: a study takes many of them,
    /// by the spell's level (`data/study.toml`).
    Study,
    /// A turn of writing a scroll of a spell one knows (the wizard's Scribe):
    /// a scroll takes as many of them as a study of its spell.
    Scribe,
    /// A turn of calling a familiar (the witch's Call familiar): the
    /// ritual takes `data/familiars.toml`'s `call_turns` of them.
    CallFamiliar,
    /// A turn of digging into a wall with a digging tool: a dig takes many
    /// of them.
    Dig,
    /// A turn of searching for hidden features: searching for a while
    /// takes several.
    Search,
    /// A turn of making out a labelled scroll (the Decipher ability): a
    /// try takes many.
    Decipher,
    /// A turn of praying at an old altar: a prayer takes several.
    Pray,
    /// A turn of drinking at a healing spring: a drink takes one or
    /// two. Drinking a potion takes one.
    Drink,
    /// A turn of foraging in the wild: a forage takes several.
    Forage,
    /// A turn of gathering herbs from the glowing fungus (Herbalism): a
    /// gather takes several.
    Gather,
    /// A turn of working an item at a forge's anvil: an attempt
    /// takes many.
    Temper,
    /// A turn of whittling a wooden item with a knife: an attempt takes many.
    Whittle,
    /// A turn of making a recipe (a profession's): the work takes many.
    Craft,
    /// A turn of salvaging an item for its materials (`world/crafting/salvage.rs`): an attempt takes
    /// many.
    Salvage,
    /// Trying to disarm a trap, whatever comes of it.
    Disarm,
    /// Treating oneself (the Heal ability): binding a wound, easing a poison
    /// or a disease, whatever comes of it.
    Heal,
    /// Chatting with a creature: a short action.
    Chat,
    /// Singing a song (Music's songs; `world/skills/song.rs`): Inspire, the Lullaby.
    Song,
    /// Trying to steal from a creature, whatever comes of it.
    Steal,
    /// One turn of taming a beast (Tame): the try takes `[tame] turns` of
    /// them.
    Tame,
    /// Threatening a foe (Intimidate), whatever comes of it.
    Intimidate,
    /// Throwing one's voice to a cell.
    ThrowVoice,
    /// Climbing out of the water onto ice: on top of the step onto it.
    Climb,
}

impl ActionKind {
    /// Every kind, in `data/actions.toml` order (a slice: a new kind goes next to its group).
    pub const ALL: &[ActionKind] = &[
        ActionKind::Step,
        ActionKind::Wait,
        ActionKind::HoldBack,
        ActionKind::OpenDoor,
        ActionKind::CloseDoor,
        ActionKind::OpenChest,
        ActionKind::Unlock,
        ActionKind::PickLock,
        ActionKind::Kick,
        ActionKind::Light,
        ActionKind::Hood,
        ActionKind::Stairs,
        ActionKind::PickUp,
        ActionKind::Drop,
        ActionKind::Melee,
        ActionKind::Shoot,
        ActionKind::Throw,
        ActionKind::Reload,
        ActionKind::Cast,
        ActionKind::Wield,
        ActionKind::Wear,
        ActionKind::BodyArmor,
        ActionKind::Ready,
        ActionKind::Eat,
        ActionKind::Read,
        ActionKind::Study,
        ActionKind::Scribe,
        ActionKind::CallFamiliar,
        ActionKind::Dig,
        ActionKind::Search,
        ActionKind::Decipher,
        ActionKind::Pray,
        ActionKind::Drink,
        ActionKind::Forage,
        ActionKind::Gather,
        ActionKind::Temper,
        ActionKind::Whittle,
        ActionKind::Craft,
        ActionKind::Salvage,
        ActionKind::Disarm,
        ActionKind::Heal,
        ActionKind::Chat,
        ActionKind::Song,
        ActionKind::Steal,
        ActionKind::Tame,
        ActionKind::Intimidate,
        ActionKind::ThrowVoice,
        ActionKind::Climb,
    ];

    /// Its id in `data/actions.toml`.
    pub const fn id(self) -> &'static str {
        match self {
            ActionKind::Step => "step",
            ActionKind::Wait => "wait",
            ActionKind::HoldBack => "hold_back",
            ActionKind::OpenDoor => "open_door",
            ActionKind::CloseDoor => "close_door",
            ActionKind::OpenChest => "open_chest",
            ActionKind::Unlock => "unlock",
            ActionKind::PickLock => "pick_lock",
            ActionKind::Kick => "kick",
            ActionKind::Light => "light",
            ActionKind::Hood => "hood",
            ActionKind::Stairs => "stairs",
            ActionKind::PickUp => "pick_up",
            ActionKind::Drop => "drop",
            ActionKind::Melee => "melee",
            ActionKind::Shoot => "shoot",
            ActionKind::Throw => "throw",
            ActionKind::Reload => "reload",
            ActionKind::Cast => "cast",
            ActionKind::Wield => "wield",
            ActionKind::Wear => "wear",
            ActionKind::BodyArmor => "body_armor",
            ActionKind::Ready => "ready",
            ActionKind::Eat => "eat",
            ActionKind::Read => "read",
            ActionKind::Study => "study",
            ActionKind::Scribe => "scribe",
            ActionKind::CallFamiliar => "call_familiar",
            ActionKind::Dig => "dig",
            ActionKind::Search => "search",
            ActionKind::Decipher => "decipher",
            ActionKind::Pray => "pray",
            ActionKind::Drink => "drink",
            ActionKind::Forage => "forage",
            ActionKind::Gather => "gather",
            ActionKind::Temper => "temper",
            ActionKind::Whittle => "whittle",
            ActionKind::Craft => "craft",
            ActionKind::Salvage => "salvage",
            ActionKind::Disarm => "disarm",
            ActionKind::Heal => "heal",
            ActionKind::Chat => "chat",
            ActionKind::Song => "song",
            ActionKind::Steal => "steal",
            ActionKind::Tame => "tame",
            ActionKind::Intimidate => "intimidate",
            ActionKind::ThrowVoice => "throw_voice",
            ActionKind::Climb => "climb",
        }
    }

    /// Whether it is an attack (a creature type may give its attacks their own cost).
    pub const fn is_attack(self) -> bool {
        matches!(
            self,
            ActionKind::Melee | ActionKind::Shoot | ActionKind::Throw | ActionKind::Cast
        )
    }

    /// Whether it puts equipment on or takes it off (a slot's `action` in `data/slots.toml`).
    /// Taking a thing off costs what putting it on does.
    pub const fn is_equipment(self) -> bool {
        matches!(
            self,
            ActionKind::Wield | ActionKind::Wear | ActionKind::BodyArmor | ActionKind::Ready
        )
    }

    /// What an actor does in it, after "cannot" ("You cannot read while raging.": a status that
    /// `blocks` it), a message id (`messages/words.toml`, `doing_*`).
    pub const fn doing(self) -> crate::lang::MessageId {
        match self {
            ActionKind::Step => crate::msg::words::DOING_STEP,
            ActionKind::Wait => crate::msg::words::DOING_WAIT,
            ActionKind::HoldBack => crate::msg::words::DOING_HOLD_BACK,
            ActionKind::OpenDoor => crate::msg::words::DOING_OPEN_DOOR,
            ActionKind::CloseDoor => crate::msg::words::DOING_CLOSE_DOOR,
            ActionKind::OpenChest => crate::msg::words::DOING_OPEN_CHEST,
            ActionKind::Unlock => crate::msg::words::DOING_UNLOCK,
            ActionKind::PickLock => crate::msg::words::DOING_PICK_LOCK,
            ActionKind::Kick => crate::msg::words::DOING_KICK,
            ActionKind::Light => crate::msg::words::DOING_LIGHT,
            ActionKind::Hood => crate::msg::words::DOING_HOOD,
            ActionKind::Stairs => crate::msg::words::DOING_STAIRS,
            ActionKind::PickUp => crate::msg::words::DOING_PICK_UP,
            ActionKind::Drop => crate::msg::words::DOING_DROP,
            ActionKind::Melee => crate::msg::words::DOING_MELEE,
            ActionKind::Shoot => crate::msg::words::DOING_SHOOT,
            ActionKind::Throw => crate::msg::words::DOING_THROW,
            ActionKind::Reload => crate::msg::words::DOING_RELOAD,
            ActionKind::Cast => crate::msg::words::DOING_CAST,
            ActionKind::Wield => crate::msg::words::DOING_WIELD,
            ActionKind::Wear => crate::msg::words::DOING_WEAR,
            ActionKind::BodyArmor => crate::msg::words::DOING_BODY_ARMOR,
            ActionKind::Ready => crate::msg::words::DOING_READY,
            ActionKind::Eat => crate::msg::words::DOING_EAT,
            ActionKind::Read => crate::msg::words::DOING_READ,
            ActionKind::Study => crate::msg::words::DOING_STUDY,
            ActionKind::Scribe => crate::msg::words::DOING_SCRIBE,
            ActionKind::CallFamiliar => crate::msg::words::DOING_CALL_FAMILIAR,
            ActionKind::Dig => crate::msg::words::DOING_DIG,
            ActionKind::Search => crate::msg::words::DOING_SEARCH,
            ActionKind::Decipher => crate::msg::words::DOING_DECIPHER,
            ActionKind::Pray => crate::msg::words::DOING_PRAY,
            ActionKind::Drink => crate::msg::words::DOING_DRINK,
            ActionKind::Forage => crate::msg::words::DOING_FORAGE,
            ActionKind::Gather => crate::msg::words::DOING_GATHER,
            ActionKind::Temper => crate::msg::words::DOING_TEMPER,
            ActionKind::Whittle => crate::msg::words::DOING_WHITTLE,
            ActionKind::Craft => crate::msg::words::DOING_CRAFT,
            ActionKind::Salvage => crate::msg::words::DOING_SALVAGE,
            ActionKind::Disarm => crate::msg::words::DOING_DISARM,
            ActionKind::Heal => crate::msg::words::DOING_HEAL,
            ActionKind::Chat => crate::msg::words::DOING_CHAT,
            ActionKind::Song => crate::msg::words::DOING_SONG,
            ActionKind::Steal => crate::msg::words::DOING_STEAL,
            ActionKind::Tame => crate::msg::words::DOING_TAME,
            ActionKind::Intimidate => crate::msg::words::DOING_INTIMIDATE,
            ActionKind::ThrowVoice => crate::msg::words::DOING_THROW_VOICE,
            ActionKind::Climb => crate::msg::words::DOING_CLIMB,
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// How quick a weapon is in the hand (#2834, `docs/design/attack-speed.md` §4): a weapon's or a
/// missile weapon's own `attack_cost` lies in its tier's band (`[weapon_tiers]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WeaponTier {
    /// Knives and daggers.
    Quick,
    /// Short blades and the hand axe.
    Light,
    /// Most of the arsenal: long blades, maces, spears, staves, and every missile weapon.
    Standard,
    /// The great weapons and the polearms.
    Great,
}

impl WeaponTier {
    /// Every tier, quickest first.
    pub const ALL: [WeaponTier; 4] = [
        WeaponTier::Quick,
        WeaponTier::Light,
        WeaponTier::Standard,
        WeaponTier::Great,
    ];

    /// Its id in `data/actions.toml` and `data/objects/` (`tier = "quick"`).
    pub const fn id(self) -> &'static str {
        match self {
            WeaponTier::Quick => "quick",
            WeaponTier::Light => "light",
            WeaponTier::Standard => "standard",
            WeaponTier::Great => "great",
        }
    }
}

/// `[weapon_tiers]`: each tier's band of costs, and how a weapon's material moves its cost.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeaponTiers {
    quick: Band,
    light: Band,
    standard: Band,
    great: Band,
    /// The percent of a weapon's weight change against its base item's (made of another
    /// material) that its cost moves by: 30, a weapon half the weight swings 15 % quicker.
    pub material_share: u32,
    /// How far, in percent, a material may move a weapon's cost either way.
    pub material_bound: u32,
}

/// The costs a tier's base weapons lie in, both ends included.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct Band {
    low: u32,
    high: u32,
}

impl WeaponTiers {
    /// The costs a base weapon of `tier` may have.
    pub fn band(&self, tier: WeaponTier) -> RangeInclusive<u32> {
        let band = match tier {
            WeaponTier::Quick => self.quick,
            WeaponTier::Light => self.light,
            WeaponTier::Standard => self.standard,
            WeaponTier::Great => self.great,
        };
        band.low..=band.high
    }

    /// The percent a weapon's cost is of its base item's when it weighs `weight` percent of
    /// it: `100 + ⌊(weight − 100) × material_share / 100⌋`, kept within `100 ± material_bound`.
    pub fn swing(&self, weight: u32) -> u32 {
        let change = (i64::from(weight) - 100) * i64::from(self.material_share);
        let bound = i64::from(self.material_bound);
        let swing = (100 + change.div_euclid(100)).clamp(100 - bound, 100 + bound);
        u32::try_from(swing).unwrap_or(100)
    }

    fn check(&self) -> Result<(), String> {
        for tier in WeaponTier::ALL {
            let band = self.band(tier);
            if band.is_empty() || !COSTS.contains(band.start()) || !COSTS.contains(band.end()) {
                return Err(format!(
                    "`{}`'s band must run low to high within {} and {}",
                    tier.id(),
                    COSTS.start(),
                    COSTS.end()
                ));
            }
        }
        if self.material_share > 100 {
            return Err("`material_share` is a percent: 0 to 100".into());
        }
        if self.material_bound > 50 {
            return Err("`material_bound` is 0 to 50".into());
        }
        Ok(())
    }
}

/// The cost of every action (`data/actions.toml`), the weapons' tiers (`[weapon_tiers]`), the
/// cap on attack speed (`[attack_speed]`), and what a shield slows the blows beside it by
/// (`[shields]`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionCosts {
    costs: [u32; ActionKind::ALL.len()],
    tiers: Option<WeaponTiers>,
    attack_speed: AttackSpeed,
    shields: Shields,
}

/// `[shields]`: how much a shield on the arm slows every blow and throw beside it (#2834,
/// `docs/design/attack-speed.md` §8), in percent: its `bulk` (its size) plus `slow_per_kg` for
/// each kilogram it weighs as made, at most `most` ([`Shields::slow`]; `World::attack_price`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shields {
    pub slow_per_kg: u32,
    pub most: u32,
}

impl Shields {
    /// The most `slow_per_kg` may be.
    const MOST_PER_KG: u32 = 10;

    /// The percent a shield of `bulk` weighing `grams` as made slows a blow beside it by:
    /// `bulk + grams × slow_per_kg / 1000`, rounded down, at most `most`.
    pub fn slow(&self, bulk: u8, grams: u64) -> u32 {
        let weight = grams.saturating_mul(u64::from(self.slow_per_kg)) / 1000;
        let slow = u64::from(bulk).saturating_add(weight);
        u32::try_from(slow).unwrap_or(u32::MAX).min(self.most)
    }

    /// The loader's checks: `slow_per_kg` 0 to 10, `most` a percent.
    fn check(&self) -> Result<(), String> {
        if self.slow_per_kg > Self::MOST_PER_KG {
            return Err(format!("`slow_per_kg` must be 0 to {}", Self::MOST_PER_KG));
        }
        if self.most > 100 {
            return Err("`most` is a percent: 0 to 100".into());
        }
        Ok(())
    }
}

impl Default for Shields {
    /// Without the table a shield slows by its bulk alone, at most by half.
    fn default() -> Self {
        Self {
            slow_per_kg: 0,
            most: 50,
        }
    }
}

/// `[attack_speed]`: everything that makes attacks quicker adds into one percent, at most `most`
/// (#2834, `docs/design/attack-speed.md` §7; `World::attack_price`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct AttackSpeed {
    most: u32,
}

impl Default for AttackSpeed {
    /// Without the table, the cap Celerity always had.
    fn default() -> Self {
        Self {
            most: MAX_SPEED.unsigned_abs(),
        }
    }
}

impl Default for ActionCosts {
    /// Without the file every action costs [`NORMAL_COST`], and no weapon has a tier's band.
    fn default() -> Self {
        Self {
            costs: [NORMAL_COST; ActionKind::ALL.len()],
            tiers: None,
            attack_speed: AttackSpeed::default(),
            shields: Shields::default(),
        }
    }
}

impl ActionCosts {
    pub(super) fn parse(file: &str, text: &str) -> Result<Self, ContentError> {
        let err = |m: String| ContentError::new(file, m);
        let mut parsed: toml::Table = toml::from_str(text).map_err(|e| err(e.to_string()))?;
        let mut costs = Self::default();
        if let Some(tiers) = parsed.remove("weapon_tiers") {
            let tiers: WeaponTiers = tiers
                .try_into()
                .map_err(|e: toml::de::Error| err(format!("[weapon_tiers]: {e}")))?;
            tiers
                .check()
                .map_err(|m| err(format!("[weapon_tiers]: {m}")))?;
            costs.tiers = Some(tiers);
        }
        if let Some(speed) = parsed.remove("attack_speed") {
            let speed: AttackSpeed = speed
                .try_into()
                .map_err(|e: toml::de::Error| err(format!("[attack_speed]: {e}")))?;
            if speed.most > 90 {
                return Err(err("[attack_speed]: `most` is a percent: 0 to 90".into()));
            }
            costs.attack_speed = speed;
        }
        if let Some(shields) = parsed.remove("shields") {
            let shields: Shields = shields
                .try_into()
                .map_err(|e: toml::de::Error| err(format!("[shields]: {e}")))?;
            shields
                .check()
                .map_err(|m| err(format!("[shields]: {m}")))?;
            costs.shields = shields;
        }
        for (id, cost) in parsed {
            let kind = ActionKind::ALL
                .iter()
                .copied()
                .find(|k| k.id() == id)
                .ok_or_else(|| err(format!("unknown action `{id}`")))?;
            let cost = (cost.as_integer())
                .and_then(|c| u32::try_from(c).ok())
                .ok_or_else(|| err(format!("`{id}`: invalid type: a cost is a whole number")))?;
            costs.costs[kind.index()] = cost;
        }
        Ok(costs)
    }

    /// What `kind` costs, in energy (1000 for a normal action).
    pub fn cost(&self, kind: ActionKind) -> u32 {
        self.costs[kind.index()]
    }

    /// The weapons' tiers (`[weapon_tiers]`), if the file gives them.
    pub fn weapon_tiers(&self) -> Option<&WeaponTiers> {
        self.tiers.as_ref()
    }

    /// The most, in percent, that everything making an attack quicker takes off its cost
    /// together (`[attack_speed] most`).
    pub fn attack_speed_most(&self) -> u32 {
        self.attack_speed.most
    }

    /// What a shield slows the blows beside it by (`[shields]`).
    pub fn shields(&self) -> Shields {
        self.shields
    }
}

impl super::RulesFile for ActionCosts {
    const PATH: &'static str = "data/actions.toml";

    fn parse(path: &str, text: &str, _content: &super::Content) -> Result<Self, ContentError> {
        Self::parse(path, text)
    }
}

/// The energy price of an action of `cost` whose base time is `base`: the cost times the base in
/// seconds, at least 1. An actor gains its speed in energy each second, so the action takes it
/// `cost / 1000 × 1000 / speed × base`.
pub fn price(cost: u32, base: Duration) -> i64 {
    let seconds = i64::try_from(base.as_seconds()).unwrap_or(i64::MAX);
    i64::from(cost).saturating_mul(seconds).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prices_are_cost_times_base_seconds() {
        assert_eq!(price(NORMAL_COST, BASE_TURN), 6000);
        assert_eq!(price(1400, BASE_TURN), 8400);
        assert_eq!(price(NORMAL_COST, Duration::minutes(45)), 2_700_000);
        assert_eq!(price(NORMAL_COST, Duration::ZERO), 1);
    }

    #[test]
    fn an_attack_speed_cap_over_90_is_refused() {
        let err = ActionCosts::parse("a", "[attack_speed]\nmost = 91\n").unwrap_err();
        assert!(err.message.contains("`most`"), "{}", err.message);
    }

    #[test]
    fn a_shield_slow_per_kg_over_10_is_refused() {
        let err = ActionCosts::parse("a", "[shields]\nslow_per_kg = 11\nmost = 50\n").unwrap_err();
        assert!(err.message.contains("`slow_per_kg`"), "{}", err.message);
    }

    #[test]
    fn costs_parse_default_and_name_actions() {
        let costs = ActionCosts::parse("a", "wait = 1000\nmelee = 1400\n").expect("valid");
        assert_eq!(costs.cost(ActionKind::Melee), 1400);
        assert_eq!(
            costs.cost(ActionKind::Cast),
            NORMAL_COST,
            "left out: normal"
        );
        assert!(
            ActionKind::ALL
                .iter()
                .all(|k| ActionCosts::default().cost(*k) == NORMAL_COST)
        );
        for (text, message) in [
            ("sleep = 1000", "unknown action `sleep`"),
            ("wait = \"slow\"", "invalid type"),
        ] {
            let err = ActionCosts::parse("a", text).unwrap_err();
            assert!(err.message.contains(message), "{text}: {}", err.message);
        }
        let ids: Vec<_> = ActionKind::ALL.iter().map(|k| k.id()).collect();
        let mut unique = ids.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), ids.len(), "ids are unique");
        assert!(
            ActionKind::ALL
                .iter()
                .enumerate()
                .all(|(i, k)| k.index() == i)
        );
    }
}
