//! Status effects (`assets/data/status/`): what can ail an actor,
//! such as bleeding or poison, and the passive healing rules (`[healing]`).
//!
//! A status is data: its name, how strong it can get (`max` degrees of severity), how a new dose
//! combines with one the actor already has ([`Stacking`]), its timers in game time (a hit point
//! lost every `tick` seconds at one degree, `n` times as often at `n` degrees; a degree eased
//! every `eases` seconds), how fast hit points come back while it lasts (`regen`), what it does to
//! stats from some severity on ([`Penalty`]: a penalty, or a raise), what it does to its
//! fighting while it lasts ([`CombatBonus`]), how much slower it makes every action (`cost`),
//! which actions it refuses (`blocks`) and which spell components (`denies`), the status that follows it as it ends (`follows`), what
//! causes it (big hits and criticals, [`Wound`]; a creature's attack, [`OnHit`]), what cures it
//! (`cured_by`), the light its bearer sheds while it lasts (`light`: Lit), the eyes it lends
//! (`vision`: a potion's Owl-eyed) and what it makes its sufferer resist (`resist`: a potion's
//! Fire-proof), and its messages. A
//! status with a `hold` table ([`Hold`]) is a hold: one actor
//! holding another fast (Held). So a status may be a harm (bleeding), a buff (raging), a hex
//! on a creature, or a cooldown (a status with `eases` and no tick, during which an ability
//! cannot be used: Exhausted). The rules that apply them live in `crate::status`,
//! `world/health/status.rs`, and `world/health/buff.rs`.
//!
//! The table's files may hold no status, but exactly one of them sets `[healing]`.

use super::action::ActionKind;
use super::disease::{DiseaseDef, DiseaseId};
use super::parsed::Parsed;
use super::table::{Ref, Table};
use super::{ContentError, DamageTypeDef, DamageTypeId, LightPreset, TraitSet, VisionProfile};
use crate::damage::Rider;
use crate::dice::Dice;
use crate::stats::{PerStat, Stat};
use serde::de::Error as _;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The most degrees of severity a status may have.
pub const MAX_SEVERITY: u16 = 100;

/// What makes a status a **hold** (`hold` in data; Held): the actor
/// that caused it (its effect's `by`) holds the sufferer, and the hold ends when the holder dies,
/// leaves its side, or is held or slowed itself (`world/health/hold.rs`); the player breaks free by a
/// check of `check` against the holder's grip as they try to step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hold {
    /// The stat the held player struggles with (Strength).
    #[serde(default = "strength")]
    pub check: Stat,
    /// The grip's difficulty when the holder's attack names none (its `on_hit` entry's
    /// `difficulty`): 1 to 40.
    pub difficulty: i32,
    /// The most turns a hold lasts: a dose's degrees are drawn from these dice (at least 1, at
    /// most the status's `max`), and it eases a degree every `eases` seconds (a turn), so no hold
    /// can last for ever. A new dose keeps the longer of the two (`stacking = "highest"`).
    pub turns: Dice,
}

/// How a creature's rider of a status is resisted when the rider names no check of its own
/// (`rider_check` in data): a check of `check` against `difficulty` plus a point for every
/// `levels` levels of the creature ([`RiderCheck::at`]). The rider's `chance` stays
/// whether the blow carries it at all; the check is whether it takes hold (`World::rider`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RiderCheck {
    /// The stat that resists it.
    pub check: Stat,
    /// The difficulty against a creature of level 0: 1 to 40.
    pub difficulty: i32,
    /// Levels of the creature for each point the difficulty rises: at least 1.
    pub levels: u8,
}

impl RiderCheck {
    /// The check against a creature of `level`: its stat, and `difficulty + level / levels`.
    pub fn at(&self, level: u8) -> (Stat, i32) {
        let rise = i32::from(level) / i32::from(self.levels.max(1));
        (self.check, self.difficulty.saturating_add(rise))
    }
}

fn strength() -> Stat {
    Stat::Strength
}

/// How the Heal skill treats a status (`treat` in data; the Heal ability,
/// `world/health/heal.rs`): an Intelligence check plus Heal against `difficulty` and `per_degree` for
/// each of its degrees. A status that `stops` (bleeding) ends when the check is made, and a
/// failed try may be made again at once; any other (poison) eases a degree when it is made, and
/// may be tried once only, whatever comes of it, until it ends.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Treat {
    /// The check's difficulty before the degrees: 0 to 40.
    pub difficulty: i32,
    /// What each degree adds to it: 0 to 10.
    #[serde(default)]
    pub per_degree: i32,
    /// Whether a made check ends it, and a failed one may be tried again.
    #[serde(default)]
    pub stops: bool,
    /// What the player is told when the check is made: "You bind the wound."
    pub made: String,
    /// What the player is told when it fails: "The blood still runs."
    pub failed: String,
}

impl Treat {
    /// The difficulty of treating it at `severity` degrees.
    pub fn difficulty_at(&self, severity: u16) -> i32 {
        self.difficulty + self.per_degree * i32::from(severity)
    }
}

/// Index of a status definition in [`super::Content::status_defs`], in file order (which is
/// also how important it is: the status bar shows the first first).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct StatusId(pub u16);

/// How a new dose of a status combines with the one an actor already has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stacking {
    /// The degrees add up, to the status's `max`; its timers run on (bleeding wounds, poison).
    #[default]
    Add,
    /// The stronger of the two, and its easing starts over.
    Refresh,
    /// The stronger of the two; its timers run on.
    Highest,
}

impl Stacking {
    /// Its id in data: `add`.
    pub const fn id(self) -> &'static str {
        match self {
            Stacking::Add => "add",
            Stacking::Refresh => "refresh",
            Stacking::Highest => "highest",
        }
    }
}

/// What a status does to stats from a severity on: `penalty = { from = 4, strength = -1 }`.
/// Every rule that reads a stat reads it lowered (raised) by this ([`crate::world::Actor::
/// effective_stats`]); penalties of several statuses add up.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(from = "PenaltySpec")]
pub struct Penalty {
    /// The lowest severity it applies at.
    pub from: u16,
    /// What it adds to each score (negative: a penalty; positive: a raise, as Raging gives).
    pub by: PerStat<i8>,
    /// Whether `by` counts once per degree of severity (a potion's boost: +2 a degree), rather
    /// than once whatever the severity.
    pub per_degree: bool,
}

