//! What an actor's hot numbers are made from, and those numbers, made as it changes.
//!
//! An actor's speed, its effective stats, its maximum hit points and mana, and its effective
//! traits (`content/traits.rs`) are read many times
//! a turn (the scheduler, every check, every second of a rest), and each is worked out from many
//! inputs: its body (its creature type), stats, skills, status effects, what it wears, level,
//! grade, and base hit points and mana ([`Inputs`]), and of its rare fields its form, stat damage,
//! ally, hunger, and talents ([`RareInputs`]). Those inputs are locked ([`Locked`]): an actor reads
//! them as its own fields (it derefs to [`Inputs`], its rare block to [`RareInputs`]), and changes
//! them only through [`Actor::edit`], whose guard makes the numbers again ([`Actor::rederive`]) as
//! it goes (hunger's hot path through [`Actor::change_satiation`], which makes them only as it
//! crosses Weak). The numbers ([`Derived`]) are derived: never saved, hashed, or compared;
//! `World::assemble` makes them for every actor loaded, and in debug builds `World::check_derived`
//! checks before each action that each actor's are what fresh ones would be
//! (`docs/dev/creatures.md` "Derived numbers").

use super::actor::Actor;
use super::actor_rare::Rare;
use crate::content::{Content, CreatureId, People, TraitId, TraitSet};
use crate::hunger::Satiation;
use crate::inventory::Inventory;
use crate::skills::{SkillId, Skills};
use crate::stats::{StatDamage, Stats};
use crate::status::Effects;
use crate::talent::Talents;
use crate::world::{ActorId, Ally, AllySource, CompanionData, Underneath, World};
use serde::{Deserialize, Serialize};
use std::ops::{Deref, DerefMut};

/// A value read through `&` ([`Deref`]) and changed only by the actor's own modules: through
/// [`Actor::edit`], which makes what is derived from it again, or (`world/turn`'s storage: a
/// thaw's shift, a save read back) where nothing derived can change.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Locked<T>(T);

impl<T> Locked<T> {
    pub const fn new(value: T) -> Self {
        Self(value)
    }

    /// It, to change without making anything again: for `world/turn`'s own storage only.
    pub(in crate::world::turn) fn unlock(&mut self) -> &mut T {
        &mut self.0
    }
}

impl<T> Deref for Locked<T> {
    type Target = T;

    #[inline]
    fn deref(&self) -> &T {
        &self.0
    }
}

/// What an actor's derived numbers are made from, held inline (module docs). An actor reads them
/// as its own fields; [`Actor::edit`] changes them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Inputs {
    /// Its body's type: its own, or a form's while one shapes it ([`RareInputs::underneath`]). Its
    /// faction and side read [`Actor::true_type`].
    pub creature: CreatureId,
    /// What it carries, lettered `a` on (see [`crate::object`]), and what of it it wears and
    /// wields, by slot ([`crate::equipment`]), with what that does to it and what it weighs,
    /// summed as it changes ([`crate::inventory`]): read through `&`, changed only through its
    /// methods. Others see what a creature wears and wields; never what else it carries.
    pub inventory: Inventory,
    /// Its scores and potentials ([`crate::stats`]): from its creature type,
    /// the player's from the scenario. Known to the rules (and dev tools) for every actor; the
    /// player is shown only their own scores. Rules read them through
    /// [`Actor::effective_stats`], which magic items raise and status effects and stat damage
    /// may lower.
    pub stats: Stats,
    /// What its maximum hit points add to its Toughness: the creature type's `base_hp`, the
    /// player's race and class (the scenario's `hp`), and what the levels that came added
    /// ([`Actor::rise_to`]).
    pub hp_base: i32,
    /// What its maximum mana adds to its mental stats' modifiers: the creature type's `mana`, the
    /// player's race and class (the scenario's `mana`), and what the levels that came added.
    pub mana_base: i32,
    /// Its trained skills, with their values and training marks ([`crate::skills`]): its creature
    /// type's, the player's from their race and class. Every other skill is untrained: it gives
    /// nothing. Known to the rules (and dev tools) for every actor; the player is shown only their
    /// own trained skills' values.
    pub skills: Skills,
    /// The status effects it suffers ([`crate::status`]).
    pub effects: Effects,
    /// The people it is of, whoever it is and under any form: the player's race, a creature's
    /// by its type ([`Content::people_of`]). Read through [`Actor::own_people`] and
    /// [`Actor::body_people`]; changed only by `World::change_species`.
    pub people: People,
    /// Its experience level, whoever it is ([`Actor::level`] is the place it stands on): its
    /// creature type's as it is made, 1 for a new character. What raises or lowers one
    /// ([`Actor::rise_to`], [`Actor::lose_level`]) changes it here, and every rule that asks how
    /// high anyone stands reads it here.
    pub own_level: u8,
    /// Its grade ([`crate::grade`]): −1 lesser, +1 greater, 0
    /// neither, drawn as it is made. Read through [`Actor::graded`].
    pub grade: i8,
}

