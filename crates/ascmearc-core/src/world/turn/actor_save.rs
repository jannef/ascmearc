//! How an [`Actor`] saves (#3271): every field by name, in the order the fields had when all of
//! them were inline, each empty one left out, so a save and a state hash hold the bytes they
//! held before the rare fields moved into their block (`world/turn/actor_rare.rs`). Writing
//! borrows the fields ([`Out`]); reading fills [`In`] and moves it into an actor.

use super::actor::{Actor, ActorId, ActorKey, ActorKind, Mind, Noticed, Patrol, undrained};
use super::actor_rare::Rare;
use crate::alignment::{Alignment, Score};
use crate::content::{CombatStance, CreatureId, FactionId, FaithId, SpellId};
use crate::disease::Diseases;
use crate::equipment::Equipment;
use crate::geom::Pos;
use crate::hunger::Satiation;
use crate::ident::Ident;
use crate::noise::Heard;
use crate::object::Stack;
use crate::resource::Pools;
use crate::skills::Skills;
use crate::stats::{PerStat, StatDamage, Stats};
use crate::status::Effects;
use crate::talent::{Taken, Talents};
use crate::time::GameTime;
use crate::weapon_skills::WeaponSkills;
use crate::world::combat::tally::Tallies;
use crate::world::creatures::split::Split;
use crate::world::{Ally, FreeBlows, Gathered, Planted, Shield, Streak, Talk, Truce, Underneath};
use serde::{Deserialize, Serialize, Serializer};
use std::collections::BTreeMap;

impl Serialize for Actor {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        Out::of(self).serialize(s)
    }
}

impl From<In> for Actor {
    fn from(i: In) -> Actor {
        let rare = Rare {
            underneath: i.underneath,
            mind: i.mind,
            resources: i.resources,
            stat_marks: i.stat_marks,
            diseases: i.diseases,
            damage: i.damage,
            drained: i.drained,
            faction_override: i.faction_override,
            summoner: i.summoner,
            split_from: i.split_from,
            ally: i.ally,
            risen: i.risen,
            alignment: i.alignment,
            alignment_override: i.alignment_override,
            faith: i.faith,
            satiation: i.satiation,
            free_blows: i.free_blows,
            talents: i.talents,
            boons: i.boons,
            streak: i.streak,
            npc: i.npc,
            talk: i.talk,
            home: i.home,
            rage_sleeps: i.rage_sleeps,
            tallies: i.tallies,
            planted: i.planted,
            gathered: i.gathered,
            truce: i.truce,
            shield: i.shield,
            frozen_at: i.frozen_at,
        };
        Actor {
            id: i.id,
            key: i.key,
            kind: i.kind,
            creature: i.creature,
            level: i.level,
            pos: i.pos,
            patrol: i.patrol,
            energy: i.energy,
            heard: i.heard,
            noticed: i.noticed,
            waited: i.waited,
            inventory: i.inventory,
            equipment: i.equipment,
            stats: i.stats,
            hp: i.hp,
            hp_base: i.hp_base,
            regen: i.regen,
            mana: i.mana,
            mana_base: i.mana_base,
            mana_regen: i.mana_regen,
            skills: i.skills,
            effects: i.effects,
            weapon_skills: i.weapon_skills,
            grade: i.grade,
            stance: i.stance,
            spells: i.spells,
            rare: rare.boxed(),
        }
    }
}

/// A saved actor as it reads: every field, inline or rare, in save order.
#[derive(Deserialize)]
pub(super) struct In {
    id: ActorId,
    key: ActorKey,
    kind: ActorKind,
    creature: CreatureId,
    #[serde(default)]
    underneath: Option<Underneath>,
    level: Ident,
    pos: Pos,
    patrol: Option<Patrol>,
    energy: i64,
    #[serde(default)]
    heard: Vec<Heard>,
    #[serde(default)]
    mind: Mind,
    #[serde(default)]
    noticed: Noticed,
    #[serde(default)]
    waited: bool,
    #[serde(default, deserialize_with = "crate::exact::vec")]
    inventory: Vec<Stack>,
    #[serde(default)]
    equipment: Equipment,
    stats: Stats,
    hp: i32,
    hp_base: i32,
    #[serde(default)]
    regen: u32,
    #[serde(default)]
    mana: i32,
    #[serde(default)]
    mana_base: i32,
    #[serde(default)]
    mana_regen: u32,
    #[serde(default)]
    resources: Pools,
    #[serde(default)]
    skills: Skills,
    #[serde(default)]
    stat_marks: PerStat<i32>,
    #[serde(default)]
    effects: Effects,
    #[serde(default)]
    diseases: Diseases,
    #[serde(default)]
    damage: StatDamage,
    #[serde(default)]
    drained: PerStat<u8>,
    #[serde(default)]
    weapon_skills: WeaponSkills,
    #[serde(default)]
    faction_override: Option<FactionId>,
    #[serde(default)]
    grade: i8,
    #[serde(default)]
    summoner: Option<ActorId>,
    #[serde(default)]
    split_from: Option<Split>,
    #[serde(default)]
    ally: Option<Ally>,
    #[serde(default)]
    risen: Option<GameTime>,
    #[serde(default)]
    alignment: Option<Score>,
    #[serde(default)]
    alignment_override: Option<Alignment>,
    #[serde(default)]
    faith: Option<FaithId>,
    #[serde(default)]
    satiation: Option<Satiation>,
    #[serde(default)]
    stance: CombatStance,
    #[serde(default)]
    free_blows: FreeBlows,
    #[serde(default)]
    talents: Talents,
    #[serde(default)]
    boons: Vec<Taken>,
    #[serde(default)]
    spells: BTreeMap<SpellId, u8>,
    #[serde(default)]
    streak: Option<Streak>,
    #[serde(default)]
    npc: Option<Ident>,
    #[serde(default)]
    talk: Talk,
    #[serde(default)]
    home: Option<Ident>,
    #[serde(default)]
    rage_sleeps: Option<GameTime>,
    #[serde(default)]
    tallies: Tallies,
    #[serde(default)]
    planted: Option<Planted>,
    #[serde(default)]
    gathered: Option<Gathered>,
    #[serde(default)]
    truce: Option<Truce>,
    #[serde(default)]
    shield: Option<Shield>,
    #[serde(default)]
    frozen_at: Option<GameTime>,
}

