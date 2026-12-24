//! Overworld encounters (`docs/dev/creatures.md`): the roll by time, the two lookouts, the four
//! outcomes, the pending choice that must be answered ([`crate::action::Action::Encounter`]),
//! evading, and the dev `meet`. Where everyone stands when a fight opens is `encounter_area.rs`.
//!
//! - **The roll** ([`World::meet_tick`]): one for the time each turn on the map or on the walk
//!   under it (`world:0`: its square is the cell) took, whatever the
//!   player did in it (a step, a rest, a forage, work), as the turn ends; on a cell with a local
//!   area that is no location (no `stairs`: a steading's square rolls nothing, as a town's), in a
//!   campaign with tables, with nothing pending. The landscape's rate (basis points an hour) ×
//!   the turn's seconds × the phase's percent × each matching table's `rate_percent`, a rest's at
//!   `[rest] rate_percent` of it, drawn exactly (one `below` of [`OUT_OF`]) on the `encounters`
//!   stream (made on the first roll), before anything of the place is read; then the matching
//!   tables' entries by weight (one `below`), and each group row's dice. On the walk the party
//!   sets out for the player (`encounter_walk.rs`); what follows here is the map's.
//! - A resting player's lookout is by ear alone ([`World::sleepers_lookout`]) and the party always
//!   finds them: made, met; failed, ambushed. Any other keeps a traveller's. What the encounter
//!   says stops a run, a rest, a forage, and a work.
//! - **The lookouts** ([`World::lookouts`]): two `check::check`s on the gameplay stream, the
//!   player's then the party's, only for a hostile entry. Made / failed: the drop; both: met; the
//!   party alone: ambushed; neither: they pass each other by (nothing happens, nothing is said).
//! - **The pending choice** ([`Pending`], `WorldState::encounter`): the drop, met, a peaceful or
//!   a wildlife party wait for `encounter:CHOICE`; every other action but the free ones is
//!   refused ([`World::refuse_pending`]). Ambushed and a failed evade never pend: the area opens.
//! - **Opening** happens after the action's turn (`World::encounter_tick`, one line in
//!   `World::after_action`), so the detour's or the wait's time passes on the overworld, never in
//!   the area.

use crate::check;
use crate::chunk::Chunk;
use crate::content::{
    ActionKind, BASE_TURN, Content, CreatureId, EncounterEntry, EncounterTable, EncounterWhen,
    EntryStance, Landscape, LevelKind, SURFACE, Trait, View, local_area_id,
};
use crate::daylight::{self, DayPhase};
use crate::geom::{Dir, Pos};
use crate::lang::{Arg, MessageId, Msg};
use crate::msg;
use crate::rng::Rng;
use crate::rng::draw;
use crate::skills::{Effect, Use};
use crate::stats::Stat;
use crate::weather::Weather;
use crate::world::{ActorId, Spent, World};
use serde::{Deserialize, Serialize};

/// What the player answers a pending encounter with (`encounter:CHOICE`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Choice {
    /// Lie in wait: the party walks into the player's ambush (the drop only).
    Ambush,
    /// Talk your way past: a Bluff check (`talk_past.rs`; a flagged entry, met, trained only).
    Bluff,
    /// Slip past or away: a check.
    Evade,
    /// Stand and fight.
    Fight,
    /// Hail travellers.
    Hail,
    /// Hunt animals.
    Hunt,
    /// Pass by travellers or animals.
    Pass,
}

impl Choice {
    pub const ALL: &[Choice] = &[
        Choice::Ambush,
        Choice::Bluff,
        Choice::Evade,
        Choice::Fight,
        Choice::Hail,
        Choice::Hunt,
        Choice::Pass,
    ];

    /// Its id in action text: `ambush`.
    pub const fn id(self) -> &'static str {
        match self {
            Choice::Ambush => "ambush",
            Choice::Bluff => "bluff",
            Choice::Evade => "evade",
            Choice::Fight => "fight",
            Choice::Hail => "hail",
            Choice::Hunt => "hunt",
            Choice::Pass => "pass",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|c| c.id() == id)
    }
}

/// How a pending encounter came about: what the player may answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// The player saw them first.
    Drop,
    /// Each saw the other.
    Met,
    /// Travellers.
    Peaceful,
    /// Animals.
    Wildlife,
}

impl Outcome {
    /// Its id (dumps): `drop`.
    pub const fn id(self) -> &'static str {
        match self {
            Outcome::Drop => "drop",
            Outcome::Met => "met",
            Outcome::Peaceful => "peaceful",
            Outcome::Wildlife => "wildlife",
        }
    }

    /// The choices it offers anyone, in the dialog's order (`talk_past::offered` adds Bluff's).
    pub const fn choices(self) -> &'static [Choice] {
        match self {
            Outcome::Drop => &[Choice::Ambush, Choice::Evade, Choice::Fight],
            Outcome::Met => &[Choice::Evade, Choice::Fight],
            Outcome::Peaceful => &[Choice::Hail, Choice::Pass],
            Outcome::Wildlife => &[Choice::Hunt, Choice::Pass],
        }
    }
}