/// What an actor's derived numbers are made from among its rare fields (module docs): read
/// through its block ([`Rare`] derefs to them), changed through [`Edit::rare`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RareInputs {
    /// Its own self under a form (`world/health/form.rs`): its true type, the form status, and
    /// what the form adds to its scores. `None` in its own body.
    pub underneath: Option<Underneath>,
    /// The points its diseases took off its scores, mending once none shows ([`StatDamage`]).
    pub damage: StatDamage,
    /// Whose ally it is, and what it was told (`world/allies/ally.rs`): a summon or a
    /// companion on the player's side. `None` for every other actor. Changed only through
    /// `Actors::set_ally`, which keeps the index of allies.
    pub ally: Option<Ally>,
    /// How fed it is: the player's, when the content has hunger; creatures
    /// do not hunger (`None`).
    pub satiation: Option<Satiation>,
    /// How many times it has risen from death on credit (Death's debtor, `World::rise_indebted`).
    pub deaths_owed: u8,
    /// The talents it holds ([`crate::talent`]), by id: the player's picks;
    /// a creature's empty until data gives it some. What they do is read through
    /// [`Actor::talent_mods`].
    pub talents: Talents,
}

impl RareInputs {
    /// None of them: an actor without a block's.
    pub const NONE: Self = Self {
        underneath: None,
        damage: StatDamage::none(),
        ally: None,
        satiation: None,
        deaths_owed: 0,
        talents: Talents::none(),
    };
}

/// What is derived from an actor's inputs (module docs), made by [`Actor::rederive`].
#[derive(Clone, Copy, Debug, Default)]
pub struct Derived {
    speed: u32,
    stats: Stats,
    max_hp: i32,
    max_mana: i32,
    pub(super) traits: TraitSet,
}

/// Always equal: it follows from the inputs, which an actor's equality compares.
impl PartialEq for Derived {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for Derived {}

impl Derived {
    #[cfg(any(debug_assertions, test))]
    fn same(&self, other: &Self) -> bool {
        (
            self.speed,
            self.stats,
            self.max_hp,
            self.max_mana,
            self.traits,
        ) == (
            other.speed,
            other.stats,
            other.max_hp,
            other.max_mana,
            other.traits,
        )
    }
}

/// An actor's inputs to change ([`Actor::edit`]): as it goes out of scope, a rare block the
/// change left empty is dropped and what is derived is made again: its talents' sum when its
/// body, or a status one of them counts under, is another.
#[derive(Debug)]
pub struct Edit<'a> {
    actor: &'a mut Actor,
    content: &'a Content,
}

impl Deref for Edit<'_> {
    type Target = Inputs;

    #[inline]
    fn deref(&self) -> &Inputs {
        &self.actor.inputs
    }
}

impl DerefMut for Edit<'_> {
    #[inline]
    fn deref_mut(&mut self) -> &mut Inputs {
        self.actor.inputs.unlock()
    }
}

