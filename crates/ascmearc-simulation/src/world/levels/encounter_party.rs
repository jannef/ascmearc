//! Who comes when an entry is drawn ([`World::comers`]), and how they are put on the land
//! ([`World::bring_party`]): the same for a meeting on the map (`encounter_area.rs`) and for those
//! who come walking (`encounter_walk.rs`).
//!
//! - **A one-off party** stays where it was left: drawn again in that square, it is met again;
//!   anywhere else others come.
//! - **A band** (an entry with `grows`) is one party all through the run, met wherever its entry is
//!   drawn: its members are brought from where they are, underground too. An ally of the player is
//!   no longer one of them.
//!
//! Nothing happens to a band while it is away: what the days brought (`[band]` in
//! `data/encounters.toml`) is worked out as it comes.
//!
//! - **Recruits**, one for each `recruit_days` since it was met, until each of its types is as many
//!   as its dice allow.
//! - **Its level**: its strongest is raised to the player's level, `known` more if they have met,
//!   the others by as many ([`crate::world::Actor::keep_pace`]); never lowered. What a recruit
//!   carries is of that level.
//! - **Its wounds** are healed after a day.
//! - **Wiped out**, nobody comes for `rest_days` ([`World::party_dies`]); then a new band does.

use super::encounter::Party;
use crate::content::{CreatureId, CreatureSpawn, EncounterEntry, SURFACE, local_area_id};
use crate::gear;
use crate::geom::{Dir, Pos};
use crate::rng::Rng;
use crate::time::{DAY, Duration};
use crate::world::levels::travel::make_creature;
use crate::world::{Actor, ActorId, Actors, World};

/// The types of the first `n` who join a band of `entry` with members of types `alive`: those its
/// dice allow and it lacks, in its rows' order.
fn recruits(entry: &EncounterEntry, alive: &[CreatureId], n: u64) -> Vec<CreatureId> {
    (entry.group.iter())
        .flat_map(|&(creature, dice)| {
            let most = usize::try_from(dice.max()).unwrap_or(0);
            let have = alive.iter().filter(|&&c| c == creature).count();
            std::iter::repeat_n(creature, most.saturating_sub(have))
        })
        .take(usize::try_from(n).unwrap_or(usize::MAX))
        .collect()
}

impl Party {
    /// Its living members, wherever they are; one who follows a master is no longer one of them.
    pub(super) fn left<'a>(&'a self, actors: &'a Actors) -> impl Iterator<Item = &'a Actor> {
        (self.members.iter())
            .filter_map(|id| actors.get(id))
            .filter(|a| a.master().is_none())
    }
}

impl World {
    /// Who comes when `entry` is drawn in the map's square `cell`: those of an earlier party, and
    /// the types of the new ones (the lead's first in a new party). `None` if nobody does.
    pub(super) fn comers(
        &mut self,
        entry: &EncounterEntry,
        cell: Pos,
    ) -> Option<(Vec<ActorId>, Vec<CreatureId>)> {
        self.forget_parties();
        let known = self.known_party(entry, cell);
        if !entry.grows {
            let new = match known.is_empty() {
                true => self.roll_members(entry)?,
                false => Vec::new(),
            };
            return Some((known, new));
        }
        let Some(band) = self.state.parties.iter().find(|p| p.entry == entry.id) else {
            return Some((known, self.roll_members(entry)?));
        };
        if known.is_empty() {
            return None;
        }
        let away = band
            .met
            .map_or(0, |met| self.state.time.since(met).as_seconds() / DAY);
        let alive: Vec<CreatureId> = (known.iter())
            .map(|id| self.state.actors[id].true_type())
            .collect();
        let days = self.content.meetings()?.band.recruit_days;
        Some((known, recruits(entry, &alive, away / days)))
    }

    /// The living members of earlier parties of `entry`: a band's wherever they are, another's met
    /// in the square of `cell` and still on the walk.
    pub(super) fn known_party(&self, entry: &EncounterEntry, cell: Pos) -> Vec<ActorId> {
        let area = local_area_id(cell);
        (self.state.parties.iter())
            .filter(|p| p.entry == entry.id && (entry.grows || p.area == area))
            .flat_map(|p| p.left(&self.state.actors))
            .filter(|a| entry.grows || a.level == SURFACE)
            .map(|a| a.id)
            .collect()
    }

    /// Forgets the parties with nobody left, a band once its road has rested.
    fn forget_parties(&mut self) {
        let content = self.content.clone();
        let state = &mut *self.state;
        let view = content.view(&state.campaign);
        let (actors, now) = (&state.actors, state.time);
        let rest = |p: &Party| {
            let grows = (view.encounter_entry(&p.entry)).is_some_and(|(_, e)| e.grows);
            let days = content.meetings().map_or(0, |m| m.band.rest_days);
            grows && (p.met).is_some_and(|met| now < met + Duration::seconds(days * DAY))
        };
        (state.parties).retain(|p| p.left(actors).next().is_some() || rest(p));
    }

