//! Creature traits (docs/dev/creatures.md "Chokepoints"): one declared yes-or-no fact about
//! what a creature is (`airborne`, `undead`, `goblin`), each a file of `data/traits/` with the
//! traits it implies. A creature type lists its `traits`; statuses, worn uniques, and talents
//! grant more (`grants`). A rule asks one question, `World::has_trait`, of the actor's effective
//! set (`world/turn/actor_derived.rs`), or [`Content::kind_has`] of a type.
//!
//! A [`TraitId`] is a place in a [`TraitSet`]: the traits the rules name ([`Trait`]) first, in
//! the enum's order, then the rest in file path order. Places are never saved or hashed.
//! Implications are closed once here: a trait's `closure`, a type's set, a source's grants are
//! finished sets, and nothing walks an implication in play.

use super::campaign::ours;
use super::creature::CreatureId;
use super::table::{Ref, Table};
use super::{Content, ContentError, ContentFiles, DamageTypeDef, DamageTypeId, load_table};
use serde::Deserialize;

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
    /// No bones to rise on.
    Boneless = "boneless",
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
    /// It keeps a shop and keeps pace with the player; nothing teleports it, and its corpse never rises.
    Shopkeeper = "shopkeeper",
    /// Its death leaves no corpse.
    NoCorpse = "no-corpse",
    /// Its corpse never rots and is always laid.
    Everlasting = "everlasting",
    /// Nothing drives, holds, charms, slows, or stops it.
    Unyielding = "unyielding",
    /// Nothing harms or kills it.
    Deathless = "deathless",
    /// It walks after the player wherever they go (`world/creatures/pursuer.rs`).
    Pursuer = "pursuer",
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
    /// The kinds of damage that heal every bearer instead of harming it.
    pub absorbs: Vec<DamageTypeId>,
    /// It and everything it implies, however far.
    pub closure: TraitSet,
}

super::table::record!(TraitDef: TraitId = "trait");

/// The registry: the declared traits by place.
#[derive(Clone, Debug, Default)]
pub struct Traits {
    defs: Table<TraitDef>,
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
    #[serde(default, deserialize_with = "Ref::<TraitDef>::ids")]
    implies: Vec<TraitId>,
    #[serde(default, deserialize_with = "Ref::<DamageTypeDef>::ids")]
    absorbs: Vec<DamageTypeId>,
}

/// A trait's id alone, for the first pass that gives the traits their places.
#[derive(Deserialize)]
struct TraitIds {
    #[serde(rename = "trait", default)]
    traits: Vec<TraitIdRow>,
}

#[derive(Deserialize)]
struct TraitIdRow {
    id: String,
}

impl Traits {
    /// The registry of `data/traits/`; empty without the folder (a fixture that names no trait).
    pub(super) fn load(files: &ContentFiles) -> Result<Self, ContentError> {
        let mut ids = load_table(files, "traits", |f: TraitIds| f.traits)?;
        let Some(&(first, _)) = ids.first() else {
            return Ok(Self::default());
        };
        for (path, row) in &ids {
            let id = row.id.as_str();
            if id.contains(|c: char| c == ':' || c.is_whitespace()) {
                let m = format!("trait `{id}`: an id is a word without `:` or whitespace");
                return Err(ContentError::new(path, m));
            }
        }
        // The rules' traits take their own places; the rest follow in path order.
        let mut defs = Table::<TraitDef>::default();
        for (_, name) in Trait::ALL {
            if !ids.iter().any(|(_, s)| s.id == *name) {
                let m = format!("the rules' trait `{name}` has no file");
                return Err(ContentError::new(first, m));
            }
        }
        let rules = |id: &str| Trait::ALL.iter().position(|(_, name)| *name == id);
        ids.sort_by_key(|(_, s)| rules(&s.id).unwrap_or(Trait::ALL.len()));
        for (path, row) in &ids {
            defs.name(path, &row.id)?;
        }
        if ids.len() > MOST {
            let m = format!("{} traits: a set holds {MOST}", ids.len());
            return Err(ContentError::new(first, m));
        }
        let mut rows: Vec<Option<TraitDef>> = vec![None; ids.len()];
        for (_, spec) in load_table(files, "traits", |f: TraitFile| f.traits)? {
            let at = defs.id(&spec.id).expect("named above").place();
            rows[at] = Some(TraitDef {
                id: spec.id,
                means: spec.means,
                implies: spec.implies,
                absorbs: spec.absorbs,
                closure: TraitSet::NONE,
            });
        }
        defs.fill(rows.into_iter().flatten());
        let mut traits = Self { defs };
        for i in 0..traits.defs.len() {
            let me = TraitId(i as u8);
            if (traits.defs[i].implies.iter()).any(|&t| traits.close(&[t]).has(me)) {
                let m = format!(
                    "trait `{}`: its implications come back to it",
                    traits.defs[i].id
                );
                return Err(ContentError::new(traits.defs.file(me), m));
            }
            let closure = traits.close(&[me]);
            traits.defs[i].closure = closure;
        }
        Ok(traits)
    }

