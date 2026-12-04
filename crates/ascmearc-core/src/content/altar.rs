//! Altars (`data/altars.toml`; `docs/dev/faith.md` "Altars", the design `docs/design/prayer.md`
//! §6, #2808): every living altar but an old one belongs to one faith. Its kind, seen by its
//! glow and named by its words, follows the faith's side: a **hallowed** altar (a goodly
//! faith's), an **unhallowed** one (a wicked faith's), or a **crude** one (a faith of no side:
//! the Big Ones, the Frogs Beyond); an **old** altar (unaligned) is no living faith's, the dead
//! gods' gamble. The faith's own glow and `altar_description` show on it.
//!
//! The record lives on the level (`LevelState::altars`, `LevelTemplate::altars`), one per altar
//! cell, on the altar terrain or a spent one; the file holds the four kinds (a name, a
//! description, a glow, a face) and the default weights a generated altar draws its kind by (a
//! dungeon level's `altars` sets its own, `content/dungeon.rs`), the faith among the kind's
//! faiths by their `altar_weight` ([`Content::altar_table`]).
//!
//! The file is optional: without it the weights are one hallowed to two old to one unhallowed,
//! and every kind is a plain "altar" with no glow of its own.

use super::{Content, ContentError, Face, FaithId, LightId, TerrainId};
use crate::alignment::Alignment;
use crate::lang::Phrase;
use serde::{Deserialize, Serialize};

const PATH: &str = "data/altars.toml";

/// The terrain every altar stands on, of any kind (`data/terrain/`).
const TERRAIN: &str = "altar";
/// The terrain a spent altar becomes: cold, its record kept.
const SPENT: &str = "spent_altar";

/// An altar on a level: its side and the faith it belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Altar {
    /// Its faith's side: good (hallowed), evil (unhallowed), or neutral (a crude altar of a
    /// faith of no side, or an old altar of none).
    pub side: Alignment,
    /// The faith it belongs to; `None` on an old altar (and on a hallowed or unhallowed altar
    /// only in content without faiths).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub faith: Option<FaithId>,
    /// Its church's own altar (the Mynster of Cēaptūn, the Glimmering): only with a `faith`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub home: bool,
}

impl Altar {
    /// An altar of `side` that belongs to no faith: of `Neutral`, an old altar.
    pub fn of(side: Alignment) -> Self {
        Self {
            side,
            faith: None,
            home: false,
        }
    }

    /// Its kind, seen by its glow.
    pub fn kind(&self) -> AltarKindId {
        match (self.side, self.faith) {
            (Alignment::Good, _) => AltarKindId::Good,
            (Alignment::Evil, _) => AltarKindId::Evil,
            (Alignment::Neutral, Some(_)) => AltarKindId::Crude,
            (Alignment::Neutral, None) => AltarKindId::Old,
        }
    }
}

/// The four kinds of altar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AltarKindId {
    /// Hallowed: a goodly faith's.
    Good,
    /// Old: no living faith's, the gamble.
    Old,
    /// Unhallowed: a wicked faith's.
    Evil,
    /// Crude: a faith's of no side (the Big Ones, the Frogs Beyond).
    Crude,
}

impl AltarKindId {
    /// Every kind, in the file's order.
    pub const ALL: [Self; 4] = [Self::Good, Self::Old, Self::Evil, Self::Crude];

    /// Its id in data and the lexicon (`altar:<id>`): `good`, `unaligned`, `evil`, `crude`.
    pub const fn id(self) -> &'static str {
        match self {
            Self::Good => "good",
            Self::Old => "unaligned",
            Self::Evil => "evil",
            Self::Crude => "crude",
        }
    }

    /// The kind with id `id`.
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.id() == id)
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// What a prayer at an altar is, by the praying faith and the altar's (#2808; the design
/// `docs/design/prayer-streamlined.md` §2.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Relation {
    /// An altar of their own faith (their church's home altar too): the prayer at the place's
    /// share of the price (`prayer.toml`'s `[place] own`; the whole price for a faith heard only
    /// at its altars).
    Own,
    /// A living altar of another faith of their side, or of no side, or theirs of no side at
    /// another's: refused, no time ("This is not your god's altar.").
    Other,
    /// A living altar of the other side: heresy (`world/faith/heresy.rs`).
    Heresy,
    /// An old altar: the dead gods' gamble, open to everyone.
    Gamble,
    /// A living altar, to the faithless: taking up its faith, if their race and class may hold
    /// it (`world/faith/convert.rs`, #2810).
    Convert,
}

