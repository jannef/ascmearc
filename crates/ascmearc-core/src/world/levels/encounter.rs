//! Overworld encounters (`docs/dev/encounters.md`; the design
//! `docs/design/overworld-encounters.md`, its §15 the owner's decisions): the roll after an
//! overworld step, the two lookouts, the four outcomes, the pending choice that must be answered
//! ([`crate::action::Action::Encounter`]), evading, and the dev `meet`. Where everyone stands
//! when a fight opens is `encounter_area.rs`.
//!
//! - **The roll** ([`World::encounter_roll`]): after a step onto an overworld cell with a local
//!   area that is no location (no `stairs`: a steading's square rolls nothing, as a town's), in a
//!   campaign with tables, with nothing pending: the destination landscape's rate
//!   (basis points an hour) × the step's seconds × the phase's percent × each matching table's
//!   `rate_percent`, one `below(10_000)` of the `encounters` stream (made on the first roll);
//!   then the matching tables' entries by weight (one `below`), and each group row's dice.
//! - **Camping and foraging** ([`World::watch_roll`], #807; one line in each turn of a rest,
//!   `rest.rs`, and of a forage, `forage.rs`): the same roll for each turn's time, drawn exactly
//!   (`below(3_600_000_000)`, a chance in basis points × seconds × percent), a rest's at
//!   `[rest] rate_percent` of the rate. A forager keeps a traveller's lookouts; a resting
//!   player's is by ear alone ([`World::sleepers_lookout`]) and the party always finds them:
//!   made, met; failed, ambushed. The message it says stops the rest or the forage.
//! - **The lookouts** ([`World::lookouts`]): two `check::check`s on the gameplay stream, the
//!   player's then the party's, only for a hostile entry. Made / failed: the drop; both: met; the
//!   party alone: ambushed; neither: they pass each other by (nothing happens, nothing is said).
//! - **The pending choice** ([`Pending`], `WorldState::encounter`): the drop, met, a peaceful or
//!   a wildlife party wait for `encounter:CHOICE`; every other action but the free ones is
//!   refused ([`World::refuse_pending`]). Ambushed and a failed evade never pend: the area opens.
//! - **Opening** happens after the action's turn (`World::encounter_tick`, one line in
//!   `World::apply`), so the step's or the wait's time passes on the overworld, never in the area.

use crate::check;
use crate::content::{
    ActionKind, BASE_TURN, Content, CreatureId, EncounterEntry, EncounterTable, EncounterWhen,
    EntryStance, Landscape, LevelKind, SURFACE, Trait, local_area_id,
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
    #[serde(default)]
    pub members: Vec<CreatureId>,
    /// The step's energy price: a detour takes its share of it.
    pub step: i64,
    /// The area holds this party already: one the player got away from (the owner, #796 Q10).
    #[serde(default)]
    pub known: bool,
    /// Met while the player rested: they woke to the party (#807).
    #[serde(default)]
    pub woken: bool,
}

/// What the player was doing on the overworld when an encounter is rolled (#807).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::world) enum Watch {
    /// A step: the rate for its time, both lookouts.
    Travel,
    /// A rest: `[rest] rate_percent` of the rate, the sleeper's lookout by ear alone.
    Rest,
    /// A forage: the rate for its time, both lookouts, as a traveller's.
    Forage,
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

/// What an encounter has under way within one action (not saved: resolved before it returns).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::world) struct Underway {
    /// The overworld step just taken: its price, for the roll after its turn.
    pub step: Option<i64>,
    pub opening: Option<Opening>,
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
struct Here {
    region: Option<String>,
    landscape: Landscape,
    terrain: crate::content::TerrainId,
    phase: DayPhase,
    weather: Weather,
    level: u8,
    days: u32,
}

impl World {
    /// The overworld step just taken, for the roll after its turn (one line in `player_moves`).
    pub(super) fn encounter_step(&mut self, price: i64) {
        self.encounter.step = Some(price);
    }