/// What a status adds to the fighting of an actor who suffers it, while it lasts, as a combat
/// stance does: `combat = { to_hit = 1, dodge = 1 }` (Inspired), each -20
/// to 20 and 0 when left out. Several statuses add up, but in the Parry category only the highest
/// bonus counts, as always (`crate::combat::Defence`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct CombatBonus {
    /// Added to the to-hit of its attacks.
    pub to_hit: i32,
    /// Added to every roll of the damage of its attacks.
    pub damage: i32,
    /// Added to its Defence in the Dodge category (bonuses stack there).
    pub dodge: i32,
    /// Added to its Defence in the Parry category.
    pub parry: i32,
    /// Added on top of its Defence in the Shield category while it holds a shield (Walled):
    /// unlike the other categories' bonuses, it adds to the shield's own.
    pub shield: i32,
    /// Added to its Defence in the Deflection category, summed with its worn magic's and its
    /// talents' Deflection (Mage armour).
    pub deflection: i32,
}

impl CombatBonus {
    /// Whether it changes nothing.
    pub fn is_none(&self) -> bool {
        *self == Self::default()
    }
}

/// Which blows cause a status, and how many degrees of it: a big hit
/// (damage of at least a third of the target's most hit points, [`crate::combat::big_hit`]) or
/// a confirmed critical. A blow that is both causes the more of the two. `from` names the kinds
/// of damage that wound this way (bleeding from slashing and piercing);
/// none named: every kind.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wound {
    #[serde(default)]
    pub big_hit: u16,
    #[serde(default)]
    pub critical: u16,
    /// The kinds of damage that wound this way; empty: every kind.
    #[serde(default, rename = "from")]
    pub kinds: Vec<Ref<DamageTypeDef>>,
}

impl Wound {
    /// The degrees a hit causes: `critical` for a confirmed critical, `big_hit` for a big hit,
    /// the more of the two for both.
    pub fn degrees(&self, critical: bool, big: bool) -> u16 {
        let crit = if critical { self.critical } else { 0 };
        let big = if big { self.big_hit } else { 0 };
        crit.max(big)
    }

    /// Whether a blow of `kind` wounds this way: any blow when no kinds are named, and an
    /// untyped blow always (content without damage types).
    pub fn caused_by(&self, kind: Option<DamageTypeId>) -> bool {
        match kind {
            Some(k) if !self.kinds.is_empty() => self.kinds.iter().any(|r| r.id() == k),
            _ => true,
        }
    }
}

/// What an attack may cause when it hits and the target lives (`on_hit` on a creature's natural
/// attack): a status, `{ status = "poisoned", chance = 10, severity = 2 }`, exposure to a
/// disease, `{ disease = "filth_fever", chance = 10 }`, a hold,
/// `{ status = "held", chance = 10, difficulty = 15 }` (a status with a [`Hold`]: no severity,
/// its turns are drawn; `difficulty` the grip's, the status's own without one), or a drain,
/// `{ drain = "strength", points = 1, chance = 100, check = "willpower", difficulty = 14 }`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OnHit {
    pub what: Affliction,
    /// The chance in percent (1 to 100) that a hit causes it: one draw of the gameplay stream,
    /// made only when it is below 100.
    pub chance: u8,
}

impl OnHit {
    /// `severity` degrees of `status` by `chance` percent, with no check against it.
    pub fn status(status: StatusId, chance: u8, severity: u16) -> Self {
        let what = Affliction::Status {
            status,
            severity,
            check: None,
        };
        Self { what, chance }
    }
}

/// What an `on_hit` entry causes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Affliction {
    /// So many degrees of a status, unless the target makes a check of `check`'s stat against
    /// its difficulty (`None`: no check; a basilisk's stiffening, Toughness against 15).
    Status {
        status: StatusId,
        severity: u16,
        check: Option<(Stat, i32)>,
    },
    /// A hold (a status with a [`Hold`]): the attacker holds the target, with a grip of
    /// `difficulty` (`None`: the status's own), and each of the hold's ticks costs `damage`
    /// hit points while this attacker holds (`None`: the status's own `damage`; the rug of
    /// smothering's engulfing, 1).
    Hold {
        status: StatusId,
        difficulty: Option<i32>,
        damage: Option<u16>,
        /// The check the target resists the grab with (`None`: none; a creature's hold takes its
        /// status's `rider_check`, [`rider_checks`]).
        check: Option<(Stat, i32)>,
    },
    /// Exposure to a disease: the target resists it with a check, or catches it.
    Disease(DiseaseId),
    /// A drain: the target resists it with a check, or loses points of a stat for good.
    Drain(Drain),
}

/// What a drain does: unless the target makes a check of `check`
/// against `difficulty`, `points` come off its score in `stat` for good (`World::drain`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drain {
    /// The stat it drains; `None`: one of the six, drawn each time (`"random"` in data).
    pub stat: Option<Stat>,
    /// The points it takes.
    pub points: u8,
    /// The stat that resists it (Willpower unless data says otherwise).
    pub check: Stat,
    /// The check's difficulty.
    pub difficulty: i32,
}

/// Fear on a blow, a gaze, or a breath (a rider of a status that flees) takes the fear rule's
/// Willpower check (`world/health/fear.rs`): refused unless its check is Willpower (its own, or
/// for a creature's rider Frightened's `rider_check`, [`rider_checks`], filled in before).
pub(super) fn fear_riders<'a>(
    content: &super::Content,
    riders: impl IntoIterator<Item = &'a OnHit>,
) -> Result<(), String> {
    for hit in riders {
        if let Affliction::Status { status, check, .. } = hit.what {
            let def = content.status(status);
            if def.flees && !matches!(check, Some((Stat::Willpower, _))) {
                return Err(format!(
                    "on_hit `{}` is fear: it takes `check = \"willpower\"` and a `difficulty`",
                    def.id
                ));
            }
        }
    }
    Ok(())
}

/// A creature's riders (its blows', gaze's, breath's, and throw's `on_hit` entries) that name no
/// check of their own take their status's `rider_check` at the creature's `level`; one
/// whose status has none stays unchecked (every built-in rider status has one: a test in
/// `world/health/rider_check_tests.rs` keeps it so). Diseases and drains keep their own checks.
pub(super) fn rider_checks<'a>(
    content: &super::Content,
    level: u8,
    riders: impl IntoIterator<Item = &'a mut OnHit>,
) {
    for hit in riders {
        if let Affliction::Status { status, check, .. } | Affliction::Hold { status, check, .. } =
            &mut hit.what
            && check.is_none()
        {
            *check = content.status(*status).rider_check.map(|r| r.at(level));
        }
    }
}

