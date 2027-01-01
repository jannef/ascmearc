//! The magic talents: what a talent does to the holder's mana and spells: regeneration, costs, the
//! spells given and their hooks, hexes, scrolls, and potions. [`MagicEffect`] is the data (a
//! talent's `[[effect]]`), [`MagicMods`] the sum every rule reads (`TalentMods::magic`). A new
//! effect of the area is a variant here, its field and its arm in [`MagicMods::add`] here, its wiki
//! text in `xtask/src/wiki/talents/magic.rs`, and its one read.

use super::{MAX_MANA_CUT, TalentMods, per_levels_at};
use crate::content::{Content, DamageTypeDef, Ref, SpellData};
use serde::Deserialize;

/// What a talent of the area does, one typed effect, read by one rule each.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum MagicEffect {
    /// Mana comes back this percent faster (negative: slower), on
    /// [`crate::world::World::mana_rate`]'s pace.
    ManaRegenPercent { value: i32 },
    /// Maximum mana: 1 per `per_levels` character levels, at least `at_least`, handed out into
    /// the actor's base mana when the talent is taken and as each later level comes, as
    /// `max_hp_per_levels` does hit points (Deep well).
    MaxManaPerLevels { per_levels: u8, at_least: i32 },
    /// Maximum mana this percent more (negative: less, never below 0; Fell-minded), in
    /// [`crate::world::Actor::max_mana`], as `max_hp_percent` is for hit points.
    MaxManaPercent { value: i32 },
    /// Resting brings mana back this percent faster on top of resting's own pace (Meditation).
    ManaRestingPercent { value: i32 },
    /// What abilities cost in mana, this percent more (negative: less; never below 1; Frugal
    /// caster), in [`crate::world::World::spend_mana`].
    ManaCostPercent { value: i32 },
    /// What rods cost in mana, this percent more (negative: less; never below 1; Channeler), before
    /// [`MagicEffect::ManaCostPercent`].
    RodCostPercent { value: i32 },
    /// The active Blood magic: give `hp` hit points (never the last) for `mana` mana.
    BloodMagic { hp: i32, mana: i32 },
    /// Reading a scroll takes this percent more time (negative: less; Scroll savant).
    ReadPercent { value: i32 },
    /// Studying a spell: `bonus` points on the check, and it takes `percent` more time
    /// (negative: less; Quick study). Each defaults to 0.
    Study {
        #[serde(default)]
        bonus: i32,
        #[serde(default)]
        percent: i32,
    },
    /// A scroll it reads is not used up, by this chance in percent (one gameplay draw a read;
    /// Scroll savant).
    ScrollKept { chance: u8 },
    /// A potion it drinks is not used up, by this chance in percent (one gameplay draw a drink;
    /// Thrifty drinker).
    PotionKept { chance: u8 },
    /// A potion it drinks does nothing (Never hungry).
    PotionsInert,
    /// A potion working on it gives this percent more (negative: less; Forgetful draught): the
    /// hit points, mana, food, and degrees of a status, never the harm of a bad one
    /// (`world/health/potion.rs`).
    PotionsPercent { value: i32 },
    /// Each spell it casts goes off twice, the second time at a target of its own choosing, the
    /// caster among them (Echo; `world/magic/echo.rs`).
    Echoes,
    /// Its own bursts never catch it (Scroll savant).
    SparesSelf,
    /// No magic works for it or on it (Hole in the world; `world/magic/hole.rs`).
    Hole,
    /// The class active Cackle: a voice `noise` loud; every hex of the player's on a creature
    /// they see grows `degrees` and starts its degree afresh, to its status's `max`
    /// (`world/classes/witch.rs`).
    Cackle { degrees: u16, noise: u16 },
    /// A caster's spell (design §4.1 B2): its holder has the spell ability
    /// `spell`, the spell of that id in `data/spells/` (a class ability's; each given once).
    Spell { spell: Ref<SpellData> },
    /// What it does to its spells through the six hooks (`content/spell_mod.rs`): scroll and
    /// wand rungs, dice, rerolls, riders, reach, degrees, and a cost percent, for every spell or
    /// those of its `when` tags (a talent chosen for a school or an element: those of the
    /// choice). Keen mind, School focus, Scroll adept, Wand mastery, Sure hand, Brimming.
    SpellMod(crate::content::SpellModSpec),
    /// What it does to a spell type's own rule (`[types]` in `data/spells.toml`) for the damage
    /// types in `when`: `arc_chance`, the percent its spells of them arc at, read in
    /// `world/magic/spell_arc.rs` (Conductor).
    SpellType {
        arc_chance: u8,
        when: Vec<Ref<DamageTypeDef>>,
    },
    /// Its spells cost this percent more mana (negative: less; Brimming's is more), at least
    /// 1.
    SpellManaPercent { value: i32 },
    /// A held weapon of weapon skill `skill` (left out: the chosen one) counts as a free hand
    /// (Spell in hand; `world/magic/free_hand.rs`).
    SpellHandWeapon { skill: Option<String> },
    /// A held shield counts as a free hand while the holder's value in the shield's own armour
    /// skill is `value` or more (Shield-hand signs; `world/magic/free_hand.rs`).
    SpellHandShield { value: u16 },
}

