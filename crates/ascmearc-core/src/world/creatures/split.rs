//! Splitting and dying into: a thing
//! cut in two is two things, and what lived in a corpse crawls out of it. The data is
//! `content/split.rs`.
//!
//! - **Splitting** ([`Halves`], after a blow that left its target alive): a blow of a kind
//!   its type's `splits` lists (the sword's slashing and piercing; never the mace's
//!   bludgeoning, fire, or acid) that leaves it with at least `2 × least` hit points halves them:
//!   it keeps the greater half, and a second creature of
//!   its type (`travel::make_creature`, no gear, the spawner's cap ignored) takes the other on
//!   the nearest free cell beside it ([`World::summon_cells`] at 1; none free: no split). The
//!   new half shares its side, its summoner, its master if it is a summoned ally (never a kept
//!   beast's place), and its mind (it knows what the first knew). No draw: the placement is
//!   the cells' order.
//! - **Dying into** ([`World::dies_into`], one line in `fight.rs::dies`, before the creature
//!   leaves the world): its type's `dies_into` count is rolled on the gameplay stream, each
//!   one drawn from the pool (`below(pool.len())`) and made on the next of the free cells within
//!   `spread` of the corpse, of the dead one's faction. Only on the player's level.
//! - **The credit** ([`World::offspring_share`]): what was made so remembers it
//!   ([`crate::world::turn::actor_rare::Rare::split_from`]): a half's kill pays a quarter of its
//!   type's experience, a creature that crawled out of a corpse a tenth, and neither counts toward
//!   a quest's kills, so no quest counts the halves twice and a pudding farm is a poor one.
//! - **Words**: the first split of a type the player sees in a run says what to do about it
//!   ("The charnel heap comes apart, and both halves crawl."; remembered in
//!   `Progress::once` as `split:<type>`), later ones "The charnel heap splits in two."; what
//!   crawls out where the player sees it, "3 grave worms crawl out of the wormhost!". Unseen,
//!   nothing. Said with the news, after the blow's own words.

use crate::action::Event;
use crate::content::{CORPSE_SHARE, CreatureId, CreatureSpawn, HALF_SHARE, Splits};
use crate::lang::Msg;
use crate::msg;
use crate::rng::draw;
use crate::world::combat::fight;
use crate::world::combat::powers::{CombatPower, Moments, Situation, Ways};
use crate::world::{ActorId, World};
use serde::{Deserialize, Serialize};

/// What a creature was made of, for its kill's credit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Split {
    /// A half cut off a creature of its type: its kill pays a quarter.
    Half,
    /// It crawled out of a corpse: its kill pays a tenth.
    Corpse,
}

/// A creature type's splitting.
#[derive(Debug)]
pub(in crate::world) struct Halves(pub(in crate::world) Splits);

impl CombatPower for Halves {
    fn when(&self) -> Moments {
        Moments::WOUND_TAKEN
    }

    fn how(&self) -> Ways {
        Ways::ANY
    }

    fn act(&self, world: &mut World, on: &mut Situation, _: &mut Vec<Event>) {
        let kind = on.blow.and_then(|b| b.kind);
        if kind.is_some_and(|k| self.0.on.contains(&k)) {
            world.split(on.owner, self.0.least);
        }
    }
}

