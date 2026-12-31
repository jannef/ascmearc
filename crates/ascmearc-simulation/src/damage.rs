//! Typed damage: what kind of harm an amount of damage is, what a
//! target resists of it, and how its Protection stands against each physical kind. The pure
//! model; `combat::strike` and the world's blows, bursts, falls, and plunges apply it.
//!
//! - [`Damage`] is an amount of one kind ([`DamageTypeId`], or none: untyped harm such as
//!   starving, a disease, or a bleeding wound's drip, which nothing resists).
//! - [`Kinds`] are the kinds an attack may do (a sword: slashing or piercing): a blow does
//!   **whichever is better against its target** ([`Kinds::best`]): the kind the target resists
//!   least, then the one its Protection stands least against, ties to the first named. No draw.
//! - A [`Rider`] is damage added to an attack of another kind (a flaming arrow's 1d4 fire, a
//!   magic weapon's "adds 1d4 fire damage"): rolled after the attack's own dice, each kind
//!   resisted on its own, never soaked.
//! - [`Resistances`] are a target's percent per kind: negative is vulnerability. Every source
//!   (its type, its race, gear and affixes, talents, statuses) adds up and all of it counts, with
//!   no cap either way: at [`IMMUNE`] and over nothing of the kind is taken, at −200 three times
//!   as much. A creature type's `immune` kinds stand apart: nothing lowers them.
//!   A kind one absorbs (a trait's `absorbs`: the undead, necrotic) does no harm either, and
//!   gives back what it would have taken ([`Resistances::meets`]).
//!   [`resist`] takes the percentage off an amount, rounded to the nearest (half up), so a
//!   1-point hit at 50 % still hurts and at 75 % does not.
//! - [`Protection`] is a target's Pv against each kind: its base for the physical kinds, each
//!   adjusted by what the pieces worn say (chain mail +1 against slashing, −1 against piercing),
//!   nothing against an element, and the base against untyped damage.

use crate::content::{Content, DamageTypeId};
use crate::dice::Dice;
use crate::rng::Rng;
use serde::{Deserialize, Serialize};

/// The resistance that is immunity: all of a kind is taken off, nothing hurts.
pub const IMMUNE: i32 = 100;
/// The most kinds one attack may name (a sword: slashing or piercing).
pub const MAX_KINDS: usize = 2;

/// An amount of damage of one kind (`None`: untyped harm, which nothing resists).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Damage {
    pub amount: i32,
    pub kind: Option<DamageTypeId>,
}

impl Damage {
    pub const fn new(amount: i32, kind: Option<DamageTypeId>) -> Self {
        Self { amount, kind }
    }
}

/// What came of [`Damage`] once it met its target's resistances.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Met {
    /// The hit points it takes.
    pub harm: i32,
    /// The hit points it gives back instead, of a kind the target absorbs.
    pub heals: i32,
}

/// `percent` of `whole`, rounded up: a share of someone's mana or hit points.
pub fn share(whole: i32, percent: u16) -> i32 {
    (whole.max(0) * i32::from(percent) + 99) / 100
}

/// `amount` less `percent` of it, rounded to the nearest (half up): what a target of that
/// resistance takes. A negative percent is a vulnerability and adds, without end; [`IMMUNE`] and
/// more take everything.
pub fn resist(amount: i32, percent: i32) -> i32 {
    if amount <= 0 {
        return 0;
    }
    let kept = i64::from(IMMUNE) - i64::from(percent.min(IMMUNE));
    let taken = (i64::from(amount) * kept + 50) / 100;
    i32::try_from(taken).unwrap_or(i32::MAX)
}