/// An altar's side as data writes it: `good`, `unaligned`, or `evil`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum SideSpec {
    Good,
    Unaligned,
    Evil,
}

impl SideSpec {
    pub(super) fn side(self) -> Alignment {
        match self {
            SideSpec::Good => Alignment::Good,
            SideSpec::Unaligned => Alignment::Neutral,
            SideSpec::Evil => Alignment::Evil,
        }
    }
}

/// The weights a generated altar's kind is drawn by: hallowed, old, unhallowed, crude.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AltarWeights {
    #[serde(default)]
    pub good: u32,
    #[serde(default)]
    pub unaligned: u32,
    #[serde(default)]
    pub evil: u32,
    #[serde(default)]
    pub crude: u32,
}

impl Default for AltarWeights {
    /// One hallowed to two old to one unhallowed.
    fn default() -> Self {
        Self {
            good: 1,
            unaligned: 2,
            evil: 1,
            crude: 0,
        }
    }
}

impl AltarWeights {
    /// The weight of `kind`.
    pub fn of(&self, kind: AltarKindId) -> u32 {
        match kind {
            AltarKindId::Good => self.good,
            AltarKindId::Old => self.unaligned,
            AltarKindId::Evil => self.evil,
            AltarKindId::Crude => self.crude,
        }
    }

    /// Checks that some kind has a weight.
    pub(super) fn check(&self) -> Result<(), String> {
        if AltarKindId::ALL.iter().all(|&k| self.of(k) == 0) {
            return Err("`altars`: no kind has a weight".into());
        }
        Ok(())
    }
}

/// The altar a roll in `0..total` of `table` ([`Content::altar_table`]) falls on, in its order.
pub fn pick_altar(table: &[(Altar, u32)], mut roll: u32) -> Option<Altar> {
    for &(altar, weight) in table {
        if roll < weight {
            return Some(altar);
        }
        roll -= weight;
    }
    None
}

/// Every weight of `table` together.
pub fn table_total(table: &[(Altar, u32)]) -> u32 {
    table.iter().map(|(_, w)| w).sum()
}

/// One kind of altar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AltarKind {
    /// How the game names it ("hallowed altar"): the lexicon's `altar:<kind>`.
    pub name: String,
    /// What look mode adds after its name: the line of data `altar:<kind>.description`.
    pub description: Option<String>,
    /// The light it gives (`lights.toml`); `None`: the altar terrain's own.
    pub glow: Option<LightId>,
    /// Who answers a prayer at it for a faith with no face of its own (the Big Ones), and the
    /// words of an altar that names no faith; `None`: an old altar's, nobody's.
    pub face: Option<Face>,
}

impl AltarKind {
    fn plain(face: Option<Face>) -> Self {
        Self {
            name: TERRAIN.into(),
            description: None,
            glow: None,
            face,
        }
    }
}

/// `data/altars.toml`, resolved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Altars {
    /// The altar terrain and the spent one; `None` where the content has no such terrain.
    pub terrain: Option<TerrainId>,
    pub spent: Option<TerrainId>,
    /// The default weights of a generated altar's kind.
    pub weights: AltarWeights,
    kinds: [AltarKind; 4],
}

impl Default for Altars {
    fn default() -> Self {
        Self {
            terrain: None,
            spent: None,
            weights: AltarWeights::default(),
            kinds: [
                AltarKind::plain(Some(Face::Holy)),
                AltarKind::plain(None),
                AltarKind::plain(Some(Face::Dark)),
                AltarKind::plain(None),
            ],
        }
    }
}

impl Altars {
    /// The kind `kind`.
    pub fn kind(&self, kind: AltarKindId) -> &AltarKind {
        &self.kinds[kind.index()]
    }

    /// The kind of `altar`.
    pub fn kind_of(&self, altar: &Altar) -> &AltarKind {
        self.kind(altar.kind())
    }