    /// After the action's turn: the roll for an overworld step just taken, then any area an
    /// encounter opens (perceived at once). One line in `World::apply`.
    pub(in crate::world) fn encounter_tick(&mut self, events: &mut Vec<crate::action::Event>) {
        let step = self.encounter.step.take();
        if self.run_over() {
            self.encounter.opening = None;
            return;
        }
        if let Some(step) = step {
            self.encounter_roll(step);
        }
        if let Some(opening) = self.encounter.opening.take() {
            self.open_encounter(opening, events);
        }
    }

    /// The roll after an overworld step whose energy price was `step` (module docs). Draws
    /// nothing without the rules or the campaign's tables, off a cell with a local area, on a
    /// location's cell, or while an encounter is pending.
    fn encounter_roll(&mut self, step: i64) {
        let content = self.content.clone();
        let Some((rules, cell, here, tables, percent)) = self.odds(&content) else {
            return;
        };
        let seconds = self.seconds_of(step);
        let chance = u64::from(rules.rate_of(here.landscape)) * seconds * percent / (3600 * 100);
        if chance == 0 {
            return;
        }
        let rng = self.encounters_rng();
        if u64::from(rng.below(10_000)) >= chance {
            return;
        }
        self.draw_entry(&tables, &here, cell, step, Watch::Travel);
    }

    /// The roll for a turn of a rest or a forage on the overworld whose energy price is
    /// `price` (#807; one line in each one's turn): the rate for the turn's time (a rest's
    /// `[rest] rate_percent` of it), drawn exactly (`below` of 10 000 × 3600 × 100: the chance
    /// in basis points × seconds × percent), so turns of a few seconds add up to the rate an
    /// hour. Draws nothing where a step's roll draws nothing, or while an area is to open.
    pub(in crate::world) fn watch_roll(&mut self, watch: Watch, price: i64) {
        if self.encounter.opening.is_some() {
            return;
        }
        let content = self.content.clone();
        let Some((rules, cell, here, tables, percent)) = self.odds(&content) else {
            return;
        };
        let share = match watch {
            Watch::Rest => u64::from(rules.rest_percent),
            Watch::Travel | Watch::Forage => 100,
        };
        let seconds = self.seconds_of(price);
        let chance = u64::from(rules.rate_of(here.landscape)) * seconds * percent * share / 100;
        if chance == 0 {
            return;
        }
        const OUT_OF: u32 = 10_000 * 3600 * 100;
        if u64::from(self.encounters_rng().below(OUT_OF)) >= chance {
            return;
        }
        let step = price_of_travel(&content, Some(here.terrain));
        self.draw_entry(&tables, &here, cell, step, watch);
    }

    /// The game seconds an energy price is to the player, at their speed.
    fn seconds_of(&self, price: i64) -> u64 {
        let speed = u64::from(self.state.player().speed().max(1));
        u64::try_from(price).unwrap_or(0) / speed
    }

