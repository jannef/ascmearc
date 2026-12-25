//! An actor's rare fields: the ones almost every actor leaves empty, kept together in one
//! block behind a pointer, [`Actor::rare`]'s, which is `None` while every one of them is empty.
//!
//! Most creatures never fight beside the player, change form, carry a disease, hold a talent, or
//! keep a counter of a unique's, and each of those fields cost every actor its bytes inline. A creature
//! with none of them holds one null pointer instead (`docs/dev/creatures.md`). Reads go through
//! [`Actor::rare`] (the empty block while there is none: no allocation, no pointer followed);
//! writes go through [`Actor::rare_mut`], which makes the block on the first write and drops it
//! again once the write leaves every field empty. So no actor ever holds an empty block: equality
//! and memory see only the fields. An actor saves its block as it holds it: `None`, or the block.

use super::actor::Actor;
use super::actor_derived::{Locked, RareInputs};
use crate::alignment::{Alignment, Score};
use crate::content::{FactionId, FaithId};
use crate::disease::Diseases;
use crate::ident::Ident;
use crate::resource::Pools;
use crate::stats::PerStat;
use crate::talent::Taken;
use crate::time::GameTime;
use crate::world::combat::tally::Tallies;
use crate::world::creatures::split::Split;
use crate::world::{ActorId, FreeBlows, Gathered, Planted, Shield, Streak, Talk, Truce};
use serde::{Deserialize, Deserializer, Serialize};
use std::ops::{Deref, DerefMut};

/// The rare fields of an [`Actor`] (module docs), each its empty value while the actor holds no
/// block.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rare {
    /// The alternative resources it holds ([`crate::resource`]): pools
    /// beside hit points and mana that something granted it (Rage, Inspiration), in resource order.
    /// None for most actors (creatures get none); changed only through `World::grant_resource`,
    /// `gain_resource`, `spend_resource`, `end_resource`, and time passing (`World::live`).
    pub resources: Pools,
    /// Its stat training marks, a signed pile per stat (`World::train_stat`):
    /// the player's, paid out by the checks (`World::settle`); creatures earn none. Never shown.
    pub stat_marks: PerStat<i32>,
    /// The diseases it carries, incubating or showing ([`crate::disease`]).
    pub diseases: Diseases,
    /// The points drains took off its scores for good, by stat (`World::drain`): already off
    /// [`Inputs::stats`](crate::world::turn::actor_derived::Inputs::stats), counted so a temple's
    /// mending can give them back.
    pub drained: PerStat<u8>,
    /// The faction its level placed it in, if not its type's (`faction` in a level legend entry:
    /// peaceful creatures in the showcase). Read the one that counts with [`Actor::faction`].
    pub faction_override: Option<FactionId>,
    /// The faction it stood with before it turned on the player for their deed
    /// ([`Actor::turn_on_player`]): who it is still ([`Actor::own_faction`]).
    pub wronged_from: Option<FactionId>,
    /// The creature that summoned it (`world/creatures/summon.rs`), if one did: it
    /// counts toward that summoner's live summons.
    pub summoner: Option<ActorId>,
    /// What it was made of, a half cut off one of its type or what crawled out of a corpse
    /// (`world/creatures/split.rs`): its kill pays less and counts for
    /// no quest.
    pub split_from: Option<Split>,
    /// When a risen creature that serves no one departs (`world/magic/corpse_spell.rs`: Rouse the
    /// dead's berserk), or a summoned one the player struck (its ally's `until`,
    /// `world/people/provoke.rs`): it leaves nothing when it falls again. `None` for every other actor.
    pub risen: Option<GameTime>,
    /// Its alignment score ([`crate::alignment`]): the player's, when the
    /// content has alignment rules; creatures have none, and stand where [`Actor::nature`]
    /// says. Moved only by `World::shift_alignment`; never shown as a number.
    pub alignment: Option<Score>,
    /// Where its level placed it between good and evil, if not where its type stands (an
    /// `alignment` in a level legend entry). Read the one that counts with [`Actor::nature`].
    pub alignment_override: Option<Alignment>,
    /// The faith it professes (`content/faith.rs`): the player's, their people's from creation
    /// (changed only by heresy); `None` professes nothing (every creature, and a character of
    /// content without faiths).
    pub faith: Option<FaithId>,
    /// The free blows it is given: none until talents and class
    /// abilities give them. Read through `World::free_blows_of`.
    pub free_blows: FreeBlows,
    /// The talents given it for life (an old altar's bargains, a flaw of a god's wrath, ...),
    /// each also held in `talents`: never a
    /// level's pick, put back with a race's and a birth sign's gifts whenever those are
    /// (`world/character/stars.rs`), and marked as the altar's where talents are shown.
    pub boons: Vec<Taken>,
    /// Its streak of melee blows at one creature (Relentless): `None`
    /// for an actor without the talent, or before its first blow.
    pub streak: Option<Streak>,
    /// The unique character its level made it (`npc` in a level legend entry), whose dialogue it
    /// speaks rather than its type's. Never changed once it is placed: the actors are
    /// indexed by it ([`Actors`](crate::world::turn::actors::Actors)).
    pub npc: Option<Ident>,
    /// How far its talk has got: which line comes next, which mutter, and
    /// whether the player has met it.
    pub talk: Talk,
    /// The level it first left following the player down or up a staircase
    /// (`world/levels/stair_followers.rs`), where its kill counts for a quest; `None` for one that
    /// never followed.
    pub home: Option<Ident>,
    /// Until when the rage of a unique's Wakes power it wears sleeps, once it woke in it
    /// (Beornhama's, `world/health/wakes.rs`); `None` before it ever woke.
    pub rage_sleeps: Option<GameTime>,
    /// What its unique weapons keep of the blows it took: a Tally's debt, a Grudge's grudges
    /// (`world/combat/tally.rs`).
    pub tallies: Tallies,
    /// Where it stood as its last turn ended and how many turns in a row ended there, while it
    /// bears a unique shield with the Plant power (the Eorðfæst, `world/combat/plant.rs`); `None`
    /// for everyone else.
    pub planted: Option<Planted>,
    /// What its unique boots have gathered (Lēohtfōt's momentum, Fǣgerfōt's Dodge,
    /// `world/combat/gather.rs`); `None` for everyone else.
    pub gathered: Option<Gathered>,
    /// Its steps in a row unseen by anyone hostile to it, while it wears an Approach power
    /// (`world/combat/approach.rs`).
    pub unseen_steps: u8,
    /// The spells its shield has turned back since its last action (`world/combat/reflect.rs`).
    pub reflected: u8,
    /// Whether it has checked against a unique's Parley, and whether it holds its hand
    /// (the Friþwebbe's, `world/creatures/parley.rs`); `None` for one that never checked.
    pub truce: Option<Truce>,
    /// Its shield: temporary hit points that damage takes first, until a moment
    /// (`world/health/shield.rs`). Read through [`Actor::shield_at`]; `None` for one that holds
    /// none.
    pub shield: Option<Shield>,
    /// The highest level it has lost ([`Actor::lose_level`]): a level up to it, gained again, gives
    /// back its hit points and mana, but not what it learnt or was handed the first time. 0: none
    /// lost.
    pub peak: u8,
    /// What of its rare fields its derived numbers are made from (`world/turn/actor_derived.rs`):
    /// its form, stat damage, ally, hunger, and talents, read as its own fields (it derefs to
    /// them), changed only through [`Actor::edit`].
    pub inputs: Locked<RareInputs>,
}