    /// The trait with id `id`, if one is declared.
    pub(super) fn id(&self, id: &str) -> Option<TraitId> {
        self.defs.id(id)
    }

    /// `listed` and everything they imply.
    fn close(&self, listed: &[TraitId]) -> TraitSet {
        let mut set = TraitSet::NONE;
        let mut todo: Vec<TraitId> = listed.to_vec();
        while let Some(t) = todo.pop() {
            if !set.has(t) {
                set.insert(t);
                todo.extend(&self.defs[t.place()].implies);
            }
        }
        set
    }

    /// The traits `names` name (a creature's `traits`, a status's `grants`), each read by a
    /// [`Ref`].
    fn ids(&self, names: &[String]) -> Vec<TraitId> {
        (names.iter())
            .map(|t| self.id(t).expect("a `Ref` read it"))
            .collect()
    }

    /// The set `names` give (a creature type's `traits`, a source's `grants`): each with what it
    /// implies.
    pub(super) fn whole(&self, names: &[String]) -> TraitSet {
        self.close(&self.ids(names))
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

    /// The kinds of damage one of `traits` absorbs.
    pub fn absorbed_by(&self, traits: TraitSet) -> impl Iterator<Item = DamageTypeId> + '_ {
        (self.traits().iter().enumerate())
            .filter(|(_, def)| !def.absorbs.is_empty())
            .filter(move |&(place, _)| traits.has(TraitId(place as u8)))
            .flat_map(|(_, def)| def.absorbs.iter().copied())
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
        self.trait_id(id)
            .is_some_and(|t| self.kind_has(creature, t))
    }

    /// The creature types with trait `t`, in table order; the templated ones left out.
    pub fn kinds_with(&self, t: impl Into<TraitId>) -> impl Iterator<Item = CreatureId> + '_ {
        let t = t.into();
        (0..self.creature_defs().len())
            .map(|i| CreatureId(i as u16))
            .filter(move |&c| self.kind_has(c, t))
    }

    /// [`Content::kinds_with`] for a trait by its id; none for a word no file declares.
    pub fn kinds_tagged(&self, id: &str) -> impl Iterator<Item = CreatureId> + '_ {
        let with = self.trait_id(id).map(|t| self.kinds_with(t));
        with.into_iter().flatten()
    }

    /// Those of [`Content::kinds_tagged`] that a run of campaign `campaign` can meet: the shared
    /// ones and that campaign's, then the templated ones that live in it.
    pub fn kinds_in<'a>(
        &'a self,
        id: &str,
        campaign: Option<&'a str>,
    ) -> impl Iterator<Item = CreatureId> + 'a {
        let mut layered = self.layered_in(campaign);
        layered.retain(|&c| self.kind_is(c, id));
        (self.kinds_tagged(id).chain(layered))
            .filter(move |&c| ours(self.creature(c).campaign.as_deref(), campaign))
    }

    /// Those of [`Content::kinds_in`] that a draw by the trait brings (a vault's monster pool, a
    /// summoning): the templated ones by what they are now. One its templates set on another side
    /// comes for the traits they gave it, no longer for its people's: the wight of an orc captain
    /// is drawn among the `undead`, never into a hall of the `orc`s.
    pub fn drawn_by<'a>(
        &'a self,
        id: &'a str,
        campaign: Option<&'a str>,
    ) -> impl Iterator<Item = CreatureId> + 'a {
        self.kinds_in(id, campaign).filter(move |&c| {
            let def = self.creature(c);
            (def.layered.as_ref()).is_none_or(|l| {
                self.creature(l.base).faction == def.faction || !self.kind_is(l.base, id)
            })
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
