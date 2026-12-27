//! Encounters on the overworld (`assets/data/encounters.toml`; `docs/dev/creatures.md`): the
//! numbers of meeting someone on the way ([`Meetings`]); and each campaign's encounter tables
//! (`campaigns/<id>/data/encounters/*.toml`, [`EncounterTable`]).
//!
//! The meetings live in `world/levels/encounter.rs` (the roll, the lookouts, the choice) and
//! `world/levels/encounter_area.rs` (the square of the walk and who stands where). In a campaign
//! without tables nobody meets anybody.

use super::campaign::ours;
use super::table::Ref;
use super::{Content, ContentError, CreatureDef, CreatureId, Landscape, View};
use crate::daylight::DayPhase;
use crate::dice::Dice;
use crate::rng::{WEIGHTS_OVERFLOW, weight_sum};
use crate::time::Duration;
use crate::weather::Weather;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::num::NonZeroU64;

/// The numbers of encounters.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EncounterRules {
    /// Meeting someone on the way; `None` when nobody meets anybody.
    pub meetings: Option<Meetings>,
}

/// The landscapes a step may roll an encounter on: every land and the road.
const LANDSCAPES: [Landscape; 8] = [
    Landscape::Road,
    Landscape::Plains,
    Landscape::Grassland,
    Landscape::Forest,
    Landscape::Hills,
    Landscape::DenseForest,
    Landscape::Swamp,
    Landscape::Farmland,
];

/// The numbers of meeting someone on the overworld.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Meetings {
    /// Chance per hour, in basis points (1/100 of a percent), by landscape, by day.
    pub rate: BTreeMap<Landscape, u32>,
    /// Percent of the rate in each phase of the day.
    pub phase: PhaseRates,
    /// The two lookout checks' numbers.
    pub checks: Checks,
    /// Where each side stands by outcome.
    pub positions: Positions,
    /// Where a party on the walk sets out from.
    pub coming: Coming,
    /// How a band keeps up with the player.
    pub band: BandRules,
    /// Slipping away from a party.
    pub evade: Evade,
    /// How long lying in wait takes, in seconds (`encounter:ambush`).
    pub ambush_wait: u32,
    /// Ambushed, the turns the player owes before they notice the party: each member's first
    /// attack in them is a sneak attack (`world/levels/encounter_area.rs`).
    pub owed_turns: u32,
    /// Percent of the landscape's rate an hour of rest on the overworld rolls.
    pub rest_percent: u32,
}

/// Percent of the rate by day, in twilight, and at night.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhaseRates {
    pub day: u32,
    pub twilight: u32,
    pub night: u32,
}

impl PhaseRates {
    /// The percent in `phase`.
    pub fn of(&self, phase: DayPhase) -> u32 {
        match phase {
            DayPhase::Day => self.day,
            DayPhase::Twilight => self.twilight,
            DayPhase::Night => self.night,
        }
    }
}

/// The lookout checks' numbers (2d12 + modifier against `difficulty` plus the terms).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checks {
    pub difficulty: i32,
    /// What the land hides, by landscape: added to both checks.
    pub cover: BTreeMap<Landscape, i32>,
    /// The dark at night, and in twilight, for eyes without darkvision (halved for a player with
    /// it).
    pub night: i32,
    pub twilight: i32,
    /// Rain and heavy rain, for both.
    pub rain: i32,
    pub heavy_rain: i32,
    /// Taken off the party's check while the player carries a lit light at night or twilight.
    pub light: i32,
}

impl Checks {
    /// What the dark of `phase` hides, for eyes without darkvision.
    pub fn dark(&self, phase: DayPhase) -> i32 {
        match phase {
            DayPhase::Day => 0,
            DayPhase::Twilight => self.twilight,
            DayPhase::Night => self.night,
        }
    }

