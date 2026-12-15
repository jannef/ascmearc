//! Endings (each campaign's `data/endings/`, one file a place; the field reference is
//! `assets/data/endings.toml`, which holds no entry): the ways a run ends other than by death,
//! each a row at a named place of a hand-made level (docs/dev/campaign.md "Endings").
//!
//! A row ([`EndingDef`]) has an `id`, a `rank` (the best row met is offered), an `outcome`
//! (`victory` or `loss`), its place (`level` and `at`, a legend's `name` there, exactly one),
//! its words (`title`, `ask`, `record`, an optional `coda`, and `motives`, the `ask` by the run's
//! motive), and its conditions, all read from
//! what the run already keeps: `carries` (a unique item, `unique:ID`, in the player's pack or
//! worn), `slain` and `lives` (unique creature types slain at any hand, or not yet,
//! [`crate::world::Quests::slain`]). A row with no condition is always met, and at every place
//! the lowest-ranked rows have none, so leaving there always ends the run, never strands it.
//! Its optional `score` is what leaving by it adds to the run's score (`perception/score.rs`).
//! A file may also hold its campaign's `[errand]` (`errand.rs`), the quest log's first entry.
//! No Rust names an ending: [`crate::world::World::ending_here`] finds the rows met where the
//! player stands, and `Action::Depart` ends the run with the best.

use super::level::Place;
use super::unique::UNIQUE;
use super::{Content, ContentError, ErrandDef};
use crate::geom::Pos;
use crate::lang::Phrase;
use serde::Deserialize;
use std::collections::BTreeMap;

/// How a run ended by an ending turned out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EndingOutcome {
    Victory,
    Loss,
}

impl EndingOutcome {
    /// Its `outcome` in the file.
    pub fn id(self) -> &'static str {
        match self {
            EndingOutcome::Victory => "victory",
            EndingOutcome::Loss => "loss",
        }
    }
}

/// One way to leave a campaign at a place: a `[[ending]]` row, checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EndingDef {
    pub id: String,
    /// The campaign whose `data/endings/` it is in.
    pub campaign: String,
    /// Higher is better: of the rows met at a place, the highest is offered.
    pub rank: u32,
    pub outcome: EndingOutcome,
    /// The hand-made level it is on.
    pub level: String,
    /// The named place it is at (a legend's `name`), and the cell it names.
    pub at: String,
    pub pos: Pos,
    /// The place's name as a word (`place:<key>`, `place_word::of_place`): what the dialog
    /// before leaving is titled, in the language shown.
    pub place: Phrase,
    /// Its name ("The road home").
    pub title: String,
    /// What the player is asked before leaving.
    pub ask: String,
    /// `ask` by motive (`errand.rs`): a story tag, and what is asked for it.
    pub motives: BTreeMap<String, String>,
    /// A line after the epilogue, if any.
    pub coda: Option<String>,
    /// What the record of the run says of it.
    pub record: String,
    /// A unique item (its id) the player must carry, in the pack or worn.
    pub carries: Option<String>,
    /// Unique creature types that must have been slain, at any hand.
    pub slain: Vec<String>,
    /// Unique creature types that must not have been slain yet.
    pub lives: Vec<String>,
    /// What leaving by it adds to the run's score (`perception/score.rs`); 0 when not given.
    pub score: u32,
}

impl EndingDef {
    /// Whether it has no condition, so it is met whenever the player stands at its place.
    pub fn unconditional(&self) -> bool {
        self.carries.is_none() && self.slain.is_empty() && self.lives.is_empty()
    }

    /// The line of data of one of its words (`title`, `ask`, `coda`, `record`), said in the
    /// language shown: `ending:<id>.<field>` (`data_line::ending`).
    pub fn line(&self, field: &str) -> String {
        super::data_line::ending(&self.id, field)
    }

