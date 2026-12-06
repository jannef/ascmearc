//! Status effects on actors: the rules of one actor's effects. What
//! the statuses are is data ([`crate::content::StatusDef`], `data/status/`); applying them
//! to the world (causes, ticks as the clock moves, deaths, messages) is `world/health/status.rs`.
//!
//! An actor carries its **effects** ([`Effects`]): at most one of each status, each with a
//! **severity** in degrees (1 up to the status's `max`), its progress toward its next **tick**
//! and toward **easing** by a degree, and who caused it. All of it is game time, in whole seconds:
//!
//! - **Ticks**: a status with a `tick` ticks once every `tick` seconds at one degree, `n` times
//!   as often at `n` degrees: the effect banks `seconds × severity` "degree-seconds" ([`Effect::
//!   tick`]) and ticks for every `tick` of them, so a change of severity changes the pace at
//!   once and nothing is lost or gained by splitting time. A tick costs the status's `damage` in
//!   hit points.
//! - **Easing**: a status with `eases` loses a degree every `eases` seconds ([`Effect::wear`]);
//!   at none it is gone. Without, it lasts until cured.
//! - **Stacking** ([`Stacking`]): a new dose of a status the actor has adds its degrees (to the
//!   `max`), or takes the stronger of the two (`refresh` also starts its easing over).
//! - **Stats** ([`Effects::penalty`]): a status's `penalty` lowers (or raises) scores from a
//!   severity on; several add up. Rules read the stats through it
//!   ([`crate::world::Actor::effective_stats`]).
//! - **Healing** ([`Effects::regen`]): the slowest `regen` of its statuses.
//! - **Fighting** ([`Effects::sharpen`], [`Effects::defence`]): while it lasts, a status adds its
//!   `combat` to-hit and damage to every attack and its Dodge and Parry to Defence, as a combat
//!   stance does; its Deflection ([`Effects::deflection`]) joins worn magic's.
//! - **Blows** ([`Effects::blows`], `World::retaliate`): a status may add a rider to its
//!   sufferer's melee blows, or strike back whoever lands one on it.
//! - **Slowness** ([`Effects::slow`]): each status multiplies the price of every action by its
//!   `cost` percent.
//! - **Blocks** ([`Effects::blocking`]): the actions a status refuses while it lasts, by kind.
//! - **Helpless** ([`Effects::helpless`]): asleep, flat-footed, or held where it stands.
//! - **Follows**: as a status ends, the one it `follows` begins (`world/health/buff.rs`).
//!
//! Every effect is in the world state (saved, covered by the state hash). The player knows their
//! own statuses by name, and sees on creatures those a status says show (`seen`); never a
//! severity or a timer.

use crate::combat::{Category, Profile};
use crate::content::{ActionKind, Content, Stacking, StatusDef, StatusId};
use crate::damage::Rider;
use crate::stats::{PerStat, Stat};
use crate::talent::TalentMods;
use crate::world::ActorId;
use serde::{Deserialize, Serialize};

/// The means magical healing cures by, named in a status's `cured_by` (#1741): every heal of hit
/// points by magic (spells, prayers, potions, an altar's or a spring's healing, the Phoenix's
/// rising) ends every status that lists it, whatever its degree, even when it gives back no hit
/// point. Bleeding lists it. `world/health/magic_heal.rs` applies it.
pub const MAGICAL_HEALING: &str = "magical_healing";

fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// One status on an actor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Effect {
    pub status: StatusId,
    /// How strong it is, in degrees: 1 up to the status's `max`.
    pub severity: u16,
    /// Degree-seconds toward its next tick: each second adds its severity, and every `tick` of
    /// them is a tick. Always below the status's `tick`.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub tick: u32,
    /// Seconds toward easing by a degree; always below the status's `eases`.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub wear: u32,
    /// Who caused it (the last to add to it), if anyone did: a creature that dies of it counts
    /// as killed by them (experience, #133, credits the player's wounds to the player).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<ActorId>,
}

/// What came of a new dose of a status ([`Effects::add`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Added {
    /// The actor did not have it: it begins.
    Began,
    /// It grew stronger.
    Worse,
    /// Nothing changed but perhaps its timers (it was as strong already).
    Same,
}

