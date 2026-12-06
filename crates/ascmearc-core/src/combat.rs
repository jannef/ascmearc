//! Combat: hitting, Defence, criticals, damage, hit points, and
//! regeneration. These are the pure rules; `world/combat/fight.rs` applies them to actors.
//!
//! - **Hitting**: an attack hits when 2d12 (its *natural* roll, 2 to 24) plus its to-hit is at
//!   least the target's Defence ([`hits`]). A natural 2 always misses, a natural 22 or better
//!   ([`SURE_HIT`]: 6 of the 144 rolls) always hits, so about one blow in 24 lands however high
//!   a Defence climbs.
//! - **Defence** ("Dv") is [`BASE_DEFENCE`] (10) plus a bonus in each [`Category`]: within a
//!   category only the highest bonus counts, except Dodge, whose bonuses add up ([`Defence`]).
//! - **Why an attack missed**: a roll plus to-hit below 10 would have missed an unarmoured,
//!   motionless target, so it is a plain miss; otherwise one category with a positive bonus made
//!   the difference, picked by one draw weighted by its bonus ([`Defence::why_missed`]). A
//!   negative bonus (clumsy Dexterity) lowers Defence but is never the reason.
//! - **Criticals** (D&D 3.5): a hit whose natural roll is at least the attack's threat
//!   ([`DEFAULT_THREAT`] 22, 3.5's natural 20) threatens; a second roll against the same Defence
//!   confirms it, and then the damage is rolled `crit` times ([`DEFAULT_CRIT`] 2).
//! - **Sneak attacks**: an attack's [`Profile::sneak`] multiplies the damage the same way, and
//!   stacks with a critical: crit × sneak rolls (`world/combat/ambush.rs` decides it). Against a
//!   target with no vitals each multiplier is [`Target::vitals_less`] lower, never below ×1.
//! - **Damage**: the attack's dice plus its bonus, at least 1 ([`Profile`]).
//! - **Protection** ("Pv") takes damage off every physical hit that lands: one draw from ⌈Pv/2⌉
//!   to Pv ([`soak`]), after the critical multiplied the damage, less the attack's penetration;
//!   the Pv is the target's against the kind of damage ([`Protection`]: a piece may stand
//!   better or worse against one physical kind), and an element is never soaked. A hit may be
//!   soaked to nothing ([`Strike::Soaked`]).
//! - **Damage types**: an attack does one of its [`Kinds`], whichever
//!   is better against the target (decided before the dice, no draw), and may carry
//!   [`Rider`]s of other kinds (a flaming arrow's fire), rolled after its own dice. After the
//!   soak, the target's [`Resistances`] take their percentage off each kind
//!   ([`damage::resist`]); a hit resisted to nothing is [`Strike::Resisted`].
//! - **Hit points**: Toughness plus what race and class (a creature: its type) give
//!   ([`max_hp`]); one comes back every `max(60 s, 360 s − 12 s × Toughness)` of game time
//!   ([`regen_seconds`]) at the normal pace (resting and status effects change the pace,
//!   `world/health/status.rs`). A **big hit** takes at least a third of them ([`big_hit`]).
//!
//! Every roll comes from the gameplay random stream, so fights replay exactly. Nothing here is
//! shown to the player as a number but their own hit points, Defence, and Protection: never a
//! to-hit, a modifier, a roll, or a penetration.

use crate::content::{Benefit, DamageTypeId};
use crate::damage::{self, Kinds, Protection, Resistances, Rider};
use crate::dice::{Dice, Roll};
use crate::msg;
use crate::rng::Rng;
use crate::stats::{Stat, Stats};
use serde::{Deserialize, Serialize};

/// Defence with no bonus at all: an unarmoured, motionless target. Also the plain-miss line: a
/// roll plus to-hit below it is a plain miss.
pub const BASE_DEFENCE: i32 = 10;
/// Sides of each of the two dice of an attack roll.
pub const DIE: i32 = 12;
/// The natural roll that always misses (1 + 1)...
pub const FUMBLE: i32 = 2;
/// ...the lowest natural roll that always hits (22, 23, and 24: 6 of the 144 rolls)...
pub const SURE_HIT: i32 = 22;
/// ...and the highest natural roll (12 + 12).
pub const HIGHEST: i32 = 2 * DIE;
/// The lowest natural roll that threatens a critical unless the attack says otherwise: 22 to
/// 24, 3.5's natural 20 by probability.
pub const DEFAULT_THREAT: u8 = 22;
/// How many times a confirmed critical rolls its damage unless the attack says otherwise.
pub const DEFAULT_CRIT: u8 = 2;
/// The threats an attack may have: from any hit (2) to a natural 24 only.
pub const THREATS: std::ops::RangeInclusive<u8> = 2..=24;
/// The damage multipliers an attack may have.
pub const CRITS: std::ops::RangeInclusive<u8> = 2..=5;
/// The most hit points beyond Toughness that data may give: a race, a class, a creature type
/// (`base_hp`), a scenario without a character.
pub const MAX_BASE_HP: u16 = 1000;

/// The sides of bare hands' die without an Unarmed `die` curve (data/weapon_skills.toml, #3011).
pub const UNARMED_SIDES: u32 = 3;

/// Bare hands' dice without an Unarmed `die` curve: 1d3 (plus the Strength modifier, as every
/// melee attack).
pub fn unarmed_dice() -> Dice {
    Dice::of(1, UNARMED_SIDES)
}

/// The natural roll of an attack: 2d12, one draw per die.
pub fn roll_natural(rng: &mut Rng) -> i32 {
    rng.range(1, DIE) + rng.range(1, DIE)
}

/// How many of the 144 ways two twelve-sided dice can fall give the natural roll `natural`.
pub const fn ways(natural: i32) -> u32 {
    if natural < 2 || natural > HIGHEST {
        0
    } else if natural <= DIE + 1 {
        (natural - 1) as u32
    } else {
        (2 * DIE + 1 - natural) as u32
    }
}

/// Whether an attack roll hits: never on a natural 2, always on a natural 22 or better
/// ([`SURE_HIT`]), else when the natural roll plus the to-hit is at least the Defence.
pub const fn hits(natural: i32, to_hit: i32, defence: i32) -> bool {
    if natural == FUMBLE {
        false
    } else if natural >= SURE_HIT {
        true
    } else {
        natural + to_hit >= defence
    }
}

/// How many of the 144 natural rolls hit `defence` with `to_hit`.
pub fn hit_ways(to_hit: i32, defence: i32) -> u32 {
    (FUMBLE..=HIGHEST)
        .filter(|&n| hits(n, to_hit, defence))
        .map(ways)
        .sum()
}

/// Defines [`Category`] from one entry per category: its id, its name, and whether its bonuses
/// stack, in order (the order a miss is attributed in).
macro_rules! categories {
    ($($(#[$doc:meta])* $variant:ident = $id:literal, $name:literal, $stacks:literal;)+) => {
        /// A category of Defence, after D&D's third edition.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum Category {
            $($(#[$doc])* $variant,)+
        }

        impl Category {
            /// Every category, in order.
            pub const ALL: [Category; [$($id),+].len()] = [$(Category::$variant),+];

            /// Its id: `armour`.
            pub const fn id(self) -> &'static str {
                match self {
                    $(Category::$variant => $id,)+
                }
            }

            /// Its name: `Armour`.
            pub const fn name(self) -> &'static str {
                match self {
                    $(Category::$variant => $name,)+
                }
            }

            /// Whether its bonuses add up; every other category counts only its highest.
            pub const fn stacks(self) -> bool {
                match self {
                    $(Category::$variant => $stacks,)+
                }
            }
        }
    };
}

categories! {
    /// The Dexterity modifier; the worn armour with the lowest maximum Dexterity bonus caps it.
    Dexterity = "dexterity", "Dexterity", false;
    /// Worn body armour.
    Armour = "armour", "Armour", false;
    /// A held shield.
    Shield = "shield", "Shield", false;
    /// The wielded weapon's parry bonus.
    Parry = "parry", "Parry", false;
    /// A creature's hide, shell, or scales.
    Natural = "natural", "Natural", false;
    /// Training and effects (none yet). The one category whose bonuses stack.
    Dodge = "dodge", "Dodge", true;
    /// Magic (none yet).
    Deflection = "deflection", "Deflection", false;
    /// Solid terrain an incorporeal creature stands inside.
    Wall = "wall", "Wall", false;
}

impl Category {
    fn index(self) -> usize {
        self as usize
    }
}

/// A Defence: [`BASE_DEFENCE`] plus a bonus in each category.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Defence {
    bonus: [i32; Category::ALL.len()],
}