/// The block every actor without one reads: [`Rare::default`], made at compile time, so a read
/// of an actor without a block checks nothing else.
static EMPTY: Rare = Rare {
    resources: Pools::none(),
    stat_marks: PerStat::splat(0),
    diseases: Diseases::none(),
    drained: PerStat::splat(0),
    faction_override: None,
    wronged_from: None,
    summoner: None,
    split_from: None,
    risen: None,
    alignment: None,
    alignment_override: None,
    faith: None,
    free_blows: FreeBlows {
        cleave: false,
        great_cleave: false,
        riposte: false,
        opportunist: false,
        flurry: false,
        gatekeeper: false,
    },
    boons: Vec::new(),
    streak: None,
    npc: None,
    talk: Talk {
        said: 0,
        muttered: 0,
        met: false,
    },
    home: None,
    rage_sleeps: None,
    tallies: Tallies {
        owed: 0,
        grudges: std::collections::BTreeMap::new(),
        kills: 0,
    },
    planted: None,
    gathered: None,
    unseen_steps: 0,
    reflected: 0,
    truce: None,
    shield: None,
    peak: 0,
    inputs: Locked::new(RareInputs::NONE),
};

impl Rare {
    /// Whether every field is empty: what an actor without a block reads.
    pub fn is_empty(&self) -> bool {
        *self == EMPTY
    }

    /// The block to keep for these fields: none while every one is empty.
    pub(crate) fn boxed(self) -> Option<Box<Rare>> {
        (!self.is_empty()).then(|| Box::new(self))
    }
}

/// Reads an actor's saved block, dropping one that holds nothing, so no actor holds an empty one.
pub(super) fn read<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Box<Rare>>, D::Error> {
    Ok(Option::<Rare>::deserialize(d)?.and_then(Rare::boxed))
}

