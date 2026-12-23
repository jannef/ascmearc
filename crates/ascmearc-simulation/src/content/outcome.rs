//! Outcome tables (`data/outcomes/<id>.toml`, one table a file): what
//! using a place's ability draws: an old altar's prayer, a healing spring's drink. The rules
//! are `world/fixtures/outcome.rs` (applying an outcome), `world/fixtures/pray.rs` (the prayer),
//! `world/fixtures/drink.rs` (the drink), and `world/health/potion.rs` (a gamble's draught, `kind = "gamble"`:
//! the potions wave 2 design §4.3).
//!
//! ```toml
//! # data/outcomes/dead_altar.toml
//! seconds = 60                                  # how long the use takes (turns of `pray`;
//!                                               # none for a potion's gamble)
//! kinds = { boon = 3, nothing = 4, bane = 3, bargain = 2 } # the kinds' weights
//! exhaust = 50                                  # percent: spent after a completed use
//! spent = "spent_altar"                         # what the feature becomes, spent
//!
//! [[outcome]]
//! kind = "boon"            # boon, nothing, bane, or bargain
//! tier = "minor"           # minor, moderate, or great
//! id = "soothed"
//! weight = 1               # its share of its kind's draw
//! effect = { heal = "2d6" }
//! message = "A little warmth runs through you."   # or `messages`, one drawn
//! otherwise = "..."        # said instead when the effect found nothing to do (optional)
//! ```
//!
//! An `effect` is a set of hooks, each one field (none: a "nothing happens" line); the rules
//! apply them in the order [`OutcomeEffect`] lists them.

use super::spell::{Burst, SpellFields, check_effect, one_kind};
use super::table::{Ref, Table};
use super::trap::TrapNoise;
use super::{
    Content, ContentError, DamageTypeId, DiseaseDef, DiseaseId, EffectShape, ObjectDef, ObjectId,
    StatusDef, StatusId, TalentDef, TalentId, TerrainDef, TerrainId,
};
use crate::dice::Dice;
use crate::rng::{WEIGHTS_OVERFLOW, weight_sum};
use crate::stats::Stat;
use serde::Deserialize;
use std::collections::BTreeMap;

/// The seconds of one turn of a use (the `pray` action's time at normal speed).
pub const TURN_SECONDS: u32 = 10;

/// What kind of outcome it is: the kinds' weights are drawn first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutcomeKind {
    Boon,
    Nothing,
    Bane,
    /// A bargain for life: neither good nor bad ([`OutcomeEffect::bargain`]).
    Bargain,
}

impl OutcomeKind {
    /// Every kind, in the order drawn.
    pub const ALL: [OutcomeKind; 4] = [
        OutcomeKind::Boon,
        OutcomeKind::Nothing,
        OutcomeKind::Bane,
        OutcomeKind::Bargain,
    ];

    /// Its id in data and the wiki: `boon`.
    pub const fn id(self) -> &'static str {
        match self {
            OutcomeKind::Boon => "boon",
            OutcomeKind::Nothing => "nothing",
            OutcomeKind::Bane => "bane",
            OutcomeKind::Bargain => "bargain",
        }
    }
}

/// How much an outcome matters: most are minor, a few moderate, the great ones rare.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutcomeTier {
    Minor,
    Moderate,
    Great,
}

impl OutcomeTier {
    /// Every tier, the least first.
    pub const ALL: [OutcomeTier; 3] = [
        OutcomeTier::Minor,
        OutcomeTier::Moderate,
        OutcomeTier::Great,
    ];

    /// Its id in data and the wiki: `minor`.
    pub const fn id(self) -> &'static str {
        match self {
            OutcomeTier::Minor => "minor",
            OutcomeTier::Moderate => "moderate",
            OutcomeTier::Great => "great",
        }
    }
}

/// How much a heal or a mana gift gives: dice, half the maximum, or everything up to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Amount {
    Dice(Dice),
    /// Half the maximum (rounded down), never past it.
    Half,
    Full,
}

/// Harm an outcome does: `damage` of `kind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Harmful {
    pub damage: Dice,
    pub kind: Option<DamageTypeId>,
}

/// Where summoned creatures come.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Near {
    /// At the room's edge, out of the player's view if a cell there is.
    Edge,
    /// Beside the feature (the altar).
    Feature,
}

/// Hostile creatures an outcome brings: `count` of them, of the floor's danger plus `danger`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutcomeSummon {
    pub danger: u8,
    pub near: Near,
    pub count: Dice,
}

/// The feature blows apart: a burst on its cell, with its noise.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Explosion {
    pub burst: Burst,
    pub noise: Option<TrapNoise>,
}