/// An `on_hit` entry as written in content files, before its status or disease is resolved.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct OnHitSpec {
    pub status: Option<Ref<StatusDef>>,
    pub disease: Option<Ref<DiseaseDef>>,
    pub chance: u8,
    pub severity: Option<u16>,
    /// A drain's stat id, or `"random"`.
    pub drain: Option<String>,
    pub points: Option<u8>,
    pub check: Option<Stat>,
    pub difficulty: Option<i32>,
    /// A hold's harm a tick while this attacker holds, instead of its status's `damage`.
    pub damage: Option<u16>,
}

impl OnHitSpec {
    /// Whether it causes the same status, disease, or drain as `other`.
    pub(super) fn causes_what(&self, other: &Self) -> bool {
        (self.status, self.disease, &self.drain) == (other.status, other.disease, &other.drain)
    }

    /// Resolves its status by id (to the status, its `max`, and whether it is a hold; `None`:
    /// unknown, or one only a disease causes) or its disease, and checks the chance and the
    /// severity (a hold has none; only a hold has a `difficulty`).
    pub(super) fn resolve(&self, content: &super::Content) -> Result<OnHit, String> {
        let status = self.status.map(Ref::id);
        let name = (status.map(|s| &content.status(s).id))
            .or(self.disease.map(|d| &content.disease(d.id()).id))
            .or(self.drain.as_ref());
        let name = name.map_or("", String::as_str);
        // The status diseases show as comes of a disease, never of a blow.
        if status.is_some() && status == content.disease_status {
            return Err(format!(
                "on_hit `{name}`: that status comes of a disease, not a blow"
            ));
        }
        if let Some(drain) = &self.drain {
            if self.damage.is_some() {
                return Err(format!("on_hit `{name}`: `damage` belongs to a hold"));
            }
            return Ok(OnHit {
                what: Affliction::Drain(self.drain(drain)?),
                chance: self.chance,
            });
        }
        if self.points.is_some() {
            return Err(format!("on_hit `{name}`: `points` belong to a `drain`"));
        }
        let hold = status.filter(|&s| content.status(s).hold.is_some());
        if let Some(found) = hold {
            if self.disease.is_some() || self.severity.is_some() || self.check.is_some() {
                return Err(format!(
                    "on_hit `{name}`: a hold has no `severity` (its turns are drawn), no \
                     `disease`, and no `check`"
                ));
            }
            return Ok(OnHit {
                what: Affliction::Hold {
                    status: found,
                    difficulty: self.difficulty,
                    damage: self.damage,
                    check: None,
                },
                chance: self.chance,
            });
        }
        // A status may be resisted with a check (a basilisk's stiffening): both or neither.
        if self.check.is_some() != self.difficulty.is_some()
            || (self.check.is_some() && self.status.is_none())
        {
            return Err(format!(
                "on_hit `{name}`: `check` and `difficulty` go together, on a `drain` or a \
                 status (a hold takes `difficulty` alone)"
            ));
        }
        if self.damage.is_some() {
            return Err(format!("on_hit `{name}`: `damage` belongs to a hold"));
        }
        let check = self.check.zip(self.difficulty);
        let what = match (status, self.disease, self.severity) {
            (Some(status), None, Some(severity)) => Affliction::Status {
                status,
                severity,
                check,
            },
            (Some(_), None, None) => {
                return Err(format!("on_hit `{name}`: a status needs a `severity`"));
            }
            (None, Some(disease), None) => Affliction::Disease(disease.id()),
            (None, Some(_), Some(_)) => {
                return Err(format!(
                    "on_hit `{name}`: a disease has no `severity` (it is caught or resisted)"
                ));
            }
            _ => {
                return Err(
                    "on_hit: name either a `status` (with a `severity`) or a `disease`".into(),
                );
            }
        };
        Ok(OnHit {
            what,
            chance: self.chance,
        })
    }

    /// The drain of an entry with `drain = id`: no status, disease, or severity beside it,
    /// `points` 1 by default, `check` Willpower by default, and a `difficulty`.
    fn drain(&self, id: &str) -> Result<Drain, String> {
        if self.status.is_some() || self.disease.is_some() || self.severity.is_some() {
            return Err(format!(
                "on_hit drain `{id}`: a drain names no `status`, `disease`, or `severity`"
            ));
        }
        let stat = match id {
            "random" => None,
            id => Some(Stat::from_id(id).ok_or_else(|| {
                format!("on_hit drain: unknown stat `{id}` (a stat id or \"random\")")
            })?),
        };
        let points = self.points.unwrap_or(1);
        let difficulty = (self.difficulty)
            .ok_or_else(|| format!("on_hit drain `{id}`: a drain needs a `difficulty`"))?;
        Ok(Drain {
            stat,
            points,
            check: self.check.unwrap_or(Stat::Willpower),
            difficulty,
        })
    }
}

/// What a status lets its bearer feel (`senses`, Sense the quick): every living
/// creature within `reach` cells it does not see, as a sound of `kind` at a rough place
/// (`World::heartbeats`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Senses {
    pub reach: i32,
    pub kind: crate::noise::SoundKind,
}

/// The passive healing rules: `[healing]` in the file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Healing {
    /// How fast hit points come back while the player rests, in percent of normal.
    pub resting: u16,
    /// How fast mana comes back while the player rests, in percent of normal.
    pub mana_resting: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StatusFile {
    healing: Option<Healing>,
    #[serde(default)]
    status: Vec<StatusDef>,
}

/// Dice of a damage type, as a status's `retaliates` and `blows` write them: `{ damage = "1d6",
/// damage_type = "fire" }`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RiderSpec {
    damage: Dice,
    damage_type: Ref<DamageTypeDef>,
}

impl<'de> Deserialize<'de> for Rider {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let spec = RiderSpec::deserialize(d)?;
        if spec.damage.min() < 0 {
            return Err(D::Error::custom("`damage` must be dice that never heal"));
        }
        let (kind, dice) = (spec.damage_type.id(), spec.damage);
        Ok(Rider { kind, dice })
    }
}
/// `{ from = 4, strength = -1 }`: every key but `from` is a stat.
#[derive(Deserialize)]
struct PenaltySpec {
    from: u16,
    #[serde(default)]
    per_degree: bool,
    #[serde(flatten)]
    stats: BTreeMap<Stat, i8>,
}

