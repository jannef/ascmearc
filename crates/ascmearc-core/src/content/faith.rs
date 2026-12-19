//! Faiths (`assets/data/faiths/`, one faith a file; `docs/dev/character.md`, the design
//! `docs/design/prayer.md` §3 and §10): what a character professes, the faith of their people
//! from creation (`races.toml`'s `faith`; #2566). A faithless character or a heretic may be taken
//! in by another of their race's open faiths (`faiths`); no class plays a part (#2927).
//!
//! A faith's **face** is who answers its prayers, one of the prayer's [`Face`]s (holy: the
//! Light's churches; dark: the Dark and the deep powers) or none (the Frogs Beyond, the Big Ones).
//! Its `answers` and `listens` say whether its god hears a prayer away from an altar, and its
//! `words` and `use` lines say a prayer its own way (`world/faith/pray.rs`).
//!
//! A faith's **side** is good (a goodly faith), evil (a wicked one), or none: by its face (holy
//! good, dark evil, none none) unless its file sets `side` (`good`, `evil`, or `unaligned`). Only
//! an altar of the faith itself is its faithful's own (`content/altar.rs`); one of the other side
//! is heresy (`world/faith/heresy.rs`), and any other faith's living altar refuses the prayer.
//! An altar named for it glows with its `glow` and is described by its `altar_description`.
//!
//! A faith's **gifts** (`gifts`) are talents its god gives the player who reaches a band of piety
//! with it (`world/faith/gifts.rs`): each names a standing and a talent that is `granted`
//! ([`Content::check_gifts`], once the talents are loaded).
//!
//! The table is optional: without it nobody has a faith, and a race may not name one.

use super::{Content, ContentError, Face, LightId, PrayerUse, Races, Standing, load_table};
use crate::alignment::Alignment;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Where the faiths are, for errors.
const DIR: &str = "data/faiths/";

/// Index of a faith in [`Faiths`], in path order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct FaithId(pub u8);

/// Who answers a faith's prayers as written: a [`Face`], or `none`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum FaceSpec {
    /// The Light, every church of it.
    Holy,
    /// The Dark and the powers under the hills.
    Dark,
    /// The thing that hums at a crude altar (#2887): of no side.
    Alien,
    /// Nothing that answers as a god does (the Frogs Beyond, the Big Ones).
    None,
}

impl FaceSpec {
    fn face(self) -> Option<Face> {
        match self {
            FaceSpec::Holy => Some(Face::Holy),
            FaceSpec::Dark => Some(Face::Dark),
            FaceSpec::Alien => Some(Face::Alien),
            FaceSpec::None => None,
        }
    }
}

/// Where a faith's god hears its faithful.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Listens {
    /// Anywhere.
    #[default]
    Anywhere,
    /// Only at its own living altar, at the plain price (the Big Ones).
    Altar,
}

fn yes() -> bool {
    true
}

fn one() -> u32 {
    1
}

/// A faith's own words for its prayers (`[faith.words]`), each optional: the face's
/// (`prayer.toml`'s `[words]`) where it says none. Lines of data, `faith:<id>.words.<field>`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FaithWords {
    /// A prayer begun and answered.
    #[serde(default)]
    pub pray: Option<String>,
    /// A prayer refused with nothing to answer.
    #[serde(default)]
    pub nothing: Option<String>,
    /// A prayer its god does not hear (the standing `unheard`).
    #[serde(default)]
    pub unheard: Option<String>,
    /// What an altar named for it says to a heretic it does not take in.
    #[serde(default)]
    pub stranger: Option<String>,
    /// Said before the wrath a prayer that asked too much brings.
    #[serde(default)]
    pub weary: Option<String>,
    /// Said before the wrath a heretic prayer brings (its god's own, the one forsaken).
    #[serde(default)]
    pub heresy: Option<String>,
    /// Said when a heretic is taken in: the new god's.
    #[serde(default)]
    pub taken: Option<String>,
    /// Pray's clause beside a living altar of its own.
    #[serde(default)]
    pub near: Option<String>,
    /// Pray's clause beside a living altar of the other side: the warning.
    #[serde(default)]
    pub forsake: Option<String>,
    /// Pray's clause while the god is tired of being asked.
    #[serde(default)]
    pub tired: Option<String>,
    /// Said for every worship at its altar.
    #[serde(default)]
    pub worship: Option<String>,
    /// Said after `worship` when worship gives nothing more.
    #[serde(default)]
    pub worship_full: Option<String>,
    /// Said after `worship` when the day's worships are done.
    #[serde(default)]
    pub worship_today: Option<String>,
    /// Pray's clause beside its side's altar while it does not hear the player.
    #[serde(default)]
    pub worship_here: Option<String>,
    /// Said for an offering taken at its altar.
    #[serde(default)]
    pub sacrifice: Option<String>,
    /// Said in place of `sacrifice` for an offering taken gladly.
    #[serde(default)]
    pub sacrifice_great: Option<String>,
    /// Said after it while things it does not want are left lying.
    #[serde(default)]
    pub spurned: Option<String>,
    /// Said for an offering that offends it, before its wrath.
    #[serde(default)]
    pub offended: Option<String>,
    /// Pray's clause at its side's altar while something it takes lies there.
    #[serde(default)]
    pub offerings_here: Option<String>,
    /// Why the abilities menu greys Pray where its god answers nothing (a clause, "the Frogs do
    /// not answer"): only a faith that answers nothing or listens only at an altar says it.
    #[serde(default)]
    pub silent: Option<String>,
}