    /// The player meets actor `id`, and its party with it, if it came with one.
    pub(in crate::world) fn party_met(&mut self, id: ActorId) {
        let now = self.state.time;
        if let Some(party) = (self.state.parties.iter_mut()).find(|p| p.members.contains(&id)) {
            party.met = Some(now);
        }
    }

    /// Actor `id` died: if it was the last of its party, the party met its end now.
    pub(in crate::world) fn party_dies(&mut self, id: ActorId) {
        let actors = &self.state.actors;
        let last = (self.state.parties.iter())
            .any(|p| p.members.contains(&id) && p.left(actors).next().is_none());
        if last {
            self.party_met(id);
        }
    }

    /// Makes a new member of `entry`'s party on the surface at `pos`, of the first type given. The
    /// lead's type, the second, speaks the entry's voice (villagers all). A band's gear is of
    /// `level`, another's of the place.
    fn make_member(
        &mut self,
        entry: &EncounterEntry,
        (creature, lead): (CreatureId, Option<CreatureId>),
        pos: Pos,
        level: u8,
    ) -> ActorId {
        let state = &mut *self.state;
        let mut spawn = CreatureSpawn {
            npc: entry.npc.clone().filter(|_| Some(creature) == lead),
            rolls_gear: !entry.grows,
            ..CreatureSpawn::bare(creature, pos)
        };
        if entry.grows {
            let key = format!("band/{}", state.next_actor_id);
            let pack = gear::equip(
                &self.content,
                &mut Rng::gear(state.seed, &key),
                &mut gear::condition::stream(state.seed, &key),
                (creature, level, &state.campaign),
            );
            (spawn.carry, spawn.equipment) = (pack.items, pack.equipment);
        }
        make_creature(state, &self.content, SURFACE, &spawn)
    }

    /// The party of `entry` that [`World::comers`] gave comes to `places` on the surface, in the
    /// square `cell`: each to a cell, with the route it walks there, as many as there are places.
    /// They know of nobody yet. Returns who came.
    pub(super) fn bring_party(
        &mut self,
        entry: &EncounterEntry,
        cell: Pos,
        (known, new): (&[ActorId], &[CreatureId]),
        places: impl Iterator<Item = (Pos, Vec<Dir>)>,
    ) -> Vec<ActorId> {
        let content = self.content.clone();
        let Some(rules) = content.meetings() else {
            return Vec::new();
        };
        let own = |c: CreatureId| content.creature(c).level;
        let types: Vec<CreatureId> = (known.iter())
            .map(|id| self.state.actors[id].true_type())
            .chain(new.iter().copied())
            .collect();
        let lead = self.lead_of(entry, new, cell);
        let of = |p: &Party| known.iter().any(|id| p.members.contains(id));
        let party = self.state.parties.iter().position(of);
        let met = party.and_then(|i| self.state.parties[i].met);
        let now = self.state.time;
        let healed = entry.grows && met.is_some_and(|met| now.since(met).as_seconds() >= DAY);
        // How far above its own level each is raised; a one-off party is as its types are.
        let strongest = types.iter().map(|&c| own(c)).max().unwrap_or(0);
        let more = if met.is_some() { rules.band.known } else { 0 };
        let level = (self.player_level().saturating_add(more)).max(strongest);
        let raised = if entry.grows { level - strongest } else { 0 };
        let mut members = Vec::new();
        for (i, (&creature, (pos, route))) in types.iter().zip(places).enumerate() {
            let id = match known.get(i) {
                Some(&id) => {
                    self.cross_to(id, SURFACE, pos);
                    id
                }
                None => self.make_member(entry, (creature, lead), pos, level),
            };
            let member = self.state.actors.get_mut(&id).expect("alive or just made");
            member.energy = 0;
            member.mind = Default::default();
            member.noticed.clear();
            member.patrol = crate::world::Patrol::new(&route);
            if raised > 0 {
                member.keep_pace(&content, own(creature) + raised);
            }
            if healed {
                member.hp = member.max_hp();
            }
            members.push(id);
        }
        let joined = members.get(known.len()..).unwrap_or_default();
        let area = local_area_id(cell);
        if let Some(party) = party.map(|i| &mut self.state.parties[i]) {
            party.area = area;
            party.members.extend(joined);
            // The days that brought them are spent.
            let spent = joined.len() as u64 * rules.band.recruit_days.get() * DAY;
            party.met = party.met.map(|met| met + Duration::seconds(spent));
        } else if !members.is_empty() {
            self.state.parties.push(Party {
                entry: entry.id.clone(),
                area,
                members: members.clone(),
                met: None,
            });
        }
        members
    }
}
