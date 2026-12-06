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
//! Without the file there are no status effects, and resting heals at the default rate
//! ([`Healing::default`]).

use super::action::ActionKind;
use super::disease::DiseaseId;
use super::{ContentError, DamageTypeId, LightId};
use crate::damage::Rider;
use crate::dice::Dice;
use crate::stats::{PerStat, Stat};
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
/// (`rider_check` in data, #2581): a check of `check` against `difficulty` plus a point for every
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
struct WoundSpec {
    #[serde(default)]
    big_hit: u16,
    #[serde(default)]
    critical: u16,
    #[serde(default)]
    from: Vec<String>,
}

/// Which blows cause a status, and how many degrees of it: a big hit
/// or a confirmed critical, of one of `kinds` (every kind when none are named).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Wound {
    pub big_hit: u16,
    pub critical: u16,
    /// The kinds of damage that wound this way; empty: every kind.
    pub kinds: Vec<DamageTypeId>,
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
            Some(k) if !self.kinds.is_empty() => self.kinds.contains(&k),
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
/// check of their own take their status's `rider_check` at the creature's `level` (#2581); one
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
    pub status: Option<String>,
    pub disease: Option<String>,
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
    /// Resolves its status by id (to the status, its `max`, and whether it is a hold; `None`:
    /// unknown, or one only a disease causes) or its disease, and checks the chance and the
    /// severity (a hold has none; only a hold has a `difficulty`).
    pub(super) fn resolve(
        &self,
        status: impl Fn(&str) -> Option<(StatusId, u16, bool)>,
        disease: impl Fn(&str) -> Option<DiseaseId>,
    ) -> Result<OnHit, String> {
        let name = (self.status.as_ref().or(self.disease.as_ref())).or(self.drain.as_ref());
        let name = name.map_or("", String::as_str);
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
        let hold = (self.status.as_deref())
            .and_then(&status)
            .filter(|&(_, _, hold)| hold);
        if let Some((found, _, _)) = hold {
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
        let what = match (&self.status, &self.disease, self.severity) {
            (Some(id), None, Some(severity)) => {
                let (found, _, _) =
                    status(id).ok_or_else(|| format!("on_hit: unknown status `{id}`"))?;
                Affliction::Status {
                    status: found,
                    severity,
                    check,
                }
            }
            (Some(id), None, None) => {
                return Err(format!("on_hit `{id}`: a status needs a `severity`"));
            }
            (None, Some(id), None) => Affliction::Disease(
                disease(id).ok_or_else(|| format!("on_hit: unknown disease `{id}`"))?,
            ),
            (None, Some(id), Some(_)) => {
                return Err(format!(
                    "on_hit `{id}`: a disease has no `severity` (it is caught or resisted)"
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
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Healing {
    /// How fast hit points come back while the player rests, in percent of normal.
    pub resting: u16,
    /// How fast mana comes back while the player rests, in percent of normal (default 200).
    #[serde(default = "twice")]
    pub mana_resting: u16,
}

fn twice() -> u16 {
    200
}

impl Default for Healing {
    /// Resting heals, and brings mana back, twice as fast.
    fn default() -> Self {
        Self {
            resting: 200,
            mana_resting: 200,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StatusFile {
    healing: Option<Healing>,
    #[serde(default)]
    status: Vec<StatusSpec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StatusSpec {
    id: String,
    name: String,
    seen: Option<String>,
    #[serde(default)]
    stacking: Stacking,
    max: u16,
    tick: Option<u32>,
    #[serde(default)]
    damage: u16,
    eases: Option<u32>,
    #[serde(default = "normal_regen")]
    regen: u16,
    #[serde(default = "normal_regen")]
    mana_regen: u16,
    #[serde(default)]
    mana_damage: u16,
    penalty: Option<PenaltySpec>,
    #[serde(default)]
    combat: CombatBonus,
    #[serde(default = "normal_cost")]
    cost: u32,
    #[serde(default = "normal_cost")]
    attack_cost: u32,
    #[serde(default)]
    blocks: Vec<String>,
    #[serde(default)]
    denies: Vec<super::Component>,
    #[serde(default)]
    flees: bool,
    #[serde(default)]
    sleeps: bool,
    #[serde(default)]
    player_turns: u8,
    #[serde(default)]
    hides: bool,
    #[serde(default)]
    unseen: bool,
    #[serde(default)]
    sees_unseen: bool,
    #[serde(default)]
    flat_footed: bool,
    #[serde(default)]
    auto_critical: bool,
    #[serde(default)]
    per_action: bool,
    follows: Option<String>,
    wound: Option<WoundSpec>,
    /// The kind of damage it is (poison): a target immune to it never suffers it, and a
    /// resistance shrinks every dose.
    damage_type: Option<String>,
    #[serde(default)]
    cured_by: Vec<String>,
    start: Option<String>,
    end: Option<String>,
    dies: Option<String>,
    death: Option<String>,
    #[serde(default)]
    stages: Vec<String>,
    #[serde(default)]
    kills_at_max: bool,
    #[serde(default)]
    statue: bool,
    hold: Option<Hold>,
    escape: Option<i32>,
    treat: Option<Treat>,
    light: Option<String>,
    #[serde(default)]
    quenched: bool,
    senses: Option<Senses>,
    retaliates: Option<RiderSpec>,
    blows: Option<RiderSpec>,
    #[serde(default)]
    wades_free: bool,
    #[serde(default)]
    ice_holds: bool,
    vision: Option<String>,
    #[serde(default)]
    resist: BTreeMap<String, i32>,
    rider_check: Option<RiderCheck>,
    form: Option<String>,
}

/// Dice of a damage type, as a status's `retaliates` and `blows` write them: `{ damage = "1d6",
/// damage_type = "fire" }`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RiderSpec {
    damage: Dice,
    damage_type: String,
}

fn normal_regen() -> u16 {
    100
}

fn normal_cost() -> u32 {
    100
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

/// A status effect, in file order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatusDef {
    pub id: String,
    /// As the status bar and the character screen show it: `Bleeding`.
    pub name: String,
    /// How look mode names it on a creature the player sees (`bleeding`); `None`: it does not
    /// show on others.
    pub seen: Option<String>,
    pub stacking: Stacking,
    /// The most degrees of severity it reaches.
    pub max: u16,
    /// Seconds of game time per tick at one degree of severity; at `n` degrees it ticks `n`
    /// times as often. `None`: it does not tick.
    pub tick: Option<u32>,
    /// Hit points each tick costs.
    pub damage: u16,
    /// Seconds of game time for it to ease by one degree; at none it is gone. `None`: it lasts
    /// until cured.
    pub eases: Option<u32>,
    /// How fast hit points come back while it lasts, in percent of normal: 0 not at all, 100 as
    /// usual. With several statuses the slowest counts.
    pub regen: u16,
    /// How fast mana comes back while it lasts, in percent of normal, the same
    /// way.
    pub mana_regen: u16,
    /// Mana each tick drains: none below 0, and never a death.
    pub mana_damage: u16,
    pub penalty: Option<Penalty>,
    /// What it adds to the actor's fighting while it lasts.
    pub combat: CombatBonus,
    /// What every action costs the actor while it lasts, in percent of its price (above 0):
    /// 150 half again as much (Slowed), 100 as usual, 75 hastened. Only a spell's buff on its
    /// caster, the player, and Sic 'em's Savage on their companion may hasten (`spell_def`
    /// refuses a hex's or a damage spell's that would), so the quickest step of a creature that
    /// disturbs a rest is what it always was (a rest's batching counts on it,
    /// `World::out_of_view_for`; an ally never disturbs one).
    pub cost: u32,
    /// What every attack costs the actor while it lasts, in percent of its price, on top of
    /// `cost` (above 0; Walled: 125). Several multiply.
    pub attack_cost: u32,
    /// The actions refused while it lasts, by their kind (`read`: a raging berserker cannot
    /// read); an ability that costs one of them cannot be used.
    pub blocks: Vec<ActionKind>,
    /// The spell components refused while it lasts (Silenced: `verbal`): a spell needing one of
    /// them cannot be cast, the player's or a creature's (`spell_component.rs`); `blocks =
    /// ["cast"]` refuses every spell.
    pub denies: Vec<super::Component>,
    /// A creature suffering it runs from the one who gave it, or from the nearest foe it sees,
    /// instead of fighting, while a step takes it farther away (Frightened; Hound's bay).
    pub flees: bool,
    /// A creature suffering it sleeps (Asleep, a teeming den's): it
    /// takes no turn and is unaware of everyone until noise, a blow, or a cry wakes it, which
    /// ends the status (`world/creatures/den.rs`).
    pub sleeps: bool,
    /// With `sleeps`: the turns the player sleeps on through the action they take asleep, each
    /// the price of a wait, before they wake; a blow wakes them at once (`World::doze`, #2674).
    /// 0 (the default): that action wakes them.
    pub player_turns: u8,
    /// A creature suffering it hides as something else (Disguised, a mimic's): it takes no turn, is
    /// unaware of everyone, no creature sets on it, and the perception snapshot shows a shut chest
    /// in its place, never it (`world/creatures/mimic.rs`). Nothing ends it but being found out.
    pub hides: bool,
    /// Its sufferer is unseen by the player whatever the light (Invisible; docs/dev/creatures.md
    /// "The unseen"): perception leaves it out of the snapshot, and it sheds no light of its own.
    pub unseen: bool,
    /// Its bearer, the player, sees the unseen and the shadowy while it lasts (Seeing).
    pub sees_unseen: bool,
    /// Its sufferer is flat-footed while it lasts (Stunned): its Dexterity and Dodge
    /// count nothing toward its Defence, it makes no free blow out of its turn, and an attack
    /// on it is a sneak attack (`world/combat/surprise.rs`).
    pub flat_footed: bool,
    /// Its sufferer's blows that hit are criticals without the confirmation roll, and each such
    /// hit spends a degree (Savage, Sic 'em's; `world/allies/sic.rs`).
    pub auto_critical: bool,
    /// It eases a degree with each action its sufferer takes, instead of with time (Staggered,
    /// Pinned, Light-footed; the combat progression design §6): at one degree it is the next
    /// action's, which is priced with it. One given during an action is not eased by that
    /// action (`World::spend_actions`).
    pub per_action: bool,
    /// The status that begins (at one degree) as this one ends, worn off or cured: Raging is
    /// followed by Exhausted. A chain never leads back to where it began.
    pub follows: Option<StatusId>,
    /// The blows that cause it, if any.
    pub wound: Option<Wound>,
    /// The kind of damage it is (poison): a resistance to it shrinks
    /// every dose, immunity refuses it. `None`: nothing resists it (bleeding).
    pub damage_type: Option<DamageTypeId>,
    /// The means that cure it (`bandage`): [`crate::World`]'s cure takes one of these.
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
    pub stages: Vec<String>,
    /// Its bearer dies as it reaches its `max` (Stiffening, to stone; `World::afflict`'s degree
    /// step): of it, by whoever gave the last degree.
    pub kills_at_max: bool,
    /// A creature it kills leaves no corpse but a statue holding what it carried (Stiffening's;
    /// `world/creatures/statue.rs`). Only with `kills_at_max`.
    pub statue: bool,
    /// What makes it a hold (Held), if it is one.
    pub hold: Option<Hold>,
    /// Bonds (`escape` in data): the difficulty of the struggle a blocked action is instead
    /// (`world/health/hold.rs`). A status with a `hold` counts as bonds too, with its grip.
    pub escape: Option<i32>,
    /// How the Heal skill treats it, if it can (bleeding, poison).
    pub treat: Option<Treat>,
    /// The light its bearer sheds while it lasts (Lit, the Light spell's), if any.
    pub light: Option<LightId>,
    /// A step or a fall into water ends it (Burning).
    pub quenched: bool,
    /// What its bearer, the player, feels about them while it lasts (Quick-sensed).
    pub senses: Option<Senses>,
    /// What a melee blow that lands on its sufferer does to the striker, as a spell of its kind
    /// would, the type's rule and all (Fire cloak's; `World::retaliate`).
    pub retaliates: Option<Rider>,
    /// What its sufferer's melee blows do besides, a rider as a worn `elemental` affix's: no
    /// spell, so no type's rule (Brand's; [`crate::status::Effects::blows`]).
    pub blows: Option<Rider>,
    /// Its sufferer wades as if on dry land (Water walking's; `Actor::wades_free`).
    pub wades_free: bool,
    /// Ice never gives way under its sufferer, however thin, and a burst that would melt or
    /// shatter it leaves the ice it stands on (Water walking's; `Actor::ice_holds`).
    pub ice_holds: bool,
    /// The eyes it lends while it lasts (a potion's Owl-eyed): an index into
    /// [`super::Content::vision_profiles`], bettering its sufferer's eyes part by part as a
    /// unique item's Vision power does (`Actor::eyes`).
    pub vision: Option<usize>,
    /// What it makes its sufferer resist while it lasts, in percent per damage type (a potion's
    /// Fire-proof: `{ fire = 50 }`), counted with what it wears (`Actor::resistances`): gear-like,
    /// never immunity.
    pub resist: Vec<(DamageTypeId, i32)>,
    /// How a creature's rider of it is resisted when the rider names no check (#2581).
    pub rider_check: Option<RiderCheck>,
    /// The body it gives its bearer while it lasts (`form` in data, a creature type's id;
    /// `world/health/form.rs`): resolved once the creatures are known (`content/form.rs`).
    pub form: Option<super::CreatureId>,
    /// `form` as written, until it is resolved.
    pub form_spec: Option<String>,
}

impl StatusDef {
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

    /// Whether all it does is to mana (drains it, slows its return): nothing to one with no mana,
    /// so a room's status of this kind passes such a one by (`World::dwell`).
    pub fn touches_only_mana(&self) -> bool {
        (self.mana_damage > 0 || self.mana_regen != 100)
            && self.damage == 0
            && self.regen == 100
            && self.penalty.is_none()
            && self.combat == CombatBonus::default()
            && self.cost == 100
            && self.attack_cost == 100
            && self.blocks.is_empty()
            && self.denies.is_empty()
            && !self.flees
            && !self.sleeps
            && self.player_turns == 0
            && !self.hides
            && !self.unseen
            && !self.sees_unseen
            && !self.flat_footed
            && !self.auto_critical
            && !self.per_action
            && self.follows.is_none()
            && self.wound.is_none()
            && self.hold.is_none()
            && self.light.is_none()
            && self.retaliates.is_none()
            && self.blows.is_none()
            && !self.wades_free
            && !self.ice_holds
            && self.vision.is_none()
            && self.resist.is_empty()
            && self.form_spec.is_none()
    }
}

/// Parses one file's `text` as the whole status table (tests).
#[cfg(test)]
pub(super) fn parse(
    file: &str,
    text: &str,
    damage: impl Fn(&str) -> Option<DamageTypeId>,
    light: impl Fn(&str) -> Option<LightId>,
    vision: impl Fn(&str) -> Option<usize>,
) -> Result<(Healing, Vec<StatusDef>), ContentError> {
    parse_table([(file, text)], damage, light, vision)
}

/// Parses the status table (`data/status.toml`, the healing rules, then a file per status in
/// `data/status/`; `ContentFiles::table`): the healing rules and the statuses in the table's
/// order; `damage` resolves damage type ids (`damage_type`, a wound's `from`, `resist`), `light`
/// light ids (`light`), `vision` vision profiles (`vision`, to their index). `[healing]` is set in
/// at most one file.
pub(super) fn parse_table<'a>(
    files: impl IntoIterator<Item = (&'a str, &'a str)>,
    damage: impl Fn(&str) -> Option<DamageTypeId>,
    light: impl Fn(&str) -> Option<LightId>,
    vision: impl Fn(&str) -> Option<usize>,
) -> Result<(Healing, Vec<StatusDef>), ContentError> {
    let mut healing: Option<(&str, Healing)> = None;
    let mut list: Vec<StatusDef> = Vec::new();
    let mut paths: Vec<&str> = Vec::new();
    let mut follows = Vec::new();
    for (file, text) in files {
        let err = |m: String| ContentError::new(file, m);
        let parsed: StatusFile = toml::from_str(text).map_err(|e| err(e.to_string()))?;
        if let Some(h) = parsed.healing {
            if let Some((first, _)) = healing {
                return Err(err(format!("`[healing]` is set in {first} too")));
            }
            healing = Some((file, h));
        }
        for spec in parsed.status {
            let id = spec.id.clone();
            if let Some(at) = list.iter().position(|s| s.id == id) {
                return Err(super::duplicate_id("status", &id, file, paths[at]));
            }
            follows.push(spec.follows.clone());
            let def = resolve(spec, (&damage, &light, &vision))
                .map_err(|m| err(format!("status `{id}`: {m}")))?;
            list.push(def);
            paths.push(file);
        }
    }
    resolve_follows(&mut list, &follows)
        .map_err(|(i, m)| ContentError::new(paths.get(i).copied().unwrap_or("data/status/"), m))?;
    Ok((healing.map(|(_, h)| h).unwrap_or_default(), list))
}

/// Resolves each status's `follows` (`names`, in list order) to the status it names, which may
/// come later in the table; none may lead back to itself, at once or down a chain. An error
/// comes with the index of the status it is about.
fn resolve_follows(
    list: &mut [StatusDef],
    names: &[Option<String>],
) -> Result<(), (usize, String)> {
    for (i, name) in names.iter().enumerate() {
        let Some(name) = name else {
            continue;
        };
        let at = (list.iter().position(|s| s.id == *name)).ok_or_else(|| {
            let m = format!("status `{}`: follows: unknown status `{name}`", list[i].id);
            (i, m)
        })?;
        let id = u16::try_from(at).map_err(|_| (i, "too many statuses".to_string()))?;
        list[i].follows = Some(StatusId(id));
    }
    for (i, def) in list.iter().enumerate() {
        let mut next = def.follows;
        // A chain that loops without coming back here is found from one of its own.
        for _ in 0..list.len() {
            let Some(status) = next else {
                break;
            };
            if usize::from(status.0) == i {
                return Err((
                    i,
                    format!("status `{}`: follows: it leads back to itself", def.id),
                ));
            }
            next = list[usize::from(status.0)].follows;
        }
    }
    Ok(())
}

fn resolve(
    spec: StatusSpec,
    (damage, light, vision): (
        &impl Fn(&str) -> Option<DamageTypeId>,
        &impl Fn(&str) -> Option<LightId>,
        &impl Fn(&str) -> Option<usize>,
    ),
) -> Result<StatusDef, String> {
    if spec.id.is_empty() {
        return Err("`id` must not be empty".into());
    }
    // Degrees run 1 to `max`; one that kills at its max is lived through to `max - 1`.
    if spec.max == 0 {
        return Err("max must be at least 1".into());
    }
    // A tick or an easing every 0 seconds would never let time pass.
    if spec.tick == Some(0) || spec.eases == Some(0) {
        return Err("`tick` and `eases` are seconds and must be at least 1".into());
    }
    if spec.damage > 0 && spec.tick.is_none() {
        return Err("`damage` needs a `tick`".into());
    }
    if spec.mana_damage > 0 && spec.tick.is_none() {
        return Err("`mana_damage` needs a `tick`".into());
    }
    let penalty = spec.penalty.map(|p| penalty(p, spec.max)).transpose()?;
    // A price of 0 percent would let its sufferer act without end in no time.
    if spec.cost == 0 || spec.attack_cost == 0 {
        return Err("`cost` and `attack_cost` are percents above 0".into());
    }
    if spec.per_action && (spec.eases.is_some() || spec.tick.is_some()) {
        return Err("per_action: it eases by actions, so no `eases` and no `tick`".into());
    }
    if spec.player_turns > 0 && !spec.sleeps {
        return Err("player_turns: only a status that `sleeps` has them".into());
    }
    let blocks = blocks(&spec.blocks)?;
    let denies = super::spell_component::checked(spec.denies, "denies", false)?;
    let kind = |name: &str| damage(name).ok_or_else(|| format!("unknown damage type `{name}`"));
    let wound = match spec.wound {
        None => None,
        Some(w) => {
            let mut kinds = Vec::new();
            for name in &w.from {
                kinds.push(kind(name).map_err(|m| format!("wound: from: {m}"))?);
            }
            Some(Wound {
                big_hit: w.big_hit,
                critical: w.critical,
                kinds,
            })
        }
    };
    let damage_type = spec.damage_type.as_deref().map(kind).transpose()?;
    if let Some(hold) = &spec.hold {
        check_hold(hold)?;
    }
    check_escape(
        spec.escape,
        spec.hold.is_some(),
        blocks.is_empty() && spec.cost <= 100,
    )?;
    let rider = |what: &str, spec: &Option<RiderSpec>| {
        spec.as_ref()
            .map(|r| {
                if r.damage.min() < 0 {
                    return Err(format!("{what}: `damage` must be dice that never heal"));
                }
                let kind = kind(&r.damage_type).map_err(|m| format!("{what}: {m}"))?;
                Ok(Rider {
                    kind,
                    dice: r.damage,
                })
            })
            .transpose()
    };
    let retaliates = rider("retaliates", &spec.retaliates)?;
    let blows = rider("blows", &spec.blows)?;
    let light = (spec.light.as_deref())
        .map(|name| light(name).ok_or_else(|| format!("light: unknown light `{name}`")))
        .transpose()?;
    let vision = (spec.vision.as_deref())
        .map(|name| vision(name).ok_or_else(|| format!("vision: unknown vision profile `{name}`")))
        .transpose()?;
    let mut resist = Vec::new();
    for (name, &percent) in &spec.resist {
        let id = kind(name).map_err(|m| format!("resist: {m}"))?;
        resist.push((id, percent));
    }
    resist.sort_by_key(|&(id, _)| id);
    // Stages: a line per degree, the first the start; one that kills at its max has none for it.
    let lived = spec.max - u16::from(spec.kills_at_max);
    if !spec.stages.is_empty() {
        if spec.start.is_some() {
            return Err(
                "stages: the first stage is the `start` line; give one or the other".into(),
            );
        }
        // A line past the degrees it is lived through would never be said.
        if spec.stages.len() > usize::from(lived) {
            return Err(format!(
                "stages: at most {lived} lines (one a degree it is lived through)"
            ));
        }
    }
    if let Some(r) = &spec.rider_check
        && (!(1..=40).contains(&r.difficulty) || r.levels == 0)
    {
        return Err("rider_check: `difficulty` 1 to 40 and `levels` at least 1".into());
    }
    if spec.statue && !spec.kills_at_max {
        return Err("statue: only a status that `kills_at_max` leaves a statue".into());
    }
    let start = spec.start.or_else(|| spec.stages.first().cloned());
    Ok(StatusDef {
        id: spec.id,
        name: spec.name,
        seen: spec.seen,
        stacking: spec.stacking,
        max: spec.max,
        tick: spec.tick,
        damage: spec.damage,
        eases: spec.eases,
        regen: spec.regen,
        mana_regen: spec.mana_regen,
        mana_damage: spec.mana_damage,
        penalty,
        combat: spec.combat,
        cost: spec.cost,
        attack_cost: spec.attack_cost,
        blocks,
        denies,
        flees: spec.flees,
        sleeps: spec.sleeps,
        player_turns: spec.player_turns,
        hides: spec.hides,
        unseen: spec.unseen,
        sees_unseen: spec.sees_unseen,
        flat_footed: spec.flat_footed,
        auto_critical: spec.auto_critical,
        per_action: spec.per_action,
        follows: None,
        wound,
        damage_type,
        cured_by: spec.cured_by,
        start,
        end: spec.end,
        dies: spec.dies,
        death: spec.death,
        stages: spec.stages,
        kills_at_max: spec.kills_at_max,
        statue: spec.statue,
        hold: spec.hold,
        escape: spec.escape,
        treat: spec.treat,
        light,
        quenched: spec.quenched,
        senses: spec.senses,
        retaliates,
        blows,
        wades_free: spec.wades_free,
        ice_holds: spec.ice_holds,
        vision,
        resist,
        rider_check: spec.rider_check,
        form: None,
        form_spec: spec.form,
    })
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

/// The action kinds `ids` names (`["read"]`).
pub(super) fn blocks(ids: &[String]) -> Result<Vec<ActionKind>, String> {
    let mut kinds = Vec::new();
    for id in ids {
        let kind = (ActionKind::ALL.iter().copied())
            .find(|k| k.id() == id)
            .ok_or_else(|| format!("blocks: unknown action `{id}` (an id in actions.toml)"))?;
        kinds.push(kind);
    }
    Ok(kinds)
}

fn penalty(spec: PenaltySpec, max: u16) -> Result<Penalty, String> {
    // One from past the status's max would never count.
    if spec.from > max {
        return Err(format!("penalty: from must be at most {max} (max)"));
    }
    let mut by = PerStat::splat(0i8);
    for (stat, value) in spec.stats {
        by[stat] = value;
    }
    Ok(Penalty {
        from: spec.from,
        by,
        per_degree: spec.per_degree,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLEEDING: &str = "[[status]]\nid = \"bleeding\"\nname = \"Bleeding\"\nmax = 5\n\
                            tick = 40\ndamage = 1\neases = 60\nregen = 0\n";

    #[test]
    fn statuses_parse_with_defaults() {
        let text = format!(
            "[healing]\nresting = 300\n{BLEEDING}wound = {{ big_hit = 1, critical = 2 }}\n\
             cured_by = [\"bandage\"]\n\
             [[status]]\nid = \"poisoned\"\nname = \"Poisoned\"\nmax = 10\nstacking = \"refresh\"\n\
             penalty = {{ from = 4, strength = -1, dexterity = -1 }}\n"
        );
        let (healing, list) =
            parse("status.toml", &text, |_| None, |_| None, |_| None).expect("valid");
        assert_eq!(healing.resting, 300);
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
        assert_eq!(bleeding.cured_by, ["bandage"]);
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
        // Without statuses: none, and resting heals twice as fast.
        let (healing, list) =
            parse("status.toml", "", |_| None, |_| None, |_| None).expect("empty is valid");
        assert_eq!((healing, list.len()), (Healing::default(), 0));
        assert_eq!(Healing::default().resting, 200);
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
        ] {
            let e = parse("status.toml", &text, |_| None, |_| None, |_| None).unwrap_err();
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
        let (_, list) = parse("status.toml", &text, |_| None, |_| None, |_| None).expect("valid");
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
        assert_eq!(raging.follows, Some(StatusId(2)));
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
            (
                raging("\"cast\"", "\"sleep\""),
                "blocks: unknown action `sleep`",
            ),
            (
                raging("\"exhausted\"", "\"calm\""),
                "status `raging`: follows: unknown status `calm`",
            ),
            (
                raging("\"exhausted\"", "\"raging\""),
                "status `raging`: follows: it leads back to itself",
            ),
            (
                format!("{RAGING}{EXHAUSTED}follows = \"raging\"\n"),
                "status `raging`: follows: it leads back to itself",
            ),
        ] {
            let e = parse("status.toml", &text, |_| None, |_| None, |_| None).unwrap_err();
            assert!(e.message.contains(why), "{why}: {}", e.message);
        }
        // One that is cured ends too, so something may follow it.
        let cured = raging("eases = 300\n", "cured_by = [\"calm\"]\n");
        assert!(parse("status.toml", &cured, |_| None, |_| None, |_| None).is_ok());
    }

    #[test]
    fn on_hit_entries_name_a_status_within_its_max_or_a_disease() {
        let known = |id: &str| (id == "poisoned").then_some((StatusId(1), 10, false));
        let disease = |id: &str| (id == "fever").then_some(DiseaseId(0));
        let spec = |status: Option<&str>, disease: Option<&str>, chance, severity| OnHitSpec {
            status: status.map(String::from),
            disease: disease.map(String::from),
            chance,
            severity,
            ..OnHitSpec::default()
        };
        assert_eq!(
            spec(Some("poisoned"), None, 10, Some(2)).resolve(known, disease),
            Ok(OnHit {
                what: Affliction::Status {
                    status: StatusId(1),
                    severity: 2,
                    check: None,
                },
                chance: 10,
            })
        );
        assert_eq!(
            spec(None, Some("fever"), 25, None).resolve(known, disease),
            Ok(OnHit {
                what: Affliction::Disease(DiseaseId(0)),
                chance: 25,
            })
        );
        for (bad, why) in [
            (
                spec(Some("rotten"), None, 10, Some(2)),
                "unknown status `rotten`",
            ),
            (spec(Some("poisoned"), None, 10, None), "needs a `severity`"),
            (spec(None, Some("pox"), 10, None), "unknown disease `pox`"),
            (spec(None, Some("fever"), 10, Some(1)), "has no `severity`"),
            (spec(None, None, 10, None), "name either"),
            (
                spec(Some("poisoned"), Some("fever"), 10, Some(1)),
                "name either",
            ),
        ] {
            let e = bad.resolve(known, disease).unwrap_err();
            assert!(e.contains(why), "{why}: {e}");
        }
    }

    #[test]
    fn on_hit_holds_take_a_grip_and_no_severity() {
        let known = |id: &str| match id {
            "held" => Some((StatusId(2), 12, true)),
            "poisoned" => Some((StatusId(1), 10, false)),
            _ => None,
        };
        let disease = |_: &str| None;
        let hold = |difficulty, severity| OnHitSpec {
            status: Some("held".into()),
            chance: 10,
            difficulty,
            severity,
            ..OnHitSpec::default()
        };
        assert_eq!(
            hold(Some(15), None).resolve(known, disease).map(|o| o.what),
            Ok(Affliction::Hold {
                status: StatusId(2),
                difficulty: Some(15),
                damage: None,
                check: None,
            })
        );
        assert_eq!(
            hold(None, None).resolve(known, disease).map(|o| o.what),
            Ok(Affliction::Hold {
                status: StatusId(2),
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
            gentle.resolve(known, disease).map(|o| o.what),
            Ok(Affliction::Hold {
                status: StatusId(2),
                difficulty: None,
                damage: Some(1),
                check: None,
            })
        );
        let gripping_poison = OnHitSpec {
            status: Some("poisoned".into()),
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
            let e = bad.resolve(known, disease).unwrap_err();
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
        let (_, list) =
            parse("status.toml", &held(12), |_| None, |_| None, |_| None).expect("valid");
        let hold = list[0].hold.expect("a hold");
        assert_eq!((hold.check, hold.difficulty), (Stat::Strength, 13));
        assert_eq!((hold.turns.min(), hold.turns.max()), (3, 12));
        let text = held(12).replace("3d4", "1d4-1");
        let e = parse("status.toml", &text, |_| None, |_| None, |_| None).unwrap_err();
        assert!(
            e.message.contains("turns must roll 1 or more"),
            "{}",
            e.message
        );
    }

    #[test]
    fn on_hit_drains_name_a_stat_or_random_with_points_and_a_difficulty() {
        let known = |_: &str| None;
        let disease = |_: &str| None;
        let drain = |stat: &str, points, check, difficulty| OnHitSpec {
            drain: Some(stat.to_string()),
            chance: 100,
            points,
            check,
            difficulty,
            ..OnHitSpec::default()
        };
        assert_eq!(
            drain("strength", None, None, Some(14)).resolve(known, disease),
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
            random.resolve(known, disease).map(|o| o.what),
            Ok(Affliction::Drain(Drain {
                stat: None,
                points: 2,
                check: Stat::Toughness,
                difficulty: 12,
            }))
        );
        let with_status = OnHitSpec {
            status: Some("poisoned".into()),
            ..drain("strength", None, None, Some(14))
        };
        let lone_points = OnHitSpec {
            status: Some("poisoned".into()),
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
            let e = bad.resolve(known, disease).unwrap_err();
            assert!(e.contains(why), "{why}: {e}");
        }
    }

    #[test]
    fn mana_paces_and_drains_parse() {
        let text = format!(
            "[healing]\nresting = 200\nmana_resting = 400\n{BLEEDING}mana_regen = 50\n\
             mana_damage = 2\n"
        );
        let (healing, list) =
            parse("status.toml", &text, |_| None, |_| None, |_| None).expect("valid");
        assert_eq!((healing.mana_resting, list[0].mana_regen), (400, 50));
        assert_eq!(list[0].mana_damage, 2);
        let (healing, list) =
            parse("status.toml", BLEEDING, |_| None, |_| None, |_| None).expect("valid");
        assert_eq!(healing.mana_resting, 200, "twice as fast resting");
        assert_eq!(
            (list[0].mana_regen, list[0].mana_damage),
            (100, 0),
            "the defaults"
        );
        let text = format!(
            "{}mana_damage = 1\n",
            BLEEDING.replace("tick = 40\ndamage = 1\n", "")
        );
        let e = parse("status.toml", &text, |_| None, |_| None, |_| None).unwrap_err();
        assert!(
            e.message.contains("`mana_damage` needs a `tick`"),
            "{}",
            e.message
        );
    }

    #[test]
    fn eyes_and_resistances_name_what_exists() {
        let damage = |id: &str| (id == "fire").then_some(DamageTypeId(3));
        let vision = |id: &str| (id == "darkvision").then_some(2);
        let status = |extra: &str| {
            format!("[[status]]\nid = \"x\"\nname = \"X\"\nmax = 2\neases = 60\n{extra}\n")
        };
        let text = status("vision = \"darkvision\"\nresist = { fire = 50 }");
        let (_, list) = parse("status.toml", &text, damage, |_| None, vision).expect("valid");
        assert_eq!(list[0].vision, Some(2));
        assert_eq!(list[0].resist, vec![(DamageTypeId(3), 50)]);
        assert!(!list[0].touches_only_mana());
        for (extra, why) in [
            ("vision = \"eagle\"", "unknown vision profile `eagle`"),
            (
                "resist = { brimstone = 50 }",
                "unknown damage type `brimstone`",
            ),
        ] {
            let text = status(extra);
            let e = parse("status.toml", &text, damage, |_| None, vision).unwrap_err();
            assert!(e.message.contains(why), "{why}: {}", e.message);
        }
    }

    #[test]
    fn a_raise_per_degree_counts_once_a_degree() {
        let text = "[[status]]\nid = \"fortified\"\nname = \"Fortified\"\nmax = 2\n\
                    eases = 600\npenalty = { from = 1, strength = 2, per_degree = true }\n";
        let (_, list) = parse("status.toml", text, |_| None, |_| None, |_| None).expect("valid");
        assert_eq!(list[0].penalty_times(1), 1);
        assert_eq!(list[0].penalty_times(2), 2);
        let blessed = "[[status]]\nid = \"b\"\nname = \"B\"\nmax = 3\n\
                       penalty = { from = 1, willpower = 1 }\n";
        let (_, list) = parse("status.toml", blessed, |_| None, |_| None, |_| None).expect("ok");
        assert_eq!(list[0].penalty_times(3), 1, "once whatever the severity");
    }
}