    /// What the rain of `weather` hides, for both sides.
    pub fn wet(&self, weather: Weather) -> i32 {
        match weather {
            Weather::Rain => self.rain,
            Weather::HeavyRain => self.heavy_rain,
            Weather::Clear | Weather::Overcast => 0,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChecksSpec {
    difficulty: i32,
    cover: BTreeMap<String, i32>,
    night: i32,
    twilight: i32,
    rain: i32,
    heavy_rain: i32,
    light: i32,
}

/// Where each side stands by outcome (the owner's: the more
/// advantaged the encounter, the nearer the player stands to the edge they came from).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Positions {
    /// The player's place, in percent of the way from the arrival edge to the area's middle.
    pub player: PlayerPlaces,
    /// The party's distance from the player, in cells: a fight (chosen, or after meeting).
    pub fight: i32,
    /// Lying in wait: the party further in, walking toward the player's cover.
    pub ambush: i32,
    /// Ambushed: around the player.
    pub ambushed: i32,
    /// A failed evade: between the player and the edge.
    pub close: i32,
}

/// The player's place by outcome, in percent of the way from the arrival edge to the middle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlayerPlaces {
    pub ambush: u32,
    pub fight: u32,
    pub close: u32,
    pub ambushed: u32,
}

/// A party on the walk (`world/levels/encounter_walk.rs`): how far from the player it sets out, in
/// cells, at least and at most, and in how many minutes one that means no harm goes on its way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Coming {
    pub from: i32,
    pub to: i32,
    pub leaves_after: u32,
}

impl Coming {
    /// How long a party that means no harm stays about.
    pub fn stay(self) -> Duration {
        Duration::minutes(self.leaves_after.into())
    }
}

/// How a band keeps up with the player while it is away (`world/levels/encounter_party.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BandRules {
    /// How many levels above the player one they have met before is brought.
    pub known: u8,
    /// Days a lost member takes to replace.
    pub recruit_days: NonZeroU64,
    /// Days one that was met, or wiped out, is not met again.
    pub rest_days: u64,
}

