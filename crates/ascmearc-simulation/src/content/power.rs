//! Powers the data writes: when one works, in what kinds of attack, by what chance, and what it
//! does ([`PowerDef`]). The world lists a fighter's own and lets them act
//! (`world/combat/powers.rs`). Whatever gives one holds the same table; a weapon ability:
//!
//! ```toml
//! [weapon_ability.power]
//! when = ["parried", "blocked"]   # a moment, or a list ([`Trigger`])
//! how = "melee"                   # a kind of attack, or a list; any, left out
//! chance = 50                     # in a hundred; 100, left out
//! effect = { kind = "status", status = "staggered" }   # [`PowerDoes`]
//! ```
//!
//! One that can never come to anything is refused: a moment no attack of its `how` has, or one
//! its effect finds nothing to work on.

use super::de::{self, OneOrMany};
use super::table::Ref;
use super::{DamageTypeDef, DamageTypeId, StatusDef, StatusId};
use crate::action::AttackKind;
use crate::dice::Dice;
use crate::ident::Ident;
use serde::Deserialize;

/// Kinds of attack, a bit each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ways(u8);

impl Ways {
    pub const MELEE: Self = Self::of(AttackKind::Melee);
    pub const MISSILE: Self = Self::of(AttackKind::Ranged).and(Self::of(AttackKind::Thrown));
    pub const ANY: Self = Self(u8::MAX);

    pub const fn of(kind: AttackKind) -> Self {
        Self(1 << kind as u8)
    }

    const fn and(self, more: Self) -> Self {
        Self(self.0 | more.0)
    }

    pub const fn meets(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }
}

/// The moments of a fight a power works at (`when`), each raised at one line that already marks it
/// (`world/combat/powers.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Trigger {
    /// A blow, shot, or throw of the actor's hits (soaked or resisted too: it landed).
    Hit,
    /// A critical of the actor's is confirmed.
    Critical,
    /// A blow, shot, or throw of the actor's is a big hit (a third of the target's hit points)
    /// and leaves it alive.
    BigHit,
    /// A blow, shot, or throw of the actor's kills.
    Kill,
    /// A sneak attack of the actor's hits (`world/combat/ambush.rs`).
    SneakAttack,
    /// The actor is hit.
    Struck,
    /// A melee attack on the actor missed by its Parry.
    Parried,
    /// A melee attack on the actor missed by its Shield.
    Blocked,
    /// A melee attack on the actor missed by its Dexterity or Dodge.
    Dodged,
    /// A hostile's spell that rolls an attack against the actor's Defence (a bolt, a ray, a
    /// touch; a wand's too) missed by its Shield.
    SpellBlocked,
    /// Both blows of the actor's two-weapon attack hit the same target, which lives.
    BothHandsHit,
    /// A hostile steps up beside the actor.
    Approaches,
}

impl Trigger {
    /// Every trigger, in the wiki's order.
    pub const ALL: [Trigger; 12] = [
        Trigger::Hit,
        Trigger::Critical,
        Trigger::BigHit,
        Trigger::Kill,
        Trigger::SneakAttack,
        Trigger::Struck,
        Trigger::Parried,
        Trigger::Blocked,
        Trigger::Dodged,
        Trigger::SpellBlocked,
        Trigger::BothHandsHit,
        Trigger::Approaches,
    ];

    /// When it fires, in words (the wiki).
    pub const fn describe(self) -> &'static str {
        match self {
            Trigger::Hit => "a blow, shot, throw, or spell attack of yours hits",
            Trigger::Critical => "a critical of yours is confirmed",
            Trigger::BigHit => "a hit of yours takes a third of the target's hit points",
            Trigger::Kill => "a blow, shot, or throw of yours kills",
            Trigger::SneakAttack => "a sneak attack of yours hits",
            Trigger::Struck => "you are hit",
            Trigger::Parried => "a melee attack on you misses by your Parry",
            Trigger::Blocked => "a melee attack on you misses by your Shield",
            Trigger::Dodged => "a melee attack on you misses by your Dexterity or Dodge",
            Trigger::SpellBlocked => "a spell's attack on you misses by your Shield",
            Trigger::BothHandsHit => "both blows of your two-weapon attack hit, and the foe lives",
            Trigger::Approaches => "a hostile steps up beside you",
        }
    }

    /// Whether the actor it fires for is the one attacked (its skills are what it holds), not
    /// the attacker (its skills are the attack's).
    pub const fn defending(self) -> bool {
        matches!(
            self,
            Trigger::Struck
                | Trigger::Parried
                | Trigger::Blocked
                | Trigger::Dodged
                | Trigger::SpellBlocked
                | Trigger::Approaches
        )
    }

    /// The kinds of attack it is ever raised for.
    const fn ways(self) -> Ways {
        match self {
            Trigger::Hit | Trigger::Critical | Trigger::SneakAttack | Trigger::Struck => Ways::ANY,
            Trigger::BigHit | Trigger::Kill => Ways::MELEE.and(Ways::MISSILE),
            Trigger::Parried | Trigger::Blocked | Trigger::Dodged | Trigger::BothHandsHit => {
                Ways::MELEE
            }
            Trigger::SpellBlocked => Ways::of(AttackKind::Spell),
            Trigger::Approaches => Ways::MISSILE,
        }
    }
}

/// Moments of the data, a bit each ([`Trigger`] as a number).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Triggers(pub u32);

impl Triggers {
    pub const fn has(self, trigger: Trigger) -> bool {
        self.0 & 1 << trigger as u32 != 0
    }