impl From<PenaltySpec> for Penalty {
    fn from(spec: PenaltySpec) -> Self {
        let mut by = PerStat::splat(0i8);
        for (stat, value) in spec.stats {
            by[stat] = value;
        }
        let (from, per_degree) = (spec.from, spec.per_degree);
        Penalty {
            from,
            by,
            per_degree,
        }
    }
}

/// A status effect, in file order.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatusDef {
    pub id: String,
    /// As the status bar and the character screen show it: `Bleeding`.
    pub name: String,
    /// How look mode names it on a creature the player sees (`bleeding`); `None`: it does not
    /// show on others.
    pub seen: Option<String>,
    #[serde(default)]
    pub stacking: Stacking,
    /// The most degrees of severity it reaches.
    pub max: u16,
    /// Seconds of game time per tick at one degree of severity; at `n` degrees it ticks `n`
    /// times as often. `None`: it does not tick.
    pub tick: Option<u32>,
    /// Hit points each tick costs.
    #[serde(default)]
    pub damage: u16,
    /// Seconds of game time for it to ease by one degree; at none it is gone. `None`: it lasts
    /// until cured.
    pub eases: Option<u32>,
    /// How fast hit points come back while it lasts, in percent of normal: 0 not at all, 100 as
    /// usual. With several statuses the slowest counts.
    #[serde(default = "super::de::n_u16::<100>")]
    pub regen: u16,
    /// How fast mana comes back while it lasts, in percent of normal, the same
    /// way.
    #[serde(default = "super::de::n_u16::<100>")]
    pub mana_regen: u16,
    /// Mana each tick drains: none below 0, and never a death.
    #[serde(default)]
    pub mana_damage: u16,
    pub penalty: Option<Penalty>,
    /// What it adds to the actor's fighting while it lasts.
    #[serde(default)]
    pub combat: CombatBonus,
    /// What every action costs the actor while it lasts, in percent of its price (above 0):
    /// 150 half again as much (Slowed), 100 as usual, 75 hastened. Only a spell's buff on its
    /// caster, the player, and Sic 'em's Savage on their companion may hasten (`spell_def`
    /// refuses a hex's or a damage spell's that would), so the quickest step of a creature that
    /// disturbs a rest is what it always was (a rest's batching counts on it,
    /// `World::out_of_view_for`; an ally never disturbs one).
    #[serde(default = "super::de::n_u32::<100>")]
    pub cost: u32,
    /// What every attack costs the actor while it lasts, in percent of its price, on top of
    /// `cost` (above 0; Walled: 125). Several multiply.
    #[serde(default = "super::de::n_u32::<100>")]
    pub attack_cost: u32,
    /// The actions refused while it lasts, by their kind (`read`: a raging berserker cannot
    /// read); an ability that costs one of them cannot be used.
    #[serde(default)]
    pub blocks: Vec<ActionKind>,
    /// The spell components refused while it lasts (Silenced: `verbal`): a spell needing one of
    /// them cannot be cast, the player's or a creature's (`spell_component.rs`); `blocks =
    /// ["cast"]` refuses every spell.
    #[serde(default)]
    pub denies: Vec<super::Component>,
    /// A creature suffering it runs from the one who gave it, or from the nearest foe it sees,
    /// instead of fighting, while a step takes it farther away (Frightened; Hound's bay).
    #[serde(default)]
    pub flees: bool,
    /// A creature suffering it sleeps (Asleep, a teeming den's): it
    /// takes no turn and is unaware of everyone until noise, a blow, or a cry wakes it, which
    /// ends the status (`world/creatures/den.rs`).
    #[serde(default)]
    pub sleeps: bool,
    /// With `sleeps`: the turns the player sleeps on through the action they take asleep, each
    /// the price of a wait, before they wake; a blow wakes them at once (`World::doze`).
    /// 0 (the default): that action wakes them.
    #[serde(default)]
    pub player_turns: u8,
    /// A creature suffering it hides as something else (Disguised, a mimic's): it takes no turn, is
    /// unaware of everyone, no creature sets on it, and the perception snapshot shows a shut chest
    /// in its place, never it (`world/creatures/mimic.rs`). Nothing ends it but being found out.
    #[serde(default)]
    pub hides: bool,
    /// The traits its sufferer has while it lasts (`grants`: Invisible's `invisible`, Seeing's
    /// `sees-invisible`, Water walking's), each with what it implies (`content/traits.rs`).
    #[serde(skip)]
    pub grants: TraitSet,
    /// `grants` as written, resolved by `Content::load_statuses`.
    #[serde(
        default,
        rename = "grants",
        deserialize_with = "super::Ref::<super::TraitDef>::names"
    )]
    pub(crate) grants_spec: Vec<String>,
    /// Its sufferer is flat-footed while it lasts (Stunned): its Dexterity and Dodge
    /// count nothing toward its Defence, it makes no free blow out of its turn, and an attack
    /// on it is a sneak attack (`world/combat/surprise.rs`).
    #[serde(default)]
    pub flat_footed: bool,
    /// Its sufferer's blows that hit are criticals without the confirmation roll, and each such
    /// hit spends a degree (Savage, Sic 'em's; `world/allies/sic.rs`).
    #[serde(default)]
    pub auto_critical: bool,
    /// It eases a degree with each action its sufferer takes, instead of with time (Staggered,
    /// Pinned, Light-footed; the combat progression design §6): at one degree it is the next
    /// action's, which is priced with it. One given during an action is not eased by that
    /// action (`World::spend_actions`).
    #[serde(default)]
    pub per_action: bool,
    /// The status that begins (at one degree) as this one ends, worn off or cured: Raging is
    /// followed by Exhausted. A chain never leads back to where it began.
    pub follows: Option<Ref<StatusDef>>,
    /// The blows that cause it, if any.
    pub wound: Option<Wound>,
    /// The kind of damage it is (poison): a resistance to it keeps degrees of a dose from
    /// taking, lessens its ticks, and eases it faster, and immunity refuses it
    /// ([`crate::damage::Pace`]). `None`: nothing resists it (bleeding).
    pub damage_type: Option<Ref<DamageTypeDef>>,
    /// The degrees of it that every hit doing harm of its `damage_type` gives (Poisoned, 1).
    #[serde(default)]
    pub harm_gives: u16,
    /// The means that cure it (`clear_head`): [`crate::World`]'s cure takes one of these.
    #[serde(default)]
    pub cured_by: Vec<String>,
    /// Said when the player comes to suffer it: "You are bleeding."
    pub start: Option<String>,
    /// Said when it leaves the player: "The bleeding stops."
    pub end: Option<String>,
    /// What a creature the player sees does when it kills it: "bleeds to death" ("The giant rat
    /// bleeds to death."); `None`: it dies.
    pub dies: Option<String>,
    /// The death screen's line when it kills the player: "Bled to death".
    pub death: Option<String>,
    /// What the player is told as each degree is reached (Stiffening's "Your skin greys and
    /// hardens."): the line for degree `n` is `stages[n - 1]`, the first its `start`. Empty: only
    /// `start` is said.
    #[serde(default)]
    pub stages: Vec<String>,
    /// Its bearer dies as it reaches its `max` (Stiffening, to stone; `World::afflict`'s degree
    /// step): of it, by whoever gave the last degree.
    #[serde(default)]
    pub kills_at_max: bool,
    /// A creature it kills leaves no corpse but a statue holding what it carried (Stiffening's;
    /// `world/creatures/statue.rs`). Only with `kills_at_max`.
    #[serde(default)]
    pub statue: bool,
    /// What makes it a hold (Held), if it is one.
    pub hold: Option<Hold>,
    /// Bonds (`escape` in data): the difficulty of the struggle a blocked action is instead
    /// (`world/health/hold.rs`). A status with a `hold` counts as bonds too, with its grip.
    pub escape: Option<i32>,
    /// How the Heal skill treats it, if it can (bleeding, poison).
    pub treat: Option<Treat>,
    /// The light its bearer sheds while it lasts (Lit, the Light spell's), if any.
    pub light: Option<Ref<LightPreset>>,
    /// A step or a fall into water ends it (Burning).
    #[serde(default)]
    pub quenched: bool,
    /// What its bearer, the player, feels about them while it lasts (Quick-sensed).
    pub senses: Option<Senses>,
    /// What a melee blow that lands on its sufferer does to the striker, as a spell of its kind
    /// would, the type's rule and all (Fire cloak's; `combat/strike_back.rs`).
    pub retaliates: Option<Rider>,
    /// What its sufferer's melee blows do besides, a rider as a worn `elemental` affix's: no
    /// spell, so no type's rule (Brand's; [`crate::status::Effects::blows`]).
    pub blows: Option<Rider>,
    /// The eyes it lends while it lasts (a potion's Owl-eyed): an index into
    /// [`super::Content::vision_profiles`], bettering its sufferer's eyes part by part as a
    /// unique item's Vision power does (`Actor::eyes`).
    pub vision: Option<Ref<VisionProfile>>,
    /// What it makes its sufferer resist while it lasts, in percent per damage type (a potion's
    /// Fire-proof: `{ fire = 50 }`), counted with what it wears (`Actor::resistances`).
    #[serde(default, deserialize_with = "by_kind")]
    pub resist: Vec<(DamageTypeId, i32)>,
    /// How a creature's rider of it is resisted when the rider names no check.
    pub rider_check: Option<RiderCheck>,
    /// The body it gives its bearer while it lasts (a creature type's id;
    /// `world/health/form.rs`), checked once the creatures are known (`content/form.rs`).
    #[serde(
        default,
        deserialize_with = "super::table::Ref::<super::CreatureDef>::maybe"
    )]
    pub form: Option<super::CreatureId>,
}