/// Whether Spell in hand taken for weapon skill `skill` frees a hand: some weapon of it goes in
/// a hand that signs and does not sign already (a staff does; a bow goes in no hand). Only such
/// a skill may be chosen (`talent::may_take`).
pub fn frees_a_hand(content: &Content, skill: crate::content::WeaponSkillId) -> bool {
    let signing = |fits: &String| (content.slots().iter()).any(|s| s.signs && s.fits == *fits);
    (content.object_defs().iter())
        .any(|o| o.skill == Some(skill) && !o.spell_hand && o.slot.as_ref().is_some_and(signing))
}

/// What an actor's talents of the area do, summed: one field per effect kind, read by one
/// rule each.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MagicMods {
    /// Percent faster mana comes back.
    pub mana_regen_percent: i32,
    /// Mana by level, one entry per talent: `(per_levels, at_least)`
    /// ([`MagicMods::mana_at`]).
    pub mana_per_levels: Vec<(u8, i32)>,
    /// Percent more maximum mana (negative: less).
    pub max_mana_percent: i32,
    /// Percent faster resting brings mana back, on top of resting's own pace.
    pub mana_resting_percent: i32,
    /// Percent more abilities cost in mana (negative: less; [`MagicMods::mana_cost`]).
    pub mana_cost_percent: i32,
    /// Percent more mana a rod costs (negative: less; Channeler).
    pub rod_cost_percent: i32,
    /// What it does to its spells through the six hooks, one entry
    /// per `spell_mod` effect, each with its tag filter
    /// ([`MagicMods::spell_mods`]).
    pub spell: Vec<crate::content::SpellMod>,
    /// The percent chance its spells of a damage type arc at, one entry per type a `spell_type`
    /// effect names ([`MagicMods::arc_chance`]; Conductor).
    pub arc_chance: Vec<(crate::content::DamageTypeId, u8)>,
    /// The active Blood magic, if it has it.
    pub blood_magic: Option<BloodMagic>,
    /// Percent more time reading a scroll takes (negative: less).
    pub read_percent: i32,
    /// The chance in percent a scroll it reads is not used up (the most counts).
    pub scroll_kept: u8,
    /// The chance in percent a potion it drinks is not used up (the most counts).
    pub potion_kept: u8,
    /// A potion it drinks does nothing.
    pub potions_inert: bool,
    /// Percent more a potion gives (negative: less).
    pub potions_percent: i32,
    /// Its spells go off twice.
    pub echoes: bool,
    /// Its own bursts never catch it.
    pub spares_self: bool,
    /// No magic works for it or on it.
    pub hole: bool,
    /// Points on the check of its studies, and percent more time they take (negative: less;
    /// Quick study).
    pub study_bonus: i32,
    pub study_percent: i32,
    /// The active Cackle, if it has it.
    pub cackle: Option<Cackle>,
    /// The caster's spells it has (design §4.1 B2), in the order taken.
    pub spells: Vec<crate::content::SpellId>,
    /// Percent more mana its spells cost (negative: less).
    pub spell_mana_percent: i32,
    /// The weapon skills whose weapons its hands hold free to cast (Spell in hand).
    pub spell_hand_weapons: Vec<crate::content::WeaponSkillId>,
    /// The value in a held shield's armour skill from which the shield leaves its hand free to
    /// cast, the lowest any talent asks (Shield-hand signs).
    pub spell_hand_shield: Option<u16>,
}