/// An actor as it writes: its fields borrowed, inline or rare, in save order.
#[derive(Serialize)]
struct Out<'a> {
    id: &'a ActorId,
    key: &'a ActorKey,
    kind: &'a ActorKind,
    creature: &'a CreatureId,
    #[serde(skip_serializing_if = "none")]
    underneath: &'a Option<Underneath>,
    level: &'a Ident,
    pos: &'a Pos,
    patrol: &'a Option<Patrol>,
    energy: &'a i64,
    #[serde(skip_serializing_if = "no_items")]
    heard: &'a Vec<Heard>,
    #[serde(skip_serializing_if = "calm")]
    mind: &'a Mind,
    #[serde(skip_serializing_if = "no_one", serialize_with = "noticed")]
    noticed: &'a Noticed,
    #[serde(skip_serializing_if = "not")]
    waited: &'a bool,
    #[serde(skip_serializing_if = "no_items")]
    inventory: &'a Vec<Stack>,
    #[serde(skip_serializing_if = "bare")]
    equipment: &'a Equipment,
    stats: &'a Stats,
    hp: &'a i32,
    hp_base: &'a i32,
    #[serde(skip_serializing_if = "zero")]
    regen: &'a u32,
    #[serde(skip_serializing_if = "nought")]
    mana: &'a i32,
    #[serde(skip_serializing_if = "nought")]
    mana_base: &'a i32,
    #[serde(skip_serializing_if = "zero")]
    mana_regen: &'a u32,
    #[serde(skip_serializing_if = "no_pools")]
    resources: &'a Pools,
    #[serde(skip_serializing_if = "untrained")]
    skills: &'a Skills,
    #[serde(skip_serializing_if = "unmarked")]
    stat_marks: &'a PerStat<i32>,
    #[serde(skip_serializing_if = "unaffected")]
    effects: &'a Effects,
    #[serde(skip_serializing_if = "healthy")]
    diseases: &'a Diseases,
    #[serde(skip_serializing_if = "undamaged")]
    damage: &'a StatDamage,
    #[serde(skip_serializing_if = "never_drained")]
    drained: &'a PerStat<u8>,
    #[serde(skip_serializing_if = "unskilled")]
    weapon_skills: &'a WeaponSkills,
    #[serde(skip_serializing_if = "none")]
    faction_override: &'a Option<FactionId>,
    #[serde(skip_serializing_if = "ungraded")]
    grade: &'a i8,
    #[serde(skip_serializing_if = "none")]
    summoner: &'a Option<ActorId>,
    #[serde(skip_serializing_if = "none")]
    split_from: &'a Option<Split>,
    #[serde(skip_serializing_if = "none")]
    ally: &'a Option<Ally>,
    #[serde(skip_serializing_if = "none")]
    risen: &'a Option<GameTime>,
    #[serde(skip_serializing_if = "none")]
    alignment: &'a Option<Score>,
    #[serde(skip_serializing_if = "none")]
    alignment_override: &'a Option<Alignment>,
    #[serde(skip_serializing_if = "none")]
    faith: &'a Option<FaithId>,
    #[serde(skip_serializing_if = "none")]
    satiation: &'a Option<Satiation>,
    #[serde(skip_serializing_if = "neutral")]
    stance: &'a CombatStance,
    #[serde(skip_serializing_if = "no_free_blows")]
    free_blows: &'a FreeBlows,
    #[serde(skip_serializing_if = "no_talents")]
    talents: &'a Talents,
    #[serde(skip_serializing_if = "no_items")]
    boons: &'a Vec<Taken>,
    #[serde(skip_serializing_if = "no_spells")]
    spells: &'a BTreeMap<SpellId, u8>,
    #[serde(skip_serializing_if = "none")]
    streak: &'a Option<Streak>,
    #[serde(skip_serializing_if = "none")]
    npc: &'a Option<Ident>,
    #[serde(skip_serializing_if = "unspoken")]
    talk: &'a Talk,
    #[serde(skip_serializing_if = "none")]
    home: &'a Option<Ident>,
    #[serde(skip_serializing_if = "none")]
    rage_sleeps: &'a Option<GameTime>,
    #[serde(skip_serializing_if = "no_tallies")]
    tallies: &'a Tallies,
    #[serde(skip_serializing_if = "none")]
    planted: &'a Option<Planted>,
    #[serde(skip_serializing_if = "none")]
    gathered: &'a Option<Gathered>,
    #[serde(skip_serializing_if = "none")]
    truce: &'a Option<Truce>,
    #[serde(skip_serializing_if = "none")]
    shield: &'a Option<Shield>,
    #[serde(skip_serializing_if = "none")]
    frozen_at: &'a Option<GameTime>,
}

