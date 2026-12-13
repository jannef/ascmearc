//! How an [`Actor`] saves (#3271): every field, in the order the fields had when all of them
//! were inline, so a save and a state hash hold the bytes they held before the rare fields moved
//! into their block (`world/turn/actor_rare.rs`). Writing borrows the fields ([`Out`]); reading
//! fills [`In`] and moves it into an actor.

use super::actor::{Actor, ActorId, ActorKey, ActorKind, Mind, Noticed, Patrol};
use super::actor_derived::{Inputs, Locked, RareInputs};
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
use crate::skills::{Skills, Trained};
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
            resources: i.resources,
            stat_marks: i.stat_marks,
            diseases: i.diseases,
            drained: i.drained,
            faction_override: i.faction_override,
            summoner: i.summoner,
            split_from: i.split_from,
            risen: i.risen,
            alignment: i.alignment,
            alignment_override: i.alignment_override,
            faith: i.faith,
            free_blows: i.free_blows,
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
            inputs: Locked::new(RareInputs {
                underneath: i.underneath,
                damage: i.damage,
                ally: i.ally,
                satiation: i.satiation,
                talents: i.talents,
            }),
        };
        Actor {
            id: i.id,
            key: i.key,
            kind: i.kind,
            level: i.level,
            pos: i.pos,
            patrol: i.patrol,
            energy: i.energy,
            heard: i.heard,
            mind: i.mind,
            noticed: i.noticed,
            waited: i.waited,
            hp: i.hp,
            regen: i.regen,
            mana: i.mana,
            mana_regen: i.mana_regen,
            weapon_skills: i.weapon_skills,
            stance: i.stance,
            spells: i.spells,
            frozen_at: i.frozen_at,
            rare: rare.boxed(),
            // Made as the world is assembled (`World::assemble`).
            inputs: Locked::new(Inputs {
                creature: i.creature,
                inventory: crate::inventory::Inventory::unsummed(i.inventory, i.equipment),
                stats: i.stats,
                hp_base: i.hp_base,
                mana_base: i.mana_base,
                skills: i.skills,
                effects: i.effects,
                grade: i.grade,
            }),
            derived: Default::default(),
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
    #[serde(default)]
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
    spells: BTreeMap<SpellId, Trained>,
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
    underneath: &'a Option<Underneath>,
    level: &'a Ident,
    pos: &'a Pos,
    patrol: &'a Option<Patrol>,
    energy: &'a i64,
    heard: &'a Vec<Heard>,
    mind: &'a Mind,
    #[serde(serialize_with = "noticed")]
    noticed: &'a Noticed,
    waited: &'a bool,
    inventory: &'a [Stack],
    equipment: &'a Equipment,
    stats: &'a Stats,
    hp: &'a i32,
    hp_base: &'a i32,
    regen: &'a u32,
    mana: &'a i32,
    mana_base: &'a i32,
    mana_regen: &'a u32,
    resources: &'a Pools,
    skills: &'a Skills,
    stat_marks: &'a PerStat<i32>,
    effects: &'a Effects,
    diseases: &'a Diseases,
    damage: &'a StatDamage,
    drained: &'a PerStat<u8>,
    weapon_skills: &'a WeaponSkills,
    faction_override: &'a Option<FactionId>,
    grade: &'a i8,
    summoner: &'a Option<ActorId>,
    split_from: &'a Option<Split>,
    ally: &'a Option<Ally>,
    risen: &'a Option<GameTime>,
    alignment: &'a Option<Score>,
    alignment_override: &'a Option<Alignment>,
    faith: &'a Option<FaithId>,
    satiation: &'a Option<Satiation>,
    stance: &'a CombatStance,
    free_blows: &'a FreeBlows,
    talents: &'a Talents,
    boons: &'a Vec<Taken>,
    spells: &'a BTreeMap<SpellId, Trained>,
    streak: &'a Option<Streak>,
    npc: &'a Option<Ident>,
    talk: &'a Talk,
    home: &'a Option<Ident>,
    rage_sleeps: &'a Option<GameTime>,
    tallies: &'a Tallies,
    planted: &'a Option<Planted>,
    gathered: &'a Option<Gathered>,
    truce: &'a Option<Truce>,
    shield: &'a Option<Shield>,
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
            mind: &a.mind,
            noticed: &a.noticed,
            waited: &a.waited,
            inventory: a.inventory.stacks(),
            equipment: a.inventory.equipment(),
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
            frozen_at: &a.frozen_at,
        }
    }
}

fn noticed<S: Serializer>(n: &&Noticed, s: S) -> Result<S::Ok, S::Error> {
    super::actor_key::save_noticed(n, s)
}