/// Seconds until `bank` reaches `need` while it grows by `rate` a second: at least 1.
fn until(bank: u64, need: u64, rate: u64) -> u64 {
    need.saturating_sub(bank).div_ceil(rate.max(1)).max(1)
}

impl Effect {
    /// Seconds until its next tick (`None`: it does not tick).
    pub fn until_tick(&self, def: &StatusDef) -> Option<u64> {
        let every = u64::from(def.tick?);
        Some(until(u64::from(self.tick), every, u64::from(self.severity)))
    }

    /// Seconds until it eases by a degree (`None`: it lasts until cured).
    pub fn until_eases(&self, def: &StatusDef) -> Option<u64> {
        self.until_eases_every(def.eases)
    }

    /// Seconds until it eases by a degree when it eases every `every` seconds (its sufferer's
    /// own pace: a talent may ease it faster; `None`: it lasts until cured).
    pub fn until_eases_every(&self, every: Option<u32>) -> Option<u64> {
        Some(until(u64::from(self.wear), u64::from(every?), 1))
    }

    /// `seconds` pass at its present severity: returns how many times it ticked and how many
    /// degrees it eased. Callers keep `seconds` within [`Effect::until_eases`], so its severity
    /// held all along; the severity itself is left to them.
    pub fn advance(&mut self, def: &StatusDef, seconds: u64) -> (u64, u64) {
        self.advance_every(def, def.eases, seconds)
    }

    /// [`Effect::advance`] at its sufferer's own pace of easing, a degree every `eases` seconds.
    pub fn advance_every(
        &mut self,
        def: &StatusDef,
        eases: Option<u32>,
        seconds: u64,
    ) -> (u64, u64) {
        let ticks = def.tick.map_or(0, |every| {
            let banked = u64::from(self.tick) + seconds * u64::from(self.severity);
            self.tick = u32::try_from(banked % u64::from(every)).unwrap_or(0);
            banked / u64::from(every)
        });
        let eased = eases.map_or(0, |every| {
            let worn = u64::from(self.wear) + seconds;
            self.wear = u32::try_from(worn % u64::from(every)).unwrap_or(0);
            worn / u64::from(every)
        });
        (ticks, eased)
    }
}

/// An actor's effects: at most one per status, in status order (the most important first).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Effects(Vec<Effect>);

impl Effects {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Every effect, the most important first.
    pub fn iter(&self) -> impl Iterator<Item = &Effect> {
        self.0.iter()
    }

    pub(crate) fn iter_mut(&mut self) -> impl Iterator<Item = &mut Effect> {
        self.0.iter_mut()
    }

    /// Its effect of `status`, if it suffers it.
    pub fn get(&self, status: StatusId) -> Option<&Effect> {
        self.0.iter().find(|e| e.status == status)
    }

    /// Its effect of `status`, to change, if it suffers it.
    pub(crate) fn get_mut(&mut self, status: StatusId) -> Option<&mut Effect> {
        self.0.iter_mut().find(|e| e.status == status)
    }

    pub fn has(&self, status: StatusId) -> bool {
        self.get(status).is_some()
    }

    /// A new dose of `severity` degrees of status `status` (`def`), caused by `by`: added by the
    /// status's stacking rule, never above its `max`.
    pub fn add(
        &mut self,
        status: StatusId,
        def: &StatusDef,
        severity: u16,
        by: Option<ActorId>,
    ) -> Added {
        let severity = severity.clamp(1, def.max);
        let Some(effect) = self.0.iter_mut().find(|e| e.status == status) else {
            let at = self.0.partition_point(|e| e.status < status);
            self.0.insert(
                at,
                Effect {
                    status,
                    severity,
                    tick: 0,
                    wear: 0,
                    by,
                },
            );
            return Added::Began;
        };
        let before = effect.severity;
        effect.severity = match def.stacking {
            Stacking::Add => before.saturating_add(severity).min(def.max),
            Stacking::Refresh | Stacking::Highest => before.max(severity),
        };
        if def.stacking == Stacking::Refresh {
            effect.wear = 0;
        }
        if by.is_some() {
            effect.by = by;
        }
        if effect.severity > before {
            Added::Worse
        } else {
            Added::Same
        }
    }