impl FaithWords {
    /// The line `field` (`pray`, `nothing`, `unheard`, `stranger`, `weary`, `heresy`, `taken`,
    /// `near`, `forsake`, `tired`, `worship`, `worship_full`, `worship_today`, `worship_here`,
    /// `sacrifice`, `sacrifice_great`, `spurned`, `offended`, `offerings_here`, `silent`), if it
    /// says one.
    pub fn get(&self, field: &str) -> Option<&str> {
        match field {
            "pray" => self.pray.as_deref(),
            "nothing" => self.nothing.as_deref(),
            "unheard" => self.unheard.as_deref(),
            "stranger" => self.stranger.as_deref(),
            "weary" => self.weary.as_deref(),
            "heresy" => self.heresy.as_deref(),
            "taken" => self.taken.as_deref(),
            "near" => self.near.as_deref(),
            "forsake" => self.forsake.as_deref(),
            "tired" => self.tired.as_deref(),
            "worship" => self.worship.as_deref(),
            "worship_full" => self.worship_full.as_deref(),
            "worship_today" => self.worship_today.as_deref(),
            "worship_here" => self.worship_here.as_deref(),
            "sacrifice" => self.sacrifice.as_deref(),
            "sacrifice_great" => self.sacrifice_great.as_deref(),
            "spurned" => self.spurned.as_deref(),
            "offended" => self.offended.as_deref(),
            "offerings_here" => self.offerings_here.as_deref(),
            "silent" => self.silent.as_deref(),
            _ => None,
        }
    }

    /// Every line it says, with its field, in a fixed order.
    pub fn each(&self) -> impl Iterator<Item = (&'static str, &str)> {
        [
            "pray",
            "nothing",
            "unheard",
            "stranger",
            "weary",
            "heresy",
            "taken",
            "near",
            "forsake",
            "tired",
            "worship",
            "worship_full",
            "worship_today",
            "worship_here",
            "sacrifice",
            "sacrifice_great",
            "spurned",
            "offended",
            "offerings_here",
            "silent",
        ]
        .into_iter()
        .filter_map(|f| Some((f, self.get(f)?)))
    }
}

/// A faith as written in `data/faiths/`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct FaithSpec {
    id: String,
    name: String,
    description: String,
    face: FaceSpec,
    /// Its side where it is not its face's (`good`, `evil`, `unaligned`).
    side: Option<super::altar::SideSpec>,
    /// The light of an altar named for it (`lights.toml`); default its side's.
    glow: Option<String>,
    /// What look mode says of an altar named for it.
    altar_description: Option<String>,
    /// How often a generated altar of its kind is its, beside the kind's other faiths (#2808).
    #[serde(default = "one")]
    altar_weight: u32,
    #[serde(default = "yes")]
    answers: bool,
    #[serde(default)]
    listens: Listens,
    #[serde(default)]
    words: FaithWords,
    #[serde(default, rename = "use")]
    uses: BTreeMap<PrayerUse, String>,
    #[serde(default)]
    piety: Option<super::FaithPiety>,
    #[serde(default)]
    gifts: Vec<Gift>,
}

/// A gift of a faith's god (`gifts`): the talent it gives the player who reaches `standing`
/// with it, a `granted` talent by id.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gift {
    pub standing: Standing,
    pub talent: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct FaithFile {
    #[serde(default)]
    faith: Vec<FaithSpec>,
}