impl Defence {
    /// The Defence these bonuses give: in each category the highest of its bonuses (a single
    /// negative one counts), the sum of them for Dodge; no bonus is 0.
    pub fn from_bonuses(bonuses: impl IntoIterator<Item = (Category, i32)>) -> Self {
        let mut best: [Option<i32>; Category::ALL.len()] = [None; Category::ALL.len()];
        for (category, bonus) in bonuses {
            let slot = &mut best[category.index()];
            *slot = Some(match *slot {
                None => bonus,
                Some(b) if category.stacks() => b + bonus,
                Some(b) => b.max(bonus),
            });
        }
        Self {
            bonus: best.map(|b| b.unwrap_or(0)),
        }
    }

    /// The bonus in `category`.
    /// This Defence with `bonus` more in `category` (a bonus against one kind of attack).
    pub fn plus(mut self, category: Category, bonus: i32) -> Self {
        self.bonus[category.index()] += bonus;
        self
    }

    pub fn bonus(&self, category: Category) -> i32 {
        self.bonus[category.index()]
    }

    /// 10 plus every category's bonus: what an attack roll must reach.
    pub fn total(&self) -> i32 {
        BASE_DEFENCE + self.bonus.iter().sum::<i32>()
    }

    /// What a miss is attributed by: the positive bonuses, in category order.
    fn weights(&self) -> impl Iterator<Item = (Category, u32)> + '_ {
        (Category::ALL.into_iter())
            .map(|c| (c, u32::try_from(self.bonus(c)).unwrap_or(0)))
            .filter(|&(_, w)| w > 0)
    }

    /// The sum of the positive bonuses: the range of the draw that picks why an attack missed.
    pub fn reason_weight(&self) -> u32 {
        self.weights().map(|(_, w)| w).sum()
    }

    /// Why an attack missed whose natural roll plus to-hit came to `total`: `None` for a plain
    /// miss (below [`BASE_DEFENCE`]: it would have missed an unarmoured, motionless target),
    /// else the category `pick` (a draw in `0..`[`Defence::reason_weight`]) falls in, each
    /// category taking as many values as its bonus.
    pub fn why_missed(&self, total: i32, pick: u32) -> Option<Category> {
        if total < BASE_DEFENCE {
            return None;
        }
        let mut left = pick;
        for (category, weight) in self.weights() {
            if left < weight {
                return Some(category);
            }
            left -= weight;
        }
        None
    }
}

/// What an attack does: its to-hit, its damage (dice plus a bonus to every roll of them), and
/// its critical (threat and multiplier). Built from a weapon, a creature's natural attack, or
/// bare hands, with the attacker's stats ([`Profile::melee`], [`Profile::ranged`],
/// [`Profile::thrown`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    pub to_hit: i32,
    /// Its damage dice ([`Roll`]: groups of more than one size, a spell's `3d6+1d10`).
    pub damage: Roll,
    /// Added to every roll of the damage dice.
    pub bonus: i32,
    /// A die of the damage dice showing this or less is drawn once more (a spell's roll hook:
    /// "Hooks"; 0 for every blow).
    pub reroll: u32,
    /// The lowest natural roll that threatens a critical.
    pub threat: u8,
    /// How many times a confirmed critical rolls the damage.
    pub crit: u8,
    /// How many times a sneak attack rolls the damage, times the critical's (1: not a sneak
    /// attack; `World::sneak_profile`, `world/combat/ambush.rs`). Never capped.
    pub sneak: u32,
    /// Added to the roll that confirms a critical, on top of the to-hit (Bane-eyed).
    pub confirm: i32,
    /// Every hit is a critical, with no confirmation roll (Vital strike, Sic 'em's Savage).
    pub sure_critical: bool,
    /// Dice rolled with every roll of the damage, after its own (a magic weapon's "adds 1d4
    /// damage").
    pub extra: Option<Dice>,
    /// How much of the target's Protection it ignores (a weapon's or a missile's
    /// `penetration`: a war hammer, a crossbow bolt).
    pub penetration: i32,
    /// How much more of the target's Protection a confirmed critical ignores (Armour-breaker).
    pub critical_penetration: i32,
    /// The kinds of damage its own dice do: a blow does whichever is
    /// better against its target; none for an untyped attack.
    pub kinds: Kinds,
    /// Damage of other kinds added to every roll (a flaming arrow's fire, a magic weapon's
    /// "adds 1d4 fire damage"), rolled after the extra die, in this order; never soaked.
    pub riders: Vec<Rider>,
    /// What a hit that leaves its target alive causes besides its damage, by its chance: the
    /// power of the unique weapon it is made with (Inflict; a natural
    /// attack's `on_hit` is read from its creature).
    pub on_hit: Vec<crate::content::OnHit>,
    /// A hit also strikes whoever stands right behind the one struck, for this percent of the
    /// damage: the thrust-through of the unique weapon it is made with (Gār's Thrust power,
    /// `world/combat/thrust.rs`); `None` for every other attack.
    pub thrust: Option<u8>,
    /// To hit and damage against creatures of a tag, from bane affixes (a bow of orc-bane,
    /// arrows of undead-bane), by tag in the order first met: added where the attack meets its
    /// target (`World::resolve`), only when the target's type carries the tag.
    pub banes: Vec<(String, i32)>,
    /// The prayer strain its hits take off its wielder: the power of the unique weapon it is
    /// made with (Scrift's Shrive, #2111; `world/combat/shrive.rs`).
    pub shrive: Option<crate::content::Shrive>,
    /// Damage added once to a hit's roll, after a critical has multiplied it and before the
    /// soak (a Tally's debt paid: `world/combat/tally.rs`).
    pub once: i32,
    /// What the unique weapon it is made with keeps of the blows its bearer takes (a Tally's
    /// debt, a Grudge's): read where the attack meets its target (`World::resolve`).
    pub keeps: Option<crate::content::Keeps>,
    /// The damage dice and to-hit by the wielder's level of the unique weapon it is made with
    /// (the Stick's Grows): set in place of its dice where it meets its target
    /// (`World::resolve`, `world/combat/grows.rs`), and for the player's own attacks shown.
    pub grows: Option<crate::content::WeaponGrowth>,
    /// A hit on a foe at full health is a sure critical (Satisfaction's FirstBlood), decided
    /// where it meets its target (`World::resolve`, `world/combat/first_blood.rs`).
    pub first_blood: bool,
    /// Its blows make no noise (the Dierne's Silent power): read where a blow is resolved
    /// (`World::resolve`).
    pub silent: bool,
    /// Its blows spill no blood (the Dierne's Silent power, `blood = false`).
    pub bloodless: bool,
    /// What it kills its wielder eats, whole (Gorb's Devour power, `world/combat/devour.rs`).
    pub devour: bool,
    /// How far its wielder's hexes on the one it hits spread (Smitte's Spread), in cells: read
    /// where a blow lands (`World::resolve`, `world/combat/spread.rs`).
    pub spreads: Option<u8>,
}

/// What an attack is made with, as data gives it: a weapon (`data/objects.toml`) or a creature's
/// natural attack (`data/creatures.toml`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Attack {
    /// Its damage dice, which may carry a fixed bonus (`1d8+2`: a bow's draw weight): a
    /// [`Roll`], a weapon's or a natural attack's one [`Dice`] group converted where it is
    /// built, a spell's of more than one size.
    pub damage: Roll,
    pub to_hit: i32,
    pub threat: u8,
    pub crit: u8,
    /// The Strength a bow needs (`None`: any).
    pub strength: Option<u8>,
    /// A finesse weapon: in melee, Dexterity adds to hit instead of Strength.
    pub finesse: bool,
    /// The kinds of damage it does: one, or two of which a blow does
    /// the better; none without damage types in content.
    pub kinds: Kinds,
}