impl Edit<'_> {
    /// Trains it in skill `id` (at 0 if untrained) and adds `by` to the value, within the cap
    /// ([`crate::skills::Skills::add`]).
    pub fn add_skill(&mut self, id: SkillId, by: i32) {
        let rules = self.content.skill_rolls();
        self.actor.inputs.unlock().skills.add(id, by, rules);
    }

    /// Its rare inputs to change: the block is made if it holds none (and dropped again if the
    /// change leaves it empty).
    pub fn rare(&mut self) -> &mut RareInputs {
        (self.actor.rare.get_or_insert_with(Box::default))
            .inputs
            .unlock()
    }

    /// Its rare inputs to change in place, if it holds a block.
    pub fn rare_held(&mut self) -> Option<&mut RareInputs> {
        (self.actor.rare.as_deref_mut()).map(|r| r.inputs.unlock())
    }

    /// How fed it is, to change, if it hungers.
    pub fn satiation(&mut self) -> Option<&mut Satiation> {
        self.rare_held()?.satiation.as_mut()
    }

    /// Whose ally it is, to change, if anyone's.
    pub fn ally(&mut self) -> Option<&mut Ally> {
        self.rare_held()?.ally.as_mut()
    }

    /// Its data as someone's kept beast ([`Actor::kept`]), to change.
    pub fn kept(&mut self) -> Option<&mut CompanionData> {
        self.ally()?.source.data_mut()
    }

    /// Its data as the player's companion ([`Actor::companion`]), to change.
    pub fn companion(&mut self) -> Option<&mut CompanionData> {
        match &mut self.ally()?.source {
            AllySource::Companion(data) => Some(data),
            AllySource::Summoned { .. }
            | AllySource::Familiar(_)
            | AllySource::Charmed { .. }
            | AllySource::Escort { .. } => None,
        }
    }
}

impl Drop for Edit<'_> {
    fn drop(&mut self) {
        if self.actor.rare.as_deref().is_some_and(Rare::is_empty) {
            self.actor.rare = None;
        }
        if !self.actor.talents_fit(self.content) {
            self.actor.resum_talents(self.content);
        }
        self.actor.rederive(self.content);
    }
}

impl Deref for Actor {
    type Target = Inputs;

    #[inline]
    fn deref(&self) -> &Inputs {
        &self.inputs
    }
}

impl Deref for Rare {
    type Target = RareInputs;

    #[inline]
    fn deref(&self) -> &RareInputs {
        &self.inputs
    }
}

impl Actor {
    /// Its inputs to change (module docs): what is derived from them is made again with `content`
    /// when the change is done.
    pub fn edit<'a>(&'a mut self, content: &'a Content) -> Edit<'a> {
        Edit {
            actor: self,
            content,
        }
    }

    /// How fed it is, changed by `change`, if it hungers (`None`, and `change` not run, if it
    /// does not): the hot path of hunger, a step of every time step. Of hunger its numbers
    /// read only whether it is Weak or worse ([`crate::hunger::Hunger::is_weak`]), so they are
    /// made again only when the change crosses that line, either way.
    pub fn change_satiation<R>(
        &mut self,
        content: &Content,
        change: impl FnOnce(&mut Satiation) -> R,
    ) -> Option<R> {
        let def = content.hunger();
        let weak = |fed: &Satiation| def.state(fed.nutrition).is_weak();
        let rare = self.rare.as_deref_mut()?;
        let fed = rare.inputs.unlock().satiation.as_mut()?;
        let was = weak(fed);
        let out = change(fed);
        if weak(fed) != was {
            self.rederive(content);
        }
        Some(out)
    }

    /// Makes what is derived from its inputs again: every [`Actor::edit`] ends here, and so does
    /// an actor made or read back ([`Actor::rebuild`]).
    pub(crate) fn rederive(&mut self, content: &Content) {
        self.derived = self.derive(content);
    }

    /// Makes everything derived of it afresh: what it wears summed and weighed, its talents
    /// summed for its body, and its numbers (an actor made, or read back from a save).
    pub fn rebuild(&mut self, content: &Content) {
        self.inputs.unlock().inventory.sum(content);
        self.resum_talents(content);
        self.rederive(content);
    }

    /// Whether its talents' stored sum is for its body and the statuses it suffers.
    pub(super) fn talents_fit(&self, content: &Content) -> bool {
        let talents = &self.rare().talents;
        talents.is_empty() || talents.fits(&self.effects, self.slotted(content))
    }

    /// Sums its talents again for its body and the statuses it suffers.
    fn resum_talents(&mut self, content: &Content) {
        let slotted = self.slotted(content);
        if let Some(rare) = self.rare.as_deref_mut() {
            (rare.inputs.unlock().talents).resum(content, &self.inputs.effects, slotted);
        }
    }