impl MagicMods {
    /// Adds what `effect` does.
    pub(crate) fn add(&mut self, content: &Content, effect: MagicEffect, choice: Option<&str>) {
        match effect {
            MagicEffect::ManaRegenPercent { value } => self.mana_regen_percent += value,
            MagicEffect::MaxManaPercent { value } => self.max_mana_percent += value,
            MagicEffect::MaxManaPerLevels {
                per_levels,
                at_least,
            } => self.mana_per_levels.push((per_levels, at_least)),
            MagicEffect::ManaRestingPercent { value } => self.mana_resting_percent += value,
            MagicEffect::ManaCostPercent { value } => self.mana_cost_percent += value,
            MagicEffect::RodCostPercent { value } => self.rod_cost_percent += value,
            MagicEffect::BloodMagic { hp, mana } => {
                self.blood_magic = Some(BloodMagic { hp, mana });
            }
            MagicEffect::ReadPercent { value } => self.read_percent += value,
            MagicEffect::Study { bonus, percent } => {
                self.study_bonus += bonus;
                self.study_percent += percent;
            }
            MagicEffect::ScrollKept { chance } => self.scroll_kept = self.scroll_kept.max(chance),
            MagicEffect::PotionKept { chance } => self.potion_kept = self.potion_kept.max(chance),
            MagicEffect::PotionsInert => self.potions_inert = true,
            MagicEffect::PotionsPercent { value } => self.potions_percent += value,
            MagicEffect::Echoes => self.echoes = true,
            MagicEffect::SparesSelf => self.spares_self = true,
            MagicEffect::Hole => self.hole = true,
            MagicEffect::Spell { spell } => {
                if !self.spells.contains(&spell.id()) {
                    self.spells.push(spell.id());
                }
            }
            MagicEffect::SpellMod(spec) => self.spell.push(spec.resolve(content, choice)),
            MagicEffect::SpellType { arc_chance, when } => {
                (self.arc_chance).extend(when.iter().map(|k| (k.id(), arc_chance)));
            }
            MagicEffect::SpellManaPercent { value } => self.spell_mana_percent += value,
            MagicEffect::Cackle { degrees, noise } => {
                self.cackle = Some(Cackle { degrees, noise });
            }
            MagicEffect::SpellHandWeapon { skill } => {
                let id = skill.as_deref().or(choice);
                if let Some(id) = id.and_then(|id| content.weapon_skills().id(id))
                    && !self.spell_hand_weapons.contains(&id)
                {
                    self.spell_hand_weapons.push(id);
                }
            }
            MagicEffect::SpellHandShield { value } => {
                let least = self.spell_hand_shield.map_or(value, |v| v.min(value));
                self.spell_hand_shield = Some(least);
            }
        }
    }

    /// Whether it has the caster's spell `spell`.
    pub fn has_spell(&self, spell: crate::content::SpellId) -> bool {
        self.spells.contains(&spell)
    }