    /// Whether these effects make sense with `content` (a save from other content, or damaged,
    /// does not): known statuses, in order, each once, their severities and timers in range (an
    /// easing at the slower of the status's pace and its sufferer's, whose `talents` may make
    /// it last longer).
    pub fn is_valid_for(&self, content: &Content, talents: &TalentMods) -> bool {
        let known = content.status_defs().len();
        let in_order = self.0.windows(2).all(|w| w[0].status < w[1].status);
        in_order
            && self.0.iter().all(|e| {
                usize::from(e.status.0) < known && {
                    let def = content.status(e.status);
                    (1..=def.max).contains(&e.severity)
                        && def.tick.map_or(e.tick == 0, |every| e.tick < every)
                        && def.eases.map_or(e.wear == 0, |every| {
                            e.wear < every.max(talents.vigour.eases_every(e.status, every))
                        })
                }
            })
    }

    /// Removes its effect of `status`; returns whether it had one.
    pub fn remove(&mut self, status: StatusId) -> bool {
        let before = self.0.len();
        self.0.retain(|e| e.status != status);
        self.0.len() < before
    }

    /// Removes the effects that have eased away (severity 0), returning them as they were.
    pub(crate) fn drop_spent(&mut self) -> Vec<Effect> {
        let spent = self.0.iter().filter(|e| e.severity == 0).copied().collect();
        self.0.retain(|e| e.severity > 0);
        spent
    }

    /// What its statuses do to each score now (their penalties at their severities, added up);
    /// `None` when they do nothing to any.
    pub fn penalty(&self, content: &Content) -> Option<PerStat<i32>> {
        self.penalty_for(content, &TalentMods::default())
    }

    /// [`Effects::penalty`] for a sufferer with `talents`: a status that never lowers its scores
    /// takes nothing, and the lowerings shrink by what its talents say ([`VigourMods::penalty`]:
    /// poison resistance, Unbowed).
    pub fn penalty_for(&self, content: &Content, talents: &TalentMods) -> Option<PerStat<i32>> {
        let mut total: Option<PerStat<i32>> = None;
        for e in &self.0 {
            let def = content.status(e.status);
            if let Some(by) = def.penalty_at(e.severity) {
                let sum = total.get_or_insert(PerStat::splat(0));
                // A potion's boost counts once a degree.
                let times = def.penalty_times(e.severity);
                for stat in Stat::ALL {
                    sum[stat] +=
                        talents
                            .vigour
                            .penalty(e.status, stat, i32::from(by[stat]) * times);
                }
            }
        }
        total
    }

    /// `profile` with what its statuses add to the to-hit and to every roll of the damage of its
    /// attacks (their `combat`, added up).
    pub fn sharpen(&self, content: &Content, profile: Profile) -> Profile {
        let (to_hit, damage) = (self.0.iter())
            .map(|e| content.status(e.status).combat)
            .fold((0, 0), |(h, d), c| (h + c.to_hit, d + c.damage));
        Profile {
            to_hit: profile.to_hit + to_hit,
            bonus: profile.bonus + damage,
            ..profile
        }
    }

    /// What its statuses add to its melee blows (`blows`: Brand's fire), in status order: riders,
    /// as a worn `elemental` affix's are.
    pub fn blows<'a>(&'a self, content: &'a Content) -> impl Iterator<Item = Rider> + 'a {
        (self.0.iter()).filter_map(|e| content.status(e.status).blows)
    }

    /// Whether any of its statuses says so.
    pub fn any(&self, content: &Content, says: impl Fn(&StatusDef) -> bool) -> bool {
        self.0.iter().any(|e| says(content.status(e.status)))
    }