/// What an outcome does: each field one hook (`world/fixtures/outcome.rs`), applied in this order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OutcomeEffect {
    /// Hit points back.
    pub heal: Option<Amount>,
    /// Mana back.
    pub mana: Option<Amount>,
    /// Mana lost (never below 0).
    pub drain: Option<Dice>,
    /// Statuses, each at its degrees (`status = { id, degrees }`, or a list of them: troll's
    /// blood's Renewing and Poisoned at once).
    pub status: Vec<(StatusId, u16)>,
    /// Nutrition this many states better (or worse, negative), never past Satiated nor into
    /// Starving.
    pub hunger: i8,
    /// One of these is left at the feature's foot: an object, how many, and its weight.
    pub objects: Vec<(ObjectId, Dice, u32)>,
    /// One identified magic item carried is unidentified again.
    pub forget: bool,
    /// Damage that never takes the last hit point (resistance counts).
    pub burn: Option<Harmful>,
    /// Damage from above that may kill (resistance counts).
    pub smite: Option<Harmful>,
    /// The light the player has ready (a lantern) goes out.
    pub snuff: bool,
    /// Hostile creatures come.
    pub summon: Option<OutcomeSummon>,
    /// A random disease is caught.
    pub disease: bool,
    /// This disease is caught.
    pub catch: Option<DiseaseId>,
    /// Stat damage to a random stat.
    pub wither: Option<Dice>,
    /// Points drained off this stat's score for good, with no check (`drain_stat = { stat,
    /// points }`; a brewer's blunder): the drain path a creature's touch takes, which a
    /// restoration or a temple's mending gives back.
    pub drain_stat: Option<(Stat, u8)>,
    /// The most valuable stack carried vanishes.
    pub tithe: bool,
    /// The feature blows apart.
    pub explode: Option<Explosion>,
    /// What the feature becomes.
    pub becomes: Option<TerrainId>,
    /// A random stat's score and potential this much higher, for good (Gift of the forgotten).
    pub gift: Option<Dice>,
    /// An experience level is lost (`World::lose_level`, Unmade).
    pub level_lost: bool,
    /// A flaw talent the player lacks, kept for life (Forsaken; `Actor::boons`).
    pub flaw: bool,
    /// This talent, kept for life: a bargain struck, never drawn for one who holds it
    /// (`World::may_befall`).
    pub bargain: Option<TalentId>,
}

super::table::record!(OutcomeDef = "outcome");

/// One outcome of a table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutcomeDef {
    pub id: String,
    /// The id of the table it is of (its file's name): what its lines are keyed by
    /// (`content/data_line.rs`).
    pub table: String,
    pub kind: OutcomeKind,
    pub tier: OutcomeTier,
    /// Its share of its kind's draw.
    pub weight: u32,
    /// Said as it happens: one of them, drawn.
    pub messages: Vec<String>,
    /// Said instead when its effect found nothing to do (no unidentified item to make clear).
    pub otherwise: Option<String>,
    pub effect: OutcomeEffect,
}

/// An outcome table (`data/outcomes/<id>.toml`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutcomeTable {
    pub id: String,
    /// How long a use takes, in seconds.
    pub seconds: u32,
    /// The kinds' weights, by [`OutcomeKind::ALL`].
    pub kinds: [u32; 4],
    /// Percent: the place is spent after a completed use.
    pub exhaust: u8,
    /// What the feature becomes, spent.
    pub spent: Option<TerrainId>,
    pub outcomes: Table<OutcomeDef>,
}

impl OutcomeTable {
    /// How many turns a use takes.
    pub fn turns(&self) -> u32 {
        self.seconds.div_ceil(TURN_SECONDS).max(1)
    }

    /// The weight of `kind`.
    pub fn weight(&self, kind: OutcomeKind) -> u32 {
        self.kinds[kind as usize]
    }

    /// The outcomes of `kind`, in file order.
    pub fn of(&self, kind: OutcomeKind) -> impl Iterator<Item = &OutcomeDef> {
        self.outcomes.iter().filter(move |o| o.kind == kind)
    }