    /// What its talents do to a spell with `tags`: every
    /// `spell_mod` whose filter the spell fits, summed.
    pub fn spell_mods(&self, tags: &[&str]) -> crate::content::SpellMods {
        let mut sum = crate::content::SpellMods::default();
        for one in self.spell.iter().filter(|m| m.fits(tags)) {
            sum.add(&one.mods);
        }
        sum
    }

    /// The chance its spell of damage type `kind` arcs at, by its talents: the highest any gives
    /// (0: none; the type's own stands then).
    pub fn arc_chance(&self, kind: crate::content::DamageTypeId) -> u8 {
        (self.arc_chance.iter())
            .filter(|(k, _)| *k == kind)
            .map(|&(_, chance)| chance)
            .max()
            .unwrap_or(0)
    }

    /// The mana one of its spells that costs `mana` costs it: scaled by `spell_mana_percent` and
    /// `more` percent besides (School focus's, for a spell of its tag), at least 1.
    pub fn spell_mana_with(&self, mana: u16, more: i32) -> i32 {
        let scaled = TalentMods::scaled(u64::from(mana), self.spell_mana_percent + more);
        i32::try_from(scaled).unwrap_or(i32::MAX).max(1)
    }

    /// The mana the per-level effects give at character `level` (Deep well), as
    /// [`VigourMods::hp_at`](super::VigourMods::hp_at) does hit points.
    pub fn mana_at(&self, level: u8) -> i32 {
        per_levels_at(&self.mana_per_levels, level)
    }

    /// What an ability whose cost is `price` costs with these talents and `worn_off` percent
    /// less from magic items (of Thrift's `mana_cost`): `mana_cost_percent` more (Frugal
    /// caster's −20: a fifth less) and the items' less, the two summed before the one rounding;
    /// rounded to the nearest, never below 1 for a cost above 0. The one cap of every cut: never
    /// more than [`MAX_MANA_CUT`] off what is asked, nor off the full price before the spell's or
    /// the rod's own talents ([`ManaPrice`]).
    pub fn mana_cost(&self, price: impl Into<ManaPrice>, worn_off: i32) -> i32 {
        let ManaPrice { full, asked } = price.into();
        if asked <= 0 {
            return asked;
        }
        let percent = (self.mana_cost_percent - worn_off.max(0)).max(-MAX_MANA_CUT);
        let cost = if percent == 0 {
            asked
        } else {
            ((asked * (100 + percent) + 50) / 100).max(1)
        };
        cost.max((full * (100 - MAX_MANA_CUT) + 50) / 100)
    }

    /// What a rod whose cost is `base` mana costs with these talents, before
    /// [`MagicMods::mana_cost`]: `rod_cost_percent` more (Channeler's −25: a quarter less),
    /// rounded to the nearest, never below 1.
    pub fn rod_cost(&self, base: i32) -> i32 {
        if base <= 0 || self.rod_cost_percent == 0 {
            return base;
        }
        let scaled = (base * (100 + self.rod_cost_percent).max(0) + 50) / 100;
        scaled.max(1)
    }
}

/// A mana cost on its way to [`MagicMods::mana_cost`]: what is `asked` after a spell's or a
/// rod's own talents (Brimming, School focus; Channeler), and the `full` price
/// before them, which the cap of every cut ([`MAX_MANA_CUT`]) is counted from. A cost no talent
/// has touched yet (an `i32`) is both.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ManaPrice {
    pub full: i32,
    pub asked: i32,
}

impl From<i32> for ManaPrice {
    fn from(mana: i32) -> Self {
        Self {
            full: mana,
            asked: mana,
        }
    }
}

/// The active Cackle (`world/classes/witch.rs`): how many degrees it adds
/// to each hex of its holder's in sight, and how loud it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cackle {
    pub degrees: u16,
    pub noise: u16,
}

/// The active Blood magic: `hp` hit points given for `mana` mana.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BloodMagic {
    pub hp: i32,
    pub mana: i32,
}