super::table::record!(StatusDef: StatusId = "status");

impl StatusDef {
    /// Whether it slows, stops, holds, frightens, or changes its sufferer, or lets their guard
    /// down: what an unyielding type is immune to ([`super::Trait::Unyielding`]).
    pub fn hinders(&self) -> bool {
        self.cost > 100
            || self.attack_cost > 100
            || !self.blocks.is_empty()
            || self.hold.is_some()
            || self.form.is_some()
            || self.sleeps
            || self.flees
            || self.flat_footed
    }

    /// What it does to each score at `severity` (nothing below its penalty's `from`).
    pub fn penalty_at(&self, severity: u16) -> Option<&PerStat<i8>> {
        self.penalty
            .as_ref()
            .filter(|p| severity >= p.from)
            .map(|p| &p.by)
    }

    /// How many times its penalty counts at `severity`: the severity for one that counts per
    /// degree (a potion's boost), else once.
    pub fn penalty_times(&self, severity: u16) -> i32 {
        match &self.penalty {
            Some(p) if p.per_degree => i32::from(severity),
            _ => 1,
        }
    }
}

/// Parses one file's `text` as the status table, after a `[healing]` of its own, naming the
/// built-in damage types, lights, and vision profiles (tests).
#[cfg(test)]
pub(super) fn parse(file: &str, text: &str) -> Result<(Healing, Table<StatusDef>), ContentError> {
    let healing = "[healing]\nresting = 200\nmana_resting = 200\n";
    let content = crate::test_support::builtin();
    super::table::scope(|| {
        use super::table::tests::named;
        named(content.damage_types());
        named(content.light_presets());
        named(content.vision_profiles());
        let files = vec![
            Parsed::new("data/status.toml", healing)?,
            Parsed::new(file, text)?,
        ];
        let mut list = Table::default();
        list.name_rows(&files, "status")?;
        parse_table(files, list)
    })
}

/// Parses the status table (`data/status.toml`, the healing rules, then a file per status in
/// `data/status/`; `ContentFiles::table`): the healing rules and the statuses in the table's
/// order. `[healing]` is set in exactly one file.
pub(super) fn parse_table(
    files: Vec<Parsed>,
    mut list: Table<StatusDef>,
) -> Result<(Healing, Table<StatusDef>), ContentError> {
    let mut healing: Option<(&str, Healing)> = None;
    for table in files {
        let file = table.path;
        let err = |m: String| ContentError::new(file, m);
        let parsed: StatusFile = table.read()?;
        if let Some(h) = parsed.healing {
            if let Some((first, _)) = healing {
                return Err(err(format!("`[healing]` is set in {first} too")));
            }
            healing = Some((file, h));
        }
        for mut def in parsed.status {
            check(&mut def).map_err(|m| err(format!("status `{}`: {m}", def.id)))?;
            list.fill([def]);
        }
    }
    check_follows(&list)?;
    let Some((_, healing)) = healing else {
        return Err(ContentError::new(
            "data/status.toml",
            "missing field `healing`",
        ));
    };
    Ok((healing, list))
}

/// Percents per damage type written by name (`{ fire = 50 }`), in id order.
pub(super) fn by_kind<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Vec<(DamageTypeId, i32)>, D::Error> {
    let map = BTreeMap::<Ref<DamageTypeDef>, i32>::deserialize(d)?;
    Ok(map.into_iter().map(|(kind, n)| (kind.id(), n)).collect())
}