/// The dev `meet:ENTRY:OUTCOME`'s forced outcome of the lookouts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Forced {
    Drop,
    Met,
    Ambushed,
    Pass,
}

impl Forced {
    pub const ALL: &[Forced] = &[Forced::Drop, Forced::Met, Forced::Ambushed, Forced::Pass];

    pub const fn id(self) -> &'static str {
        match self {
            Forced::Drop => "drop",
            Forced::Met => "met",
            Forced::Ambushed => "ambushed",
            Forced::Pass => "pass",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|c| c.id() == id)
    }
}

/// An encounter the player must answer (saved: a quit mid-question resumes on it).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pending {
    /// The entry's id in the run's campaign's tables.
    pub entry: String,
    /// The overworld cell: its local area is where a fight opens.
    pub cell: Pos,
    /// The side of the area the player arrives on (the step's opposite).
    pub side: Dir,
    pub outcome: Outcome,
    /// The party's types, as rolled; empty for a known party.
    pub members: Vec<CreatureId>,
    /// The area holds this party already, one the player has met.
    pub known: bool,
    /// Met while the player rested: they woke to the party.
    pub woken: bool,
}

/// A party made by an encounter, on its area's level (saved): who to place again when the same
/// entry is met there, and the dev dumps' `of encounter ID`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Party {
    pub entry: String,
    /// The square it was met in, by its local area's id (`local:x,y`); its members are on the
    /// walk.
    pub area: String,
    pub members: Vec<ActorId>,
    /// The player has met it: on the walk it may come and go unnoticed.
    pub met: bool,
}

/// How a fight opens (`encounter_area.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::world) enum How {
    Fight,
    Ambush,
    Ambushed,
    Close,
    Hail,
    Hunt,
}

/// An area to open once the action's turn has run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::world) struct Opening {
    pub pending: Pending,
    pub how: How,
}

/// What the player is shown of a pending encounter ([`crate::perception::PerceptionView::encounter`]):
/// the one dialog's text and choices. The app titles it by the name and labels each choice by
/// the outcome ("Give them the slip" when each saw the other; `ui/encounter.rs`), and renders
/// both in the language shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EncounterView {
    /// The entry's name, by its key ([`party_name`]): "a band of footpads".
    pub name: Arg,
    pub outcome: Outcome,
    /// What the player is told, with the line for a party met again after it.
    pub text: Msg,
    pub choices: Vec<Choice>,
}

/// The party spotted "ahead" as the way there is: on the road, on the trail, or across the land.
fn spotted(landscape: Option<Landscape>) -> MessageId {
    match landscape {
        Some(Landscape::Road) => msg::levels::SPOT_ON_ROAD,
        Some(Landscape::Forest | Landscape::DenseForest) => msg::levels::SPOT_ON_TRAIL,
        _ => msg::levels::SPOT_AHEAD,
    }
}

/// The ambush, from the cover the land gives.
fn set_upon(landscape: Option<Landscape>) -> MessageId {
    match landscape {
        Some(Landscape::Road) => msg::levels::SET_UPON_ROADSIDE,
        Some(Landscape::Forest | Landscape::DenseForest) => msg::levels::SET_UPON_UNDERGROWTH,
        Some(Landscape::Hills) => msg::levels::SET_UPON_HILLS,
        Some(Landscape::Swamp) => msg::levels::SET_UPON_REEDS,
        _ => msg::levels::SET_UPON_GRASS,
    }
}

/// A party lost, where the land lets it be.
fn lost_in(landscape: Option<Landscape>) -> MessageId {
    match landscape {
        Some(Landscape::Road) => msg::levels::LOSE_THEM_BYWAYS,
        Some(Landscape::Forest | Landscape::DenseForest) => msg::levels::LOSE_THEM_WOODS,
        Some(Landscape::Hills) => msg::levels::LOSE_THEM_HILLS,
        Some(Landscape::Swamp) => msg::levels::LOSE_THEM_MARSH,
        _ => msg::levels::LOSE_THEM_GRASS,
    }
}

/// Entry `entry`'s name, of campaign `campaign`'s tables: its `name`, as the data writes it,
/// article and all ("a band of footpads"), a line of data by its key
/// (`data_line::encounter_name`), so a saved line renders in any language.
pub(crate) fn party_name(campaign: &str, entry: &EncounterEntry) -> Arg {
    Arg::said(crate::content::data_line::encounter_name(
        campaign, &entry.id,
    ))
}

/// An encounter's party in a line, by its name ([`party_name`]).
fn party(id: MessageId, name: Arg) -> Msg {
    Msg::new(id).role("party", name)
}

/// What the player is told of a party `name` met with `outcome` on `landscape`.
fn told(outcome: Outcome, name: Arg, landscape: Option<Landscape>, woken: bool) -> Msg {
    let id = match (woken, outcome) {
        (true, Outcome::Drop | Outcome::Met) => msg::levels::WAKE_CLOSE_BY,
        (true, Outcome::Peaceful) => msg::levels::WAKE_AT_CAMP,
        (true, Outcome::Wildlife) => msg::levels::WAKE_NEAR_CAMP,
        (false, Outcome::Drop) => spotted(landscape),
        (false, Outcome::Met) => msg::levels::SEE_EACH_OTHER,
        (false, Outcome::Peaceful) => msg::levels::MEET_ON_WAY,
        (false, Outcome::Wildlife) => msg::levels::COME_UPON,
    };
    party(id, name)
}