/// A loaded faith.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FaithDef {
    pub id: String,
    /// How the game names it ("the Mynster"): the lexicon's `faith:<id>`.
    pub name: String,
    /// One line of what it is: the line of data `faith:<id>.description`.
    pub description: String,
    /// Who answers it (the prayer's faces); `None`: nothing does as a god does.
    pub face: Option<Face>,
    /// Its side: good (a goodly faith), evil (a wicked one), neutral (an unaligned one), or
    /// none. Heresy is between good and evil only; an altar of its side is still no altar of
    /// its faithful's unless it is the faith's own.
    pub side: Option<Alignment>,
    /// The light of an altar named for it; `None`: its side's.
    pub glow: Option<LightId>,
    /// What look mode says of an altar named for it: the line of data
    /// `faith:<id>.altar_description`.
    pub altar_description: Option<String>,
    /// How often a generated altar of its kind is its, beside the kind's other faiths
    /// (`Content::altar_table`); 0: never.
    pub altar_weight: u32,
    /// Whether it answers prayer at all (the Frogs Beyond do not).
    pub answers: bool,
    pub listens: Listens,
    /// Its own words for its prayers.
    pub words: FaithWords,
    /// Its own line for a use answered (`[faith.use]`), by use: a line of data,
    /// `faith:<id>.use.<use>`; the face's where it says none.
    pub uses: BTreeMap<PrayerUse, String>,
    /// Its own piety (`[faith.piety]`): deeds and kills over its side's base, its waning, its
    /// words for the standings (`content/piety.rs`).
    pub piety: Option<super::FaithPiety>,
    /// Its god's gifts, in file order (`world/faith/gifts.rs`).
    pub gifts: Vec<Gift>,
}

impl FaithDef {
    /// Whether its god hears a prayer away from an altar: it answers, it listens anywhere, and
    /// it has a face.
    pub fn hears_anywhere(&self) -> bool {
        self.answers && self.listens == Listens::Anywhere && self.face.is_some()
    }
}

/// Every faith, in path order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Faiths {
    defs: Vec<FaithDef>,
    ids: BTreeMap<String, FaithId>,
}

impl Faiths {
    /// Whether the content has no faiths.
    pub fn is_empty(&self) -> bool {
        self.defs.is_empty()
    }

    /// Every faith with its id, in path order.
    pub fn list(&self) -> impl Iterator<Item = (FaithId, &FaithDef)> {
        (self.defs.iter().enumerate()).map(|(i, d)| (FaithId(i as u8), d))
    }

    /// The faith with index `id`.
    pub fn get(&self, id: FaithId) -> &FaithDef {
        &self.defs[usize::from(id.0)]
    }

    /// The faith with id `id`.
    pub fn id(&self, id: &str) -> Option<FaithId> {
        self.ids.get(id).copied()
    }

    /// Resolves the faiths of `data/faiths/`: unique ids, a `glow` naming a light (`light`), and
    /// a faith with no face saying how it does not answer (`answers = false` or `listens =
    /// "altar"`).
    fn resolve(
        specs: Vec<(&str, FaithSpec)>,
        light: impl Fn(&str) -> Option<LightId>,
    ) -> Result<Self, ContentError> {
        let mut ids = BTreeMap::new();
        let mut seen: BTreeMap<&str, &str> = BTreeMap::new();
        for (i, (path, spec)) in specs.iter().enumerate() {
            if let Some(first) = seen.insert(&spec.id, path) {
                return Err(super::duplicate_id("faith", &spec.id, path, first));
            }
            let id = u8::try_from(i).map_err(|_| ContentError::new(DIR, "too many faiths"))?;
            ids.insert(spec.id.clone(), FaithId(id));
        }
        let mut defs = Vec::new();
        for (path, spec) in specs {
            let err = |m: String| ContentError::new(path, format!("faith `{}`: {m}", spec.id));
            if spec.words.silent.is_some() && spec.answers && spec.listens == Listens::Anywhere {
                return Err(err(
                    "`words.silent` is for a faith that answers nothing or listens only at an \
                     altar"
                        .into(),
                ));
            }
            if spec.face == FaceSpec::None && spec.answers && spec.listens == Listens::Anywhere {
                return Err(err(
                    "a faith with no face answers nothing (`answers = false`) or listens only \
                     at an altar (`listens = \"altar\"`)"
                        .into(),
                ));
            }
            let glow = match &spec.glow {
                Some(name) => {
                    Some(light(name).ok_or_else(|| err(format!("unknown light `{name}`")))?)
                }
                None => None,
            };
            let face = spec.face.face();
            let side = match (spec.side, face) {
                (Some(side), _) => Some(side.side()),
                (None, Some(Face::Holy)) => Some(Alignment::Good),
                (None, Some(Face::Dark)) => Some(Alignment::Evil),
                (None, Some(Face::Alien) | None) => None,
            };
            defs.push(FaithDef {
                id: spec.id,
                name: spec.name,
                description: spec.description,
                face,
                side,
                glow,
                altar_description: spec.altar_description,
                altar_weight: spec.altar_weight,
                answers: spec.answers,
                listens: spec.listens,
                words: spec.words,
                uses: spec.uses,
                piety: spec.piety,
                gifts: spec.gifts,
            });
        }
        Ok(Self { defs, ids })
    }
}