/// No `follows` chain leads back to where it began.
fn check_follows(list: &Table<StatusDef>) -> Result<(), ContentError> {
    for (id, def) in list.ids() {
        let mut next = def.follows;
        // A chain that loops without coming back here is found from one of its own.
        for _ in 0..list.len() {
            let Some(status) = next else {
                break;
            };
            if status.id() == id {
                let m = format!("status `{}`: follows: it leads back to itself", def.id);
                return Err(ContentError::new(list.file(id), m));
            }
            next = list.at(status.id()).follows;
        }
    }
    Ok(())
}

/// What serde cannot say about a status; its `start` defaults to its first stage.
fn check(def: &mut StatusDef) -> Result<(), String> {
    // Degrees run 1 to `max`; one that kills at its max is lived through to `max - 1`.
    if def.max == 0 {
        return Err("max must be at least 1".into());
    }
    // A tick or an easing every 0 seconds would never let time pass.
    if def.tick == Some(0) || def.eases == Some(0) {
        return Err("`tick` and `eases` are seconds and must be at least 1".into());
    }
    if def.damage > 0 && def.tick.is_none() {
        return Err("`damage` needs a `tick`".into());
    }
    if def.mana_damage > 0 && def.tick.is_none() {
        return Err("`mana_damage` needs a `tick`".into());
    }
    if def.harm_gives > 0 && def.damage_type.is_none() {
        return Err("harm_gives: needs a `damage_type`".into());
    }
    if def.harm_gives > def.max {
        return Err(format!("harm_gives: at most {} (max)", def.max));
    }
    // One from past the status's max would never count.
    if let Some(p) = def.penalty
        && p.from > def.max
    {
        return Err(format!("penalty: from must be at most {} (max)", def.max));
    }
    // A price of 0 percent would let its sufferer act without end in no time.
    if def.cost == 0 || def.attack_cost == 0 {
        return Err("`cost` and `attack_cost` are percents above 0".into());
    }
    if def.per_action && (def.eases.is_some() || def.tick.is_some()) {
        return Err("per_action: it eases by actions, so no `eases` and no `tick`".into());
    }
    if def.player_turns > 0 && !def.sleeps {
        return Err("player_turns: only a status that `sleeps` has them".into());
    }
    def.denies = super::spell_component::checked(std::mem::take(&mut def.denies), "denies", false)?;
    if let Some(hold) = &def.hold {
        check_hold(hold)?;
    }
    check_escape(
        def.escape,
        def.hold.is_some(),
        def.blocks.is_empty() && def.cost <= 100,
    )?;
    // Stages: a line per degree, the first the start; one that kills at its max has none for it.
    let lived = def.max - u16::from(def.kills_at_max);
    if !def.stages.is_empty() {
        if def.start.is_some() {
            return Err(
                "stages: the first stage is the `start` line; give one or the other".into(),
            );
        }
        // A line past the degrees it is lived through would never be said.
        if def.stages.len() > usize::from(lived) {
            return Err(format!(
                "stages: at most {lived} lines (one a degree it is lived through)"
            ));
        }
    }
    if let Some(r) = &def.rider_check
        && (!(1..=40).contains(&r.difficulty) || r.levels == 0)
    {
        return Err("rider_check: `difficulty` 1 to 40 and `levels` at least 1".into());
    }
    if def.statue && !def.kills_at_max {
        return Err("statue: only a status that `kills_at_max` leaves a statue".into());
    }
    def.start = def.start.take().or_else(|| def.stages.first().cloned());
    Ok(())
}

/// Checks a hold: its turns are drawn as degrees, so they never roll below 1.
fn check_hold(hold: &Hold) -> Result<(), String> {
    if hold.turns.min() < 1 {
        return Err("hold: turns must roll 1 or more".into());
    }
    Ok(())
}