/// Slipping away (`encounter:evade`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Evade {
    pub difficulty: i32,
    /// Percent of a step's time the detour takes, whatever comes of it.
    pub detour_percent: u32,
    /// Added to the difficulty when the party has seen the player.
    pub aware: i32,
    /// Speed above normal per point added to the difficulty (the lead's pursuit).
    pub pursuit_per: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RulesFile {
    rate: Option<BTreeMap<String, u32>>,
    phase: Option<PhaseRates>,
    checks: Option<ChecksSpec>,
    positions: Option<Positions>,
    coming: Option<Coming>,
    band: Option<BandRules>,
    evade: Option<Evade>,
    ambush: Option<AmbushSpec>,
    rest: Option<RestSpec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AmbushSpec {
    wait_seconds: u32,
    owed_turns: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RestSpec {
    rate_percent: u32,
}

/// The landscape an id names, among those a step may roll on.
fn landscape(id: &str) -> Result<Landscape, String> {
    (LANDSCAPES.into_iter())
        .find(|l| l.id() == id)
        .ok_or_else(|| format!("`{id}` is no landscape of land or road"))
}

/// A table keyed by landscape id, with every landscape of [`LANDSCAPES`] named.
fn by_landscape<T: Copy>(
    what: &str,
    table: &BTreeMap<String, T>,
) -> Result<BTreeMap<Landscape, T>, String> {
    let mut out = BTreeMap::new();
    for (id, &v) in table {
        out.insert(landscape(id).map_err(|m| format!("`{what}`: {m}"))?, v);
    }
    if let Some(missing) = LANDSCAPES.iter().find(|l| !out.contains_key(l)) {
        return Err(format!("`{what}` names no `{}`", missing.id()));
    }
    Ok(out)
}

impl super::table::Rules for EncounterRules {
    const PATH: &'static str = "data/encounters.toml";
    type File = RulesFile;

    fn resolve(parsed: RulesFile, _: &super::Content) -> Result<Self, String> {
        let meetings = match parsed {
            RulesFile {
                rate: None,
                phase: None,
                checks: None,
                positions: None,
                coming: None,
                band: None,
                evade: None,
                ambush: None,
                rest: None,
                ..
            } => None,
            RulesFile {
                rate: Some(rate),
                phase: Some(phase),
                checks: Some(checks),
                positions: Some(positions),
                coming: Some(coming),
                band: Some(band),
                evade: Some(evade),
                ambush: Some(ambush),
                rest: Some(rest),
                ..
            } => Some(Meetings::parse(MeetingsFile {
                rate,
                phase,
                checks,
                positions,
                coming,
                band,
                evade,
                ambush,
                rest,
            })),
            _ => Some(Err(
                "`rate`, `phase`, `checks`, `positions`, `coming`, `band`, `evade`, `ambush`, and \
                 `rest` are all given or none"
                    .to_string(),
            )),
        };
        Ok(Self {
            meetings: meetings.transpose()?,
        })
    }
}

/// The meetings' tables of the rules file.
struct MeetingsFile {
    rate: BTreeMap<String, u32>,
    phase: PhaseRates,
    checks: ChecksSpec,
    positions: Positions,
    coming: Coming,
    band: BandRules,
    evade: Evade,
    ambush: AmbushSpec,
    rest: RestSpec,
}

impl Meetings {
    /// Every landscape of land and the road rated and covered; the pursuit's divisor not 0.
    fn parse(parsed: MeetingsFile) -> Result<Self, String> {
        let rate = by_landscape("rate", &parsed.rate)?;
        let c = &parsed.checks;
        let cover = by_landscape("checks.cover", &c.cover)?;
        let pos = parsed.positions;
        let e = parsed.evade;
        if e.pursuit_per == 0 {
            return Err("`evade.pursuit_per` is at least 1".into());
        }
        Ok(Self {
            rate,
            phase: parsed.phase,
            checks: Checks {
                difficulty: c.difficulty,
                cover,
                night: c.night,
                twilight: c.twilight,
                rain: c.rain,
                heavy_rain: c.heavy_rain,
                light: c.light,
            },
            positions: pos,
            coming: parsed.coming,
            band: parsed.band,
            evade: e,
            ambush_wait: parsed.ambush.wait_seconds,
            owed_turns: parsed.ambush.owed_turns,
            rest_percent: parsed.rest.rate_percent,
        })
    }

    /// The rate per hour on `landscape` by day, in basis points; 0 off land and road.
    pub fn rate_of(&self, landscape: Landscape) -> u32 {
        self.rate.get(&landscape).copied().unwrap_or(0)
    }

    /// The rate on `landscape` in `phase`.
    pub fn rate_in(&self, landscape: Landscape, phase: DayPhase) -> u64 {
        u64::from(self.rate_of(landscape)) * u64::from(self.phase.of(phase)) / 100
    }

    /// A rate no land, phase, and tables of `view`'s campaign come above together; `None` without
    /// tables.
    pub(crate) fn highest(&self, view: View<'_, '_>) -> Option<u64> {
        let land = u64::from(self.rate.values().copied().max()?);
        let phase = [self.phase.day, self.phase.twilight, self.phase.night];
        let rate = land * u64::from(phase.into_iter().max()?) / 100;
        (view.encounter_tables()).fold(None, |most, t| {
            Some(most.unwrap_or(rate) * u64::from(t.rate_percent.max(100)) / 100)
        })
    }

    /// What `landscape` hides, for both lookouts.
    pub fn cover_of(&self, landscape: Landscape) -> i32 {
        self.checks.cover.get(&landscape).copied().unwrap_or(0)
    }
}

/// Where and when a table (or an entry) applies: every condition given must hold.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct When {
    /// Region names of the campaign's overworld (`[[region]]`).
    pub regions: Vec<String>,
    pub landscapes: Vec<Landscape>,
    pub terrains: Vec<super::TerrainId>,
    pub phase: Vec<DayPhase>,
    pub weather: Vec<Weather>,
    /// The highest player level it stands at (the owner: entries may retire as the player
    /// rises; no lower gate).
    pub level_max: Option<u8>,
    /// A quest active (given, not done), done (completed at least once), or never given.
    pub quest_active: Option<String>,
    pub quest_done: Option<String>,
    pub quest_not: Option<String>,
    /// A rolled quest drew this variant (`QuestRecord::roll`): `(quest, variant)`.
    pub quest_variant: Option<(String, String)>,
    /// A hidden location of the overworld revealed, or still hidden.
    pub revealed: Option<String>,
    pub hidden: Option<String>,
    /// Whole days since the run began: at least, and fewer than.
    pub after_days: Option<u32>,
    pub before_days: Option<u32>,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct WhenSpec {
    #[serde(default)]
    regions: Vec<String>,
    #[serde(default)]
    landscapes: Vec<String>,
    #[serde(default, deserialize_with = "super::Ref::<super::TerrainDef>::ids")]
    terrains: Vec<super::TerrainId>,
    #[serde(default)]
    phase: Vec<String>,
    #[serde(default)]
    weather: Vec<String>,
    level: Option<LevelSpec>,
    quest_active: Option<String>,
    quest_done: Option<String>,
    quest_not: Option<String>,
    quest_variant: Option<VariantSpec>,
    revealed: Option<String>,
    hidden: Option<String>,
    after_days: Option<u32>,
    before_days: Option<u32>,
}

/// `level = { max = 8 }`: only a ceiling (no level gates).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LevelSpec {
    max: u8,
}

/// `quest_variant = { quest = "guild_wanted", variant = "wystan" }`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VariantSpec {
    quest: String,
    variant: String,
}