    fn derive(&self, content: &Content) -> Derived {
        let stats = self.stats_afresh(content);
        Derived {
            speed: self.speed_afresh(content),
            stats,
            max_hp: self.max_hp_from(content, &stats),
            max_mana: self.max_mana_from(content, &stats),
            traits: self.traits_afresh(content),
        }
    }

    /// Its effective traits: its body's type's, then what its statuses and the uniques it wears
    /// grant, then its talents.
    fn traits_afresh(&self, content: &Content) -> TraitSet {
        let mut traits = content.creature(self.creature).traits;
        for effect in self.effects.iter() {
            traits.add(content.status(effect.status).grants);
        }
        traits.add(self.mods().grants);
        if !self.rare().talents.is_empty() {
            traits.add(self.talent_mods(content).movement.traits);
        }
        traits
    }

    /// Whether what is derived of it is what its inputs make afresh: its numbers, what it wears
    /// summed and weighed, and its talents' sum (debug builds check it before each action,
    /// `World::check_derived`).
    #[cfg(any(debug_assertions, test))]
    pub(crate) fn derived_afresh(&self, content: &Content) -> bool {
        self.inventory.summed(content)
            && self.talents_summed(content)
            && self.derived.same(&self.derive(content))
    }

    /// Whether it has trait `t` now: its body's, or one a status, a worn unique, or a talent
    /// grants (`content/traits.rs`). Stored (module docs).
    #[inline]
    pub fn is(&self, t: impl Into<TraitId>) -> bool {
        self.derived.traits.has(t)
    }

    /// [`Actor::is`] for a trait by its id, as a data list names it; false for an id no file
    /// declares.
    pub fn is_named(&self, content: &Content, id: &str) -> bool {
        content.trait_id(id).is_some_and(|t| self.is(t))
    }

    /// Its speed: its creature type's, scaled by its talents' percent (a birth
    /// sign's Fleet, Ponderous) plus its skills' (Athletics, [`crate::skills::Effect::Speed`]),
    /// the two added together; the skills never take the sum past
    /// [`crate::content::MAX_SPEED`] percent. At least 1. Hidden from the player. Stored
    /// (module docs).
    #[inline]
    pub fn speed(&self) -> u32 {
        self.derived.speed
    }

    /// Its stats as the rules read them: its own scores, each raised by what it wears and
    /// wields, then less what its status effects take from them (strong poison lowers Strength and
    /// Dexterity), what hunger takes while it is Weak or worse (`[weak]` in `data/hunger.toml`,
    /// Strength and Dexterity), and its stat damage. The penalties add up; no score goes
    /// below 1. Every rule that reads a score reads these. Stored (module docs).
    #[inline]
    pub fn effective_stats(&self) -> Stats {
        self.derived.stats
    }

    /// Its maximum hit points: its (effective) Toughness plus [`Inputs::hp_base`] plus what it
    /// wears and wields adds, at least 1. Toughness damage lowers it, as in D&D 3.5. Stored
    /// (module docs).
    #[inline]
    pub fn max_hp(&self) -> i32 {
        self.derived.max_hp
    }

    /// Its maximum mana: [`Inputs::mana_base`] plus what it wears and wields
    /// adds, plus its (effective) mental stats' modifiers, at least 0, scaled by its talents'
    /// percent. Damage to those stats lowers it, as Toughness damage lowers the hit points.
    /// Stored (module docs).
    #[inline]
    pub fn max_mana(&self) -> i32 {
        self.derived.max_mana
    }
}

impl World {
    /// Whether actor `id` has trait `t` now ([`Actor::is`]): the one question a rule asks about
    /// what a creature in play is. False for an actor that is gone.
    #[inline]
    pub fn has_trait(&self, id: ActorId, t: impl Into<TraitId>) -> bool {
        self.state.actors.get(&id).is_some_and(|a| a.is(t))
    }
}

/// Test set-up: a save broken on purpose (a skill or an object the content lacks), whose numbers
/// could not be made.
#[cfg(test)]
impl Actor {
    /// Its inputs to change with nothing made again.
    pub(crate) fn inputs_unmade(&mut self) -> &mut Inputs {
        self.inputs.unlock()
    }
}

#[cfg(test)]
#[path = "actor_derived_tests.rs"]
mod tests;