    /// The Defence bonuses its statuses give, one per status and category (none that are zero):
    /// Dodge bonuses stack, and of the Parry bonuses the highest counts, as always.
    pub fn defence<'a>(
        &'a self,
        content: &'a Content,
    ) -> impl Iterator<Item = (Category, i32)> + 'a {
        (self.0.iter())
            .map(|e| content.status(e.status).combat)
            .flat_map(|c| [(Category::Dodge, c.dodge), (Category::Parry, c.parry)])
            .filter(|&(_, bonus)| bonus != 0)
    }

    /// What its statuses add to its Deflection (Mage armour), added up: summed with its worn
    /// magic's and talents' Deflection into one bonus (`Actor::defence`).
    pub fn deflection(&self, content: &Content) -> i32 {
        (self.0.iter())
            .map(|e| content.status(e.status).combat.deflection)
            .sum()
    }

    /// What its statuses add on top of a held shield's Defence (Walled).
    pub fn shield(&self, content: &Content) -> i32 {
        (self.0.iter())
            .map(|e| content.status(e.status).combat.shield)
            .sum()
    }

    /// An attack's `price` as its statuses make it, on top of [`Effects::slow`]: each
    /// multiplies it by its `attack_cost` percent, rounded up (Walled).
    pub fn slow_attack(&self, content: &Content, price: i64) -> i64 {
        (self.0.iter())
            .map(|e| i64::from(content.status(e.status).attack_cost))
            .filter(|&cost| cost != 100)
            .fold(price, |price, cost| {
                price.saturating_mul(cost).saturating_add(99) / 100
            })
    }

    /// `price` as its statuses make it: each multiplies it by its `cost` percent, rounded up.
    pub fn slow(&self, content: &Content, price: i64) -> i64 {
        self.slow_with(price, |s| content.status(s).cost)
    }

    /// [`Effects::slow`] with each status's `cost` percent as `cost` says (Staggered's eased,
    /// `World::status_cost`).
    pub fn slow_with(&self, price: i64, cost: impl Fn(StatusId) -> u32) -> i64 {
        (self.0.iter())
            .map(|e| i64::from(cost(e.status)))
            .filter(|&cost| cost != 100)
            .fold(price, |price, cost| {
                price.saturating_mul(cost).saturating_add(99) / 100
            })
    }

    /// Whether one of its statuses hides its sufferer as something else (`hides`: a mimic's
    /// Disguised).
    pub fn hides(&self, content: &Content) -> bool {
        !self.0.is_empty() && self.0.iter().any(|e| content.status(e.status).hides)
    }

    /// Whether one of its statuses leaves its sufferer unseen by the player (`unseen`:
    /// Invisible; docs/dev/creatures.md "The unseen").
    pub fn unseen(&self, content: &Content) -> bool {
        !self.0.is_empty() && self.0.iter().any(|e| content.status(e.status).unseen)
    }

    /// Whether one of its statuses lets its bearer see the unseen (`sees_unseen`: Seeing).
    pub fn sees_unseen(&self, content: &Content) -> bool {
        !self.0.is_empty() && self.0.iter().any(|e| content.status(e.status).sees_unseen)
    }

    /// Whether one of its statuses leaves its sufferer flat-footed (`flat_footed`:
    /// Stunned).
    pub fn flat_footed(&self, content: &Content) -> bool {
        !self.0.is_empty() && self.0.iter().any(|e| content.status(e.status).flat_footed)
    }

    /// Whether its statuses leave their bearer unable to act of its own will (#2489): asleep
    /// (`sleeps`), flat-footed (`flat_footed`: Stunned), or held where it stands (a
    /// status that blocks a step: Held, Webbed, Pinned, Latched, Engulfed, Swallowed). An altar
    /// takes the helpless (`world/faith/sacrifice.rs`); a performer so caught plays nothing
    /// (`perception/played.rs`).
    pub fn helpless(&self, content: &Content) -> bool {
        self.any(content, |def| {
            def.sleeps || def.flat_footed || def.blocks.contains(&ActionKind::Step)
        })
    }

    /// The first (the most important) of its statuses that refuses actions of `kind` while it
    /// lasts (`blocks`), if any.
    pub fn blocking(&self, content: &Content, kind: ActionKind) -> Option<StatusId> {
        (self.0.iter())
            .map(|e| e.status)
            .find(|&s| content.status(s).blocks.contains(&kind))
    }

    /// The first (the most important) of its statuses that refuses one of `components` while it
    /// lasts (`denies`: Silenced a spoken spell), if any.
    pub fn denying(
        &self,
        content: &Content,
        components: &[crate::content::Component],
    ) -> Option<StatusId> {
        (self.0.iter()).map(|e| e.status).find(|&s| {
            let denies = &content.status(s).denies;
            components.iter().any(|c| denies.contains(c))
        })
    }

    /// How fast hit points come back while these last on one whose own pace is `innate` (its
    /// creature type's `regen`: a troll's 400, everyone else's 100), in percent of normal: the
    /// slowest of their statuses' `regen` and `innate` while any slows it (below 100), else the
    /// fastest (Renewal's `renewing`, a troll's own), 100 without any. So Burning and Corroded
    /// (`regen = 0`) stop a troll's healing as they stop everyone's.
    pub fn regen(&self, content: &Content, innate: u16) -> u16 {
        let statuses = (self.0.iter()).map(|e| content.status(e.status).regen);
        let paces = statuses.chain(std::iter::once(innate));
        let slowest = paces.clone().min().unwrap_or(100);
        if slowest < 100 {
            slowest
        } else {
            paces.max().unwrap_or(100)
        }
    }

    /// How fast mana comes back while these last: the slowest of their
    /// statuses' `mana_regen`, 100 without any.
    pub fn mana_regen(&self, content: &Content) -> u16 {
        (self.0.iter())
            .map(|e| content.status(e.status).mana_regen)
            .min()
            .unwrap_or(100)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::ContentFiles;

    /// The built-in statuses.
    fn content() -> Content {
        Content::load(&ContentFiles::builtin()).expect("builtin content")
    }

    fn def(content: &Content, id: &str) -> (StatusId, StatusDef) {
        let status = content.status_id(id).expect(id);
        (status, content.status(status).clone())
    }

    #[test]
    fn ticks_come_faster_with_severity_and_split_time_changes_nothing() {
        let content = content();
        let (status, bleeding) = def(&content, "bleeding");
        let every = u64::from(bleeding.tick.expect("bleeding ticks"));
        let mut one = Effect {
            status,
            severity: 1,
            tick: 0,
            wear: 0,
            by: None,
        };
        let mut three = Effect { severity: 3, ..one };
        assert_eq!(one.until_tick(&bleeding), Some(every));
        assert_eq!(three.until_tick(&bleeding), Some(every.div_ceil(3)));
        // Within an easing, three degrees tick three times as often.
        let span = u64::from(bleeding.eases.expect("bleeding eases")) - 1;
        let (a, _) = one.advance(&bleeding, span);
        let (b, _) = three.advance(&bleeding, span);
        assert_eq!((a, b), (span / every, 3 * span / every));
        // A span passed in pieces ticks exactly as often as in one go.
        let mut whole = Effect {
            severity: 2,
            tick: 0,
            wear: 0,
            ..one
        };
        let mut pieces = whole;
        let (t, _) = whole.advance(&bleeding, 50);
        let split: u64 = [7, 13, 1, 29]
            .iter()
            .map(|&s| pieces.advance(&bleeding, s).0)
            .sum();
        assert_eq!((t, whole), (split, pieces));
    }

    #[test]
    fn doses_stack_by_the_status_rule() {
        let content = content();
        let (status, bleeding) = def(&content, "bleeding");
        let mut effects = Effects::default();
        assert_eq!(
            effects.add(status, &bleeding, 1, Some(ActorId(3))),
            Added::Began
        );
        assert_eq!(effects.add(status, &bleeding, 2, None), Added::Worse);
        let e = *effects.get(status).expect("bleeding");
        assert_eq!(
            (e.severity, e.by),
            (3, Some(ActorId(3))),
            "added; the cause kept"
        );
        // Never past the max.
        effects.add(status, &bleeding, bleeding.max, Some(ActorId(4)));
        let e = *effects.get(status).expect("bleeding");
        assert_eq!((e.severity, e.by), (bleeding.max, Some(ActorId(4))));
        assert_eq!(effects.add(status, &bleeding, 1, None), Added::Same);
        // The others keep the stronger, and refresh starts its easing over.
        for (stacking, wear) in [(Stacking::Highest, 7), (Stacking::Refresh, 0)] {
            let def = StatusDef {
                stacking,
                ..bleeding.clone()
            };
            let mut effects = Effects::default();
            effects.add(status, &def, 3, None);
            effects.iter_mut().for_each(|e| e.wear = 7);
            assert_eq!(effects.add(status, &def, 2, None), Added::Same);
            let e = *effects.get(status).expect("it");
            assert_eq!((e.severity, e.wear), (3, wear), "{stacking:?}");
            assert_eq!(effects.add(status, &def, 4, None), Added::Worse);
        }
        assert!(effects.remove(status) && !effects.remove(status));
        assert!(effects.is_empty());
    }

    #[test]
    fn slows_multiply_rounding_up_and_the_first_block_names_why() {
        let mut files = ContentFiles::builtin();
        let text = files.table_text("status");
        let text = format!(
            "{text}[[status]]\nid = \"slowed\"\nname = \"Slowed\"\nmax = 1\ncost = 150\n\
             blocks = [\"read\"]\n\
             [[status]]\nid = \"mired\"\nname = \"Mired\"\nmax = 1\ncost = 200\n\
             blocks = [\"read\", \"melee\"]\n\
             combat = {{ to_hit = 2, damage = -1, dodge = -2, parry = 1 }}\n"
        );
        files.replace_table("status", &text);
        let content = Content::load(&files).expect("content");
        let (slowed, slow) = def(&content, "slowed");
        let (mired, mire) = def(&content, "mired");
        let mut effects = Effects::default();
        assert_eq!(effects.slow(&content, 6000), 6000, "nothing: as it was");
        effects.add(slowed, &slow, 1, None);
        assert_eq!(effects.slow(&content, 6000), 9000);
        assert_eq!(effects.slow(&content, 7), 11, "10.5, rounded up");
        effects.add(mired, &mire, 1, None);
        assert_eq!(effects.slow(&content, 6000), 18_000, "×1.5, then ×2");
        // The most important first: Slowed comes before Mired in the file.
        assert_eq!(effects.blocking(&content, ActionKind::Read), Some(slowed));
        assert_eq!(effects.blocking(&content, ActionKind::Melee), Some(mired));
        assert_eq!(effects.blocking(&content, ActionKind::Wait), None);
        // Fighting: to-hit and damage add to a profile; Dodge and Parry are bonuses of their own.
        let profile = Profile {
            to_hit: 3,
            damage: "1d3".parse().expect("dice"),
            bonus: 1,
            reroll: 0,
            threat: 24,
            crit: 2,
            sneak: 1,
            confirm: 0,
            sure_critical: false,
            extra: None,
            penetration: 0,
            critical_penetration: 0,
            kinds: Default::default(),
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
        };
        let sharp = effects.sharpen(&content, profile);
        assert_eq!((sharp.to_hit, sharp.bonus), (5, 0));
        let defence: Vec<(Category, i32)> = effects.defence(&content).collect();
        assert_eq!(defence, [(Category::Dodge, -2), (Category::Parry, 1)]);
    }

    #[test]
    fn effects_keep_status_order_and_combine_penalties_and_healing() {
        let content = content();
        let (bleed, bleeding) = def(&content, "bleeding");
        let (poison, poisoned) = def(&content, "poisoned");
        let mut effects = Effects::default();
        effects.add(poison, &poisoned, 1, None);
        effects.add(bleed, &bleeding, 1, None);
        let order: Vec<StatusId> = effects.iter().map(|e| e.status).collect();
        assert_eq!(order, [bleed, poison], "the most important first");
        assert_eq!(
            effects.regen(&content, 100),
            bleeding.regen.min(poisoned.regen)
        );
        assert_eq!(Effects::default().regen(&content, 100), 100);
        // Poison does nothing to stats until it is strong.
        assert_eq!(effects.penalty(&content), None);
        let from = poisoned.penalty.expect("poison has a penalty").from;
        effects.add(poison, &poisoned, from, None);
        assert!(effects.penalty(&content).is_some(), "strong poison");
    }
}