    /// The sum of the weights of `kind`'s outcomes.
    pub fn total(&self, kind: OutcomeKind) -> u32 {
        self.of(kind).map(|o| o.weight).sum()
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TableSpec {
    #[serde(default)]
    seconds: u32,
    kinds: KindsSpec,
    #[serde(default = "super::de::n_u8::<50>")]
    exhaust: u8,
    spent: Option<Ref<TerrainDef>>,
    #[serde(default)]
    outcome: Vec<OutcomeSpec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KindsSpec {
    #[serde(default)]
    boon: u32,
    #[serde(default)]
    nothing: u32,
    #[serde(default)]
    bane: u32,
    #[serde(default)]
    bargain: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OutcomeSpec {
    kind: OutcomeKind,
    tier: OutcomeTier,
    id: String,
    weight: u32,
    #[serde(default)]
    effect: EffectSpec,
    message: Option<String>,
    #[serde(default)]
    messages: Vec<String>,
    otherwise: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct EffectSpec {
    heal: Option<String>,
    mana: Option<String>,
    drain: Option<Dice>,
    status: Option<super::de::OneOrMany<StatusSpec>>,
    #[serde(default)]
    hunger: i8,
    #[serde(default)]
    objects: Vec<ObjectSpec>,
    #[serde(default)]
    forget: bool,
    burn: Option<HarmSpec>,
    smite: Option<HarmSpec>,
    #[serde(default)]
    snuff: bool,
    summon: Option<SummonSpec>,
    #[serde(default)]
    disease: bool,
    catch: Option<Ref<DiseaseDef>>,
    wither: Option<Dice>,
    drain_stat: Option<DrainSpec>,
    #[serde(default)]
    tithe: bool,
    explode: Option<ExplodeSpec>,
    becomes: Option<Ref<TerrainDef>>,
    gift: Option<Dice>,
    #[serde(default)]
    level_lost: bool,
    #[serde(default)]
    flaw: bool,
    bargain: Option<Ref<TalentDef>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StatusSpec {
    id: Ref<StatusDef>,
    #[serde(default = "super::de::n_u16::<1>")]
    degrees: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DrainSpec {
    stat: String,
    #[serde(default = "super::de::n_u8::<1>")]
    points: u8,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ObjectSpec {
    object: Ref<ObjectDef>,
    count: Dice,
    #[serde(default = "super::de::n_u32::<1>")]
    weight: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HarmSpec {
    damage: Dice,
    #[serde(default, deserialize_with = "super::object::kinds")]
    damage_type: crate::damage::Kinds,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SummonSpec {
    #[serde(default)]
    danger: u8,
    near: Near,
    count: Option<Dice>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ExplodeSpec {
    spell: String,
    radius: i32,
    damage: Dice,
    #[serde(default, deserialize_with = "super::object::kinds")]
    damage_type: crate::damage::Kinds,
    #[serde(default)]
    heat: bool,
    noise: Option<TrapNoise>,
}

/// The outcome tables, by id.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OutcomeTables(BTreeMap<String, OutcomeTable>);

impl OutcomeTables {
    /// The table `id` names.
    pub fn get(&self, id: &str) -> Option<&OutcomeTable> {
        self.0.get(id)
    }

    /// Every table, by id.
    pub fn iter(&self) -> impl Iterator<Item = &OutcomeTable> {
        self.0.values()
    }

    /// Parses the outcome files (`data/outcomes/<id>.toml`; the id is the file's name), in path
    /// order; terrain, statuses, objects, damage types, and spell effects must be loaded.
    pub(super) fn parse<'a>(
        files: impl Iterator<Item = (&'a str, &'a str)>,
        content: &Content,
    ) -> Result<Self, ContentError> {
        let mut tables = BTreeMap::new();
        for (path, text) in files {
            let id = (path.rsplit('/').next())
                .and_then(|name| name.strip_suffix(".toml"))
                .unwrap_or(path)
                .to_string();
            let err = |m: String| ContentError::new(path, m);
            let spec: TableSpec = toml::from_str(text).map_err(|e| err(e.to_string()))?;
            if tables.contains_key(&id) {
                return Err(err(format!("duplicate outcome table `{id}`")));
            }
            let table = resolve(&id, spec, content).map_err(err)?;
            tables.insert(id, table);
        }
        Ok(Self(tables))
    }
}

fn resolve(id: &str, spec: TableSpec, content: &Content) -> Result<OutcomeTable, String> {
    // A kind is drawn among the weights: some weight to draw.
    let KindsSpec {
        boon,
        nothing,
        bane,
        bargain,
    } = spec.kinds;
    let kinds = [boon, nothing, bane, bargain];
    if kinds.iter().all(|&w| w == 0) {
        return Err("`kinds` weights are not all 0".into());
    }
    if weight_sum(kinds).is_none() {
        return Err(WEIGHTS_OVERFLOW.into());
    }
    let spent = spec.spent.map(Ref::id);
    if spec.exhaust > 0 && spent.is_none() {
        return Err("a table that may be spent (`exhaust` above 0) needs `spent`".into());
    }
    let mut outcomes = Table::default();
    for o in spec.outcome {
        let bad = |m: String| format!("outcome `{}`: {m}", o.id);
        // One of its messages is drawn.
        let mut messages = o.messages;
        messages.extend(o.message);
        if messages.is_empty() {
            return Err(bad("needs a `message` or `messages`".into()));
        }
        let effect = resolve_effect(o.effect, content).map_err(bad)?;
        let def = OutcomeDef {
            id: o.id,
            table: id.to_string(),
            kind: o.kind,
            tier: o.tier,
            weight: o.weight,
            messages,
            otherwise: o.otherwise,
            effect,
        };
        outcomes.push(id, def).map_err(|e| e.message)?;
    }
    if weight_sum(outcomes.iter().map(|o| o.weight)).is_none() {
        return Err(WEIGHTS_OVERFLOW.into());
    }
    let table = OutcomeTable {
        id: id.to_string(),
        seconds: spec.seconds,
        kinds,
        exhaust: spec.exhaust,
        spent,
        outcomes,
    };
    for kind in OutcomeKind::ALL {
        if table.weight(kind) > 0 && table.total(kind) == 0 {
            return Err(format!("kind `{}` has a weight but no outcome", kind.id()));
        }
    }
    Ok(table)
}

fn amount(text: &str) -> Result<Amount, String> {
    match text {
        "full" => return Ok(Amount::Full),
        "half" => return Ok(Amount::Half),
        _ => {}
    }
    let dice: Dice = text.parse()?;
    if dice.min() < 0 {
        return Err(format!("`{text}` never gives below 0"));
    }
    Ok(Amount::Dice(dice))
}

fn harmful(spec: Option<HarmSpec>) -> Result<Option<Harmful>, String> {
    let Some(spec) = spec else {
        return Ok(None);
    };
    if spec.damage.min() < 0 {
        return Err("`damage` dice never roll below 0".into());
    }
    let kind = one_kind(spec.damage_type)?;
    Ok(Some(Harmful {
        damage: spec.damage,
        kind,
    }))
}

fn resolve_effect(e: EffectSpec, content: &Content) -> Result<OutcomeEffect, String> {
    let specs = e
        .status
        .map_or_else(Vec::new, super::de::OneOrMany::into_vec);
    let mut effect_status = Vec::new();
    for s in specs {
        let id = s.id.id();
        // No dose of nothing; more than the status's `max` is clamped as it is given.
        if s.degrees == 0 {
            let name = &content.status(id).id;
            return Err(format!("status `{name}`: `degrees` is at least 1"));
        }
        effect_status.push((id, s.degrees));
    }
    let drain_stat = match e.drain_stat {
        Some(d) => Some((
            Stat::from_id(&d.stat)
                .ok_or_else(|| format!("`drain_stat` names no stat `{}`", d.stat))?,
            d.points,
        )),
        None => None,
    };
    let objects: Vec<_> = (e.objects.iter())
        .map(|o| (o.object.id(), o.count, o.weight))
        .collect();
    if !objects.is_empty() {
        match weight_sum(objects.iter().map(|o| o.2)) {
            Some(0) => return Err("`objects` weights are not all 0".into()),
            None => return Err(WEIGHTS_OVERFLOW.into()),
            Some(_) => {}
        }
    }
    let summon = match e.summon {
        Some(s) => {
            let count = s.count.unwrap_or_else(|| "1".parse().expect("one"));
            Some(OutcomeSummon {
                danger: s.danger,
                near: s.near,
                count,
            })
        }
        None => None,
    };
    let explode = match e.explode {
        Some(x) => {
            let fields = SpellFields {
                spell: Some(x.spell.clone()),
                damage: Some(x.damage),
                kind: one_kind(x.damage_type)?,
                radius: Some(x.radius),
                heat: x.heat,
                ..SpellFields::default()
            };
            let burst = Burst::new(&fields).map_err(|m| format!("explode: {m}"))?;
            check_effect(content, &x.spell, EffectShape::Burst)?;
            // Sound carries no farther than the loudest noise's reach (`noise::MAX_REACH`).
            if let Some(n) = x.noise
                && n.loudness > crate::noise::MAX_LOUDNESS
            {
                return Err(format!(
                    "explode: `noise.loudness` is at most {}",
                    crate::noise::MAX_LOUDNESS
                ));
            }
            Some(Explosion {
                burst,
                noise: x.noise,
            })
        }
        None => None,
    };
    let (catch, becomes) = (e.catch.map(Ref::id), e.becomes.map(Ref::id));
    if e.gift.is_some_and(|d| d.min() < 0) {
        return Err("`gift` dice never roll below 0".into());
    }
    Ok(OutcomeEffect {
        heal: e.heal.as_deref().map(amount).transpose()?,
        mana: e.mana.as_deref().map(amount).transpose()?,
        drain: e.drain,
        status: effect_status,
        hunger: e.hunger,
        objects,
        forget: e.forget,
        burn: harmful(e.burn)?,
        smite: harmful(e.smite)?,
        snuff: e.snuff,
        summon,
        disease: e.disease,
        catch,
        wither: e.wither,
        drain_stat,
        tithe: e.tithe,
        explode,
        becomes,
        gift: e.gift,
        level_lost: e.level_lost,
        flaw: e.flaw,
        bargain: e.bargain.map(Ref::id),
    })
}

#[cfg(test)]
#[path = "outcome_tests.rs"]
mod tests;