impl World {
    /// Creature `id`, cut by a blow that left it alive, splits if each half has `least` hit
    /// points (module docs).
    fn split(&mut self, id: ActorId, least: i32) {
        let content = self.content.clone();
        let Some(me) = self.state.actors.get(&id).filter(|me| me.hp >= 2 * least) else {
            return;
        };
        let def = content.creature(me.creature);
        if me.level != self.state.current_level {
            return;
        }
        let Some(&at) = self.summon_cells(id, 1).first() else {
            return;
        };
        let (creature, pos, hp) = (me.creature, me.pos, me.hp);
        let (mind, faction, summoner) = (me.mind, me.rare().faction_override, me.rare().summoner);
        // An ally's half is an ally too; a kept beast is one of its kind and never two.
        let ally = (me.rare().ally.clone()).filter(|a| !a.source.kept());
        let spawn = CreatureSpawn {
            creature,
            faction,
            alignment: None,
            npc: None,
            pos: at,
            route: Vec::new(),
            carry: Vec::new(),
            equipment: Default::default(),
            rolls_gear: false,
            asleep: false,
            status: Vec::new(),
        };
        let level = self.state.current_level.clone();
        let made =
            crate::world::levels::travel::make_creature(&mut self.state, &content, &level, &spawn);
        let half = hp / 2;
        if let Some(new) = self.state.actors.get_mut(&made) {
            new.hp = half;
            new.mind = mind;
            new.rare_mut().summoner = summoner;
            new.rare_mut().split_from = Some(Split::Half);
        }
        self.state.actors.set_ally(&self.content, made, ally);
        if let Some(me) = self.state.actors.get_mut(&id) {
            me.hp = hp - half;
        }
        if !self.perception.sees_actors_at(pos) && !self.perception.sees_actors_at(at) {
            return;
        }
        let yours =
            (self.state.actors.get(&id)).is_some_and(|a| a.master() == Some(self.state.player));
        let who = match yours {
            true => fight::creature(def).owned_by(self.you()),
            false => fight::creature(def),
        };
        let first = self.state.progress.once.insert(format!("split:{}", def.id));
        let line = match first {
            true => msg::creatures::SPLITS_FIRST,
            false => msg::creatures::SPLITS,
        };
        self.action.news.push(Msg::new(line).role("who", who));
    }

    /// Creature `id`, dying, lets out what its type's `dies_into` says (module docs). Returns
    /// what the player is told, said with its death.
    pub(in crate::world) fn dies_into(&mut self, id: ActorId) -> Option<Msg> {
        let content = self.content.clone();
        let me = self.state.actors.get(&id)?;
        let def = content.creature(me.creature);
        let into = def.dies_into.as_ref()?;
        if me.level != self.state.current_level {
            return None;
        }
        let (pos, faction) = (me.pos, me.faction(&content));
        let cells = self.summon_cells(id, into.spread);
        let mut rng = draw!(self, "split/{}", me.key);
        let rolled = into.count.roll(&mut rng);
        let count = usize::try_from(rolled.max(1)).unwrap_or(1);
        let level = self.state.current_level.clone();
        let mut seen: Vec<(CreatureId, u32)> = Vec::new();
        for &at in cells.iter().take(count) {
            let len = u32::try_from(into.pool.len()).unwrap_or(u32::MAX);
            let creature = into.pool[rng.below(len) as usize];
            let own = content.creature(creature).faction;
            let spawn = CreatureSpawn {
                creature,
                faction: faction.filter(|&f| Some(f) != own),
                alignment: None,
                npc: None,
                pos: at,
                route: Vec::new(),
                carry: Vec::new(),
                equipment: Default::default(),
                rolls_gear: false,
                asleep: false,
                status: Vec::new(),
            };
            let made = crate::world::levels::travel::make_creature(
                &mut self.state,
                &content,
                &level,
                &spawn,
            );
            if let Some(actor) = self.state.actors.get_mut(&made) {
                actor.rare_mut().split_from = Some(Split::Corpse);
            }
            if self.perception.sees_actors_at(at) {
                match seen.iter_mut().find(|(c, _)| *c == creature) {
                    Some((_, n)) => *n += 1,
                    None => seen.push((creature, 1)),
                }
            }
        }
        if seen.is_empty() || !self.perception.sees_actors_at(pos) {
            return None;
        }
        let what = super::summon::counted_arg(&content, &seen)?;
        let line = Msg::new(msg::creatures::CRAWL_OUT).role("what", what);
        Some(line.role("from", fight::creature(def)))
    }

    /// The share of a kill of actor `id` its master earns, `percent` before what it was made
    /// of (module docs), and whether the kill counts toward a quest's.
    pub(in crate::world) fn offspring_share(&self, id: ActorId, percent: u8) -> (u8, bool) {
        let made = self.state.actors.get(&id).and_then(|a| a.rare().split_from);
        let share = match made {
            None => return (percent, true),
            Some(Split::Half) => HALF_SHARE,
            Some(Split::Corpse) => CORPSE_SHARE,
        };
        let percent = u16::from(percent) * u16::from(share) / 100;
        (u8::try_from(percent).unwrap_or(u8::MAX), false)
    }
}