/// The degrees of a status of a damage type that take, of a dose of `severity`, on a target that
/// resists `percent` of that type: each has `percent` % chance not to, one draw a degree. A
/// vulnerability gives more: at −50 % each has one chance in two of bringing a second. No draw
/// where nothing is left to chance (0 %, −100 %, [`IMMUNE`]).
pub fn dose(severity: u16, percent: i32, rng: &mut Rng) -> u16 {
    let share = IMMUNE.saturating_sub(percent).max(0).unsigned_abs();
    let (sure, rest) = (u16::try_from(share / 100).unwrap_or(u16::MAX), share % 100);
    (0..severity)
        .map(|_| sure.saturating_add(u16::from(rest > 0 && rng.chance(rest))))
        .fold(0, u16::saturating_add)
}

/// How a sufferer's resistance paces a status of a damage type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pace {
    /// Seconds in which it eases by a degree (`None`: it lasts until cured).
    pub eases: Option<u32>,
    /// What each second counts toward a tick, in percent.
    pub ticks: u32,
}

impl Pace {
    /// The pace of a status that eases every `eases` seconds on one who resists `percent` of its
    /// kind: its ticks that share fewer and its easing that much faster (at 50 % in two thirds
    /// of the time); for a vulnerability more and slower (at −50 % in one and a half times it).
    pub fn at(eases: Option<u32>, percent: i32) -> Self {
        let slower = u64::from(100 + percent.min(0).unsigned_abs());
        let faster = u64::from(100 + percent.max(0).unsigned_abs());
        let eased = |every: u32| u32::try_from(u64::from(every) * slower / faster);
        Self {
            eases: eases.map(|every| eased(every).unwrap_or(u32::MAX).max(1)),
            ticks: IMMUNE.saturating_sub(percent).max(0).unsigned_abs(),
        }
    }
}

/// A set of damage types: those a blow took hit points by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KindSet(u64);

impl KindSet {
    pub const NONE: Self = Self(0);

    /// This set and `kind` (untyped adds nothing).
    pub const fn with(self, kind: Option<DamageTypeId>) -> Self {
        match kind {
            Some(DamageTypeId(bit)) if bit < 64 => Self(self.0 | 1 << bit),
            _ => self,
        }
    }

    pub const fn has(self, DamageTypeId(bit): DamageTypeId) -> bool {
        bit < 64 && self.0 >> bit & 1 == 1
    }
}

/// The kinds of damage an attack may do, in the order data names them: one, two, or none (an
/// untyped attack, without `data/damage_types.toml`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Kinds([Option<DamageTypeId>; MAX_KINDS]);

impl Kinds {
    /// No kind: untyped.
    pub const NONE: Kinds = Kinds([None; MAX_KINDS]);

    /// One kind.
    pub const fn one(kind: DamageTypeId) -> Self {
        Kinds([Some(kind), None])
    }

    /// The kinds listed, at most [`MAX_KINDS`] (`None` for more).
    pub fn of(kinds: &[DamageTypeId]) -> Option<Self> {
        if kinds.len() > MAX_KINDS {
            return None;
        }
        let mut out = [None; MAX_KINDS];
        for (slot, kind) in out.iter_mut().zip(kinds) {
            *slot = Some(*kind);
        }
        Some(Kinds(out))
    }

    /// The kinds, in order.
    pub fn iter(&self) -> impl Iterator<Item = DamageTypeId> + '_ {
        self.0.iter().flatten().copied()
    }

    /// The first kind named: what an attack is called by.
    pub fn main(&self) -> Option<DamageTypeId> {
        self.0[0]
    }

    pub fn is_empty(&self) -> bool {
        self.0[0].is_none()
    }

    /// The kind that is best against a target: the one it resists least (`resistance`), then
    /// the one its Protection stands least against (`protection`), ties to the first named.
    /// `None` for an untyped attack. Decided before anything is rolled: no draw.
    pub fn best(
        &self,
        resistance: impl Fn(DamageTypeId) -> i32,
        protection: impl Fn(DamageTypeId) -> i32,
    ) -> Option<DamageTypeId> {
        let mut best: Option<(i32, i32, DamageTypeId)> = None;
        for kind in self.iter() {
            let key = (resistance(kind), protection(kind));
            if best.is_none_or(|(r, p, _)| key < (r, p)) {
                best = Some((key.0, key.1, kind));
            }
        }
        best.map(|(_, _, kind)| kind)
    }
}

