//! Creature traits (#3651; docs/dev/creatures.md "Traits"): one declared yes-or-no fact about
//! what a creature is (`airborne`, `undead`, `goblin`), each a file of `data/traits/` with the
//! traits it implies. A creature type lists its `traits` (and `lacks`, to refuse an implied
//! one); statuses, worn uniques, and talents grant more (`grants`). A rule asks one question,
//! `World::has_trait`, of the actor's effective set (`world/turn/actor_derived.rs`), or
//! [`Content::kind_has`] of a type.
//!
//! A [`TraitId`] is a place in a [`TraitSet`]: the traits the rules name ([`Trait`]) first, in
//! the enum's order, then the rest in file path order. Places are never saved or hashed.
//! Implications are closed once here: a trait's `closure`, a type's set, a source's grants are
//! finished sets, and nothing walks an implication in play.

use crate::content::Trait;
use super::creature::CreatureId;
use super::{Content, ContentError, ContentFiles, duplicate_id, load_table};
use serde::Deserialize;
use std::collections::BTreeMap;

/// The prefix of a kill quest's `target` that names a trait (`trait:goblin`).
pub const TRAIT_TARGET: &str = "trait:";

/// The most traits a registry holds: the bits of a [`TraitSet`].
const MOST: usize = 256;

/// A trait as the player reads it, one of them: `marsh-thing` is "marsh thing".
pub fn spoken(id: &str) -> String {
    id.replace('-', " ")
}

/// A trait: its place in a [`TraitSet`] and in [`Content::traits`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TraitId(u8);

impl TraitId {
    /// Its place in [`Content::traits`].
    pub fn place(self) -> usize {
        usize::from(self.0)
    }
}

/// A set of traits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TraitSet([u64; 4]);

impl TraitSet {
    pub const NONE: Self = Self([0; 4]);

    #[inline]
    pub fn has(&self, t: impl Into<TraitId>) -> bool {
        let t = t.into().0;
        self.0[usize::from(t >> 6)] & (1 << (t & 63)) != 0
    }

    pub fn insert(&mut self, t: impl Into<TraitId>) {
        let t = t.into().0;
        self.0[usize::from(t >> 6)] |= 1 << (t & 63);
    }

    pub fn add(&mut self, other: Self) {
        for (mine, theirs) in self.0.iter_mut().zip(other.0) {
            *mine |= theirs;
        }
    }

    pub fn is_empty(&self) -> bool {
        self.0 == [0; 4]
    }

    /// Its traits, in place order.
    pub fn iter(self) -> impl Iterator<Item = TraitId> {
        (0..=u8::MAX).map(TraitId).filter(move |&t| self.has(t))
    }
}