    /// The line of data of what the player is asked before leaving, in the words of the run's
    /// `motive` (`PerceptionView::motive`) where it has some: `ending:<id>.motives.<tag>`.
    pub fn ask(&self, motive: Option<&str>) -> String {
        match motive.filter(|m| self.motives.contains_key(*m)) {
            Some(m) => self.line(&format!("motives.{m}")),
            None => self.line("ask"),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EndingFile {
    #[serde(default)]
    ending: Vec<EndingSpec>,
    /// The campaign's errand, the quest log's first entry (`errand.rs`): one in all its files.
    #[serde(default)]
    errand: Option<super::errand::ErrandSpec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EndingSpec {
    id: String,
    rank: u32,
    outcome: EndingOutcome,
    level: String,
    at: String,
    title: String,
    ask: String,
    #[serde(default)]
    motives: BTreeMap<String, String>,
    #[serde(default)]
    coda: Option<String>,
    record: String,
    #[serde(default)]
    carries: Option<String>,
    #[serde(default)]
    slain: Vec<String>,
    #[serde(default)]
    lives: Vec<String>,
    #[serde(default)]
    score: u32,
}

impl Content {
    /// The ending rows of every campaign, in table order.
    pub fn endings(&self) -> &[EndingDef] {
        &self.endings
    }

    /// The ending row `id`.
    pub fn ending(&self, id: &str) -> Option<&EndingDef> {
        self.endings.iter().find(|e| e.id == id)
    }
}

/// Reads and checks the `endings` table's files (`ContentFiles::table("endings")`): the ending
/// rows, and each campaign's errand (`errand.rs`).
pub(super) fn parse<'a>(
    table: impl Iterator<Item = (&'a str, &'a str)>,
    content: &Content,
) -> Result<(Vec<EndingDef>, Vec<ErrandDef>), ContentError> {
    let mut endings: Vec<EndingDef> = Vec::new();
    let mut errands: Vec<ErrandDef> = Vec::new();
    let mut seen: BTreeMap<String, &str> = BTreeMap::new();
    // The file each place's rows are in, for the error of a place without a sure row.
    let mut files: BTreeMap<(String, Pos), &str> = BTreeMap::new();
    for (file, text) in table {
        let err = |m: String| ContentError::new(file, m);
        let parsed: EndingFile = toml::from_str(text).map_err(|e| err(e.to_string()))?;
        if let Some(spec) = parsed.errand {
            let campaign = super::campaign::of_path(file);
            let def = super::errand::resolve(spec, campaign, &errands, content)
                .map_err(|m| err(format!("errand: {m}")))?;
            errands.push(def);
        }
        for spec in parsed.ending {
            let id = spec.id.clone();
            if let Some(first) = seen.insert(id.clone(), file) {
                return Err(super::duplicate_id("ending", &id, file, first));
            }
            let campaign = super::campaign::of_path(file);
            let def =
                resolve(spec, campaign, content).map_err(|m| err(format!("ending `{id}`: {m}")))?;
            files.insert((def.level.clone(), def.pos), file);
            endings.push(def);
        }
    }
    // An ending words its `ask` only by its campaign's errand's motives.
    for e in &endings {
        let errand = errands.iter().find(|r| r.campaign == e.campaign);
        let has = |m: &str| errand.is_some_and(|r| r.motives.contains_key(m));
        if let Some(m) = e.motives.keys().find(|m| !has(m)) {
            return Err(ContentError::new(
                seen[&e.id],
                format!(
                    "ending `{}`: `motives.{m}`: the errand has no such motive",
                    e.id
                ),
            ));
        }
    }
    // At every place the lowest-ranked rows have no condition: leaving there always ends the run.
    for ((level, pos), file) in files {
        let here: Vec<&EndingDef> = (endings.iter())
            .filter(|e| e.level == level && e.pos == pos)
            .collect();
        let lowest = here.iter().map(|e| e.rank).min().unwrap_or_default();
        if let Some(e) = here.iter().find(|e| e.rank == lowest && !e.unconditional()) {
            return Err(ContentError::new(
                file,
                format!(
                    "ending `{}`: the lowest-ranked row at `{}` on `{level}` must have no \
                     condition, so leaving there always ends the run",
                    e.id, e.at
                ),
            ));
        }
    }
    Ok((endings, errands))
}

/// One row as written, checked against `content`; `campaign` is the one whose table it is in.
fn resolve(
    spec: EndingSpec,
    campaign: Option<&str>,
    content: &Content,
) -> Result<EndingDef, String> {
    if !super::dialogue::is_id(&spec.id) {
        return Err(super::dialogue::ID_SHAPE.into());
    }
    let campaign = campaign.ok_or("an ending is a campaign's: put it in its `data/endings/`")?;
    let template = (content.level(&spec.level))
        .filter(|_| content.level_campaign(&spec.level) == Some(campaign))
        .ok_or_else(|| {
            format!(
                "`level`: `{}` is no hand-made level of the campaign",
                spec.level
            )
        })?;
    let named: Vec<(&Pos, &Place)> = (template.places.iter())
        .filter(|(_, p)| p.name == spec.at)
        .collect();
    let [(&pos, place)] = named[..] else {
        return Err(format!(
            "`at`: level `{}` has {} places named `{}`, not one",
            spec.level,
            named.len(),
            spec.at
        ));
    };
    let carries = match spec.carries {
        Some(c) => {
            let id = (c.strip_prefix(UNIQUE))
                .filter(|id| content.unique(id).is_some())
                .ok_or_else(|| format!("`carries`: `{c}` names no unique item (`unique:ID`)"))?;
            Some(id.to_string())
        }
        None => None,
    };
    for (field, list) in [("slain", &spec.slain), ("lives", &spec.lives)] {
        for name in list {
            let unique = (content.creature_id(name))
                .is_some_and(|c| name != "player" && content.creature(c).unique);
            if !unique {
                return Err(format!("`{field}`: `{name}` is no unique creature type"));
            }
        }
    }
    let texts = [
        ("title", Some(&spec.title)),
        ("ask", Some(&spec.ask)),
        ("record", Some(&spec.record)),
        ("coda", spec.coda.as_ref()),
    ];
    if let Some((field, _)) = texts
        .iter()
        .find(|(_, t)| t.is_some_and(|t| t.trim().is_empty()))
    {
        return Err(format!("`{field}` is empty"));
    }
    super::errand::check_motives(&spec.motives)?;
    Ok(EndingDef {
        id: spec.id,
        campaign: campaign.to_string(),
        rank: spec.rank,
        outcome: spec.outcome,
        level: spec.level,
        at: spec.at,
        pos,
        place: super::place_word::of_place(place),
        title: spec.title,
        ask: spec.ask,
        motives: spec.motives,
        coda: spec.coda,
        record: spec.record,
        carries,
        slain: spec.slain,
        lives: spec.lives,
        score: spec.score,
    })
}