/// Damage of another kind added to an attack: its dice, rolled with every roll of the attack's
/// own, after them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rider {
    pub kind: DamageTypeId,
    pub dice: Dice,
}

/// A target's resistance to each kind, in percent: one total per damage type in content order,
/// added up from every source, and the kinds it is immune to or absorbs whatever that total.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Resistances {
    total: Vec<i32>,
    immune: Vec<bool>,
    absorbs: Vec<DamageTypeId>,
}

impl Resistances {
    /// No resistance to anything (`count` kinds).
    pub fn none(count: usize) -> Self {
        Self {
            total: vec![0; count],
            immune: vec![false; count],
            absorbs: Vec::new(),
        }
    }

    /// The kinds in `immune` (a creature type's immunities) and every (kind, percent) of
    /// `sources` (its type's and race's, what it wears, its affixes, talents, and statuses)
    /// added up.
    pub fn sum(
        count: usize,
        immune: impl IntoIterator<Item = DamageTypeId>,
        sources: impl IntoIterator<Item = (DamageTypeId, i32)>,
    ) -> Self {
        let mut out = Self::none(count);
        for kind in immune {
            if let Some(slot) = out.immune.get_mut(usize::from(kind.0)) {
                *slot = true;
            }
        }
        for (kind, percent) in sources {
            if let Some(slot) = out.total.get_mut(usize::from(kind.0)) {
                *slot = slot.saturating_add(percent);
            }
        }
        out
    }

    /// These, absorbing `kinds`.
    pub fn absorbing(mut self, kinds: impl IntoIterator<Item = DamageTypeId>) -> Self {
        self.absorbs.extend(kinds);
        self
    }

    /// Whether `kind` heals it.
    pub fn absorbs(&self, kind: Option<DamageTypeId>) -> bool {
        kind.is_some_and(|k| self.absorbs.contains(&k))
    }

    /// What `damage` does to it: the harm less what it resists, or as many hit points back for a
    /// kind it absorbs.
    pub fn meets(&self, damage: Damage) -> Met {
        match self.absorbs(damage.kind) {
            true => Met {
                heals: resist(damage.amount, self.total(damage.kind)),
                ..Met::default()
            },
            false => Met {
                harm: resist(damage.amount, self.get(damage.kind)),
                ..Met::default()
            },
        }
    }

    /// The resistance to `kind`, in percent: [`IMMUNE`] for a kind it is immune to or absorbs and
    /// for a total of that or more; 0 for untyped damage and unknown kinds. What every rule reads.
    pub fn get(&self, kind: Option<DamageTypeId>) -> i32 {
        let Some(i) = kind.map(|k| usize::from(k.0)) else {
            return 0;
        };
        if self.immune.get(i).copied().unwrap_or(false) || self.absorbs(kind) {
            return IMMUNE;
        }
        self.total(kind).min(IMMUNE)
    }

    /// The total resistance to `kind` added up from every source (an immunity aside).
    pub fn total(&self, kind: Option<DamageTypeId>) -> i32 {
        kind.and_then(|k| self.total.get(usize::from(k.0)))
            .copied()
            .unwrap_or(0)
    }

    /// Every kind resisted, suffered, or immune, with the percent that counts
    /// ([`Resistances::get`]), in content order (0 left out).
    pub fn iter(&self) -> impl Iterator<Item = (DamageTypeId, i32)> + '_ {
        (0..self.total.len())
            .map(|i| DamageTypeId(i as u8))
            .map(|k| (k, self.get(Some(k))))
            .filter(|(_, p)| *p != 0)
    }

    /// What there is to say of each kind, in content order.
    pub fn words(&self) -> impl Iterator<Item = (DamageTypeId, ResistanceWord)> + '_ {
        self.iter().filter_map(|(kind, percent)| {
            let word = match self.absorbs(Some(kind)) {
                true => ResistanceWord::Absorbs,
                false => ResistanceWord::of(percent)?,
            };
            Some((kind, word))
        })
    }

    /// Whether there is nothing to tell.
    pub fn is_empty(&self) -> bool {
        self.iter().next().is_none()
    }
}