macro_rules! rule_traits {
    ($($(#[$doc:meta])* $variant:ident = $id:literal,)*) => {
        /// The traits the rules name in code, each with the rule's reading of it; every other
        /// trait is data only. Its discriminant is its place.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        #[repr(u8)]
        pub enum Trait {
            $($(#[$doc])* $variant,)*
        }

        impl Trait {
            pub const ALL: &[(Trait, &str)] = &[$((Trait::$variant, $id),)*];
        }
    };
}

rule_traits! {
    /// It keeps above the ground and the water.
    Airborne = "airborne",
    /// No solid body: it passes through solid terrain.
    Incorporeal = "incorporeal",
    /// It presses on nothing under it.
    Weightless = "weightless",
    /// No web catches it.
    WebProof = "web-proof",
    /// Deep water is open to it.
    Aquatic = "aquatic",
    /// Water and ice bear it.
    WaterWalker = "water-walker",
    /// Wading costs it a plain step.
    WadesFree = "wades-free",
    /// It never leaves its cell.
    Rooted = "rooted",
    /// It opens shut doors in its way.
    OpensDoors = "opens-doors",
    /// Unseen on a dim cell unless adjacent.
    Shadowy = "shadowy",
    /// Eyes miss it.
    Invisible = "invisible",
    /// Its eyes do not miss the invisible.
    SeesInvisible = "sees-invisible",
    /// No eyes: no gaze, no flash, not fooled by invisibility.
    Eyeless = "eyeless",
    /// No mind to fear, fool, or charm.
    Mindless = "mindless",
    /// No vitals for a sneak or a critical to find.
    NoVitals = "no-vitals",
    /// No heartbeat; nothing to leech.
    Lifeless = "lifeless",
    /// Healing harms it.
    Undead = "undead",
    /// A smite's foe.
    Unholy = "unholy",
    /// Shriven as the undead are.
    Fiend = "fiend",
    /// A thinking, speaking body with hands.
    Sapient = "sapient",
    /// It draws breath.
    Breathing = "breathing",
    /// It slips into a disguise.
    Mimic = "mimic",
    /// It waits for a foe to come beside it.
    Lurker = "lurker",
    /// It tracks the player with no one in sight.
    ScentHunter = "scent-hunter",
    /// It may be tamed and kept.
    Tameable = "tameable",
    /// Its death leaves no corpse.
    NoCorpse = "no-corpse",
    /// Its corpse never rots and is always laid.
    Everlasting = "everlasting",
}

impl From<Trait> for TraitId {
    #[inline]
    fn from(t: Trait) -> Self {
        TraitId(t as u8)
    }
}

/// A declared trait (`data/traits/README.toml`).
#[derive(Clone, Debug)]
pub struct TraitDef {
    pub id: String,
    /// The wiki's sentence for it; a kind (`goblin`) has none.
    pub means: Option<String>,
    /// The traits its file says every bearer also has.
    pub implies: Vec<TraitId>,
    /// It and everything it implies, however far.
    pub closure: TraitSet,
}

/// The registry: the declared traits by place, and their places by id.
#[derive(Clone, Debug, Default)]
pub struct Traits {
    defs: Vec<TraitDef>,
    ids: BTreeMap<String, TraitId>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TraitFile {
    #[serde(rename = "trait", default)]
    traits: Vec<TraitSpec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TraitSpec {
    id: String,
    means: Option<String>,
    #[serde(default)]
    implies: Vec<String>,
}

impl Traits {
    /// The registry of `data/traits/`; empty without the folder (a fixture that names no trait).
    pub(super) fn load(files: &ContentFiles) -> Result<Self, ContentError> {
        let specs = load_table(files, "traits", |f: TraitFile| f.traits)?;
        let Some(&(first, _)) = specs.first() else {
            return Ok(Self::default());
        };
        let mut seen: BTreeMap<&str, &str> = BTreeMap::new();
        for (path, spec) in &specs {
            let id = spec.id.as_str();
            if id.is_empty() || id.contains(|c: char| c == ':' || c.is_whitespace()) {
                let m = format!("trait `{id}`: an id is a word without `:` or whitespace");
                return Err(ContentError::new(path, m));
            }
            if let Some(first) = seen.insert(id, path) {
                return Err(duplicate_id("trait", id, path, first));
            }
        }
        // The rules' traits take their own places; the rest follow in path order.
        let named = |id: &str| Trait::ALL.iter().any(|(_, name)| *name == id);
        let mut order: Vec<&(&str, TraitSpec)> = Vec::new();
        for (_, name) in Trait::ALL {
            let spec = specs.iter().find(|(_, s)| s.id == *name).ok_or_else(|| {
                ContentError::new(first, format!("the rules' trait `{name}` has no file"))
            })?;
            order.push(spec);
        }
        order.extend(specs.iter().filter(|(_, s)| !named(&s.id)));
        if order.len() > MOST {
            let m = format!("{} traits: a set holds {MOST}", order.len());
            return Err(ContentError::new(first, m));
        }
        let ids: BTreeMap<String, TraitId> = (order.iter().enumerate())
            .map(|(i, (_, s))| (s.id.clone(), TraitId(i as u8)))
            .collect();
        let mut defs = Vec::new();
        for (path, spec) in &order {
            let implies = (spec.implies.iter())
                .map(|t| {
                    ids.get(t).copied().ok_or_else(|| {
                        let m = format!("trait `{}`: `implies` names no trait `{t}`", spec.id);
                        ContentError::new(path, m)
                    })
                })
                .collect::<Result<Vec<_>, _>>()?;
            defs.push(TraitDef {
                id: spec.id.clone(),
                means: spec.means.clone(),
                implies,
                closure: TraitSet::NONE,
            });
        }
        let mut traits = Self { defs, ids };
        for (i, (path, spec)) in order.iter().enumerate() {
            let me = TraitId(i as u8);
            if (traits.defs[i].implies.iter()).any(|&t| traits.close(&[t], &[]).has(me)) {
                let m = format!("trait `{}`: its implications come back to it", spec.id);
                return Err(ContentError::new(path, m));
            }
            traits.defs[i].closure = traits.close(&[me], &[]);
        }
        Ok(traits)
    }

    /// The trait with id `id`, if one is declared.
    pub(super) fn id(&self, id: &str) -> Option<TraitId> {
        self.ids.get(id).copied()
    }

    /// `listed` and everything they imply, never passing through one of `lacks`.
    fn close(&self, listed: &[TraitId], lacks: &[TraitId]) -> TraitSet {
        let mut set = TraitSet::NONE;
        let mut todo: Vec<TraitId> = listed.to_vec();
        while let Some(t) = todo.pop() {
            if !set.has(t) && !lacks.contains(&t) {
                set.insert(t);
                todo.extend(&self.defs[t.place()].implies);
            }
        }
        set
    }

    /// The traits `names` name, as `what` lists them (a creature's `traits`, a status's
    /// `grants`): a word no file declares is the error.
    pub(super) fn ids(&self, what: &str, names: &[String]) -> Result<Vec<TraitId>, String> {
        (names.iter())
            .map(|t| {
                (self.id(t))
                    .ok_or_else(|| format!("{what}: no trait `{t}` in data/traits/"))
            })
            .collect()
    }

    /// The set a source's `grants` give: each with what it implies.
    pub(super) fn granted(&self, names: &[String]) -> Result<TraitSet, String> {
        Ok(self.close(&self.ids("grants", names)?, &[]))
    }

    /// A creature type's set: its `traits` closed, less its `lacks`, each of which must refuse
    /// a trait the type would have by implication and does not list.
    pub(super) fn of_kind(&self, traits: &[String], lacks: &[String]) -> Result<TraitSet, String> {
        let listed = self.ids("traits", traits)?;
        let lacks = self.ids("lacks", lacks)?;
        let whole = self.close(&listed, &[]);
        if let Some(&stale) = (lacks.iter()).find(|t| listed.contains(t) || !whole.has(**t)) {
            let id = &self.defs[stale.place()].id;
            return Err(format!("lacks: `{id}` is not implied by its traits"));
        }
        Ok(self.close(&listed, &lacks))
    }
}

impl Content {
    /// The declared traits, by place.
    pub fn traits(&self) -> &[TraitDef] {
        &self.traits.defs
    }

    /// The trait with id `id`, if one is declared.
    pub fn trait_id(&self, id: &str) -> Option<TraitId> {
        self.traits.id(id)
    }

    /// Trait `t`'s id, as data writes it.
    pub fn trait_name(&self, t: TraitId) -> &str {
        &self.traits.defs[t.place()].id
    }

    /// Whether creature type `creature` has trait `t`: for a question about a type (a kill
    /// counted, a corpse, a roster). An actor in play is asked `World::has_trait`.
    #[inline]
    pub fn kind_has(&self, creature: CreatureId, t: impl Into<TraitId>) -> bool {
        self.creature(creature).traits.has(t)
    }

    /// [`Content::kind_has`] for a trait by its id; false for a word no file declares.
    pub fn kind_is(&self, creature: CreatureId, id: &str) -> bool {
        self.trait_id(id).is_some_and(|t| self.kind_has(creature, t))
    }

    /// The creature types with trait `t`, in table order.
    pub fn kinds_with(&self, t: impl Into<TraitId>) -> impl Iterator<Item = CreatureId> + '_ {
        let t = t.into();
        (0..self.creature_defs().len())
            .map(|i| CreatureId(i as u16))
            .filter(move |&c| self.kind_has(c, t))
    }

    /// The types with the trait of id `id` that a run of campaign `campaign` can meet: the shared
    /// ones and that campaign's (every one when `campaign` is `None`, outside every campaign).
    pub fn kinds_in<'a>(
        &'a self,
        id: &str,
        campaign: Option<&'a str>,
    ) -> impl Iterator<Item = CreatureId> + 'a {
        let with = self.trait_id(id).map(|t| self.kinds_with(t));
        with.into_iter().flatten().filter(move |&c| {
            let theirs = self.creature(c).campaign.as_deref();
            campaign.is_none() || theirs.is_none() || theirs == campaign
        })
    }

    /// The declared trait `id` of `list` (a data list's name), or the error for a word no file
    /// declares.
    pub(super) fn declared(&self, list: &str, id: &str) -> Result<TraitId, String> {
        (self.trait_id(id)).ok_or_else(|| format!("`{list}`: no trait `{id}` in data/traits/"))
    }
}

#[cfg(test)]
#[path = "traits_tests.rs"]
mod tests;