    /// What a roll on the player's overworld cell now goes by: the rules, the cell, the moment,
    /// the matching tables, and the percent of the rate (the phase's × each table's); `None`
    /// where nothing is rolled (the module docs' roll).
    #[allow(clippy::type_complexity)]
    fn odds<'c>(
        &self,
        content: &'c Content,
    ) -> Option<(
        &'c crate::content::Meetings,
        Pos,
        Here,
        Vec<&'c EncounterTable>,
        u64,
    )> {
        let rules = content.meetings()?;
        if self.state.encounter.is_some()
            || self.state.current().record.kind != LevelKind::Overworld
        {
            return None;
        }
        let campaign = &self.state.campaign;
        content.encounter_tables(campaign).next()?;
        let cell = self.player_pos();
        let here = self.here(cell).filter(|h| !self.location(h))?;
        let tables = self.matching(content, campaign, &here);
        let percent = (tables.iter()).fold(u64::from(rules.phase.of(here.phase)), |p, t| {
            p * u64::from(t.rate_percent) / 100
        });
        Some((rules, cell, here, tables, percent))
    }

    /// A roll made: the matching tables' entries whose own `when` holds, one by weight (one
    /// draw), met on `cell` (`step` the price a detour takes its share of).
    fn draw_entry(
        &mut self,
        tables: &[&EncounterTable],
        here: &Here,
        cell: Pos,
        step: i64,
        watch: Watch,
    ) {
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
        let side = self.arrival_side();
        self.meet(entry, cell, side, step, None, watch);
    }

    /// The `encounters` stream, made on the first draw.
    fn encounters_rng(&mut self) -> &mut Rng {
        let seed = self.state.seed;
        (self.state.encounters).get_or_insert_with(|| Rng::stream(seed, "encounters"))
    }

    /// The side of the area the player arrives on: the opposite of their last overworld step,
    /// else the south.
    fn arrival_side(&self) -> Dir {
        self.state.overworld_step.map_or(Dir::S, Dir::opposite)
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
    /// mouth, a steading), where nothing is rolled even when it has a local area (#3274).
    fn location(&self, here: &Here) -> bool {
        self.content.terrain(here.terrain).stairs.is_some()
    }

    /// The campaign's tables whose `when` holds here, less those a kept one `replaces`.
    fn matching<'c>(
        &self,
        content: &'c Content,
        campaign: &str,
        here: &Here,
    ) -> Vec<&'c EncounterTable> {
        let kept: Vec<&EncounterTable> = (content.encounter_tables(campaign))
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

    /// The ids of the tables that match the player's overworld cell now (dev dumps).
    pub fn encounter_tables_here(&self) -> Vec<String> {
        let content = self.content.clone();
        match self.here(self.player_pos()) {
            Some(here) if self.state.current().record.kind == LevelKind::Overworld => (self
                .matching(&content, &self.state.campaign, &here)
                .into_iter())
            .map(|t| t.id.clone())
            .collect(),
            _ => Vec::new(),
        }
    }

    /// The ids of the entries a roll on the player's overworld cell could draw now: the
    /// matching tables' entries whose own `when` holds (dev; tests).
    #[cfg(test)]
    pub fn encounter_entries_here(&self) -> Vec<String> {
        let content = self.content.clone();
        match self.here(self.player_pos()) {
            Some(here) if self.state.current().record.kind == LevelKind::Overworld => (self
                .matching(&content, &self.state.campaign, &here)
                .into_iter())
            .flat_map(|t| &t.entries)
            .filter(|e| self.when_holds(&e.when, &here))
            .map(|e| e.id.clone())
            .collect(),
            _ => Vec::new(),
        }
    }

    /// The encounter rate on the player's overworld cell now, in basis points an hour, with
    /// the phase and the matching tables (dev dumps); `None` where nothing is rolled.
    pub fn encounter_rate_here(&self) -> Option<u64> {
        let content = self.content.clone();
        let rules = content.meetings()?;
        let tabled = content
            .encounter_tables(&self.state.campaign)
            .next()
            .is_some();
        if !tabled || self.state.current().record.kind != LevelKind::Overworld {
            return None;
        }
        let here = (self.here(self.player_pos())).filter(|h| !self.location(h))?;
        let tables = self.matching(&content, &self.state.campaign, &here);
        let percent = (tables.iter()).fold(u64::from(rules.phase.of(here.phase)), |p, t| {
            p * u64::from(t.rate_percent) / 100
        });
        Some(u64::from(rules.rate_of(here.landscape)) * percent / 100)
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

    /// `entry` is met on `cell`, arriving on `side`, after a step of price `step`: the party
    /// rolled (or the known one), then the lookouts (or `forced`), and what comes of them.
    fn meet(
        &mut self,
        entry: &EncounterEntry,
        cell: Pos,
        side: Dir,
        step: i64,
        forced: Option<Forced>,
        watch: Watch,
    ) {
        // Parties whose members are all gone are forgotten.
        let state = &mut *self.state;
        let actors = &state.actors;
        state
            .parties
            .retain(|p| p.members.iter().any(|m| actors.contains_key(m)));
        let known = !self.known_party(&entry.id, cell).is_empty();
        let mut members = Vec::new();
        if !known {
            for &(creature, dice) in &entry.group {
                let n = dice.roll(self.encounters_rng()).max(0);
                members.extend(std::iter::repeat_n(creature, n as usize));
            }
            if let Some(draw) = &entry.draw {
                members = self.draw_members(draw);
                if members.is_empty() {
                    return;
                }
            }
            // The lead first: it stands where the outcome puts the lead.
            if let Some(lead) = entry.lead {
                members.sort_by_key(|&c| c != lead);
            }
        }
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
                    None if watch == Watch::Rest => (self.sleepers_lookout(lead), true),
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
        let pending = Pending {
            entry: entry.id.clone(),
            cell,
            side,
            outcome: outcome.unwrap_or(Outcome::Met),
            members,
            step,
            known,
            woken: watch == Watch::Rest,
        };
        let Some(outcome) = outcome else {
            // Ambushed: no question; the fight opens on the party's terms.
            let id = match pending.woken {
                true => msg::levels::WAKE_UPON_YOU,
                false => set_upon(landscape),
            };
            self.say(party(id, party_name(&self.state.campaign, entry)));
            self.encounter.opening = Some(Opening {
                pending,
                how: How::Ambushed,
            });
            return;
        };
        let name = party_name(&self.state.campaign, entry);
        self.say(told(outcome, name, landscape, pending.woken));
        if known {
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
        let dark = match here.phase {
            DayPhase::Day => 0,
            DayPhase::Twilight => c.twilight,
            DayPhase::Night => c.night,
        };
        let rain = match here.weather {
            Weather::Rain => c.rain,
            Weather::HeavyRain => c.heavy_rain,
            _ => 0,
        };
        let cover = rules.cover_of(here.landscape);
        let darkvision = (content.vision_profiles())
            .get(self.state.base_vision(&content))
            .is_some_and(|v| v.darkvision > 0);
        let mine_dark = if darkvision { dark / 2 } else { dark };
        let mine = player.check_modifier(&content, Stat::Willpower)
            + player.skill_effect(&content, Effect::Lookout)
            + talents.delving.notice_hidden.unwrap_or(0);
        let mine_against =
            c.difficulty + lead.skills.effect(&content, Effect::Stalk) + cover + mine_dark + rain;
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
    /// **The invisible player** (docs/design/stealth.md §7.1; #2729), by the rule sight has in a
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
        let rain = match here.weather {
            Weather::Rain => c.rain,
            Weather::HeavyRain => c.heavy_rain,
            _ => 0,
        };
        let stalk = player.skill_effect(content, Effect::Stalk);
        let willpower = def.stats.modifier(Stat::Willpower);
        let invisible = player.is(Trait::Invisible);
        if invisible && !content.kind_has(lead, Trait::Eyeless) {
            let ears = def.ears.map_or(0, |ears| {
                (ears + def.skills.effect(content, Effect::Listen))
                    .min(crate::skills::MAX_ENCOUNTER_BONUS)
            });
            return Some((willpower + ears, c.difficulty + stalk + rain));
        }
        let darkvision =
            (content.vision_profiles().get(def.vision)).is_some_and(|v| v.darkvision > 0);
        let dark = match here.phase {
            _ if darkvision => 0,
            DayPhase::Day => 0,
            DayPhase::Twilight => c.twilight,
            DayPhase::Night => c.night,
        };
        let lit = here.phase != DayPhase::Day
            && !invisible
            && self.state.carried_light(content).is_some();
        let edge = willpower + def.skills.effect(content, Effect::Lookout);
        let needed = c.difficulty + stalk + rules.cover_of(here.landscape) + dark + rain
            - if lit { c.light } else { 0 };
        Some((edge, needed))
    }

    /// The resting player's lookout (gameplay stream, two draws; #807): whether they wake in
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
        let rain = match here.weather {
            Weather::Rain => c.rain,
            Weather::HeavyRain => c.heavy_rain,
            _ => 0,
        };
        let mine = player.check_modifier(&content, Stat::Willpower)
            + ears
            + talents.delving.notice_hidden.unwrap_or(0);
        let against = c.difficulty + lead.skills.effect(&content, Effect::Stalk) + rain;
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
        self.say(refused);
        Some(Spent::Nothing)
    }

    /// `encounter:CHOICE` ([`crate::action::Action::Encounter`]): the answer to the pending
    /// encounter. Refused (no time) with nothing pending or a choice it does not offer.
    pub(in crate::world) fn answer_encounter(&mut self, choice: Choice) -> Spent {
        let Some(pending) = self.state.encounter.clone() else {
            self.say(msg::levels::NOTHING_TO_DECIDE);
            return Spent::Nothing;
        };
        let content = self.content.clone();
        let Some((_, entry)) = content.encounter_entry(&self.state.campaign, &pending.entry) else {
            // Content changed under a save: the encounter is gone.
            self.state.encounter = None;
            return Spent::NoTime;
        };
        let offered = super::talk_past::offered(&pending, entry, self.state.player(), &content);
        let name = party_name(&self.state.campaign, entry);
        if !offered.contains(&choice) {
            self.say(msg::levels::NOT_A_CHOICE);
            return Spent::Nothing;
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
                self.encounter.opening = open(How::Ambush);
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
                self.encounter.opening = open(how);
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
        let price = (pending.step * i64::from(e.detour_percent) / 100).max(1);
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
            self.encounter.opening = Some(Opening {
                pending,
                how: How::Close,
            });
        }
        Spent::Turn(price)
    }

    /// The dev `meet:ENTRY[:OUTCOME]`: entry `id` of the run's campaign is met now on the
    /// player's overworld cell, by the lookouts or with `forced`'s outcome. Takes no time;
    /// refused (no time) off the overworld, on a cell without a local area, for an unknown entry,
    /// or while one is pending.
    pub(in crate::world) fn meet_dev(&mut self, id: &str, forced: Option<Forced>) -> Spent {
        let content = self.content.clone();
        let Some((_, entry)) = content.encounter_entry(&self.state.campaign, id) else {
            self.say(Msg::new(msg::levels::NO_ENCOUNTER_DEV).role("id", Arg::id(id)));
            return Spent::Nothing;
        };
        let cell = self.player_pos();
        let local = content.local_area(&self.state.campaign, &local_area_id(cell));
        if self.state.current().record.kind != LevelKind::Overworld || local.is_none() {
            self.say(msg::levels::NO_LOCAL_AREA_DEV);
            return Spent::Nothing;
        }
        if content.meetings().is_none() {
            self.say(msg::levels::NO_ENCOUNTER_RULES_DEV);
            return Spent::Nothing;
        }
        let side = self.arrival_side();
        let step = price_of_travel(&content, local.map(|l| l.terrain));
        self.meet(entry, cell, side, step, forced, Watch::Travel);
        Spent::NoTime
    }
}

/// The energy price of a plain step onto overworld terrain `terrain` (the dev `meet`'s stand-in
/// for the step a roll follows): its map step's time, else a second.
fn price_of_travel(content: &Content, terrain: Option<crate::content::TerrainId>) -> i64 {
    let journey = terrain
        .and_then(|t| content.terrain(t).map_step)
        .unwrap_or(crate::time::Duration::seconds(1));
    crate::content::price(1000, journey)
}