/// The view of `pending`, its entry named by `name`, offering `choices`: what the player is
/// told, with the line for a party met again after it.
pub(crate) fn view(
    pending: &Pending,
    name: Arg,
    landscape: Option<Landscape>,
    choices: &[Choice],
) -> EncounterView {
    let text = told(pending.outcome, name.clone(), landscape, pending.woken);
    let text = if pending.known {
        Msg::new(msg::levels::TOLD_KNOWN)
            .role("told", text)
            .role("known", msg::levels::KNOWN)
    } else {
        text
    };
    EncounterView {
        name,
        outcome: pending.outcome,
        text,
        choices: choices.to_vec(),
    }
}

/// What a cell and the moment are, for a table's `when`.
pub(super) struct Here {
    region: Option<String>,
    landscape: Landscape,
    terrain: crate::content::TerrainId,
    phase: DayPhase,
    weather: Weather,
    level: u8,
    days: u32,
}

/// What the roll is drawn out of: a rate of a certain chance (basis points an hour) × an hour's
/// seconds × 100 percent.
pub(super) const OUT_OF: u32 = 10_000 * 3600 * 100;

impl World {
    /// After the player's action: the area an encounter opens, if one does (perceived at once).
    /// One line in `World::after_action`.
    pub(in crate::world) fn encounter_tick(&mut self, events: &mut Vec<crate::action::Event>) {
        let opening = self.action.opening.take();
        if let Some(opening) = opening.filter(|_| !self.run_over()) {
            self.open_encounter(opening, events);
        }
    }

    /// The roll as a turn that took `seconds` ends (module docs; one line in
    /// [`World::run_turn`]). Draws nothing off the map and the walk, without the campaign's
    /// tables, at a rate of 0, or while an encounter is pending or an area is to open.
    pub(in crate::world) fn meet_tick(&mut self, seconds: u64) {
        let busy = self.state.encounter.is_some() || self.action.opening.is_some();
        if busy || self.state.death.is_some() || !(self.on_map() || self.on_walk()) {
            return;
        }
        let content = self.content.clone();
        let Some(rules) = content.meetings() else {
            return;
        };
        let share = if self.resting() {
            rules.rest_percent
        } else {
            100
        };
        let chance = |rate: u64| rate * seconds * u64::from(share);
        // The highest rate the tables allow: the place and the moment are read only under it.
        let Some(most) = rules.highest(content.view(&self.state.campaign)) else {
            return;
        };
        if chance(most) == 0 {
            return;
        }
        let roll = u64::from(self.encounters_rng().below(OUT_OF));
        if roll >= chance(most) {
            return;
        }
        if let Some((here, tables, rate)) = self.odds(&content)
            && roll < chance(rate)
        {
            self.draw_entry(&tables, &here);
        }
    }

    /// Whether the player is on the overworld map.
    fn on_map(&self) -> bool {
        self.state.current().kind() == LevelKind::Overworld
    }

    /// Whether the player is on the walk's surface.
    fn on_walk(&self) -> bool {
        self.state.current_level == SURFACE
    }

    /// The map's cell the player is on, or the one whose square of the walk they are in.
    fn square(&self) -> Option<Pos> {
        let at = self.player_pos();
        let c = Chunk::of(at);
        (self.on_map().then_some(at)).or_else(|| self.on_walk().then_some(Pos::new(c.x, c.y)))
    }