/// How a resistance reads to the player: never a number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResistanceWord {
    /// Below 0: it takes more.
    Vulnerable,
    /// Above 0, short of immunity.
    Resistant,
    /// [`IMMUNE`] or more: nothing of that kind hurts it.
    Immune,
    /// It heals ([`Met::heals`]).
    Absorbs,
}

impl ResistanceWord {
    /// Every word, in the order they are listed in.
    pub const LISTED: [Self; 4] = [
        Self::Absorbs,
        Self::Immune,
        Self::Resistant,
        Self::Vulnerable,
    ];

    /// The word for `percent`; `None` at 0.
    pub fn of(percent: i32) -> Option<Self> {
        match percent {
            0 => None,
            IMMUNE.. => Some(ResistanceWord::Immune),
            1.. => Some(ResistanceWord::Resistant),
            _ => Some(ResistanceWord::Vulnerable),
        }
    }

    /// The word, a message id (`messages/words.toml`): `resistant`.
    pub const fn word(self) -> crate::lang::MessageId {
        match self {
            ResistanceWord::Vulnerable => crate::msg::words::RESISTANCE_VULNERABLE,
            ResistanceWord::Resistant => crate::msg::words::RESISTANCE_RESISTANT,
            ResistanceWord::Immune => crate::msg::words::RESISTANCE_IMMUNE,
            ResistanceWord::Absorbs => crate::msg::words::RESISTANCE_ABSORBS,
        }
    }

    /// The row's label, a message id: `resistant to` (the character screen asks `Bare`,
    /// "Resistant to").
    pub const fn label(self) -> crate::lang::MessageId {
        match self {
            ResistanceWord::Vulnerable => crate::msg::words::RESISTANCE_VULNERABLE_TO,
            ResistanceWord::Resistant => crate::msg::words::RESISTANCE_RESISTANT_TO,
            ResistanceWord::Immune => crate::msg::words::RESISTANCE_IMMUNE_TO,
            ResistanceWord::Absorbs => crate::msg::words::RESISTANCE_ABSORBS,
        }
    }
}

/// A target's Protection as each kind of damage meets it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Protection {
    /// The total, as the player is shown it: what every piece worn and the hide give.
    pub base: i32,
    /// Against each kind, in content order: the base plus the pieces' adjustments for a
    /// physical kind, 0 for an element.
    against: Vec<i32>,
}

impl Protection {
    /// `base` Protection against every physical kind of `content`, adjusted by `adjustments`
    /// (kind, more or less) summed per kind; nothing against the elements.
    pub fn new(
        content: &Content,
        base: i32,
        adjustments: impl IntoIterator<Item = (DamageTypeId, i32)>,
    ) -> Self {
        let mut against: Vec<i32> = (content.damage_types().iter())
            .map(|t| if t.physical { base } else { 0 })
            .collect();
        for (kind, more) in adjustments {
            if let Some(slot) = against.get_mut(usize::from(kind.0))
                && content.damage_type(kind).physical
            {
                *slot = slot.saturating_add(more);
            }
        }
        Self { base, against }
    }

    /// `base` with `against` given outright (unit tests without content).
    #[cfg(test)]
    pub(crate) fn for_test(base: i32, against: Vec<i32>) -> Self {
        Self { base, against }
    }

    /// Plain Protection: `base` against every kind, for content without damage types.
    pub fn plain(base: i32) -> Self {
        Self {
            base,
            against: Vec::new(),
        }
    }

    /// What stands against damage of `kind`: the adjusted base for a physical kind, nothing for
    /// an element, the base for untyped damage (and for a kind the content does not know);
    /// never below 0.
    pub fn against(&self, kind: Option<DamageTypeId>) -> i32 {
        let pv = match kind {
            None => self.base,
            Some(k) => (self.against.get(usize::from(k.0)).copied()).unwrap_or(self.base),
        };
        pv.max(0)
    }

