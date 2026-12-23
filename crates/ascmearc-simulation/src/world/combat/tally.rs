//! What a unique weapon keeps of the blows its bearer takes (docs/dev/items.md "Unique
//! items"): one record on the bearer ([`Tallies`], `Actor::tallies`), fed in one place, where
//! harm is taken (`World::hurt`, [`World::tally_harm`]), and read in one place, where a blow
//! is made with the weapon (`World::resolve`, [`World::tallied`] and [`World::tally_paid`]).
//!
//! - **Tally** (Wergild): while its wielder is Raging, every hit point a creature's attack
//!   takes from them is owed to it ([`Tallies::owed`]), up to the power's `cap_per_level` times
//!   their level. The next blow struck with it that lands (a hit, soaked or resisted too) adds the
//!   whole debt to its roll once, after a critical multiplies the rest and before the soak
//!   ([`crate::combat::Profile::once`]: the axe's own kind, soaked as its own damage is), and the
//!   debt is paid; a miss keeps it. The debt is forgiven when the rage ends ([`World::debt_forgiven`],
//!   from `World::ended`) and never counts while calm.
//! - **Grudge** (the Wrecend): every hit a creature lands on one who carries it (wielded or
//!   not) is a grudge against that creature ([`Tallies::grudges`], by its id: never its kind);
//!   the blows struck with it deal `per_hit` more damage to that creature for each, uncapped
//!   ([`crate::combat::Profile::bonus`]). A creature's grudges end with it ([`World::grudges_end`],
//!   from `World::dies`); they last across levels while both live.
//!
//! - **Wed** (the bargain Wed to the blade; any weapon): every kill by the player's own hand is
//!   counted ([`Tallies::kills`], [`World::wed_kill`]), and the weapon in the main hand has grown by
//!   them ([`Actor::wed_growth`], read where its blow is made, `Actor::melee`).
//!
//! A kick or a bash beside the weapon is not made with it: the attack's profile carries the power
//! of what it is made with ([`crate::combat::Profile::power`]).

use crate::combat::{Blow, Profile};
use crate::content::{Content, CreatureId, Power};
use crate::lang::{Msg, Phrase};
use crate::msg;
use crate::object::Stack;
use crate::world::{Actor, ActorId, ActorKind, World};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What an actor's unique weapons keep of the blows it took (`Actor::tallies`; saved
/// and hashed).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tallies {
    /// The hit points a Tally is owed (Wergild's blood-price), at most its cap.
    pub owed: u32,
    /// The grudges a Grudge holds (the Wrecend's), by the creature that earned them.
    pub grudges: BTreeMap<ActorId, Grudge>,
    /// The kills a wed weapon has grown by (Wed to the blade).
    pub kills: u32,
}

/// The grudges held against one creature: its type (for the words) and the hits it landed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grudge {
    pub creature: CreatureId,
    pub hits: u32,
}

impl Tallies {
    pub fn is_empty(&self) -> bool {
        self.owed == 0 && self.grudges.is_empty() && self.kills == 0
    }
}