impl Attack {
    /// Bare hands: 1d3, default critical, of the kind `unarmed` (the content's unarmed damage
    /// type, bludgeoning; `None`: untyped).
    pub fn unarmed(unarmed: Option<DamageTypeId>) -> Self {
        Self {
            damage: unarmed_dice().into(),
            to_hit: 0,
            threat: DEFAULT_THREAT,
            crit: DEFAULT_CRIT,
            strength: None,
            finesse: false,
            kinds: unarmed.map_or(Kinds::NONE, Kinds::one),
        }
    }
}

/// To hit with a weapon thrown that was not made for it (a sword, a club), as in D&D: -4.
pub const IMPROVISED_TO_HIT: i32 = -4;

/// How far such a weapon is thrown, in cells.
pub const IMPROVISED_RANGE: i32 = 3;

impl Profile {
    /// A melee attack with `attack` (a weapon, a natural attack, bare hands): to-hit and damage
    /// both add the Strength modifier, but a finesse weapon's to-hit adds the Dexterity modifier
    /// instead, better or worse.
    pub fn melee(attack: &Attack, stats: &Stats) -> Self {
        let strength = stats.modifier(Stat::Strength);
        let aim = if attack.finesse {
            stats.modifier(Stat::Dexterity)
        } else {
            strength
        };
        Self::of(attack, attack.to_hit + aim, strength)
    }

    /// A thrown weapon (ranged combat, #117): to-hit adds the Dexterity modifier, damage the
    /// Strength modifier.
    pub fn thrown(attack: &Attack, stats: &Stats) -> Self {
        let (dexterity, strength) = (
            stats.modifier(Stat::Dexterity),
            stats.modifier(Stat::Strength),
        );
        Self::of(attack, attack.to_hit + dexterity, strength)
    }

    /// A shot from launcher `attack`: to-hit adds the Dexterity modifier; damage is the
    /// launcher's own (its dice and their fixed bonus, its draw weight), with no modifier. Each
    /// point of Strength below what a bow needs costs 1 to hit and 1 damage.
    pub fn ranged(attack: &Attack, stats: &Stats) -> Self {
        let short = attack.strength.map_or(0, |needed| {
            (i32::from(needed) - i32::from(stats.score(Stat::Strength))).max(0)
        });
        let dexterity = stats.modifier(Stat::Dexterity);
        Self::of(attack, attack.to_hit + dexterity - short, -short)
    }

    /// This attack with what a weapon skill's rank gives (a fighting
    /// style's adds to it): more to hit, more to every roll of the damage, a wider threat range
    /// (never past a natural 2), and a bigger critical multiplier (never past ×5).
    pub fn with(self, benefit: &Benefit) -> Self {
        Self {
            to_hit: self.to_hit + benefit.to_hit,
            bonus: self.bonus + benefit.damage,
            threat: self
                .threat
                .saturating_sub(benefit.threat)
                .max(*THREATS.start()),
            crit: self.crit.saturating_add(benefit.crit).min(*CRITS.end()),
            ..self
        }
    }

    /// This throw, of a weapon thrown whole though not made for throwing: [`IMPROVISED_TO_HIT`]
    /// to hit.
    pub fn improvised(self) -> Self {
        Self {
            to_hit: self.to_hit + IMPROVISED_TO_HIT,
            ..self
        }
    }

    /// An attack with no one's stats behind it (a trap's): its own to-hit and
    /// damage, nothing added.
    pub fn bare(attack: &Attack) -> Self {
        Self::of(attack, attack.to_hit, 0)
    }

    fn of(attack: &Attack, to_hit: i32, bonus: i32) -> Self {
        Self {
            to_hit,
            damage: attack.damage,
            bonus,
            reroll: 0,
            threat: attack.threat,
            crit: attack.crit,
            sneak: 1,
            confirm: 0,
            sure_critical: false,
            extra: None,
            penetration: 0,
            critical_penetration: 0,
            kinds: attack.kinds,
            riders: Vec::new(),
            on_hit: Vec::new(),
            thrust: None,
            banes: Vec::new(),
            shrive: None,
            once: 0,
            keeps: None,
            grows: None,
            first_blood: false,
            silent: false,
            bloodless: false,
            devour: false,
            spreads: None,
        }
    }

    /// Adds `rider` to every roll of the damage (after those added before it).
    pub fn add_rider(&mut self, rider: Rider) {
        self.riders.push(rider);
    }

    /// One roll of the damage: the dice, the extra dice if any, plus the bonus (it may be below
    /// 1; a blow's total is at least 1); then one roll of each rider, in order, added to
    /// `riders` by kind.
    fn roll_damage(&self, rng: &mut Rng, riders: &mut Vec<(DamageTypeId, i32)>) -> i32 {
        let dice = self.damage.roll(rng, self.reroll);
        let extra = self.extra.map_or(0, |d| d.roll(rng));
        for rider in &self.riders {
            let rolled = rider.dice.roll(rng).max(0);
            match riders.iter_mut().find(|(k, _)| *k == rider.kind) {
                Some((_, sum)) => *sum += rolled,
                None => riders.push((rider.kind, rolled)),
            }
        }
        dice + extra + self.bonus
    }
}

/// The side of an attack that is struck: its Defence, its Protection against each kind, and
/// its resistances.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub defence: Defence,
    pub protection: Protection,
    pub resistances: Resistances,
    /// How much less the critical and the sneak multiplier are against it, each never below ×1:
    /// the rules' `no_vitals_less` when it has no vitals to find (`Content::vitals_less`), else
    /// 0. A threat is still confirmed.
    pub vitals_less: u32,
}

impl Target {
    /// A target of `defence` with no Protection and no resistance (tests, intents).
    pub fn bare(defence: Defence) -> Self {
        Self::protected(defence, 0)
    }

    /// A target of `defence` with plain Protection `pv` against everything.
    pub fn protected(defence: Defence, pv: i32) -> Self {
        Self {
            defence,
            protection: Protection::plain(pv),
            resistances: Resistances::default(),
            vitals_less: 0,
        }
    }

    /// This target with nothing of `categories` counting toward its Defence (positive bonuses
    /// only: a penalty stays): what a False lead ignores, and a flat-footed target's Dexterity and
    /// Dodge.
    pub fn without(mut self, categories: impl IntoIterator<Item = Category>) -> Self {
        for category in categories {
            let bonus = self.defence.bonus(category);
            if bonus > 0 {
                self.defence = self.defence.plus(category, -bonus);
            }
        }
        self
    }
}

/// What came of an attack, as the event and the message say it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Strike {
    /// It missed: plainly (`by` is `None`), or because of the Defence category `by`.
    Missed {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        by: Option<Category>,
    },
    /// It hit; `critical`: a confirmed critical.
    Hit { critical: bool },
    /// It hit, but the target's Protection took all of its damage: it glanced off.
    Soaked,
    /// It hit, but the target resisted all of what was left: it did no harm.
    Resisted,
}

impl Strike {
    /// Whether it landed: a hit, whether or not it was soaked or resisted to nothing.
    pub fn is_hit(self) -> bool {
        matches!(self, Strike::Hit { .. } | Strike::Soaked | Strike::Resisted)
    }
}

/// An attack resolved: what came of it, the damage it does (0 for a miss or a hit soaked or
/// resisted to nothing, else at least 1), and the kind its own dice did (what it is said with;
/// `None` for an untyped attack or a miss).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Blow {
    pub strike: Strike,
    pub damage: i32,
    pub kind: Option<DamageTypeId>,
}

impl Blow {
    /// A miss.
    pub const fn missed(by: Option<Category>) -> Self {
        Self {
            strike: Strike::Missed { by },
            damage: 0,
            kind: None,
        }
    }

    /// A plain hit of `damage` (a blast, a bolt, a fall: nothing rolled to hit) of `kind`.
    pub const fn plain(damage: i32, kind: Option<DamageTypeId>) -> Self {
        Self {
            strike: Strike::Hit { critical: false },
            damage,
            kind,
        }
    }
}

/// Resolves an attack with `profile` against `target`, drawing from `rng` in this order: the
/// two dice of the attack roll; on an attributable miss one draw for why; on a threat the two
/// dice of the confirmation roll (none for a [`Profile::sure_critical`]); then, for each time
/// the damage is rolled (the critical's multiplier times the sneak attack's, each
/// [`Target::vitals_less`] lower, never below 1), one draw per damage die, per extra die, and per rider die (in rider
/// order); then, on a hit against Protection (against the kind done) above the attack's
/// penetration, one draw for the soak ([`soak`]).
/// The kind the attack does is picked before the dice ([`Kinds::best`]), and the resistances
/// come last ([`damage::resist`]), each kind on its own: no draws.
pub fn strike(profile: &Profile, target: &Target, rng: &mut Rng) -> Blow {
    strike_with(profile, target, rng, false)
}