    /// The adjustments per kind that differ from the base, in content order: for descriptions
    /// ("+1 against slashing").
    pub fn adjustments(&self) -> impl Iterator<Item = (DamageTypeId, i32)> + '_ {
        (self.against.iter().enumerate())
            .filter(|(_, pv)| **pv != self.base && **pv != 0)
            .map(|(i, pv)| (DamageTypeId(i as u8), pv - self.base))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_share_is_rounded_up_and_of_a_debt_nothing() {
        for (whole, percent, part) in [(10, 25, 3), (8, 25, 2), (1, 1, 1), (9, 0, 0), (-5, 50, 0)] {
            assert_eq!(share(whole, percent), part, "{percent} % of {whole}");
        }
    }

    #[test]
    fn resistance_rounds_to_the_nearest_half_up() {
        assert_eq!(resist(1, 0), 1);
        assert_eq!(resist(1, 25), 1);
        assert_eq!(resist(1, 50), 1);
        assert_eq!(resist(1, 75), 0);
        assert_eq!(resist(2, 50), 1);
        assert_eq!(resist(3, 50), 2);
        assert_eq!(resist(4, 75), 1);
        assert_eq!(resist(10, 30), 7);
        assert_eq!(resist(7, IMMUNE), 0);
        assert_eq!(resist(7, 150), 0, "no healing");
        assert_eq!(resist(1, -50), 2);
        assert_eq!(resist(3, -100), 6);
        assert_eq!(resist(3, -300), 12, "no floor");
        assert_eq!(
            resist(3, i32::MIN),
            i32::try_from(3 * (i64::from(i32::MAX) + 101) / 100).unwrap()
        );
        assert_eq!(resist(i32::MAX, i32::MIN), i32::MAX);
        assert_eq!(resist(i32::MAX, i32::MAX), 0);
        assert_eq!(resist(0, -50), 0);
        assert_eq!(resist(-4, 0), 0);
    }

    #[test]
    fn kinds_pick_the_least_resisted_then_the_least_protected_then_the_first() {
        let (a, b) = (DamageTypeId(0), DamageTypeId(1));
        let both = Kinds::of(&[a, b]).expect("two kinds");
        assert_eq!(both.best(|k| if k == a { 50 } else { 0 }, |_| 0), Some(b));
        assert_eq!(both.best(|_| 0, |k| if k == a { 3 } else { 1 }), Some(b));
        assert_eq!(both.best(|_| 0, |_| 2), Some(a), "ties to the first");
        // Resistance comes before Protection.
        assert_eq!(
            both.best(
                |k| if k == b { 10 } else { 0 },
                |k| if k == a { 5 } else { 0 }
            ),
            Some(a)
        );
        assert_eq!(Kinds::NONE.best(|_| 0, |_| 0), None);
        assert_eq!(Kinds::of(&[a, b, a]), None, "at most two");
        assert_eq!(Kinds::one(b).main(), Some(b));
    }

    #[test]
    fn resistances_add_up_and_all_of_it_counts_but_for_an_immunity_apart() {
        let (fire, cold) = (DamageTypeId(0), DamageTypeId(1));
        let r = Resistances::sum(3, [], [(fire, 20), (fire, 30), (cold, -40), (fire, 40)]);
        assert_eq!(r.iter().collect::<Vec<_>>(), [(fire, 90), (cold, -40)]);
        assert_eq!((r.get(Some(DamageTypeId(2))), r.get(None)), (0, 0));
        // The owner's case: 108 is immune, and 25 less is 83.
        for (sources, total, counts) in [
            (vec![(fire, 58), (fire, 50)], 108, IMMUNE),
            (vec![(fire, 58), (fire, 50), (fire, -25)], 83, 83),
            (vec![(fire, IMMUNE)], 100, IMMUNE),
            (vec![(fire, -80), (fire, -120)], -200, -200),
            (vec![(fire, i32::MAX), (fire, 1)], i32::MAX, IMMUNE),
        ] {
            let r = Resistances::sum(1, [], sources);
            assert_eq!((r.total(Some(fire)), r.get(Some(fire))), (total, counts));
        }
        // An immunity stands apart from every amount.
        let immune = Resistances::sum(2, [fire], [(fire, -200)]);
        assert_eq!(immune.iter().collect::<Vec<_>>(), [(fire, IMMUNE)]);
        assert!(Resistances::none(4).is_empty() && !r.is_empty());
        assert!(Resistances::sum(1, [], [(fire, 50), (fire, -50)]).is_empty());
        let unknown = Resistances::sum(1, [DamageTypeId(9)], [(DamageTypeId(9), 50)]);
        assert!(unknown.is_empty());
    }