/// Write access to an actor's rare fields ([`Actor::rare_mut`]): it drops the block when it goes
/// out of scope, if the writes left every field empty.
#[derive(Debug)]
pub struct RareMut<'a>(&'a mut Option<Box<Rare>>);

impl Deref for RareMut<'_> {
    type Target = Rare;

    #[inline]
    fn deref(&self) -> &Rare {
        self.0.as_deref().unwrap_or(&EMPTY)
    }
}

impl DerefMut for RareMut<'_> {
    #[inline]
    fn deref_mut(&mut self) -> &mut Rare {
        self.0.get_or_insert_with(Box::default)
    }
}

impl Drop for RareMut<'_> {
    #[inline]
    fn drop(&mut self) {
        if self.0.as_deref().is_some_and(Rare::is_empty) {
            *self.0 = None;
        }
    }
}

impl Actor {
    /// Whether its block, if it holds one, holds anything: a block left empty (a write through
    /// [`Actor::rare_held_mut`] that emptied it) breaks the module's rule (checked after every
    /// action in debug builds).
    pub(crate) fn rare_is_tight(&self) -> bool {
        self.rare.as_deref().is_none_or(|r| !r.is_empty())
    }

    /// Its rare fields (module docs): the empty block while it holds none.
    #[inline]
    pub fn rare(&self) -> &Rare {
        self.rare.as_deref().unwrap_or(&EMPTY)
    }

    /// Its rare fields to change: the block is made on the first write through it, and
    /// dropped when the writes leave every field empty (module docs). Reading through it makes
    /// nothing.
    #[inline]
    pub fn rare_mut(&mut self) -> RareMut<'_> {
        RareMut(&mut self.rare)
    }

    /// Its block of rare fields to change in place, if it holds one: for a change to a field
    /// already set that leaves it set (an infection's progress, a grudge's hits), where
    /// [`Actor::rare_mut`]'s guard would hold the actor borrowed. A change that may leave every
    /// field empty goes through [`Actor::rare_mut`], which drops the block then.
    #[inline]
    pub fn rare_held_mut(&mut self) -> Option<&mut Rare> {
        self.rare.as_deref_mut()
    }

    /// Whether it holds a block of rare fields: whether any of them is set.
    #[inline]
    pub fn has_rare(&self) -> bool {
        self.rare.is_some()
    }
}

#[cfg(test)]
mod tests {
    use crate::test_support;
    use crate::world::World;

    /// The block an actor without one reads is the default block.
    #[test]
    fn the_empty_block_is_the_default() {
        assert_eq!(super::EMPTY, super::Rare::default());
    }

    fn creature(w: &World) -> crate::world::ActorId {
        let player = w.state.player;
        (w.state.actors.keys())
            .find(|id| **id != player)
            .copied()
            .expect("a creature in the showcase")
    }

    /// A creature that goes about its routine holds no block.
    #[test]
    fn a_plain_creature_holds_no_block() {
        let w = test_support::world("showcase");
        let id = creature(&w);
        assert!(!w.state.actors[&id].has_rare());
    }

    /// The first write that sets a rare field makes the block; the write that empties the last
    /// one drops it.
    #[test]
    fn a_block_lives_while_a_field_is_set() {
        let mut w = test_support::world("showcase");
        let id = creature(&w);
        let at = w.state.time;
        let actor = w.state.actors.get_mut(&id).expect("the creature");
        actor.rare_mut().risen = Some(at);
        assert!(actor.has_rare());
        assert_eq!(actor.rare().risen, Some(at));
        actor.rare_mut().risen = None;
        assert!(!actor.has_rare());
    }

    /// A saved actor whose block holds nothing reads back without one.
    #[test]
    fn an_empty_saved_block_reads_as_none() {
        let w = test_support::world("showcase");
        let id = creature(&w);
        let mut saved = serde_json::to_value(&w.state.actors[&id]).expect("an actor writes");
        saved["rare"] = serde_json::to_value(super::Rare::default()).expect("a block writes");
        let actor: crate::world::Actor = serde_json::from_value(saved).expect("an actor reads");
        assert!(!actor.has_rare());
    }

    /// Writing an empty value to an actor without a block leaves it without one, and a read
    /// through the write access makes none.
    #[test]
    fn an_empty_write_makes_no_block() {
        let mut w = test_support::world("showcase");
        let id = creature(&w);
        let actor = w.state.actors.get_mut(&id).expect("the creature");
        actor.rare_mut().summoner = None;
        assert!(actor.rare_mut().risen.is_none());
        assert!(!actor.has_rare());
    }
}