/// [`strike`], and with `reroll_fumble` (a birth sign's Winner's luck) a natural 2 on the attack
/// roll is rolled again once: two more draws right after the first two, only then.
pub fn strike_with(profile: &Profile, target: &Target, rng: &mut Rng, reroll_fumble: bool) -> Blow {
    let defence = &target.defence;
    let dv = defence.total();
    let mut natural = roll_natural(rng);
    if reroll_fumble && natural == FUMBLE {
        natural = roll_natural(rng);
    }
    if !hits(natural, profile.to_hit, dv) {
        let total = natural + profile.to_hit;
        let weight = defence.reason_weight();
        // A natural 2 is a fumble: a plain miss, whatever the to-hit.
        let by = if natural == FUMBLE || total < BASE_DEFENCE || weight == 0 {
            None
        } else {
            defence.why_missed(total, rng.below(weight))
        };
        return Blow::missed(by);
    }
    let kind = profile.kinds.best(
        |k| target.resistances.get(Some(k)),
        |k| target.protection.against(Some(k)),
    );
    // A sure critical (Vital strike, Savage) asks no confirmation: no draw.
    let threat = natural >= i32::from(profile.threat);
    let confirmed = profile.sure_critical
        || (threat && hits(roll_natural(rng), profile.to_hit + profile.confirm, dv));
    // Without vitals each multiplier is less, never below ×1: a ×2 critical there is a plain hit.
    let less = |times: u32| times.saturating_sub(target.vitals_less).max(1);
    let crit = if confirmed {
        less(u32::from(profile.crit.max(1)))
    } else {
        1
    };
    let critical = crit > 1;
    // A sneak attack's multiplier stacks with the critical's: no cap.
    let times = crit.saturating_mul(less(profile.sneak.max(1)));
    let mut riders = Vec::new();
    let damage: i32 = (0..times)
        .map(|_| profile.roll_damage(rng, &mut riders))
        .sum::<i32>()
        + profile.once;
    // The critical multiplied the damage first; the soak comes off once, so criticals punch
    // through armour. An element meets no armour: the Protection against it is 0.
    let pv = target.protection.against(kind);
    let penetration = profile.penetration
        + if critical {
            profile.critical_penetration
        } else {
            0
        };
    let main = damage.max(1) - soak(pv - penetration, rng);
    let added: i32 = riders.iter().map(|(_, d)| d).sum();
    if main <= 0 && added <= 0 {
        return Blow {
            strike: Strike::Soaked,
            damage: 0,
            kind,
        };
    }
    // Then what the target resists of each kind, on its own.
    let resisted = |kind: Option<DamageTypeId>, amount: i32| {
        damage::resist(amount, target.resistances.get(kind))
    };
    let total = resisted(kind, main)
        + (riders.iter())
            .map(|&(k, d)| resisted(Some(k), d))
            .sum::<i32>();
    if total <= 0 {
        return Blow {
            strike: Strike::Resisted,
            damage: 0,
            kind,
        };
    }
    Blow {
        strike: Strike::Hit { critical },
        damage: total,
        kind,
    }
}

/// The damage `protection` takes off a hit (Protection, "Pv"): one draw in
/// [`soaks`], uniform; nothing, and no draw, when it is 0 or less (an unprotected target, a
/// penetration that ignores all of it, or an element, which no armour stops).
pub fn soak(protection: i32, rng: &mut Rng) -> i32 {
    if protection <= 0 {
        return 0;
    }
    let range = soaks(protection);
    let span = u32::try_from(range.end() - range.start() + 1).unwrap_or(1);
    range.start() + i32::try_from(rng.below(span)).unwrap_or(0)
}

/// What `protection` may take off a hit: ⌈Pv/2⌉ to Pv (0 to 0 when it is 0 or less).
pub fn soaks(protection: i32) -> std::ops::RangeInclusive<i32> {
    let pv = protection.max(0);
    (pv + 1) / 2..=pv
}

/// Whether a blow of `damage` against a target of `max` hit points is a **big hit**: at least a
/// third of them (it may make the target bleed).
pub fn big_hit(damage: i32, max: i32) -> bool {
    damage > 0 && 3 * i64::from(damage) >= i64::from(max.max(1))
}

/// Maximum hit points: Toughness plus `base` (race and class for the player, the creature
/// type's `base_hp` for a creature), at least 1. Linear in Toughness: no runaway pools.
pub fn max_hp(toughness: u8, base: i32) -> i32 {
    (i32::from(toughness) + base).max(1)
}

/// The longest a hit point takes to come back, and the shortest...
pub const REGEN_SLOWEST: u32 = 360;
pub const REGEN_FASTEST: u32 = 60;
/// ...and how much each point of Toughness takes off.
pub const REGEN_PER_TOUGHNESS: u32 = 12;

/// Seconds of game time per regenerated hit point at the normal pace: `max(60, 360 − 12 ×
/// Toughness)`.
pub fn regen_seconds(toughness: u8) -> u32 {
    REGEN_SLOWEST
        .saturating_sub(REGEN_PER_TOUGHNESS * u32::from(toughness))
        .max(REGEN_FASTEST)
}

/// How hurt a creature looks, in words (look mode): never its hit points.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Health {
    Unhurt,
    LightlyWounded,
    Wounded,
    BadlyWounded,
    NearlyDead,
}

impl Health {
    /// How `hp` of `max` looks: unhurt at full health, lightly wounded above two thirds, wounded
    /// above a third, badly wounded above a sixth, else nearly dead.
    pub fn of(hp: i32, max: i32) -> Self {
        let (hp, max) = (i64::from(hp), i64::from(max.max(1)));
        if hp >= max {
            Health::Unhurt
        } else if 3 * hp > 2 * max {
            Health::LightlyWounded
        } else if 3 * hp > max {
            Health::Wounded
        } else if 6 * hp > max {
            Health::BadlyWounded
        } else {
            Health::NearlyDead
        }
    }