    /// Whether `terrain` may carry an altar's record: the altar terrain or the spent one.
    pub fn holds(&self, terrain: TerrainId) -> bool {
        self.terrain == Some(terrain) || self.spent == Some(terrain)
    }
}

/// A kind's face as data writes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum FaceSpec {
    Holy,
    Dark,
    Alien,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KindSpec {
    name: String,
    description: Option<String>,
    glow: Option<String>,
    face: Option<FaceSpec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AltarsFile {
    #[serde(default)]
    weights: AltarWeights,
    good: KindSpec,
    unaligned: KindSpec,
    evil: KindSpec,
    crude: KindSpec,
}

impl Content {
    /// The altars' kinds and weights (`data/altars.toml`, optional): after the terrain and the
    /// lights.
    pub(super) fn load_altars(
        &mut self,
        files: &crate::content::ContentFiles,
    ) -> Result<(), ContentError> {
        let mut altars = Altars {
            terrain: self.terrain_id(TERRAIN),
            spent: self.terrain_id(SPENT),
            ..Altars::default()
        };
        if let Some(text) = files.get_optional(PATH) {
            let err = |m: String| ContentError::new(PATH, m);
            let file: AltarsFile = toml::from_str(text).map_err(|e| err(e.to_string()))?;
            file.weights.check().map_err(err)?;
            altars.weights = file.weights;
            let specs = [file.good, file.unaligned, file.evil, file.crude];
            for (i, spec) in specs.into_iter().enumerate() {
                let glow = match &spec.glow {
                    Some(name) => Some(
                        self.light_id(name)
                            .ok_or_else(|| err(format!("unknown light `{name}`")))?,
                    ),
                    None => None,
                };
                altars.kinds[i] = AltarKind {
                    name: spec.name,
                    description: spec.description,
                    glow,
                    face: spec.face.map(|f| match f {
                        FaceSpec::Holy => Face::Holy,
                        FaceSpec::Dark => Face::Dark,
                        FaceSpec::Alien => Face::Alien,
                    }),
                };
            }
        }
        self.altars = altars;
        Ok(())
    }

    /// The altars' kinds and weights.
    pub fn altars(&self) -> &Altars {
        &self.altars
    }

    /// An altar of `faith`: of its side (a faith of no side's is crude, `Neutral`), not a home.
    pub fn faith_altar(&self, faith: FaithId) -> Altar {
        Altar {
            side: self.faith(faith).side.unwrap_or(Alignment::Neutral),
            faith: Some(faith),
            home: false,
        }
    }

    /// Every altar a generated altar may be by `weights`, each with its weight (#2808): the kind
    /// is drawn by `weights`, then the faith among the kind's faiths by their `altar_weight`
    /// (`fixed`, a dungeon level's `altar_faith`, alone where it is of the kind); an old altar
    /// is no faith's. One table, so one roll draws both: each entry weighs its kind's weight
    /// times its own times every other drawn kind's sum, cut by their greatest common divisor.
    /// In content without faiths a hallowed or unhallowed altar is unnamed. Kinds with nothing
    /// to draw are left out; the order is the kinds', then the faiths'.
    pub fn altar_table(&self, weights: &AltarWeights, fixed: Option<FaithId>) -> Vec<(Altar, u32)> {
        let fixed = fixed.map(|f| self.faith_altar(f));
        let groups: Vec<(u64, Vec<(Altar, u64)>)> = (AltarKindId::ALL.into_iter())
            .filter_map(|kind| {
                let w = u64::from(weights.of(kind));
                let faiths = || {
                    (self.faiths().list())
                        .map(|(id, def)| (self.faith_altar(id), u64::from(def.altar_weight)))
                        .filter(|(a, w)| a.kind() == kind && *w > 0)
                        .collect::<Vec<_>>()
                };
                let own = fixed.filter(|a| a.kind() == kind);
                let members = match kind {
                    AltarKindId::Old => vec![(Altar::of(Alignment::Neutral), 1)],
                    _ if own.is_some() => own.into_iter().map(|a| (a, 1)).collect(),
                    AltarKindId::Good | AltarKindId::Evil if self.faiths().is_empty() => {
                        let side = if kind == AltarKindId::Good {
                            Alignment::Good
                        } else {
                            Alignment::Evil
                        };
                        vec![(Altar::of(side), 1)]
                    }
                    _ => faiths(),
                };
                (w > 0 && !members.is_empty()).then_some((w, members))
            })
            .collect();
        let sums: Vec<u64> = (groups.iter())
            .map(|(_, m)| m.iter().map(|(_, w)| w).sum())
            .collect();
        let mut table: Vec<(Altar, u64)> = Vec::new();
        for (i, (w, members)) in groups.iter().enumerate() {
            let others: u64 = (sums.iter().enumerate())
                .filter(|&(j, _)| j != i)
                .map(|(_, s)| s)
                .product();
            table.extend(members.iter().map(|&(a, m)| (a, w * m * others)));
        }
        let gcd = (table.iter()).fold(0, |g, &(_, w)| gcd(g, w)).max(1);
        (table.into_iter())
            .map(|(a, w)| (a, u32::try_from(w / gcd).unwrap_or(u32::MAX)))
            .collect()
    }

    /// What a prayer of a faithful of `faith` (`None`: the faithless) is at `altar` (#2808,
    /// `world/faith/altar.rs`): an old altar is the gamble; an altar of their own faith is their
    /// own; a living one of the other side (good and evil) is heresy; any other is not theirs.
    /// To the faithless every living altar is one to take up a faith at (#2810).
    pub fn altar_relation(&self, faith: Option<FaithId>, altar: &Altar) -> Relation {
        if altar.kind() == AltarKindId::Old {
            return Relation::Gamble;
        }
        let Some(faith) = faith else {
            return Relation::Convert;
        };
        if altar.faith == Some(faith) {
            return Relation::Own;
        }
        match (self.faith(faith).side, altar.side) {
            (Some(Alignment::Good), Alignment::Evil) | (Some(Alignment::Evil), Alignment::Good) => {
                Relation::Heresy
            }
            _ => Relation::Other,
        }
    }

    /// The percent of the price a prayer of `faith` pays at an altar it is `relation` to:
    /// `prayer.toml`'s `[place] own` at its own, but the whole for a faith heard only at its
    /// altars (the Big Ones); 100 at any other.
    pub fn altar_price(&self, faith: FaithId, relation: Relation) -> u16 {
        match relation {
            Relation::Own if self.faith(faith).hears_anywhere() => {
                self.prayer().map(|r| r.place).unwrap_or_default().own
            }
            _ => 100,
        }
    }

    /// The face `altar` speaks in, its kind's (`data/altars.toml`'s `face`: a hallowed altar the
    /// holy, an unhallowed one the dark); `None` for an old altar.
    pub fn altar_face(&self, altar: &Altar) -> Option<Face> {
        self.altars.kind_of(altar).face
    }

    /// The light `altar` gives: its faith's glow if it has its own, else its kind's; `None`:
    /// the terrain's own.
    pub fn altar_glow(&self, altar: &Altar) -> Option<LightId> {
        (altar.faith.and_then(|f| self.faith(f).glow)).or(self.altars.kind_of(altar).glow)
    }

    /// `altar` by its kind's name: `altar:<kind>` ("a hallowed altar").
    pub fn altar_phrase(&self, altar: &Altar) -> Phrase {
        Phrase::id(format!("altar:{}", altar.kind().id()))
    }

    /// The line of data look mode adds after `altar`'s name, if it has one: its faith's
    /// (`faith:<id>.altar_description`) when it says one, else its kind's
    /// (`altar:<kind>.description`).
    pub fn altar_description(&self, altar: &Altar) -> Option<String> {
        let named = altar.faith.map(|f| self.faith(f));
        match named {
            Some(def) if def.altar_description.is_some() => {
                Some(super::data_line::faith_altar(&def.id))
            }
            _ => (self.altars.kind_of(altar).description.as_ref())
                .map(|_| super::data_line::description("altar", altar.kind().id())),
        }
    }
}

/// The greatest common divisor of `a` and `b` (0 with 0: the other).
fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 { a } else { gcd(b, a % b) }
}