    #[test]
    fn what_one_absorbs_heals_by_what_it_would_have_done() {
        let (fire, cold) = (DamageTypeId(0), DamageTypeId(1));
        for (percent, heals) in [(0, 10), (50, 5), (-50, 15), (100, 0)] {
            let r = Resistances::sum(2, [], [(cold, percent)]).absorbing([cold]);
            let met = r.meets(Damage::new(10, Some(cold)));
            assert_eq!(met, Met { harm: 0, heals }, "{percent} %");
            let met = r.meets(Damage::new(10, Some(fire)));
            assert_eq!(met, Met { harm: 10, heals: 0 });
            assert_eq!(r.get(Some(cold)), IMMUNE, "no status of it takes");
            let words: Vec<_> = r.words().collect();
            assert_eq!(words, [(cold, ResistanceWord::Absorbs)]);
        }
    }

    #[test]
    fn each_degree_of_a_dose_takes_by_its_chance() {
        let mut rng = Rng::stream(7, "dose");
        for (percent, sure) in [(0, 10), (100, 0), (250, 0), (-100, 20), (-200, 30)] {
            assert_eq!(dose(10, percent, &mut rng), sure, "{percent} %");
        }
        // On both sides of the chance.
        for (percent, chance, sure) in [(50, 50, 0), (75, 25, 0), (-50, 50, 1), (-150, 50, 2)] {
            for (draw, taken) in [(chance - 1, sure + 1), (chance, sure)] {
                let mut rng = (0..)
                    .map(|seed| Rng::stream(seed, "dose"))
                    .find(|rng| rng.clone().below(100) == draw)
                    .expect("a stream");
                assert_eq!(dose(1, percent, &mut rng), taken, "{percent} %, {draw}");
            }
        }
    }

    #[test]
    fn a_resistance_paces_ticks_and_easing() {
        for (percent, eases, ticks) in [
            (0, 30, 100),
            (50, 20, 50),
            (100, 15, 0),
            (-50, 45, 150),
            (-200, 90, 300),
        ] {
            let pace = Pace::at(Some(30), percent);
            assert_eq!(
                (pace.eases, pace.ticks),
                (Some(eases), ticks),
                "{percent} %"
            );
        }
        assert_eq!(Pace::at(None, 50).eases, None);
    }

    #[test]
    fn resistance_words() {
        assert_eq!(ResistanceWord::of(0), None);
        assert_eq!(ResistanceWord::of(1), Some(ResistanceWord::Resistant));
        assert_eq!(ResistanceWord::of(75), Some(ResistanceWord::Resistant));
        assert_eq!(ResistanceWord::of(100), Some(ResistanceWord::Immune));
        assert_eq!(ResistanceWord::of(108), Some(ResistanceWord::Immune));
        assert_eq!(ResistanceWord::of(-1), Some(ResistanceWord::Vulnerable));
    }

    #[test]
    fn plain_protection_stands_against_everything() {
        let pv = Protection::plain(4);
        assert_eq!(pv.against(None), 4);
        assert_eq!(
            pv.against(Some(DamageTypeId(0))),
            4,
            "unknown kinds: the base"
        );
        assert_eq!(pv.adjustments().count(), 0);
    }
}