    /// Each, in the wiki's order.
    pub fn iter(self) -> impl Iterator<Item = Trigger> {
        (Trigger::ALL.into_iter()).filter(move |&t| self.has(t))
    }
}

/// Whose a `status` effect's status is: the other end's (the one struck, or the attacker of a
/// defending trigger), or the actor's own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum On {
    #[default]
    Target,
    #[serde(rename = "self")]
    Own,
}

/// The dice an `extra_damage` effect rolls once more.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub enum ExtraDice {
    /// The main hand's weapon's damage dice.
    MainHand,
    /// The off hand's weapon's.
    OffHand,
    /// These.
    Fixed(Dice),
}

impl TryFrom<String> for ExtraDice {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        Ok(match text.as_str() {
            "main_hand" => ExtraDice::MainHand,
            "off_hand" => ExtraDice::OffHand,
            dice => {
                ExtraDice::Fixed(dice.parse().map_err(|e| {
                    format!("`dice` is main_hand, off_hand, or dice (\"1d6\"): {e}")
                })?)
            }
        })
    }
}

/// What a power does: a closed list, each on one existing mechanism, in the order the powers of
/// one moment act.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum PowerDoes {
    /// `status` on the other end or on the actor: `severity` degrees, or degrees drawn from
    /// `turns` (one draw, as a hold's turns are).
    Status {
        #[serde(deserialize_with = "Ref::<StatusDef>::read")]
        status: StatusId,
        #[serde(default = "de::n_u16::<1>")]
        severity: u16,
        turns: Option<Dice>,
        #[serde(default)]
        on: On,
    },
    /// One more roll of `dice` (no bonus, no riders) on the target, after the blow's own damage,
    /// of the blow's kind of damage (or `damage`), resisted but never soaked.
    ExtraDamage {
        dice: ExtraDice,
        #[serde(
            default,
            rename = "damage",
            deserialize_with = "Ref::<DamageTypeDef>::maybe"
        )]
        kind: Option<DamageTypeId>,
    },
    /// A shot (or, with nothing to shoot, a throw) at the one that stepped up beside the actor,
    /// free, with what it has ready; nothing without.
    FreeShot {},
    /// The blocked spell is cast back at its caster from the actor's cell, as the caster cast
    /// it, at most `per_turn` times a turn of the actor's; a reflected spell is never reflected
    /// again (`world/combat/reflect.rs`).
    ReflectSpell { per_turn: u8 },
}

impl PowerDoes {
    /// Its place in the order powers act.
    pub const fn order(self) -> u8 {
        match self {
            PowerDoes::Status { .. } => 0,
            PowerDoes::ExtraDamage { .. } => 1,
            PowerDoes::FreeShot {} => 2,
            PowerDoes::ReflectSpell { .. } => 3,
        }
    }

    /// Why it can never come to anything at `when`, if so.
    fn idle_at(self, when: Trigger) -> Option<&'static str> {
        let on_target = match self {
            PowerDoes::Status { severity: 0, .. } => {
                return Some("a `severity` of 0 gives nothing");
            }
            PowerDoes::ReflectSpell { per_turn: 0 } => {
                return Some("a `per_turn` of 0 turns nothing back");
            }
            PowerDoes::Status { on, .. } => on == On::Target,
            PowerDoes::ExtraDamage { .. } => true,
            PowerDoes::FreeShot {} => {
                return (when != Trigger::Approaches)
                    .then_some("a `free_shot` fires on `approaches`");
            }
            PowerDoes::ReflectSpell { .. } => {
                return (when != Trigger::SpellBlocked)
                    .then_some("a `reflect_spell` fires on `spell_blocked`");
            }
        };
        (on_target && when == Trigger::Kill)
            .then_some("a `kill` leaves no one for the effect to reach")
    }
}

/// A power as data writes it (the module docs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PowerDef {
    /// Its name: of one moment's powers of one kind and source, the first by name acts first. Its
    /// chance's stream is named by it.
    pub id: Ident,
    pub when: Triggers,
    pub how: Ways,
    /// In a hundred.
    pub chance: u8,
    pub effect: PowerDoes,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PowerSpec {
    when: OneOrMany<Trigger>,
    how: Option<OneOrMany<AttackKind>>,
    #[serde(default = "de::n_u8::<100>")]
    chance: u8,
    effect: PowerDoes,
}

impl PowerSpec {
    /// The power named `id`, unless it can never come to anything.
    pub(super) fn resolve(self, id: &str) -> Result<PowerDef, String> {
        let how = self.how.map_or(Ways::ANY, |how| {
            let kinds = how.as_slice().iter();
            kinds.fold(Ways(0), |all, &kind| all.and(Ways::of(kind)))
        });
        let mut when = Triggers::default();
        for &t in self.when.as_slice() {
            if !t.ways().meets(how) {
                return Err(format!(
                    "it never works: no attack of its `how` is one where {}",
                    t.describe()
                ));
            }
            if let Some(why) = self.effect.idle_at(t) {
                return Err(why.into());
            }
            when.0 |= 1 << t as u32;
        }
        if when == Triggers::default() {
            return Err("it never works: `when` names no moment".into());
        }
        if !(1..=100).contains(&self.chance) {
            return Err("a `chance` is 1 to 100".into());
        }
        if matches!(
            self.effect,
            PowerDoes::Status {
                severity: 2..,
                turns: Some(_),
                ..
            }
        ) {
            return Err("a `status` effect has a `severity` or `turns`, not both".into());
        }
        Ok(PowerDef {
            id: Ident::new(id),
            when,
            how,
            chance: self.chance,
            effect: self.effect,
        })
    }
}