/// How a party stands toward the player.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryStance {
    /// Checks are made: the drop, met, ambushed, or passing by.
    #[default]
    Hostile,
    /// Travellers: no checks, a question (hail them or pass by).
    Peaceful,
    /// Animals: no checks, a question (hunt them or let them be).
    Wildlife,
}

/// One row of a table: who may be met.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EncounterEntry {
    pub id: String,
    /// What the player is told: "a band of footpads".
    pub name: String,
    pub weight: u32,
    /// Narrows its table's conditions.
    pub when: When,
    /// Counted types; the first row gives at least one. Empty for a `draw` entry.
    pub group: Vec<(CreatureId, Dice)>,
    /// A branch's population drawn instead of a group.
    pub draw: Option<Draw>,
    /// The type whose eyes and Stealth the party's checks use; `None` for a `draw` entry,
    /// whose first member drawn leads.
    pub lead: Option<CreatureId>,
    pub stance: EntryStance,
    /// A peaceful party's dialogue (an npc id of the campaign's dialogue), given to every member
    /// of the lead's type.
    pub npc: Option<String>,
    /// A player trained in Bluff may talk their way past the party when met face to face: only a
    /// hostile entry with a `group`.
    pub talk_past: bool,
    /// It is a band: one party met all through the run, which keeps its losses, recruits, and
    /// grows with the player (`world/levels/encounter_party.rs`).
    pub grows: bool,
    /// What its members shout as they and the player first see each other (`encounter_party.rs`).
    pub shouts: Vec<Shout>,
}

/// `[[table.entry.shout]]`: the lines of a type of its group, one of which one of them shouts.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shout {
    by: Ref<CreatureDef>,
    /// At a player the party has not met, and at one it knows.
    pub first: Vec<String>,
    pub known: Vec<String>,
}

impl Shout {
    pub fn by(&self) -> CreatureId {
        self.by.id()
    }

    /// The lines at a player it knows, or not, and their name in the keys.
    pub fn lines(&self, known: bool) -> (&'static str, &[String]) {
        match known {
            true => ("known", &self.known),
            false => ("first", &self.first),
        }
    }
}

/// `draw = { pool = "wulfeshol", danger = 5, count = "1d3" }`: members drawn one by one from a
/// branch's population at a danger (`danger::draw` with the branch's odds: strays and
/// out-of-depth as a floor's), uniques and those not hostile to the player left out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Draw {
    /// The branch: a dungeon id of the campaign with a population.
    pub pool: String,
    pub danger: u8,
    pub count: Dice,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DrawSpec {
    pool: String,
    danger: u8,
    count: String,
}