impl Actor {
    /// The power of the unique weapon it wields, if any.
    pub(in crate::world) fn wielded_power<'c>(&self, content: &'c Content) -> Option<&'c Power> {
        (self.inventory.get(self.weapon_item(content)?)?).power(content)
    }

    /// The power of the unique missile weapon it has ready, if any.
    pub(in crate::world) fn launcher_power<'c>(&self, content: &'c Content) -> Option<&'c Power> {
        (self.inventory.get(self.launcher_item(content)?)?).power(content)
    }

    /// Where in its inventory the weapon in its main hand is, if any.
    pub(in crate::world) fn main_weapon(&self, content: &Content) -> Option<usize> {
        let item = self.equipment().get(content.hand_slots().next()?)?;
        let stack = self.inventory.get(item)?;
        content
            .object(stack.object)
            .attack
            .is_some()
            .then_some(item)
    }

    /// What the weapon in its main hand adds to hit and to damage, wed to it: 1 for its first
    /// `wed_kills` kills, 1 more for twice as many after them, and so on.
    pub(in crate::world) fn wed_growth(&self, content: &Content) -> i32 {
        let Some(step) = self.talent_mods(content).offence.wed_kills else {
            return 0;
        };
        let mut left = self.rare().tallies.kills;
        let grown = (1..).take_while(|n| {
            let paid = left.checked_sub(step.max(1).saturating_mul(*n));
            left = paid.unwrap_or(0);
            paid.is_some()
        });
        i32::try_from(grown.count()).unwrap_or(i32::MAX)
    }

    /// How many times its level the debt may reach, while it wields a Tally and rages with its
    /// own Rage.
    fn tally_cap(&self, content: &Content) -> Option<u8> {
        match self.wielded_power(content)? {
            Power::Tally { cap_per_level } if super::frenzy::raging(self, content) => {
                Some(*cap_per_level)
            }
            _ => None,
        }
    }

    /// Whether it carries a Grudge, wielded or not.
    fn bears_grudges(&self, content: &Content) -> bool {
        (self.inventory.iter()).any(|s| matches!(s.power(content), Some(Power::Grudge { .. })))
    }

    /// What its unique weapon `stack` (identified) says of what it keeps, after its power: a
    /// Tally's debt in a word ("It is owed a fortune."), while it is wielded and its wielder
    /// rages, and a Grudge's grudges, the most first ("It bears 3 grudges against the troll.").
    /// Nothing for any other item. No number but the grudges, which its bearer counted.
    pub(crate) fn tally_lines(&self, content: &Content, stack: &Stack, level: u8) -> Vec<Msg> {
        if stack.known_magic().is_none() {
            return Vec::new();
        }
        match stack.power(content) {
            Some(Power::Tally { .. }) => {
                let owed = self.rare().tallies.owed;
                let Some(cap) = self.tally_cap(content).filter(|_| owed > 0) else {
                    return Vec::new();
                };
                let cap = u32::from(cap) * u32::from(level);
                let key = if owed * 3 <= cap {
                    msg::uniques::OWED_A_LITTLE
                } else if owed * 3 <= cap * 2 {
                    msg::uniques::OWED_MUCH
                } else {
                    msg::uniques::OWED_A_FORTUNE
                };
                vec![key.into()]
            }
            Some(Power::Grudge { .. }) => {
                let mut held: Vec<&Grudge> = self.rare().tallies.grudges.values().collect();
                // The most first; by id among equals (the map's order, kept by a stable sort).
                held.sort_by_key(|g| std::cmp::Reverse(g.hits));
                (held.into_iter())
                    .map(|g| {
                        let who =
                            Phrase::id(format!("creature:{}", content.creature(g.creature).id));
                        Msg::new(msg::uniques::GRUDGES)
                            .role("n", i64::from(g.hits))
                            .role("who", who)
                    })
                    .collect()
            }
            _ => Vec::new(),
        }
    }
}

impl World {
    /// Actor `id` lost `lost` hit points to actor `by`'s attack (`World::hurt`): a Tally it
    /// wields while raging is owed them (up to its cap), and a Grudge it carries holds one more
    /// grudge against `by`. Only a creature's attack counts; nothing else changes.
    pub(in crate::world) fn tally_harm(&mut self, id: ActorId, by: ActorId, lost: i32) {
        if by == id || lost <= 0 {
            return;
        }
        let Some(actor) = self.state.actors.get(&id) else {
            return;
        };
        let content = &self.content;
        let level = u32::from(self.holder_level(id));
        let cap = (actor.tally_cap(content)).map(|c| u32::from(c) * level);
        let grudge = actor.bears_grudges(content);
        let creature = (self.state.actors.get(&by))
            .filter(|a| a.kind == ActorKind::Creature)
            .map(|a| a.creature);
        let Some(creature) = creature else {
            return;
        };
        if cap.is_none() && !grudge {
            return;
        }
        let Some(actor) = self.state.actors.get_mut(&id) else {
            return;
        };
        if let Some(cap) = cap {
            let owed = actor
                .rare()
                .tallies
                .owed
                .saturating_add(lost.unsigned_abs());
            actor.rare_mut().tallies.owed = owed.min(cap);
        }
        if grudge {
            let mut rare = actor.rare_mut();
            let held = (rare.tallies.grudges.entry(by)).or_insert(Grudge { creature, hits: 0 });
            held.hits = held.hits.saturating_add(1);
        }
    }