    /// In words, a message id (`messages/words.toml`): `badly wounded`.
    pub const fn word(self) -> crate::lang::MessageId {
        match self {
            Health::Unhurt => msg::words::HEALTH_UNHURT,
            Health::LightlyWounded => msg::words::HEALTH_LIGHTLY_WOUNDED,
            Health::Wounded => msg::words::HEALTH_WOUNDED,
            Health::BadlyWounded => msg::words::HEALTH_BADLY_WOUNDED,
            Health::NearlyDead => msg::words::HEALTH_NEARLY_DEAD,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::damage::IMMUNE;
    use std::collections::BTreeMap;

    fn dice(text: &str) -> Dice {
        text.parse().expect("dice")
    }

    fn profile(to_hit: i32, damage: &str, threat: u8, crit: u8) -> Profile {
        Profile {
            to_hit,
            damage: dice(damage).into(),
            bonus: 0,
            reroll: 0,
            threat,
            crit,
            sneak: 1,
            confirm: 0,
            sure_critical: false,
            extra: None,
            penetration: 0,
            critical_penetration: 0,
            kinds: Kinds::NONE,
            riders: Vec::new(),
            on_hit: Vec::new(),
            thrust: None,
            banes: Vec::new(),
            shrive: None,
            once: 0,
            keeps: None,
            grows: None,
            first_blood: false,
            silent: false,
            bloodless: false,
            devour: false,
            spreads: None,
        }
    }

    /// The first stream (from seed 0) whose draws, played on a copy, satisfy `wanted`: the one
    /// roll a test is about, rigged, as `test_support::rig` rigs a world's draw.
    fn stream_where(mut wanted: impl FnMut(&mut Rng) -> bool) -> Rng {
        (0..100_000)
            .map(|seed| Rng::stream(seed, "combat-test"))
            .find(|rng| wanted(&mut rng.clone()))
            .expect("a stream rigs it")
    }

    /// A stream whose attack roll is `natural` and, when `then` is given, whose next roll (a
    /// critical's confirmation) is `then`.
    fn rolling(natural: i32, then: Option<i32>) -> Rng {
        stream_where(|rng| {
            roll_natural(rng) == natural && then.is_none_or(|t| roll_natural(rng) == t)
        })
    }

    /// The Defence of nothing at all: everything but a natural 2 hits.
    fn defenceless() -> Defence {
        Defence::from_bonuses([(Category::Dexterity, -10)])
    }

    #[test]
    fn extra_dice_roll_after_the_weapons_own() {
        // A plain hit (12 hits Defence 0, threat 24 is out of reach): the weapon's 1d6, then the
        // extra 1d4, and nothing after.
        let p = Profile {
            extra: Some(Dice::of(1, 4)),
            ..profile(0, "1d6", 24, 2)
        };
        let mut rng = rolling(12, None);
        let mut expected = rng.clone();
        roll_natural(&mut expected);
        let damage = p.damage.roll(&mut expected, 0) + Dice::of(1, 4).roll(&mut expected);
        let blow = strike(&p, &Target::bare(defenceless()), &mut rng);
        assert_eq!(blow.strike, Strike::Hit { critical: false });
        assert_eq!(blow.damage, damage);
        assert_eq!(rng, expected, "the extra die is the last draw");
    }

    #[test]
    fn two_twelve_sided_dice_fall_144_ways() {
        assert_eq!((2..=24).map(ways).sum::<u32>(), 144);
        assert_eq!(
            (ways(2), ways(13), ways(24), ways(1), ways(25)),
            (1, 12, 1, 0, 0)
        );
    }

    #[test]
    fn the_natural_roll_is_two_draws_of_a_twelve_sided_die() {
        let mut rng = Rng::stream(1, "combat-test");
        let mut expected = rng.clone();
        let dice = expected.range(1, DIE) + expected.range(1, DIE);
        assert_eq!(roll_natural(&mut rng), dice);
        assert_eq!(rng, expected);
    }

    /// The table in #113: the hit chance by what the roll needs (Defence − to-hit).
    #[test]
    fn hit_chances_follow_the_2d12_bell() {
        let percent = |needed: i32| f64::from(hit_ways(0, needed)) * 100.0 / 144.0;
        for (needed, expected) in [
            (6, 93.0),
            (8, 85.0),
            (10, 75.0),
            (11, 69.0),
            (12, 62.0),
            (13, 54.0),
            (14, 46.0),
            (15, 38.0),
            (16, 31.0),
            (18, 19.0),
            (20, 10.0),
            (22, 4.0),
            (24, 4.2),
            (40, 4.2),
        ] {
            let p = percent(needed);
            assert!((p - expected).abs() <= 0.5, "{needed}: {p}");
        }
        // +0 against the default Defence of 10 hits 75 % of the time; to-hit and Defence trade
        // one for one.
        assert_eq!(hit_ways(0, BASE_DEFENCE), 108);
        assert_eq!(hit_ways(3, 15), hit_ways(0, 12));
    }

    #[test]
    fn a_natural_2_always_misses_and_a_natural_22_or_better_always_hits() {
        assert!(!hits(2, 100, 10));
        for natural in SURE_HIT..=HIGHEST {
            assert!(hits(natural, -100, 60), "{natural}");
        }
        assert!(!hits(21, 0, 60), "21 hits only when it reaches the Defence");
        assert!(hits(21, 0, 21));
        assert!(hits(3, 7, 10) && !hits(3, 6, 10));
        // However good or bad the odds, one roll in 144 misses and six hit (22, 23, 24).
        assert_eq!(hit_ways(1000, 10), 143);
        assert_eq!(hit_ways(-1000, 10), 6);
        assert_eq!(hit_ways(-1000, 1000), 6);
    }

    #[test]
    fn defence_takes_the_highest_bonus_per_category_but_dodge_stacks() {
        use Category::*;
        let dv = Defence::from_bonuses([
            (Armour, 2),
            (Armour, 5),
            (Shield, 1),
            (Dodge, 1),
            (Dodge, 2),
            (Dexterity, 3),
            (Natural, 1),
            (Natural, 0),
        ]);
        assert_eq!(
            Category::ALL.map(|c| dv.bonus(c)),
            [3, 5, 1, 0, 1, 3, 0, 0],
            "Dexterity, Armour, Shield, Parry, Natural, Dodge, Deflection, Wall"
        );
        assert_eq!(dv.total(), 10 + 3 + 5 + 1 + 1 + 3);
        assert_eq!(Defence::default().total(), BASE_DEFENCE);
        // A Dexterity penalty lowers Defence...
        let clumsy = Defence::from_bonuses([(Dexterity, -2), (Armour, 3)]);
        assert_eq!(clumsy.total(), 11);
        assert_eq!(clumsy.reason_weight(), 3);
        // ...but is never why an attack missed.
        for pick in 0..3 {
            assert_eq!(clumsy.why_missed(10, pick), Some(Armour));
        }
        assert!(Dodge.stacks() && Category::ALL.iter().filter(|c| c.stacks()).count() == 1);
    }

    /// The example in #113: against Defence 16 (Dexterity 2, Armour 3, Shield 1) an attacker at
    /// +0 misses 69 % of the time: 36 % of the misses are plain, 32 % the armour, 21 % a dodge,
    /// and 11 % the shield. Exhaustive over every natural roll and every draw.
    #[test]
    fn misses_are_attributed_by_weight() {
        use Category::*;
        let dv = Defence::from_bonuses([(Dexterity, 2), (Armour, 3), (Shield, 1)]);
        assert_eq!((dv.total(), dv.reason_weight()), (16, 6));
        let mut by: BTreeMap<Option<Category>, u32> = BTreeMap::new();
        let mut misses = 0;
        for natural in 2..=24 {
            if hits(natural, 0, dv.total()) {
                continue;
            }
            for pick in 0..dv.reason_weight() {
                misses += ways(natural);
                *by.entry(dv.why_missed(natural, pick)).or_insert(0) += ways(natural);
            }
        }
        // Six draws per miss.
        assert_eq!(misses, 99 * 6);
        let share = |c: Option<Category>| f64::from(by[&c]) / f64::from(misses) * 100.0;
        assert!((share(None) - 36.4).abs() < 0.1);
        assert!((share(Some(Armour)) - 31.8).abs() < 0.1);
        assert!((share(Some(Dexterity)) - 21.2).abs() < 0.1);
        assert!((share(Some(Shield)) - 10.6).abs() < 0.1);
        // The picks fall in category order, each taking as many values as its bonus.
        let picks: Vec<_> = (0..6).map(|p| dv.why_missed(12, p)).collect();
        assert_eq!(
            picks,
            [
                Some(Dexterity),
                Some(Dexterity),
                Some(Armour),
                Some(Armour),
                Some(Armour),
                Some(Shield)
            ]
        );
        assert_eq!(dv.why_missed(9, 0), None, "below 10: a plain miss");
    }

    /// #113: against Defence 10 at +0 a default weapon confirms a critical on 3.1 % of attacks,
    /// a 19–24 weapon on 10.9 %. Exhaustive over the attack roll and the confirmation roll.
    #[test]
    fn criticals_threaten_and_confirm() {
        let confirmed = |threat: i32| -> f64 {
            let threats: u32 = (threat..=HIGHEST)
                .filter(|&n| hits(n, 0, 10))
                .map(ways)
                .sum();
            f64::from(threats * hit_ways(0, 10)) / (144.0 * 144.0) * 100.0
        };
        assert!((confirmed(22) - 3.125).abs() < 0.01);
        assert!((confirmed(19) - 10.94).abs() < 0.01);
        assert!((confirmed(20) - 7.81).abs() < 0.01);
    }

    #[test]
    fn a_roll_in_the_threat_range_that_misses_threatens_nothing() {
        // Against Defence 40 at +0 only a natural 22 or better hits (6 ways in 144), whatever
        // the threat range (2: every roll); the hit confirms only on another such roll.
        let hard = Target::bare(Defence::from_bonuses([(Category::Armour, 30)]));
        let p = profile(0, "1d4", 2, 2);
        assert_eq!(hit_ways(0, hard.defence.total()), 6);
        let missed = strike(&p, &hard, &mut rolling(21, None)).strike;
        assert!(matches!(missed, Strike::Missed { .. }), "{missed:?}");
        let plain = strike(&p, &hard, &mut rolling(22, Some(21))).strike;
        assert_eq!(plain, Strike::Hit { critical: false });
        let critical = strike(&p, &hard, &mut rolling(22, Some(22))).strike;
        assert_eq!(critical, Strike::Hit { critical: true });
    }

    /// A sure critical against a Defence a 12 just reaches: 3 a roll, ×3.
    fn sure_critical() -> (Profile, Target) {
        let sure = Profile {
            sure_critical: true,
            bonus: 3,
            ..profile(0, "+0", 24, 3)
        };
        (
            sure,
            Target::bare(Defence::from_bonuses([(Category::Dexterity, 2)])),
        )
    }

    #[test]
    fn a_sure_critical_makes_every_hit_a_critical_without_a_confirmation_roll() {
        let (sure, target) = sure_critical();
        let mut rng = rolling(12, None);
        let mut expected = rng.clone();
        roll_natural(&mut expected);
        let blow = strike(&sure, &target, &mut rng);
        assert_eq!(blow.strike, Strike::Hit { critical: true });
        assert_eq!(blow.damage, 9, "the damage rolled three times");
        assert_eq!(rng, expected, "the attack roll is its only draw");
    }

    #[test]
    fn a_missed_sure_critical_is_a_miss() {
        let (sure, target) = sure_critical();
        let blow = strike(&sure, &target, &mut rolling(11, None));
        assert!(matches!(blow.strike, Strike::Missed { .. }), "{blow:?}");
    }

    #[test]
    fn a_target_without_vitals_has_each_multiplier_one_less() {
        // A confirmed critical (threat 2, both rolls 12 against Defence 0); 1d1 is not dice, so
        // a fixed bonus of 3 shows the multiplier. Without vitals (one less) a ×3 critical is
        // ×2, a ×2 one a plain hit (its confirmation still drawn), a ×2 sneak attack ×1, and a
        // ×2 sneak critical ×1.
        let less = Target {
            vitals_less: 1,
            ..Target::bare(defenceless())
        };
        for (crit, sneak, with, without, critical) in [
            (3, 1, 9, 6, true),
            (2, 1, 6, 3, false),
            (2, 2, 12, 3, false),
            (3, 3, 27, 12, true),
            (2, 6, 36, 15, false),
        ] {
            let attack = Profile {
                bonus: 3,
                sneak,
                ..profile(0, "+0", 2, crit)
            };
            let mut one = rolling(12, Some(12));
            let mut two = one.clone();
            let a = strike(&attack, &Target::bare(defenceless()), &mut one);
            let b = strike(&attack, &less, &mut two);
            assert_eq!(a.strike, Strike::Hit { critical: true });
            assert_eq!(
                (a.damage, b.damage, b.strike),
                (with, without, Strike::Hit { critical }),
                "×{crit} crit, ×{sneak} sneak"
            );
            assert_eq!(one, two, "the same draws");
        }
    }

    #[test]
    fn a_sneak_attack_rolls_the_damage_sneak_times_and_stacks_with_a_critical() {
        // A fixed bonus of 3 against Defence 0: a hit does 3 a roll. A ×2 sneak attack doubles
        // a plain hit (its confirmation a 2), and a ×2 critical on it rolls 4 times; ×3 sneak
        // on ×3 crit, 9 times.
        for (crit, sneak, plain, critical) in [(2, 2, 6, 12), (3, 3, 9, 27), (2, 1, 3, 6)] {
            let attack = Profile {
                bonus: 3,
                sneak,
                ..profile(0, "+0", 2, crit)
            };
            let target = Target::bare(defenceless());
            let unconfirmed = strike(&attack, &target, &mut rolling(12, Some(FUMBLE)));
            assert_eq!(
                (unconfirmed.strike, unconfirmed.damage),
                (Strike::Hit { critical: false }, plain),
                "×{crit} crit, ×{sneak} sneak"
            );
            let confirmed = strike(&attack, &target, &mut rolling(12, Some(12)));
            assert_eq!(
                (confirmed.strike, confirmed.damage),
                (Strike::Hit { critical: true }, critical),
                "×{crit} crit, ×{sneak} sneak"
            );
        }
    }

    #[test]
    fn a_sneak_attacks_damage_is_soaked_once() {
        // Protection 4 comes off once, after: ⌈4/2⌉..=4 from the 6 of a ×2 sneak attack's
        // plain hit (threat 25: no critical).
        let attack = Profile {
            bonus: 3,
            sneak: 2,
            ..profile(0, "+0", 25, 2)
        };
        let mut rng = rolling(12, None);
        let mut expected = rng.clone();
        roll_natural(&mut expected);
        let soaked = soak(4, &mut expected);
        let blow = strike(&attack, &Target::protected(defenceless(), 4), &mut rng);
        assert_eq!(blow.damage, 6 - soaked);
        assert_eq!(rng, expected);
    }

    #[test]
    fn a_confirmed_critical_rolls_the_damage_crit_times() {
        // Against Defence 0 everything but a natural 2 hits; a threat of 2 makes every hit
        // threaten. 1d1 is not dice, so a fixed bonus shows the multiplier.
        let fixed = Profile {
            bonus: 3,
            ..profile(0, "+0", 2, 3)
        };
        let target = Target::bare(defenceless());
        let outcome = |natural, then| {
            let blow = strike(&fixed, &target, &mut rolling(natural, then));
            (blow.strike, blow.damage)
        };
        assert_eq!(outcome(FUMBLE, None), (Strike::Missed { by: None }, 0));
        assert_eq!(
            outcome(12, Some(FUMBLE)),
            (Strike::Hit { critical: false }, 3),
            "a normal hit once"
        );
        assert_eq!(
            outcome(12, Some(12)),
            (Strike::Hit { critical: true }, 9),
            "a critical three times"
        );
    }

    #[test]
    fn each_roll_of_a_critical_is_the_dice_plus_the_bonus() {
        // ×2 of 1d4 + 1: two rolls of the die, the bonus on each.
        let p = Profile {
            bonus: 1,
            ..profile(0, "1d4", 2, 2)
        };
        let mut rng = rolling(12, Some(12));
        let mut expected = rng.clone();
        roll_natural(&mut expected);
        roll_natural(&mut expected);
        let rolled = p.damage.roll(&mut expected, 0) + p.damage.roll(&mut expected, 0);
        let blow = strike(&p, &Target::bare(defenceless()), &mut rng);
        assert_eq!(blow.strike, Strike::Hit { critical: true });
        assert_eq!(blow.damage, rolled + 2);
        assert_eq!(rng, expected);
    }

    #[test]
    fn a_hit_always_does_at_least_1() {
        let dv = Defence::from_bonuses([(Category::Dexterity, -10)]);
        let weak = Profile {
            bonus: -5,
            ..profile(0, "1d3", 22, 2)
        };
        let mut rng = Rng::stream(4, "combat-test");
        for _ in 0..500 {
            let blow = strike(&weak, &Target::bare(dv), &mut rng);
            if blow.strike.is_hit() {
                assert_eq!(blow.damage, 1);
            }
        }
    }

    #[test]
    fn strikes_are_deterministic() {
        let dv = Defence::from_bonuses([(Category::Armour, 4), (Category::Dexterity, 2)]);
        let p = profile(1, "2d6", 20, 2);
        let run = |seed| {
            let mut rng = Rng::stream(seed, "combat-test");
            (0..50)
                .map(|_| strike(&p, &Target::bare(dv), &mut rng))
                .collect::<Vec<_>>()
        };
        assert_eq!(run(5), run(5));
        assert_ne!(run(5), run(6));
    }

    #[test]
    fn a_plain_miss_draws_the_attack_roll_alone() {
        // Far out of reach, anything below a natural 22 is a plain miss: two draws.
        let mut rng = rolling(15, None);
        let mut expected = rng.clone();
        roll_natural(&mut expected);
        let blow = strike(
            &profile(-20, "1d4", 22, 2),
            &Target::bare(defenceless()),
            &mut rng,
        );
        assert_eq!(blow.strike, Strike::Missed { by: None });
        assert_eq!(rng, expected, "two draws");
    }

    #[test]
    fn a_miss_for_a_reason_draws_the_reason_after_the_roll() {
        // Against a high Defence a roll of 10 or more misses for a reason: one draw more, in
        // the reasons' weight (Armour 20).
        let hard = Defence::from_bonuses([(Category::Armour, 20)]);
        let mut rng = rolling(15, None);
        let mut expected = rng.clone();
        roll_natural(&mut expected);
        expected.below(20);
        let blow = strike(&profile(0, "1d4", 22, 2), &Target::bare(hard), &mut rng);
        let armour = Some(Category::Armour);
        assert_eq!(blow.strike, Strike::Missed { by: armour });
        assert_eq!(rng, expected, "three draws");
    }

    #[test]
    fn protection_soaks_half_to_all_of_it_evenly() {
        assert_eq!(soaks(0), 0..=0);
        assert_eq!(soaks(-3), 0..=0);
        assert_eq!(soaks(1), 1..=1);
        assert_eq!(soaks(2), 1..=2);
        assert_eq!(soaks(3), 2..=3);
        assert_eq!(soaks(6), 3..=6);
        assert_eq!(soaks(7), 4..=7);
        // Every Pv's soak is one uniform draw over its range: ⌈Pv/2⌉ plus a draw below the
        // range's size.
        for pv in 1..=20 {
            let range = soaks(pv);
            assert_eq!(*range.start(), (pv + 1) / 2, "⌈{pv}/2⌉");
            let mut rng = Rng::stream(pv as u64, "soak-test");
            let mut expected = rng.clone();
            let span = (range.end() - range.start() + 1) as u32;
            let drawn = range.start() + expected.below(span) as i32;
            assert_eq!(soak(pv, &mut rng), drawn, "Pv {pv}");
            assert_eq!(rng, expected, "one draw at Pv {pv}");
        }
    }

    #[test]
    fn no_protection_soaks_nothing_and_draws_nothing() {
        let mut rng = Rng::stream(1, "soak-test");
        let before = rng.clone();
        assert_eq!((soak(0, &mut rng), soak(-2, &mut rng)), (0, 0));
        assert_eq!(rng, before);
    }

    /// A fixed 3 a roll that threatens on every hit, against Defence 0.
    fn fixed(crit: u8, penetration: i32) -> Profile {
        Profile {
            bonus: 3,
            penetration,
            ..profile(0, "+0", 2, crit)
        }
    }

    /// A stream whose attack roll is 12 (a hit), whose confirmation is `then`, and whose soak of
    /// `pv` that follows is `soaked`.
    fn soaking(then: i32, pv: i32, soaked: i32) -> Rng {
        stream_where(|rng| {
            roll_natural(rng) == 12 && roll_natural(rng) == then && soak(pv, rng) == soaked
        })
    }

    #[test]
    fn the_soak_comes_after_the_damage_once() {
        // Pv 4 soaks 2 to 4: a normal hit of 3 does 1 or nothing; a ×3 critical's 9 does 5 to 7,
        // the soak taken once, as the last draw.
        let mail = Target::protected(defenceless(), 4);
        let outcome = |then, soaked| {
            let mut rng = soaking(then, 4, soaked);
            let mut expected = rng.clone();
            roll_natural(&mut expected);
            roll_natural(&mut expected);
            soak(4, &mut expected);
            let blow = strike(&fixed(3, 0), &mail, &mut rng);
            assert_eq!(rng, expected, "the soak is the last draw");
            (blow.strike, blow.damage)
        };
        assert_eq!(outcome(FUMBLE, 2), (Strike::Hit { critical: false }, 1));
        assert_eq!(outcome(FUMBLE, 3), (Strike::Soaked, 0));
        assert_eq!(outcome(12, 2), (Strike::Hit { critical: true }, 7));
        assert_eq!(outcome(12, 4), (Strike::Hit { critical: true }, 5));
    }

    #[test]
    fn penetration_lowers_the_protection_met() {
        // Penetration 2 against Pv 4 leaves Pv 2: a normal hit of 3 soaked by 2 does 1.
        let mail = Target::protected(defenceless(), 4);
        let blow = strike(&fixed(2, 2), &mail, &mut soaking(FUMBLE, 2, 2));
        assert_eq!(
            (blow.strike, blow.damage),
            (Strike::Hit { critical: false }, 1)
        );
    }

    #[test]
    fn penetration_through_all_the_protection_draws_as_against_none() {
        // Penetration 4 against Pv 4 leaves none, and no soak draw; 9 is past it as well.
        let mail = Target::protected(defenceless(), 4);
        for penetration in [4, 9] {
            let mut rng = rolling(12, Some(FUMBLE));
            let mut bare = rng.clone();
            let through = strike(&fixed(2, penetration), &mail, &mut rng);
            let unarmoured = strike(&fixed(2, 0), &Target::bare(defenceless()), &mut bare);
            assert_eq!(through, unarmoured, "penetration {penetration}");
            assert_eq!(rng, bare, "penetration {penetration}");
        }
    }

    #[test]
    fn a_criticals_own_penetration_counts_only_on_a_critical() {
        // Armour-breaker: critical penetration 4 against Pv 4 makes a critical draw as against
        // an unprotected target, while a normal hit is soaked as before.
        let breaker = Profile {
            bonus: 3,
            critical_penetration: 4,
            ..profile(0, "+0", 2, 3)
        };
        let mail = Target::protected(defenceless(), 4);
        let mut rng = rolling(12, Some(12));
        let mut expected = rng.clone();
        roll_natural(&mut expected);
        roll_natural(&mut expected);
        let critical = strike(&breaker, &mail, &mut rng);
        assert_eq!(
            (critical.strike, critical.damage),
            (Strike::Hit { critical: true }, 9)
        );
        assert_eq!(rng, expected, "no soak drawn");
        let plain = strike(&breaker, &mail, &mut soaking(FUMBLE, 4, 2));
        assert_eq!(
            (plain.strike, plain.damage),
            (Strike::Hit { critical: false }, 1)
        );
    }

    /// A target that resists `resist` (kind, percent) with `pv` against the physical kinds 0
    /// and 1 (2 is an element), `pv` adjusted by `vs` (kind, more).
    fn typed_target(pv: i32, vs: &[(usize, i32)], resist: &[(usize, i32)]) -> Target {
        let mut against = vec![pv, pv, 0];
        for &(k, more) in vs {
            against[k] += more;
        }
        let (immune, resist): (Vec<_>, Vec<_>) = resist.iter().partition(|&&(_, p)| p == IMMUNE);
        let resistances = Resistances::sum(
            3,
            immune.iter().map(|&(k, _)| DamageTypeId(k as u8)),
            resist.iter().map(|&(k, p)| (DamageTypeId(k as u8), p)),
        );
        Target {
            defence: Defence::from_bonuses([(Category::Dexterity, -10)]),
            protection: Protection::for_test(pv, against),
            resistances,
            vitals_less: 0,
        }
    }

    /// A plain sword hit of 3 that slashes or pierces (threat 24: a 12 hits, never threatens).
    fn sword() -> Profile {
        Profile {
            bonus: 3,
            kinds: Kinds::of(&[DamageTypeId(0), DamageTypeId(1)]).expect("two kinds"),
            ..profile(0, "+0", 24, 2)
        }
    }

    #[test]
    fn a_blow_does_the_kind_the_armour_stands_least_against() {
        // Mail that stands +1 against slashing: the sword stabs, through Pv 2 (soaked 2: 1).
        let mail = typed_target(2, &[(0, 1)], &[]);
        let mut rng = stream_where(|r| roll_natural(r) == 12 && soak(2, r) == 2);
        let blow = strike(&sword(), &mail, &mut rng);
        assert_eq!(blow.kind, Some(DamageTypeId(1)));
        assert_eq!(
            (blow.strike, blow.damage),
            (Strike::Hit { critical: false }, 1)
        );
    }

    #[test]
    fn a_kind_the_target_resists_is_passed_over_whatever_the_armour() {
        let tough = typed_target(2, &[(0, 1)], &[(1, 50)]);
        let blow = strike(&sword(), &tough, &mut rolling(12, None));
        assert_eq!(blow.kind, Some(DamageTypeId(0)));
    }

    #[test]
    fn an_element_meets_no_protection_and_is_resisted_after() {
        // A fiery blow meets no Protection at all (no soak draw: the same draws as against no
        // armour), and the resistance comes off after: 3 at 50 % is 2 (half up).
        let torch = Profile {
            kinds: Kinds::one(DamageTypeId(2)),
            ..sword()
        };
        let mut rng = rolling(12, None);
        let mut bare = rng.clone();
        let blow = strike(&torch, &typed_target(20, &[], &[(2, 50)]), &mut rng);
        let unarmoured = strike(&torch, &typed_target(0, &[], &[(2, 50)]), &mut bare);
        assert_eq!(blow, unarmoured);
        assert_eq!(rng, bare);
        assert_eq!(
            (blow.strike, blow.damage),
            (Strike::Hit { critical: false }, 2)
        );
    }

    #[test]
    fn an_element_the_target_is_immune_to_is_resisted_not_soaked() {
        let torch = Profile {
            kinds: Kinds::one(DamageTypeId(2)),
            ..sword()
        };
        let immune = typed_target(20, &[], &[(2, IMMUNE)]);
        let blow = strike(&torch, &immune, &mut rolling(12, None));
        assert_eq!((blow.strike, blow.damage), (Strike::Resisted, 0));
    }

    /// A fixed 2 of piercing with a 1d4 fire rider, threatening only on a 24.
    fn fire_arrow() -> Profile {
        Profile {
            bonus: 2,
            kinds: Kinds::one(DamageTypeId(1)),
            riders: vec![Rider {
                kind: DamageTypeId(2),
                dice: Dice::of(1, 4),
            }],
            ..profile(0, "+0", 24, 2)
        }
    }

    #[test]
    fn a_rider_is_drawn_after_the_weapons_damage_on_every_roll_of_it() {
        // The attack roll, (on a natural 24, its threat, the confirmation,) then for each roll
        // of the damage (a fixed 2, no draw) the fire die, nothing else.
        let plain = typed_target(0, &[], &[]);
        for (natural, then, times) in [(12, None, 1), (HIGHEST, Some(12), 2)] {
            let mut rng = rolling(natural, then);
            let mut expected = rng.clone();
            roll_natural(&mut expected);
            if then.is_some() {
                roll_natural(&mut expected);
            }
            let fire: i32 = (0..times).map(|_| Dice::of(1, 4).roll(&mut expected)).sum();
            let blow = strike(&fire_arrow(), &plain, &mut rng);
            assert_eq!(rng, expected, "the rider is the last draw");
            assert_eq!(blow.damage, 2 * times + fire);
            assert_eq!(blow.kind, Some(DamageTypeId(1)));
        }
    }

    #[test]
    fn a_rider_is_never_soaked() {
        // Mail of Pv 4 soaking 2 takes the point's 2 but never the flame: the blow burns for
        // the fire die alone, and is a hit, not soaked.
        let mail = typed_target(4, &[], &[]);
        let mut rng = stream_where(|r| {
            roll_natural(r) == 12 && {
                Dice::of(1, 4).roll(r);
                soak(4, r) == 2
            }
        });
        let mut expected = rng.clone();
        roll_natural(&mut expected);
        let fire = Dice::of(1, 4).roll(&mut expected);
        let blow = strike(&fire_arrow(), &mail, &mut rng);
        assert_eq!(
            (blow.strike, blow.damage),
            (Strike::Hit { critical: false }, fire)
        );
    }

    #[test]
    fn a_rider_is_resisted_on_its_own() {
        // Immune to fire, the point alone counts; immune to both, the blow is resisted, not
        // soaked (there was damage to resist).
        let fireproof = typed_target(0, &[], &[(2, IMMUNE)]);
        let blow = strike(&fire_arrow(), &fireproof, &mut rolling(12, None));
        assert_eq!(
            (blow.strike, blow.damage),
            (Strike::Hit { critical: false }, 2)
        );
        let unhurt = typed_target(0, &[], &[(1, IMMUNE), (2, IMMUNE)]);
        let blow = strike(&fire_arrow(), &unhurt, &mut rolling(12, None));
        assert_eq!((blow.strike, blow.damage), (Strike::Resisted, 0));
    }

    #[test]
    fn a_blow_soaked_to_nothing_without_a_rider_is_soaked() {
        let point = Profile {
            riders: Vec::new(),
            ..fire_arrow()
        };
        let mail = typed_target(4, &[], &[]);
        let blow = strike(&point, &mail, &mut rolling(12, None));
        assert_eq!((blow.strike, blow.damage), (Strike::Soaked, 0));
    }

    #[test]
    fn profiles_add_the_right_modifiers() {
        let stats = |st: u8, dx: u8| {
            let scores = BTreeMap::from([(Stat::Strength, st), (Stat::Dexterity, dx)]);
            Stats::from_data(&scores, &BTreeMap::new()).expect("stats")
        };
        let sword = Attack {
            damage: dice("1d8").into(),
            to_hit: 1,
            threat: 20,
            crit: 2,
            strength: None,
            finesse: false,
            kinds: Kinds::NONE,
        };
        // Melee: Strength to hit and to damage.
        let melee = Profile::melee(&sword, &stats(16, 18));
        assert_eq!((melee.to_hit, melee.bonus, melee.threat), (4, 3, 20));
        // A finesse weapon: Dexterity to hit, Strength to damage, whichever is the better.
        let rapier = Attack {
            finesse: true,
            ..sword
        };
        let deft = Profile::melee(&rapier, &stats(16, 18));
        assert_eq!((deft.to_hit, deft.bonus), (5, 3));
        let clumsy = Profile::melee(&rapier, &stats(18, 8));
        assert_eq!((clumsy.to_hit, clumsy.bonus), (0, 4));
        // Thrown: Dexterity to hit, Strength to damage.
        let thrown = Profile::thrown(&sword, &stats(16, 18));
        assert_eq!((thrown.to_hit, thrown.bonus), (5, 3));
        // Ranged: Dexterity to hit, no modifier to damage; the bow's draw weight is its dice's.
        let bow = Attack {
            damage: dice("1d8+2").into(),
            to_hit: 0,
            threat: 22,
            crit: 3,
            strength: Some(14),
            finesse: false,
            kinds: Kinds::NONE,
        };
        let strong = Profile::ranged(&bow, &stats(16, 14));
        assert_eq!((strong.to_hit, strong.bonus, strong.crit), (2, 0, 3));
        // Each point of Strength short of what the bow needs: −1 to hit and −1 damage.
        let weak = Profile::ranged(&bow, &stats(11, 14));
        assert_eq!((weak.to_hit, weak.bonus), (-1, -3));
        // Bare hands: 1d3 plus Strength.
        let fists = Profile::melee(&Attack::unarmed(None), &stats(8, 10));
        assert_eq!(
            (fists.damage, fists.to_hit, fists.bonus),
            (dice("1d3").into(), -1, -1)
        );
    }

    #[test]
    fn hit_points_and_regeneration_follow_toughness() {
        // #113: a dwarf berserker (6 + 8) with To 16 has 30; a human warrior (4 + 7) with To 12
        // has 23; an elf wizard (2 + 0) with To 8 has 10; a giant rat (0) with To 8 has 8.
        assert_eq!(max_hp(16, 14), 30);
        assert_eq!(max_hp(12, 11), 23);
        assert_eq!(max_hp(8, 2), 10);
        assert_eq!(max_hp(8, 0), 8);
        assert_eq!(max_hp(1, -5), 1, "never below 1");
        assert_eq!(regen_seconds(10), 240);
        assert_eq!(regen_seconds(1), 348);
        assert_eq!(regen_seconds(25), 60);
        assert_eq!(regen_seconds(40), 60, "a minute at the quickest");
        assert_eq!(regen_seconds(0), 360);
    }

    #[test]
    fn health_reads_in_words() {
        let content = crate::test_support::builtin();
        let words: Vec<String> = (0..=12)
            .map(|hp| content.english_word(Health::of(hp, 12).word(), "bare"))
            .collect();
        assert_eq!(
            words,
            [
                "nearly dead",
                "nearly dead",
                "nearly dead",
                "badly wounded",
                "badly wounded",
                "wounded",
                "wounded",
                "wounded",
                "wounded",
                "lightly wounded",
                "lightly wounded",
                "lightly wounded",
                "unhurt"
            ]
        );
        assert_eq!(Health::of(-3, 12), Health::NearlyDead);
        assert_eq!(Health::of(1, 1), Health::Unhurt);
    }
}