/// Checks `escape`: on no hold (its grip is its difficulty), on a status that blocks something or
/// slows every action (not `idle`), since only such a one is struggled against.
fn check_escape(escape: Option<i32>, hold: bool, idle: bool) -> Result<(), String> {
    if escape.is_none() {
        return Ok(());
    }
    if hold {
        return Err("escape: a hold's grip is its difficulty".into());
    }
    if idle {
        return Err("escape: the status must block an action or slow every action".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLEEDING: &str = "[[status]]\nid = \"bleeding\"\nname = \"Bleeding\"\nmax = 5\n\
                            tick = 40\ndamage = 1\neases = 60\nregen = 0\n";

    #[test]
    fn statuses_parse_with_defaults() {
        let text = format!(
            "{BLEEDING}wound = {{ big_hit = 1, critical = 2 }}\n\
             cured_by = [\"clear_head\"]\n\
             [[status]]\nid = \"poisoned\"\nname = \"Poisoned\"\nmax = 10\nstacking = \"refresh\"\n\
             penalty = {{ from = 4, strength = -1, dexterity = -1 }}\n"
        );
        let (_, list) = parse("status.toml", &text).expect("valid");
        assert_eq!(list.len(), 2);
        let (bleeding, poison) = (&list[0], &list[1]);
        assert_eq!(bleeding.stacking, Stacking::Add, "the default");
        assert_eq!(
            (bleeding.tick, bleeding.eases, bleeding.regen),
            (Some(40), Some(60), 0)
        );
        let wound = bleeding.wound.as_ref();
        assert_eq!(wound.map(|w| w.degrees(true, true)), Some(2));
        assert_eq!(wound.map(|w| w.degrees(false, true)), Some(1));
        assert_eq!(wound.map(|w| w.degrees(false, false)), Some(0));
        assert_eq!(bleeding.cured_by, ["clear_head"]);
        assert_eq!(poison.stacking, Stacking::Refresh);
        assert_eq!((poison.regen, poison.tick, poison.damage), (100, None, 0));
        assert_eq!(poison.penalty_at(3), None);
        let at_4 = poison.penalty_at(4).expect("from 4 on");
        assert_eq!(
            (
                at_4[Stat::Strength],
                at_4[Stat::Dexterity],
                at_4[Stat::Toughness]
            ),
            (-1, -1, 0)
        );
    }

    #[test]
    fn bad_statuses_are_refused() {
        for (text, why) in [
            (
                format!("{BLEEDING}{BLEEDING}"),
                "duplicate status id `bleeding`",
            ),
            (
                BLEEDING.replace("max = 5", "max = 0"),
                "max must be at least 1",
            ),
            (
                BLEEDING.replace("tick = 40", "tick = 0"),
                "must be at least 1",
            ),
            (
                BLEEDING.replace("tick = 40\n", ""),
                "`damage` needs a `tick`",
            ),
            (
                format!("{BLEEDING}penalty = {{ from = 6, strength = -1 }}\n"),
                "from must be at most 5",
            ),
            (
                format!("{BLEEDING}penalty = {{ from = 1, luck = -1 }}\n"),
                "unknown stat `luck`",
            ),
            (
                format!("{BLEEDING}stacking = \"stack\"\n"),
                "unknown variant `stack`",
            ),
            (format!("{BLEEDING}colour = 1\n"), "unknown field `colour`"),
            (
                format!("{BLEEDING}harm_gives = 1\n"),
                "harm_gives: needs a `damage_type`",
            ),
            (
                format!("{BLEEDING}damage_type = \"poison\"\nharm_gives = 6\n"),
                "harm_gives: at most 5 (max)",
            ),
        ] {
            let e = parse("status.toml", &text).unwrap_err();
            assert!(e.message.contains(why), "{why}: {}", e.message);
        }
    }

    const RAGING: &str = "[[status]]\nid = \"raging\"\nname = \"Raging\"\nmax = 1\neases = 300\n\
                          penalty = { from = 1, strength = 2, intelligence = -2 }\n\
                          combat = { to_hit = 1, dodge = -2 }\ncost = 150\n\
                          blocks = [\"read\", \"cast\"]\nfollows = \"exhausted\"\n";
    const EXHAUSTED: &str =
        "[[status]]\nid = \"exhausted\"\nname = \"Exhausted\"\nmax = 1\neases = 600\n";

    #[test]
    fn buffs_and_cooldowns_parse() {
        // Raging follows into a status further down the file.
        let text = format!("{BLEEDING}{RAGING}{EXHAUSTED}");
        let (_, list) = parse("status.toml", &text).expect("valid");
        let (bleeding, raging, exhausted) = (&list[0], &list[1], &list[2]);
        // Left out: nothing.
        assert!(bleeding.combat.is_none());
        assert_eq!(
            (bleeding.cost, bleeding.blocks.len(), bleeding.follows),
            (100, 0, None)
        );
        assert_eq!(
            raging.combat,
            CombatBonus {
                to_hit: 1,
                damage: 0,
                dodge: -2,
                parry: 0,
                shield: 0,
                deflection: 0
            }
        );
        assert_eq!(raging.cost, 150);
        assert_eq!(raging.blocks, [ActionKind::Read, ActionKind::Cast]);
        assert_eq!(raging.follows.map(|r| r.id()), Some(StatusId(2)));
        // A penalty may raise a stat.
        let by = raging.penalty_at(1).expect("from 1");
        assert_eq!((by[Stat::Strength], by[Stat::Intelligence]), (2, -2));
        // A cooldown: it eases away, and ticks never.
        assert_eq!((exhausted.eases, exhausted.tick), (Some(600), None));
    }

    #[test]
    fn bad_buffs_are_refused() {
        let raging = |from: &str, to: &str| format!("{}{EXHAUSTED}", RAGING.replace(from, to));
        for (text, why) in [
            (raging("dodge = -2", "luck = 1"), "unknown field `luck`"),
            (raging("\"cast\"", "\"sleep\""), "unknown action `sleep`"),
            (raging("\"exhausted\"", "\"calm\""), "unknown status `calm`"),
            (
                raging("\"exhausted\"", "\"raging\""),
                "status `raging`: follows: it leads back to itself",
            ),
            (
                format!("{RAGING}{EXHAUSTED}follows = \"raging\"\n"),
                "status `raging`: follows: it leads back to itself",
            ),
        ] {
            let e = parse("status.toml", &text).unwrap_err();
            assert!(e.message.contains(why), "{why}: {}", e.message);
        }
        // One that is cured ends too, so something may follow it.
        let cured = raging("eases = 300\n", "cured_by = [\"calm\"]\n");
        assert!(parse("status.toml", &cured).is_ok());
    }

    fn status(content: &super::super::Content, id: &str) -> StatusId {
        content.status_id(id).expect(id)
    }

    #[test]
    fn on_hit_entries_name_a_status_within_its_max_or_a_disease() {
        let c = crate::test_support::builtin();
        let (poisoned, fever) = (
            status(&c, "poisoned"),
            c.disease_id("red_ache").expect("ache"),
        );
        let spec =
            |status: Option<StatusId>, disease: Option<DiseaseId>, chance, severity| OnHitSpec {
                status: status.map(Ref::of),
                disease: disease.map(Ref::of),
                chance,
                severity,
                ..OnHitSpec::default()
            };
        assert_eq!(
            spec(Some(poisoned), None, 10, Some(2)).resolve(&c),
            Ok(OnHit {
                what: Affliction::Status {
                    status: poisoned,
                    severity: 2,
                    check: None,
                },
                chance: 10,
            })
        );
        assert_eq!(
            spec(None, Some(fever), 25, None).resolve(&c),
            Ok(OnHit {
                what: Affliction::Disease(fever),
                chance: 25,
            })
        );
        for (bad, why) in [
            (
                spec(c.disease_status, None, 10, Some(2)),
                "comes of a disease",
            ),
            (spec(Some(poisoned), None, 10, None), "needs a `severity`"),
            (spec(None, Some(fever), 10, Some(1)), "has no `severity`"),
            (spec(None, None, 10, None), "name either"),
            (
                spec(Some(poisoned), Some(fever), 10, Some(1)),
                "name either",
            ),
        ] {
            let e = bad.resolve(&c).unwrap_err();
            assert!(e.contains(why), "{why}: {e}");
        }
    }

    #[test]
    fn on_hit_holds_take_a_grip_and_no_severity() {
        let c = crate::test_support::builtin();
        let held = status(&c, "held");
        let hold = |difficulty, severity| OnHitSpec {
            status: Some(Ref::of(held)),
            chance: 10,
            difficulty,
            severity,
            ..OnHitSpec::default()
        };
        assert_eq!(
            hold(Some(15), None).resolve(&c).map(|o| o.what),
            Ok(Affliction::Hold {
                status: held,
                difficulty: Some(15),
                damage: None,
                check: None,
            })
        );
        assert_eq!(
            hold(None, None).resolve(&c).map(|o| o.what),
            Ok(Affliction::Hold {
                status: held,
                difficulty: None,
                damage: None,
                check: None,
            })
        );
        // A hold's own harm a tick (the rug of smothering's engulfing).
        let gentle = OnHitSpec {
            damage: Some(1),
            ..hold(None, None)
        };
        assert_eq!(
            gentle.resolve(&c).map(|o| o.what),
            Ok(Affliction::Hold {
                status: held,
                difficulty: None,
                damage: Some(1),
                check: None,
            })
        );
        let gripping_poison = OnHitSpec {
            status: Some(Ref::of(status(&c, "poisoned"))),
            severity: Some(1),
            ..hold(Some(15), None)
        };
        let harmful_poison = OnHitSpec {
            difficulty: None,
            damage: Some(1),
            ..gripping_poison.clone()
        };
        for (bad, why) in [
            (hold(None, Some(1)), "a hold has no `severity`"),
            (gripping_poison, "`check` and `difficulty` go together"),
            (harmful_poison, "`damage` belongs to a hold"),
        ] {
            let e = bad.resolve(&c).unwrap_err();
            assert!(e.contains(why), "{why}: {e}");
        }
    }

    #[test]
    fn a_hold_draws_its_turns() {
        let held = |max: u16| {
            format!(
                "[[status]]\nid = \"held\"\nname = \"Held\"\nmax = {max}\n\
                 stacking = \"highest\"\neases = 6\nblocks = [\"step\"]\n\
                 hold = {{ difficulty = 13, turns = \"3d4\" }}\n"
            )
        };
        let (_, list) = parse("status.toml", &held(12)).expect("valid");
        let hold = list[0].hold.expect("a hold");
        assert_eq!((hold.check, hold.difficulty), (Stat::Strength, 13));
        assert_eq!((hold.turns.min(), hold.turns.max()), (3, 12));
        let text = held(12).replace("3d4", "1d4-1");
        let e = parse("status.toml", &text).unwrap_err();
        assert!(
            e.message.contains("turns must roll 1 or more"),
            "{}",
            e.message
        );
    }

    #[test]
    fn on_hit_drains_name_a_stat_or_random_with_points_and_a_difficulty() {
        let c = crate::test_support::builtin();
        let drain = |stat: &str, points, check, difficulty| OnHitSpec {
            drain: Some(stat.to_string()),
            chance: 100,
            points,
            check,
            difficulty,
            ..OnHitSpec::default()
        };
        assert_eq!(
            drain("strength", None, None, Some(14)).resolve(&c),
            Ok(OnHit {
                what: Affliction::Drain(Drain {
                    stat: Some(Stat::Strength),
                    points: 1,
                    check: Stat::Willpower,
                    difficulty: 14,
                }),
                chance: 100,
            })
        );
        let random = drain("random", Some(2), Some(Stat::Toughness), Some(12));
        assert_eq!(
            random.resolve(&c).map(|o| o.what),
            Ok(Affliction::Drain(Drain {
                stat: None,
                points: 2,
                check: Stat::Toughness,
                difficulty: 12,
            }))
        );
        let with_status = OnHitSpec {
            status: Some(Ref::of(status(&c, "poisoned"))),
            ..drain("strength", None, None, Some(14))
        };
        let lone_points = OnHitSpec {
            status: Some(Ref::of(status(&c, "poisoned"))),
            severity: Some(1),
            chance: 10,
            points: Some(1),
            ..OnHitSpec::default()
        };
        for (bad, why) in [
            (drain("luck", None, None, Some(14)), "unknown stat `luck`"),
            (drain("strength", None, None, None), "needs a `difficulty`"),
            (with_status, "names no `status`"),
            (lone_points, "belong to a `drain`"),
        ] {
            let e = bad.resolve(&c).unwrap_err();
            assert!(e.contains(why), "{why}: {e}");
        }
    }

    #[test]
    fn mana_paces_and_drains_parse() {
        let text = format!("{BLEEDING}mana_regen = 50\nmana_damage = 2\n");
        let (_, list) = parse("status.toml", &text).expect("valid");
        assert_eq!((list[0].mana_regen, list[0].mana_damage), (50, 2));
        let (_, list) = parse("status.toml", BLEEDING).expect("valid");
        assert_eq!(
            (list[0].mana_regen, list[0].mana_damage),
            (100, 0),
            "the defaults"
        );
        let text = format!(
            "{}mana_damage = 1\n",
            BLEEDING.replace("tick = 40\ndamage = 1\n", "")
        );
        let e = parse("status.toml", &text).unwrap_err();
        assert!(
            e.message.contains("`mana_damage` needs a `tick`"),
            "{}",
            e.message
        );
    }

    #[test]
    fn eyes_and_resistances_name_what_exists() {
        let content = crate::test_support::builtin();
        let status = |extra: &str| {
            format!("[[status]]\nid = \"x\"\nname = \"X\"\nmax = 2\neases = 60\n{extra}\n")
        };
        let text = status("vision = \"darkvision\"\nresist = { fire = 50 }");
        let (_, list) = parse("status.toml", &text).expect("valid");
        assert_eq!(
            list[0].vision.map(|r| r.id()),
            content.vision_index("darkvision")
        );
        let fire = content.damage_type_id("fire").expect("fire");
        assert_eq!(list[0].resist, vec![(fire, 50)]);
        for (extra, why) in [
            ("vision = \"eagle\"", "unknown vision profile `eagle`"),
            (
                "resist = { brimstone = 50 }",
                "unknown damage type `brimstone`",
            ),
        ] {
            let text = status(extra);
            let e = parse("status.toml", &text).unwrap_err();
            assert!(e.message.contains(why), "{why}: {}", e.message);
        }
    }

    #[test]
    fn a_raise_per_degree_counts_once_a_degree() {
        let text = "[[status]]\nid = \"fortified\"\nname = \"Fortified\"\nmax = 2\n\
                    eases = 600\npenalty = { from = 1, strength = 2, per_degree = true }\n";
        let (_, list) = parse("status.toml", text).expect("valid");
        assert_eq!(list[0].penalty_times(1), 1);
        assert_eq!(list[0].penalty_times(2), 2);
        let blessed = "[[status]]\nid = \"b\"\nname = \"B\"\nmax = 3\n\
                       penalty = { from = 1, willpower = 1 }\n";
        let (_, list) = parse("status.toml", blessed).expect("ok");
        assert_eq!(list[0].penalty_times(3), 1, "once whatever the severity");
    }
}