    /// `profile` of a blow by `attacker` at `target`, with what the unique weapon it is made with
    /// keeps: a Tally's whole debt added once (while its wielder rages), a Grudge's damage for
    /// each grudge held against `target`.
    pub(in crate::world) fn tallied(
        &self,
        attacker: ActorId,
        target: ActorId,
        mut profile: Profile,
    ) -> Profile {
        let Some(actor) = self.state.actors.get(&attacker) else {
            return profile;
        };
        match profile.power {
            Some(Power::Tally { .. }) if super::frenzy::raging(actor, &self.content) => {
                profile.once += i32::try_from(actor.rare().tallies.owed).unwrap_or(i32::MAX);
            }
            Some(Power::Grudge { per_hit }) => {
                let hits = actor
                    .rare()
                    .tallies
                    .grudges
                    .get(&target)
                    .map_or(0, |g| g.hits);
                let more = i64::from(per_hit) * i64::from(hits);
                profile.bonus += i32::try_from(more).unwrap_or(i32::MAX);
            }
            _ => {}
        }
        profile
    }

    /// The player has killed by their own hand: the weapon they are wed to counts it, and what it
    /// grows is told.
    pub(in crate::world) fn wed_kill(&mut self) {
        let content = self.content.clone();
        let me = self.state.player();
        let wed = me.talent_mods(&content).offence.wed_kills.is_some();
        let Some(item) = me.main_weapon(&content).filter(|_| wed) else {
            return;
        };
        let before = me.wed_growth(&content);
        self.player_mut().rare_mut().tallies.kills += 1;
        let me = self.state.player();
        if me.wed_growth(&content) > before {
            let what = (self.lore().title_phrase(&me.inventory[item])).owned_by(self.you());
            self.action
                .news
                .push(Msg::new(msg::combat::WED_GROWS).role("what", what));
        }
    }

    /// `attacker`'s blow made with a weapon of `power` has come to `blow`: a Tally's that landed
    /// paid the debt.
    pub(in crate::world) fn tally_paid(
        &mut self,
        attacker: ActorId,
        power: Option<&Power>,
        blow: Blow,
    ) {
        if !matches!(power, Some(Power::Tally { .. })) || !blow.strike.is_hit() {
            return;
        }
        if let Some(actor) = self.state.actors.get_mut(&attacker) {
            actor.rare_mut().tallies.owed = 0;
        }
    }

    /// Statuses ended on actor `id` (`World::ended`): calm again, its debt is forgiven.
    pub(in crate::world) fn debt_forgiven(&mut self, id: ActorId) {
        let content = &self.content;
        let Some(actor) = self.state.actors.get_mut(&id) else {
            return;
        };
        if actor.rare().tallies.owed > 0 && !super::frenzy::raging(actor, content) {
            actor.rare_mut().tallies.owed = 0;
        }
    }

    /// Actor `id` has died: every grudge held against it ends.
    pub(in crate::world) fn grudges_end(&mut self, id: ActorId) {
        // The whole map: grudges against its id, wherever they are held (§6.1).
        for actor in self.state.actors.values_mut() {
            if !actor.rare().tallies.grudges.is_empty() {
                actor.rare_mut().tallies.grudges.remove(&id);
            }
        }
    }
}