    /// What a roll where the player is goes by: the place and the moment, the matching tables, and
    /// the rate in basis points an hour (the land's, by the phase's percent and each table's);
    /// `None` where nothing is rolled (the module docs' roll).
    fn odds<'c>(&self, content: &'c Content) -> Option<(Here, Vec<&'c EncounterTable>, u64)> {
        let here = self.open(self.square()?)?;
        let rules = content.meetings()?;
        let tables = self.matching(content.view(&self.state.campaign), &here);
        let rate = (tables.iter()).fold(rules.rate_in(here.landscape, here.phase), |r, t| {
            r * u64::from(t.rate_percent) / 100
        });
        Some((here, tables, rate))
    }

    /// The map's cell `cell` and the moment, where a roll is made on it, or in its square on the
    /// walk: open land. A hidden location still rolls on the map, but on the walk its way in lies
    /// there.
    pub(super) fn open(&self, cell: Pos) -> Option<Here> {
        let placed = || (self.content).placed_at(&self.state.campaign, Chunk::new(cell.x, cell.y));
        (self.here(cell)).filter(|h| !self.location(h) && !(self.on_walk() && placed().is_some()))
    }

    /// A roll made: the matching tables' entries whose own `when` holds, one by weight (one
    /// draw), met on the player's cell of the map, or setting out for them on the walk.
    fn draw_entry(&mut self, tables: &[&EncounterTable], here: &Here) {
        let entries: Vec<&EncounterEntry> = (tables.iter())
            .flat_map(|t| &t.entries)
            .filter(|e| self.when_holds(&e.when, here))
            .collect();
        // The stream is made on its first draw: none while nothing weighs anything.
        if entries.iter().all(|e| e.weight == 0) {
            return;
        }
        let Some(&entry) = self.encounters_rng().weighted(&entries, |e| e.weight) else {
            return;
        };
        match self.on_walk() {
            true => self.send_party(entry),
            false => self.meet(entry, None),
        }
    }

    /// The `encounters` stream, made on the first draw.
    pub(super) fn encounters_rng(&mut self) -> &mut Rng {
        let seed = self.state.seed;
        (self.state.encounters).get_or_insert_with(|| Rng::stream(seed, "encounters"))
    }

    /// The cell and the moment for the tables; `None` off a cell with a local area.
    fn here(&self, cell: Pos) -> Option<Here> {
        let area = self
            .content
            .local_area(&self.state.campaign, &local_area_id(cell))?;
        let over = self.state.weather_override.as_ref();
        let now = crate::weather::conditions(
            self.state.seed,
            self.state.time,
            self.state.climate(&self.content),
            over,
        );
        let start =
            (self.content.scenario(&self.state.scenario)).map_or(self.state.time, |s| s.start);
        let days = self.state.time.since(start).as_seconds() / crate::time::DAY;
        Some(Here {
            region: area.overworld.region_at(cell).map(str::to_string),
            landscape: area.landscape,
            terrain: area.terrain,
            phase: daylight::phase(&crate::light::Sun::at(self.state.time, self.content.sky())),
            weather: now.weather,
            level: self.player_level(),
            days: u32::try_from(days).unwrap_or(u32::MAX),
        })
    }

    /// Whether the cell is a location (its terrain has a way in, `stairs`: a town, a dungeon's
    /// mouth, a steading), where nothing is rolled even when it has a local area.
    fn location(&self, here: &Here) -> bool {
        self.content.terrain(here.terrain).stairs.is_some()
    }

    /// The campaign's tables whose `when` holds here, less those a kept one `replaces`.
    fn matching<'c>(&self, view: View<'c, '_>, here: &Here) -> Vec<&'c EncounterTable> {
        let kept: Vec<&EncounterTable> = (view.encounter_tables())
            .filter(|t| self.when_holds(&t.when, here))
            .collect();
        let replaced: Vec<&String> = kept.iter().flat_map(|t| &t.replaces).collect();
        kept.into_iter()
            .filter(|t| !replaced.contains(&&t.id))
            .collect()
    }

    /// Whether `when` holds here and now.
    fn when_holds(&self, when: &EncounterWhen, here: &Here) -> bool {
        let quests = &self.state.quests;
        let active =
            |q: &String| (quests.record(q)).is_some_and(|r| r.stage == crate::world::Stage::Active);
        let done = |q: &String| {
            (quests.record(q))
                .is_some_and(|r| r.completed > 0 || r.stage == crate::world::Stage::Done)
        };
        (when.regions.is_empty()
            || here
                .region
                .as_ref()
                .is_some_and(|r| when.regions.contains(r)))
            && (when.landscapes.is_empty() || when.landscapes.contains(&here.landscape))
            && (when.terrains.is_empty() || when.terrains.contains(&here.terrain))
            && (when.phase.is_empty() || when.phase.contains(&here.phase))
            && (when.weather.is_empty() || when.weather.contains(&here.weather))
            && when.level_max.is_none_or(|m| here.level <= m)
            && when.quest_active.as_ref().is_none_or(active)
            && when.quest_done.as_ref().is_none_or(done)
            && (when.quest_not.as_ref()).is_none_or(|q| quests.record(q).is_none())
            && (when.quest_variant.as_ref()).is_none_or(|(q, v)| {
                (quests.record(q)).is_some_and(|r| {
                    (r.roll.as_ref()).is_some_and(|roll| roll.variant.as_ref() == Some(v))
                })
            })
            && (when.revealed.as_ref()).is_none_or(|h| self.state.revealed.contains(h))
            && (when.hidden.as_ref()).is_none_or(|h| !self.state.revealed.contains(h))
            && when.after_days.is_none_or(|d| here.days >= d)
            && when.before_days.is_none_or(|d| here.days < d)
    }

    /// The ids of the tables that match where the player is now (dev dumps).
    pub fn encounter_tables_here(&self) -> Vec<String> {
        let here = self.square().and_then(|cell| self.here(cell));
        (here
            .iter()
            .flat_map(|here| self.matching(self.view(), here)))
        .map(|t| t.id.clone())
        .collect()
    }

    /// The ids of the entries a roll where the player is could draw now: the matching tables'
    /// entries whose own `when` holds (dev; tests).
    #[cfg(test)]
    pub fn encounter_entries_here(&self) -> Vec<String> {
        let here = self.square().and_then(|cell| self.here(cell));
        (here.iter())
            .flat_map(|here| {
                (self
                    .matching(self.view(), here)
                    .into_iter()
                    .flat_map(|t| &t.entries))
                .filter(|e| self.when_holds(&e.when, here))
                .map(|e| e.id.clone())
            })
            .collect()
    }

    /// The encounter rate where the player is now, in basis points an hour, with the phase and
    /// the matching tables (dev dumps); `None` where nothing is rolled.
    pub fn encounter_rate_here(&self) -> Option<u64> {
        let (_, _, rate) = self.odds(&self.content)?;
        (self.view().encounter_tables().next().is_some()).then_some(rate)
    }

    /// The entry of the encounter that made actor `id`, if one did (dev dumps).
    pub fn party_of(&self, id: ActorId) -> Option<&str> {
        (self.state.parties.iter())
            .find(|p| p.members.contains(&id))
            .map(|p| p.entry.as_str())
    }

    /// The living members of earlier parties of `entry` met in the square of `cell`, still on
    /// the walk.
    pub(super) fn known_party(&self, entry: &str, cell: Pos) -> Vec<ActorId> {
        let area = local_area_id(cell);
        (self.state.parties.iter())
            .filter(|p| p.entry == entry && p.area == area)
            .flat_map(|p| &p.members)
            .copied()
            .filter(|id| {
                self.state
                    .actors
                    .get(id)
                    .is_some_and(|a| a.level == SURFACE)
            })
            .collect()
    }

    /// The type that leads a party of `entry` (rolled as `members`, or the known one in the
    /// area of `cell`): the entry's `lead`, else the first member (a `draw`'s first drawn).
    pub(super) fn lead_of(
        &self,
        entry: &EncounterEntry,
        members: &[CreatureId],
        cell: Pos,
    ) -> Option<CreatureId> {
        let known = || {
            (self.known_party(&entry.id, cell).first())
                .and_then(|id| self.state.actors.get(id))
                .map(|a| a.creature)
        };
        entry
            .lead
            .or_else(|| members.first().copied())
            .or_else(known)
    }

    /// A `draw` entry's members (the `encounters` stream: the count's dice, then `danger::draw`
    /// for each): the branch's population at the draw's danger with its odds, uniques and types
    /// not hostile to the player left out (as a hoard's guardians). Empty when nothing may be
    /// drawn.
    fn draw_members(&mut self, draw: &crate::content::EncounterDraw) -> Vec<CreatureId> {
        let content = self.content.clone();
        let Some(spawning) = (content.dungeon(&draw.pool)).and_then(|b| b.spawning.as_ref()) else {
            return Vec::new();
        };
        let player = content.ids().player;
        let fit = |list: Vec<crate::content::danger::Candidate>| -> Vec<_> {
            (list.into_iter())
                .filter(|&(c, ..)| !content.creature(c).unique)
                .filter(|&(c, ..)| {
                    player.is_some_and(|p| content.stance(c, p) == crate::content::Stance::Hostile)
                })
                .collect()
        };
        let once = self.state.progress.uniques.clone();
        let own = fit(content.candidates(&spawning.population, &once));
        let generic = fit(content.candidates(&spawning.generic, &once));
        let rng = self.encounters_rng();
        let n = draw.count.roll(rng).max(0);
        (0..n)
            .filter_map(|_| {
                let rng = self.encounters_rng();
                crate::content::danger::draw(rng, &own, &generic, draw.danger, &spawning.odds)
            })
            .collect()
    }

    /// Forgets the parties with nobody left.
    pub(super) fn forget_parties(&mut self) {
        let state = &mut *self.state;
        let actors = &state.actors;
        state
            .parties
            .retain(|p| p.members.iter().any(|m| actors.contains_key(m)));
    }

    /// The player knows of actor `id` from now on: of its party too, if it came with one.
    pub(in crate::world) fn party_met(&mut self, id: ActorId) {
        let of = |p: &&mut Party| p.members.contains(&id);
        if let Some(party) = self.state.parties.iter_mut().find(of) {
            party.met = true;
        }
    }

    /// The types of a new party of `entry`, its dice rolled, the lead first; `None` if nobody is
    /// drawn.
    pub(super) fn roll_members(&mut self, entry: &EncounterEntry) -> Option<Vec<CreatureId>> {
        let mut members = Vec::new();
        for &(creature, dice) in &entry.group {
            let n = dice.roll(self.encounters_rng()).max(0);
            members.extend(std::iter::repeat_n(creature, n as usize));
        }
        if let Some(draw) = &entry.draw {
            members = self.draw_members(draw);
        }
        // The lead first: it stands where the outcome puts the lead.
        if let Some(lead) = entry.lead {
            members.sort_by_key(|&c| c != lead);
        }
        (!members.is_empty()).then_some(members)
    }

    /// `entry` is met on the player's cell: the party rolled (or the known one), then the
    /// lookouts (or `forced`), and what comes of them. They arrive on the side they came from in
    /// their last step, else on the south. Parties with nobody left are forgotten first.
    fn meet(&mut self, entry: &EncounterEntry, forced: Option<Forced>) {
        let cell = self.player_pos();
        let side = self.state.last_step.map_or(Dir::S, Dir::opposite);
        let woken = self.resting();
        self.forget_parties();
        let known = !self.known_party(&entry.id, cell).is_empty();
        let members = match known {
            true => Vec::new(),
            false => match self.roll_members(entry) {
                Some(members) => members,
                None => return,
            },
        };
        let Some(lead) = self.lead_of(entry, &members, cell) else {
            return;
        };
        let outcome = match entry.stance {
            EntryStance::Peaceful => Some(Outcome::Peaceful),
            EntryStance::Wildlife => Some(Outcome::Wildlife),
            EntryStance::Hostile => {
                let (mine, theirs) = match forced {
                    Some(Forced::Drop) => (true, false),
                    Some(Forced::Met) => (true, true),
                    Some(Forced::Ambushed) => (false, true),
                    Some(Forced::Pass) => (false, false),
                    // Asleep: the party always finds the camp; woken in time, they meet.
                    None if woken => (self.sleepers_lookout(lead), true),
                    None => self.lookouts(lead),
                };
                match (mine, theirs) {
                    (true, false) => Some(Outcome::Drop),
                    (true, true) => Some(Outcome::Met),
                    (false, true) => None,
                    (false, false) => return,
                }
            }
        };
        let landscape = self.here(cell).map(|h| h.landscape);
        let area = local_area_id(cell);
        let mut parties = self.state.parties.iter();
        let met = known && parties.any(|p| p.entry == entry.id && p.area == area && p.met);
        let pending = Pending {
            entry: entry.id.clone(),
            cell,
            side,
            outcome: outcome.unwrap_or(Outcome::Met),
            members,
            known: met,
            woken,
        };
        let Some(outcome) = outcome else {
            // Ambushed: no question; the fight opens on the party's terms.
            let id = match woken {
                true => msg::levels::WAKE_UPON_YOU,
                false => set_upon(landscape),
            };
            self.say(party(id, party_name(&self.state.campaign, entry)));
            self.action.opening = Some(Opening {
                pending,
                how: How::Ambushed,
            });
            return;
        };
        let name = party_name(&self.state.campaign, entry);
        self.say(told(outcome, name, landscape, woken));
        if met {
            self.say(msg::levels::KNOWN);
        }
        self.state.encounter = Some(pending);
    }

    /// The two lookouts (gameplay stream, two draws each): whether the player sees the party
    /// first, and whether the party sees them. Marks Spot's and Survival's lookout, and
    /// Stealth's sneak when the party missed the player.
    fn lookouts(&mut self, lead: CreatureId) -> (bool, bool) {
        let content = self.content.clone();
        let Some(rules) = content.meetings() else {
            return (false, false);
        };
        let cell = self.player_pos();
        let Some(here) = self.here(cell) else {
            return (false, false);
        };
        let Some((theirs, theirs_against)) = self.their_lookout(lead) else {
            return (false, false);
        };
        let c = &rules.checks;
        let lead = content.creature(lead);
        let player = self.state.player();
        let talents = player.talent_mods(&content);
        let dark = c.dark(here.phase);
        let rain = c.wet(here.weather);
        let cover = rules.cover_of(here.landscape);
        let darkvision = (content.vision_profiles())
            .get(self.state.base_vision(&content))
            .is_some_and(|v| v.darkvision > 0);
        let mine_dark = if darkvision { dark / 2 } else { dark };
        let mine = player.check_modifier(&content, Stat::Willpower)
            + player.skill_effect(&content, Effect::Lookout)
            + talents.delving.notice_hidden.unwrap_or(0);
        let mine_against =
            c.difficulty + lead.skill_effect(&content, Effect::Stalk) + cover + mine_dark + rain;
        let mut rng = draw!(self, "encounter/lookouts/player");
        let saw = check::check(&mut rng, mine, mine_against);
        let seen = check::check(&mut rng, theirs, theirs_against);
        if self.trains(Use::Lookout) {
            self.train(Use::Lookout);
        }
        if !seen && self.trains(Use::Sneak) {
            self.train(Use::Sneak);
        }
        (saw, seen)
    }

    /// The party's lookout, as its edge and the number it needs (`None` off a cell with a local
    /// area or without meeting rules): by eye, the lead type's Willpower modifier + its `lookout`
    /// (Spot's), against `difficulty` + the player's `stalk` + cover + the dark (only for a lead
    /// without darkvision) + rain − `light` while the player's lantern burns at night or twilight.
    ///
    /// **The invisible player**, by the rule sight has in a
    /// dungeon: their lantern sheds no light, so no `light` (`light/cache.rs`); and the eyes of a
    /// lead that has them miss them (`unseen.rs::invisible_to`; nobody on the road is Seeing), so
    /// the party keeps watch by ear alone, as the resting player does
    /// ([`World::sleepers_lookout`], the sides swapped): the lead's Willpower modifier + its
    /// Listen (its type's `ears` and its Listen's `listen`, at most
    /// [`crate::skills::MAX_ENCOUNTER_BONUS`]; none for a deaf type)
    /// against `difficulty` + the player's `stalk` + rain. An eyeless lead watches as ever.
    pub(in crate::world) fn their_lookout(&self, lead: CreatureId) -> Option<(i32, i32)> {
        let content = &self.content;
        let rules = content.meetings()?;
        let here = self.here(self.player_pos())?;
        let c = &rules.checks;
        let player = self.state.player();
        let def = content.creature(lead);
        let rain = c.wet(here.weather);
        let stalk = player.skill_effect(content, Effect::Stalk);
        let willpower = def.stats.modifier(Stat::Willpower);
        let invisible = player.is(Trait::Invisible);
        if invisible && !content.kind_has(lead, Trait::Eyeless) {
            let ears = def.ears.map_or(0, |ears| {
                (ears + def.skill_effect(content, Effect::Listen))
                    .min(crate::skills::MAX_ENCOUNTER_BONUS)
            });
            return Some((willpower + ears, c.difficulty + stalk + rain));
        }
        let darkvision =
            (content.vision_profiles().get(def.vision)).is_some_and(|v| v.darkvision > 0);
        let dark = if darkvision { 0 } else { c.dark(here.phase) };
        let lit = here.phase != DayPhase::Day
            && !invisible
            && self.state.carried_light(content).is_some();
        let edge = willpower + def.skill_effect(content, Effect::Lookout);
        let needed = c.difficulty + stalk + rules.cover_of(here.landscape) + dark + rain
            - if lit { c.light } else { 0 };
        Some((edge, needed))
    }

    /// The resting player's lookout (gameplay stream, two draws): whether they wake in
    /// time. By ear alone: Willpower modifier + talents' Willpower checks + their Listen
    /// ([`crate::world::Actor::listen`]: Listen's `listen`, their ears, and Keen ears; at most
    /// [`crate::skills::MAX_ENCOUNTER_BONUS`]; none for the deaf) + Alert's `notice`, against
    /// `difficulty` + the lead type's `stalk` + the rain (neither cover nor the dark hides a
    /// sound). Marks Listen's `hear`.
    fn sleepers_lookout(&mut self, lead: CreatureId) -> bool {
        let content = self.content.clone();
        let Some(rules) = content.meetings() else {
            return false;
        };
        let Some(here) = self.here(self.player_pos()) else {
            return false;
        };
        let c = &rules.checks;
        let lead = content.creature(lead);
        let player = self.state.player();
        let talents = player.talent_mods(&content);
        let ears =
            (player.listen(&content)).map_or(0, |l| l.min(crate::skills::MAX_ENCOUNTER_BONUS));
        let rain = c.wet(here.weather);
        let mine = player.check_modifier(&content, Stat::Willpower)
            + ears
            + talents.delving.notice_hidden.unwrap_or(0);
        let against = c.difficulty + lead.skill_effect(&content, Effect::Stalk) + rain;
        let woke = check::check(&mut draw!(self, "encounter/sleepers/player"), mine, against);
        if self.trains(Use::Hear) {
            self.train(Use::Hear);
        }
        woke
    }

    /// Refuses `action` while an encounter or a parting is pending, unless it answers it or takes no game
    /// time and makes nothing happen (a stance, the level's picks, the dev switches).
    pub(in crate::world) fn refuse_pending(
        &mut self,
        action: &crate::action::Action,
    ) -> Option<Spent> {
        use crate::action::Action as A;
        if self.state.encounter.is_none() && self.state.parting.is_none() {
            return None;
        }
        let free = matches!(
            action,
            A::Encounter(_)
                | A::Parting(_)
                | A::Talent { .. }
                | A::Advance(_)
                | A::LevelUpAuto
                | A::SetStance(_)
                | A::SetVision(_)
                | A::SetWeather(_)
                | A::Identify(_)
                | A::Wish { .. }
                | A::Afflict(_)
                | A::Drain(_)
                | A::Resource(_)
                | A::Infect(_)
                | A::Reveal(_)
                | A::Profane(_)
                | A::Rescind(_)
                | A::QuestRoll { .. }
                | A::GrantXp(_)
                | A::SetPiety(_)
                | A::Profess(_)
                | A::SetWeaponValue { .. }
                | A::Effect { .. }
        );
        if free {
            return None;
        }
        // The quarrel's parting (`world/people/quarrel.rs`) pends the same way.
        let refused = match self.state.encounter {
            Some(_) => msg::levels::PENDING_REFUSED,
            None => msg::levels::ANSWER_FIRST,
        };
        Some(self.refuse(refused))
    }

    /// `encounter:CHOICE` ([`crate::action::Action::Encounter`]): the answer to the pending
    /// encounter. Refused (no time) with nothing pending or a choice it does not offer.
    pub(in crate::world) fn answer_encounter(&mut self, choice: Choice) -> Spent {
        let Some(pending) = self.state.encounter.clone() else {
            return self.refuse(msg::levels::NOTHING_TO_DECIDE);
        };
        let content = self.content.clone();
        let Some((_, entry)) = content
            .view(&self.state.campaign)
            .encounter_entry(&pending.entry)
        else {
            // Content changed under a save: the encounter is gone.
            self.state.encounter = None;
            return Spent::NoTime;
        };
        let offered = super::talk_past::offered(&pending, entry, self.state.player(), &content);
        let name = party_name(&self.state.campaign, entry);
        if !offered.contains(&choice) {
            return self.refuse(msg::levels::NOT_A_CHOICE);
        }
        self.state.encounter = None;
        let player = self.state.player;
        let open = |how| {
            Some(Opening {
                pending: pending.clone(),
                how,
            })
        };
        match choice {
            Choice::Pass => Spent::NoTime,
            Choice::Evade => self.evade(entry, pending),
            Choice::Bluff => self.talk_past(entry, pending),
            Choice::Ambush => {
                self.say(msg::levels::WAIT_IN_COVER);
                self.action.opening = open(How::Ambush);
                let wait = content.meetings().map_or(0, |r| u64::from(r.ambush_wait));
                let turns = i64::try_from(wait / BASE_TURN.as_seconds().max(1))
                    .unwrap_or(1)
                    .max(1);
                Spent::Turn(self.price_of(player, ActionKind::Wait) * turns)
            }
            Choice::Fight | Choice::Hail | Choice::Hunt => {
                let (how, line) = match choice {
                    Choice::Fight => (How::Fight, msg::levels::STAND_GROUND.into()),
                    Choice::Hail => (How::Hail, party(msg::levels::GO_TO_MEET, name)),
                    _ => (How::Hunt, party(msg::levels::GO_AFTER, name)),
                };
                self.say(line);
                self.action.opening = open(how);
                Spent::Turn(self.price_of(player, ActionKind::Stairs))
            }
        }
    }

    /// Slipping away (gameplay stream, two draws): the detour's time whatever comes of it;
    /// made, nothing more; failed, the fight opens with the party close.
    fn evade(&mut self, entry: &EncounterEntry, pending: Pending) -> Spent {
        let content = self.content.clone();
        let Some(rules) = content.meetings() else {
            return Spent::NoTime;
        };
        let unaware = pending.outcome == Outcome::Drop;
        let player = self.state.player();
        let stalk = match unaware {
            true => player.skill_effect(&content, Effect::Stalk),
            false => 0,
        };
        let modifier = player.check_modifier(&content, Stat::Dexterity)
            + player.skill_effect(&content, Effect::Evade)
            + stalk;
        let e = rules.evade;
        let lead = self.lead_of(entry, &pending.members, pending.cell);
        let speed = lead.map_or(crate::content::NORMAL_SPEED, |c| content.creature(c).speed);
        let pursuit =
            i32::try_from(speed.saturating_sub(crate::content::NORMAL_SPEED) / e.pursuit_per)
                .unwrap_or(i32::MAX);
        let aware = if unaware { 0 } else { e.aware };
        let made = check::check(
            &mut draw!(self, "encounter/evade/player"),
            modifier,
            e.difficulty + pursuit + aware,
        );
        let step = self.step_price_at(self.state.player, pending.cell, false);
        let price = (step * i64::from(e.detour_percent) / 100).max(1);
        let landscape = self.here(pending.cell).map(|h| h.landscape);
        if made {
            match unaware {
                true => self.say(msg::levels::SLIP_AWAY_UNSEEN),
                false => self.say(lost_in(landscape)),
            }
            if self.trains(Use::Travel) {
                self.train(Use::Travel);
            }
            if unaware && self.trains(Use::Sneak) {
                self.train(Use::Sneak);
            }
        } else {
            match unaware {
                true => self.say(msg::levels::ONTO_YOU),
                false => self.say(msg::levels::RUN_YOU_DOWN),
            }
            self.action.opening = Some(Opening {
                pending,
                how: How::Close,
            });
        }
        Spent::Turn(price)
    }

    /// The dev `meet:ENTRY[:OUTCOME]`: entry `id` of the run's campaign is met now on the
    /// player's overworld cell, by the lookouts or with `forced`'s outcome; on the walk its party
    /// sets out for the player, if one can. Takes no time;
    /// refused (no time) off both, on a cell of the map without a local area, for an unknown entry,
    /// or while one is pending.
    pub(in crate::world) fn meet_dev(&mut self, id: &str, forced: Option<Forced>) -> Spent {
        let content = self.content.clone();
        let Some((_, entry)) = content.view(&self.state.campaign).encounter_entry(id) else {
            return self.refuse(Msg::new(msg::levels::NO_ENCOUNTER_DEV).role("id", Arg::id(id)));
        };
        let campaign = &self.state.campaign;
        let here = local_area_id(self.player_pos());
        if !self.on_walk() && !(self.on_map() && content.local_area(campaign, &here).is_some()) {
            return self.refuse(msg::levels::NO_LOCAL_AREA_DEV);
        }
        if content.meetings().is_none() {
            return self.refuse(msg::levels::NO_ENCOUNTER_RULES_DEV);
        }
        match self.on_walk() {
            true => self.send_party(entry),
            false => self.meet(entry, forced),
        }
        Spent::NoTime
    }
}