impl<'a> Out<'a> {
    fn of(a: &'a Actor) -> Self {
        let r = a.rare();
        Out {
            id: &a.id,
            key: &a.key,
            kind: &a.kind,
            creature: &a.creature,
            underneath: &r.underneath,
            level: &a.level,
            pos: &a.pos,
            patrol: &a.patrol,
            energy: &a.energy,
            heard: &a.heard,
            mind: &r.mind,
            noticed: &a.noticed,
            waited: &a.waited,
            inventory: &a.inventory,
            equipment: &a.equipment,
            stats: &a.stats,
            hp: &a.hp,
            hp_base: &a.hp_base,
            regen: &a.regen,
            mana: &a.mana,
            mana_base: &a.mana_base,
            mana_regen: &a.mana_regen,
            resources: &r.resources,
            skills: &a.skills,
            stat_marks: &r.stat_marks,
            effects: &a.effects,
            diseases: &r.diseases,
            damage: &r.damage,
            drained: &r.drained,
            weapon_skills: &a.weapon_skills,
            faction_override: &r.faction_override,
            grade: &a.grade,
            summoner: &r.summoner,
            split_from: &r.split_from,
            ally: &r.ally,
            risen: &r.risen,
            alignment: &r.alignment,
            alignment_override: &r.alignment_override,
            faith: &r.faith,
            satiation: &r.satiation,
            stance: &a.stance,
            free_blows: &r.free_blows,
            talents: &r.talents,
            boons: &r.boons,
            spells: &a.spells,
            streak: &r.streak,
            npc: &r.npc,
            talk: &r.talk,
            home: &r.home,
            rage_sleeps: &r.rage_sleeps,
            tallies: &r.tallies,
            planted: &r.planted,
            gathered: &r.gathered,
            truce: &r.truce,
            shield: &r.shield,
            frozen_at: &r.frozen_at,
        }
    }
}

// What leaves a field out of a save: the predicates the fields had, for the borrowed field.

fn none<T>(v: &&Option<T>) -> bool {
    v.is_none()
}

fn no_items<T>(v: &&Vec<T>) -> bool {
    v.is_empty()
}

fn calm(m: &&Mind) -> bool {
    m.is_empty()
}

fn no_one(n: &&Noticed) -> bool {
    n.is_empty()
}

fn noticed<S: Serializer>(n: &&Noticed, s: S) -> Result<S::Ok, S::Error> {
    super::actor_key::save_noticed(n, s)
}

fn not(b: &&bool) -> bool {
    !**b
}

fn bare(e: &&Equipment) -> bool {
    e.is_empty()
}

fn zero(n: &&u32) -> bool {
    **n == 0
}

fn nought(n: &&i32) -> bool {
    **n == 0
}

fn ungraded(n: &&i8) -> bool {
    **n == 0
}

fn no_pools(p: &&Pools) -> bool {
    p.is_empty()
}

fn untrained(s: &&Skills) -> bool {
    s.is_empty()
}

fn unmarked(marks: &&PerStat<i32>) -> bool {
    marks.iter().all(|(_, n)| n == 0)
}

fn unaffected(e: &&Effects) -> bool {
    e.is_empty()
}

fn healthy(d: &&Diseases) -> bool {
    d.is_empty()
}

fn undamaged(d: &&StatDamage) -> bool {
    d.is_none()
}

fn never_drained(d: &&PerStat<u8>) -> bool {
    undrained(d)
}

fn unskilled(w: &&WeaponSkills) -> bool {
    w.is_empty()
}

fn neutral(s: &&CombatStance) -> bool {
    s.is_neutral()
}

fn no_free_blows(f: &&FreeBlows) -> bool {
    f.is_none()
}

fn no_talents(t: &&Talents) -> bool {
    t.is_empty()
}

fn no_spells(s: &&BTreeMap<SpellId, u8>) -> bool {
    s.is_empty()
}

fn unspoken(t: &&Talk) -> bool {
    t.is_new()
}

fn no_tallies(t: &&Tallies) -> bool {
    t.is_empty()
}
