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
//! A band met face to face on the map and got away from ([`World::leave_band`]) is known from
//! then on, though none of those who have not been placed yet is made: their types are kept.
//!
//! Nothing happens to a band while it is away: what the days brought (`[band]` in
//! `data/encounters.toml`) is worked out as it comes.
//!
//! - **Recruits**, one for each `recruit_days` since it was met, until each of its types is as many
//!   as its dice allow.
//! - **Its level**: the strongest of its entry's types is raised to the player's level, `known` more
//!   if they have met, the others by as many ([`crate::world::Actor::grow_to`]), whoever of them is
//!   dead; never lowered. What a recruit
//!   carries is of that level.
//! - **Its wounds** are healed.
//! - **Its shout**, if it has lines for one (`[[table.entry.shout]]`): once each time it comes, as
//!   they and the player see each other ([`World::party_shouts`]).
//! - **Met, or wiped out** ([`World::party_dies`]), nobody comes for `rest_days`; then it does, or a
//!   new band.

use super::encounter::{Outcome, Party, Pending};
use crate::content::{
    Component, CreatureId, CreatureSpawn, EncounterEntry, SURFACE, data_line, local_area_id,
};
use crate::gear;
use crate::geom::{Dir, Pos};
use crate::lang::{Arg, Msg};
use crate::msg;
use crate::rng::{Rng, draw};
use crate::time::{DAY, Duration, GameTime};
use crate::world::levels::travel::make_creature;
use crate::world::{Actor, ActorId, ActorKey, Actors, World};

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

    /// Whether it was last met fewer than `days` days before `now`.
    fn rests(&self, now: GameTime, days: u64) -> bool {
        (self.met).is_some_and(|met| now < met + Duration::seconds(days * DAY))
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
        let days = self.content.meetings()?.band;
        if band.rests(self.state.time, days.rest_days) {
            return None;
        }
        let away = band
            .met
            .map_or(0, |met| self.state.time.since(met).as_seconds() / DAY);
        let mut new = band.unmade.clone();
        let alive: Vec<CreatureId> = (known.iter())
            .map(|id| self.state.actors[id].true_type())
            .chain(new.iter().copied())
            .collect();
        new.extend(recruits(entry, &alive, away / days.recruit_days));
        Some((known, new))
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

    /// The place among the parties of the one `entry` meets again with `known` of it: a band's
    /// is its entry's, whoever of it is made.
    pub(super) fn party_at(&self, entry: &EncounterEntry, known: &[ActorId]) -> Option<usize> {
        (self.state.parties.iter()).position(|p| match entry.grows {
            true => p.entry == entry.id,
            false => known.iter().any(|id| p.members.contains(id)),
        })
    }

    /// `pending`, of `entry`, was got away from. A band that both sides saw is known from now, and
    /// comes as many as it was.
    pub(super) fn leave_band(&mut self, entry: &EncounterEntry, pending: &Pending) {
        if !entry.grows || pending.outcome != Outcome::Met {
            return;
        }
        let i = self.party_at(entry, &[]).unwrap_or_else(|| {
            self.state.parties.push(Party {
                entry: entry.id.clone(),
                area: local_area_id(pending.cell),
                members: Vec::new(),
                unmade: Vec::new(),
                met: None,
                leaves: None,
                shout: None,
            });
            self.state.parties.len() - 1
        });
        let party = &mut self.state.parties[i];
        party.unmade.clone_from(&pending.members);
        party.met = Some(self.state.time);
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
            grows && p.rests(now, days)
        };
        (state.parties)
            .retain(|p| p.left(actors).next().is_some() || !p.unmade.is_empty() || rest(p));
    }

    /// The player meets actor `id`, and its party with it, if it came with one.
    pub(in crate::world) fn party_met(&mut self, id: ActorId) {
        let now = self.state.time;
        if let Some(party) = (self.state.parties.iter_mut()).find(|p| p.members.contains(&id)) {
            party.met = Some(now);
        }
    }

    /// One of each party come to the player shouts, once, as they see each other: of those the
    /// player sees who have noticed them and can speak (a voice, and a body that thinks).
    pub(in crate::world) fn party_shouts(&mut self) {
        let content = self.content.clone();
        let campaign = self.state.campaign.clone();
        for i in 0..self.state.parties.len() {
            let party = &self.state.parties[i];
            let Some(known) = party.shout else {
                continue;
            };
            let Some((_, entry)) = content.view(&campaign).encounter_entry(&party.entry) else {
                continue;
            };
            let able: Vec<(ActorId, usize)> = (party.left(&self.state.actors))
                .filter(|a| self.perception.shows(a.id))
                .filter(|a| a.noticed.contains_key(&ActorKey::PLAYER))
                .filter(|a| a.slotted(&content))
                .filter(|a| a.effects.denying(&content, &[Component::Verbal]).is_none())
                .filter_map(|a| {
                    let row = (entry.shouts.iter()).position(|s| s.by() == a.true_type())?;
                    Some((a.id, row))
                })
                .collect();
            if able.is_empty() {
                continue;
            }
            let mut rng = draw!(self, "shout");
            let (id, row) = able[rng.index(able.len())];
            let (when, lines) = entry.shouts[row].lines(known);
            let n = rng.index(lines.len());
            let line = data_line::encounter_shout(&campaign, &entry.id, row, when, n);
            let who = self.called_phrase(&self.state.actors[&id]);
            self.state.parties[i].shout = None;
            self.say(
                Msg::new(msg::talk::MUTTERS)
                    .role("who", who)
                    .role("verb", msg::talk::VERB_SHOUTS)
                    .role("line", Arg::said(line)),
            );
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
        let party = self.party_at(entry, known);
        let met = party.and_then(|i| self.state.parties[i].met);
        let shout = (!entry.shouts.is_empty()).then_some(met.is_some());
        let healed = entry.grows && met.is_some();
        // How far above its own level each is raised, by the strongest of the entry's types, there
        // or dead; a one-off party is as its types are.
        let strongest = (entry.group.iter().map(|g| own(g.0)))
            .chain(types.iter().map(|&c| own(c)))
            .max()
            .unwrap_or(0);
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
            member.grow_to(&content, own(creature) + raised);
            if healed {
                member.hp = member.max_hp();
            }
            members.push(id);
        }
        let joined = members.get(known.len()..).unwrap_or_default();
        let area = local_area_id(cell);
        if let Some(party) = party.map(|i| &mut self.state.parties[i]) {
            party.area = area;
            party.leaves = None;
            party.shout = shout;
            party.members.extend(joined);
            // Those not made before come first; the days that brought the rest are spent.
            let waited = joined.len().min(party.unmade.len());
            party.unmade.drain(..waited);
            let spent = (joined.len() - waited) as u64 * rules.band.recruit_days.get() * DAY;
            party.met = party.met.map(|met| met + Duration::seconds(spent));
        } else if !members.is_empty() {
            self.state.parties.push(Party {
                entry: entry.id.clone(),
                area,
                members: members.clone(),
                unmade: Vec::new(),
                met: None,
                leaves: None,
                shout,
            });
        }
        members
    }
}