/// A campaign's encounter table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EncounterTable {
    pub id: String,
    /// The campaign whose `data/encounters/` it is in.
    pub campaign: String,
    pub when: When,
    /// Scales the landscape's rate while it matches (several multiply).
    pub rate_percent: u32,
    /// Tables whose entries are left out while this one matches (one-way, never transitive).
    pub replaces: Vec<String>,
    pub entries: Vec<EncounterEntry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TableFile {
    #[serde(default)]
    table: Vec<TableSpec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TableSpec {
    id: String,
    #[serde(default)]
    when: WhenSpec,
    #[serde(default = "super::de::n_u32::<100>")]
    rate_percent: u32,
    #[serde(default)]
    replaces: Vec<String>,
    #[serde(default)]
    entry: Vec<EntrySpec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EntrySpec {
    id: String,
    name: String,
    weight: u32,
    #[serde(default)]
    when: WhenSpec,
    #[serde(default)]
    group: Vec<MemberSpec>,
    draw: Option<DrawSpec>,
    lead: Option<String>,
    #[serde(default)]
    stance: EntryStance,
    npc: Option<String>,
    #[serde(default)]
    talk_past: bool,
    #[serde(default)]
    grows: bool,
    #[serde(default)]
    shout: Vec<Shout>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MemberSpec {
    creature: Ref<CreatureDef>,
    count: String,
}

/// Parses the campaigns' encounter tables (`campaigns/<id>/data/encounters/*.toml`; the
/// table's single file `data/encounters.toml` is the rules, not a table) against the levels,
/// creatures, and quests loaded already. Sorted by campaign, then id.
pub(super) fn parse<'a>(
    table: impl Iterator<Item = (&'a str, &'a str)>,
    content: &Content,
) -> Result<Vec<EncounterTable>, ContentError> {
    let mut tables: Vec<EncounterTable> = Vec::new();
    let mut seen: BTreeMap<(String, String), &str> = BTreeMap::new();
    for (file, text) in table.filter(|(f, _)| *f != RULES) {
        let err = |m: String| ContentError::new(file, m);
        let Some(campaign) = super::campaign::of_path(file) else {
            return Err(err(
                "encounter tables belong to a campaign's `data/encounters/`".into(),
            ));
        };
        let parsed: TableFile = toml::from_str(text).map_err(|e| err(e.to_string()))?;
        for spec in parsed.table {
            let id = spec.id.clone();
            let bad = |m: String| err(format!("encounter table `{id}`: {m}"));
            if let Some(first) = seen.insert((campaign.to_string(), id.clone()), file) {
                return Err(super::duplicate_id("encounter table", &id, file, first));
            }
            let table = resolve(spec, campaign, content).map_err(bad)?;
            tables.push(table);
        }
    }
    // Entries are unique within a campaign; `replaces` names its tables.
    for t in &tables {
        let file = seen[&(t.campaign.clone(), t.id.clone())];
        let err = |m: String| ContentError::new(file, format!("encounter table `{}`: {m}", t.id));
        for r in &t.replaces {
            if !tables
                .iter()
                .any(|o| o.campaign == t.campaign && &o.id == r && o.id != t.id)
            {
                return Err(err(format!("`replaces`: no other table `{r}`")));
            }
        }
        // A draw may take in every table of the campaign at once.
        let all = (tables.iter())
            .filter(|o| o.campaign == t.campaign)
            .flat_map(|o| &o.entries);
        if weight_sum(all.map(|e| e.weight)).is_none() {
            return Err(err(WEIGHTS_OVERFLOW.into()));
        }
        for e in &t.entries {
            let twice = (tables.iter())
                .filter(|o| o.campaign == t.campaign)
                .flat_map(|o| &o.entries)
                .filter(|o| o.id == e.id)
                .count();
            if twice > 1 {
                return Err(err(format!("entry id `{}` is used twice", e.id)));
            }
        }
    }
    tables.sort_by(|a, b| (&a.campaign, &a.id).cmp(&(&b.campaign, &b.id)));
    Ok(tables)
}

/// The rules file, which [`super::ContentFiles::table`] lists with the tables.
pub(super) const RULES: &str = "data/encounters.toml";

fn resolve(spec: TableSpec, campaign: &str, content: &Content) -> Result<EncounterTable, String> {
    let when = when(spec.when, campaign, content)?;
    let mut entries = Vec::new();
    for e in spec.entry {
        let id = e.id.clone();
        entries.push(entry(e, campaign, content).map_err(|m| format!("entry `{id}`: {m}"))?);
    }
    Ok(EncounterTable {
        id: spec.id,
        campaign: campaign.to_string(),
        when,
        rate_percent: spec.rate_percent,
        replaces: spec.replaces,
        entries,
    })
}

fn entry(spec: EntrySpec, campaign: &str, content: &Content) -> Result<EncounterEntry, String> {
    if !super::dialogue::is_id(&spec.id) {
        return Err(super::dialogue::ID_SHAPE.into());
    }
    let draw = match (&spec.draw, spec.group.is_empty()) {
        (Some(_), false) => return Err("an entry has a `group` or a `draw`, not both".into()),
        (None, true) => return Err("`group` names at least one creature".into()),
        (None, false) => None,
        (Some(d), true) => Some(draw(d, campaign, content, spec.stance)?),
    };
    if spec.lead.is_some() && draw.is_some() {
        return Err("a `draw` entry has no `lead`: its first member leads".into());
    }
    if let Some(npc) = &spec.npc {
        let speaker = super::Speaker::Npc(npc.clone());
        let theirs = (content.dialogues().iter())
            .any(|d| d.speaker == speaker && d.campaign.as_deref() == Some(campaign));
        if !theirs {
            return Err(format!("`npc`: no dialogue of npc `{npc}` in the campaign"));
        }
        if spec.stance != EntryStance::Peaceful {
            return Err("only a peaceful entry has an `npc`".into());
        }
    }
    if spec.talk_past && spec.stance != EntryStance::Hostile {
        return Err("only a hostile entry is talked past (`talk_past`)".into());
    }
    let mut group = Vec::new();
    for m in &spec.group {
        let c = m.creature.id();
        let def = content.creature(c);
        if !ours(def.campaign.as_deref(), Some(campaign)) {
            return Err(format!(
                "creature `{}` is campaign `{}`'s",
                def.id,
                def.campaign.as_deref().unwrap_or_default()
            ));
        }
        let dice: Dice = m.count.parse()?;
        group.push((c, dice));
    }
    if draw.is_none() && group[0].1.min() < 1 {
        return Err("the first `group` row's `count` must give at least 1".into());
    }
    let lead = match &spec.lead {
        None => group.first().map(|g| g.0),
        Some(name) => {
            let c = content.creature_id(name);
            let c = c
                .filter(|c| group.iter().any(|(g, _)| g == c))
                .ok_or_else(|| format!("`lead`: `{name}` is none of the group"))?;
            Some(c)
        }
    };
    for shout in &spec.shout {
        if !group.iter().any(|&(c, _)| c == shout.by()) {
            return Err("`shout.by` is none of the group".into());
        }
        if shout.first.is_empty() || shout.known.is_empty() {
            return Err("a `shout` has lines for `first` and for `known`".into());
        }
    }
    Ok(EncounterEntry {
        id: spec.id,
        name: spec.name,
        weight: spec.weight,
        when: when(spec.when, campaign, content)?,
        group,
        draw,
        lead,
        stance: spec.stance,
        npc: spec.npc,
        talk_past: spec.talk_past,
        grows: spec.grows,
        shouts: spec.shout,
    })
}

/// A `draw`: a hostile entry's, from a branch of the campaign with a population.
fn draw(
    spec: &DrawSpec,
    campaign: &str,
    content: &Content,
    stance: EntryStance,
) -> Result<Draw, String> {
    if stance != EntryStance::Hostile {
        return Err("only a hostile entry has a `draw`".into());
    }
    let branch = content.dungeon(&spec.pool);
    if !branch.is_some_and(|b| b.campaign.as_deref() == Some(campaign)) {
        return Err(format!(
            "`draw.pool`: no branch `{}` of the campaign",
            spec.pool
        ));
    }
    if branch.and_then(|b| b.spawning.as_ref()).is_none() {
        return Err(format!(
            "`draw.pool`: branch `{}` has no population",
            spec.pool
        ));
    }
    // The party's first member leads it: there is one.
    let count: Dice = spec.count.parse()?;
    if count.min() < 1 {
        return Err("`draw.count` gives at least 1".into());
    }
    Ok(Draw {
        pool: spec.pool.clone(),
        danger: spec.danger,
        count,
    })
}

fn when(spec: WhenSpec, campaign: &str, content: &Content) -> Result<When, String> {
    let overworld = content.overworld_of(campaign);
    for r in &spec.regions {
        if !overworld.is_some_and(|o| o.regions.iter().any(|g| &g.name == r)) {
            return Err(format!(
                "`when.regions`: no region `{r}` on the campaign's overworld"
            ));
        }
    }
    let landscapes = (spec.landscapes.iter())
        .map(|l| landscape(l).map_err(|m| format!("`when.landscapes`: {m}")))
        .collect::<Result<_, _>>()?;
    let terrains = spec.terrains.clone();
    if let Some(&t) = terrains
        .iter()
        .find(|&&t| content.terrain(t).landscape.is_none())
    {
        let t = &content.terrain(t).id;
        return Err(format!("`when.terrains`: `{t}` is no overworld terrain"));
    }
    let phase = (spec.phase.iter())
        .map(|p| match p.as_str() {
            "day" => Ok(DayPhase::Day),
            "twilight" => Ok(DayPhase::Twilight),
            "night" => Ok(DayPhase::Night),
            _ => Err(format!("`when.phase`: `{p}` is day, twilight, or night")),
        })
        .collect::<Result<_, _>>()?;
    let weather = (spec.weather.iter())
        .map(|w| match w.as_str() {
            "heavy_rain" => Ok(Weather::HeavyRain),
            other => (Weather::ALL.into_iter())
                .find(|k| k.id() == other && *k != Weather::HeavyRain)
                .ok_or_else(|| {
                    format!("`when.weather`: `{w}` is clear, overcast, rain, or heavy_rain")
                }),
        })
        .collect::<Result<_, _>>()?;
    let level_max = spec.level.map(|l| l.max);
    for q in [&spec.quest_active, &spec.quest_done, &spec.quest_not]
        .into_iter()
        .flatten()
    {
        let quest = content.quest_id(q).map(|id| content.quest(id));
        if !quest.is_some_and(|d| ours(d.campaign.as_deref(), Some(campaign))) {
            return Err(format!("`when`: no quest `{q}` of the campaign"));
        }
    }
    let quest_variant = match spec.quest_variant {
        None => None,
        Some(VariantSpec { quest, variant }) => {
            let def = content.quest_id(&quest).map(|id| content.quest(id));
            let def =
                (def.filter(|d| ours(d.campaign.as_deref(), Some(campaign)))).ok_or_else(|| {
                    format!("`when.quest_variant`: no quest `{quest}` of the campaign")
                })?;
            if def.variant(&variant).is_none() {
                return Err(format!(
                    "`when.quest_variant`: quest `{quest}` has no variant `{variant}`"
                ));
            }
            Some((quest, variant))
        }
    };
    for h in [&spec.revealed, &spec.hidden].into_iter().flatten() {
        if content.hidden_location(campaign, h).is_none() {
            return Err(format!("`when`: no hidden location `{h}` on the overworld"));
        }
    }
    Ok(When {
        regions: spec.regions,
        landscapes,
        terrains,
        phase,
        weather,
        level_max,
        quest_active: spec.quest_active,
        quest_done: spec.quest_done,
        quest_not: spec.quest_not,
        quest_variant,
        revealed: spec.revealed,
        hidden: spec.hidden,
        after_days: spec.after_days,
        before_days: spec.before_days,
    })
}

#[cfg(test)]
impl super::ContentFiles {
    /// Every campaign's encounter tables removed (the rules stay): for tests that walk the
    /// overworld for something else, or whose fixture makes peace with every type.
    pub(crate) fn remove_encounter_tables(&mut self) {
        let tables: Vec<String> = (self.table("encounters"))
            .map(|(path, _)| path.to_string())
            .filter(|path| path != RULES)
            .collect();
        for path in tables {
            self.remove(&path);
        }
    }
}

impl Content {
    /// The numbers of meeting someone on the overworld (`data/encounters.toml`); `None`
    /// without them, when nobody meets anybody.
    pub fn meetings(&self) -> Option<&Meetings> {
        self.encounters().meetings.as_ref()
    }

    /// Whether npc id `npc` is an encounter party's voice ([`EncounterEntry::npc`]), which every
    /// member of the lead's type speaks, party after party: many actors of a run carry it. Every
    /// other npc id names one character, one actor a run (`Actors::named`).
    pub fn is_voice(&self, npc: &str) -> bool {
        (self.encounter_tables.iter().flat_map(|t| &t.entries))
            .any(|e| e.npc.as_deref() == Some(npc))
    }
}