/// Resolves the races' `faith` and `faiths` against the faiths: with faiths, every race has a
/// known faith of its people and others open that are known, never its own, and none twice;
/// without them, no race names one.
pub(super) fn resolve_races(races: &mut Races, faiths: &Faiths) -> Result<(), ContentError> {
    for race in &mut races.list {
        let err =
            |m: String| ContentError::new("data/races.toml", format!("race `{}`: {m}", race.id));
        let named = (race.faith_spec.iter()).chain(&race.faiths_spec);
        if faiths.is_empty() {
            if let Some(name) = named.into_iter().next() {
                return Err(err(format!(
                    "unknown faith `{name}` (there is no data/faiths/)"
                )));
            }
            continue;
        }
        let known = |name: &str| {
            faiths
                .id(name)
                .ok_or_else(|| err(format!("unknown faith `{name}`")))
        };
        let Some(default) = &race.faith_spec else {
            return Err(err("a race professes a faith (`faith`)".into()));
        };
        let default = known(default)?;
        let mut others = Vec::new();
        for name in &race.faiths_spec {
            let id = known(name)?;
            if id == default {
                return Err(err(format!("`faiths` names its own `{name}`")));
            }
            if others.contains(&id) {
                return Err(err(format!("`faiths` names `{name}` twice")));
            }
            others.push(id);
        }
        race.faith = Some(default);
        race.faiths = others;
    }
    Ok(())
}

impl Content {
    /// The faiths (`data/faiths/`, optional: none, nobody professes anything), a file per faith
    /// in path order (`NNN-<id>.toml`: the number keeps the order creation lists them).
    pub(super) fn load_faiths(
        &mut self,
        files: &crate::content::ContentFiles,
    ) -> Result<(), ContentError> {
        let specs = load_table(files, "faiths", |f: FaithFile| f.faith)?;
        if !specs.is_empty() {
            self.faiths = Faiths::resolve(specs, |name| self.light_id(name))?;
        }
        Ok(())
    }

    /// Resolves the races' faiths, once both are loaded, then each class's starting faith, which
    /// must be known.
    pub(super) fn resolve_faiths(&mut self) -> Result<(), ContentError> {
        resolve_races(&mut self.races, &self.faiths)?;
        let mut classes = std::mem::take(&mut self.classes);
        let resolved = (classes.iter_mut()).try_for_each(|class| self.resolve_class_faith(class));
        self.classes = classes;
        resolved
    }

    /// Resolves `class`'s `faith` (`data/classes/README.toml`).
    fn resolve_class_faith(&self, class: &mut super::ClassDef) -> Result<(), ContentError> {
        let Some(name) = &class.faith_spec else {
            return Ok(());
        };
        let err = |m: String| ContentError::new(&class.file, format!("class `{}`: {m}", class.id));
        let faith = (self.faiths.id(name)).ok_or_else(|| err(format!("unknown faith `{name}`")))?;
        class.faith = Some(faith);
        Ok(())
    }

    /// Checks the faiths' gifts once the talents are loaded: each names a `granted` talent. A
    /// talent table without the class tree (a fixture's) is not checked, as the class tables
    /// are not (`content/class.rs`).
    pub(super) fn check_gifts(&self) -> Result<(), ContentError> {
        let book = &self.talents;
        if !book.has_class_tree() {
            return Ok(());
        }
        for (_, faith) in self.faiths.list() {
            for gift in &faith.gifts {
                let err = |m: String| {
                    let at = gift.standing.id();
                    ContentError::new(DIR, format!("faith `{}`: gift at `{at}`: {m}", faith.id))
                };
                let Some(id) = book.id(&gift.talent) else {
                    return Err(err(format!("no talent `{}`", gift.talent)));
                };
                if !book.get(id).granted {
                    return Err(err(format!("`{}` is no granted talent", gift.talent)));
                }
            }
        }
        Ok(())
    }

    /// The faiths (empty without `data/faiths/`).
    pub fn faiths(&self) -> &Faiths {
        &self.faiths
    }

    /// The faith with index `id`.
    pub fn faith(&self, id: FaithId) -> &FaithDef {
        self.faiths.get(id)
    }

    /// The faiths a character of `race` may take up, in the order the faiths are listed: the
    /// race's own and its others open (`faiths` in `data/races.toml`). No class plays a part
    /// (#2927). A faithless character or a heretic is taken in only by one of them
    /// (`world/faith/convert.rs`, `heresy.rs`).
    pub fn faiths_open(&self, race: &super::RaceDef) -> Vec<FaithId> {
        (self.faiths.list())
            .filter(|(id, _)| race.faith == Some(*id) || race.faiths.contains(id))
            .map(|(id, _)| id)
            .collect()
    }
}
