//! A town turned on the player (#2197; the design `docs/design/defile.md` §6): the rite worked on
//! the other side's altar on a town's level (`world/classes/rite.rs`), won or lost, turns the
//! town ([`World::outrage_town_here`]), a town being its data's `levels`
//! (`Content::town_at`).
//!
//! - Its id goes into `Progress::outraged_towns`, with when it ends (`[rite] town` of
//!   `data/prayer.toml`: `"forever"`, or a duration).
//! - Every creature on its levels that is not the player's own (an ally, one the player or an
//!   ally summoned, a town's class helper) and not already hostile to the player joins the
//!   outraged faction (`data/shops.toml` `outraged`) by `faction_override`, as a wronged
//!   shopkeeper does, and every open shop there is outraged (it trades no more). A creature made
//!   on those levels while the outrage holds joins it as it is made ([`join_if_outraged`], from
//!   `travel::make_creature`).
//! - The line: "Cēaptūn will not forgive this." (the town's first level's name).
//!
//! Each turned creature and shop is written down, the creature with the faction it had, so that
//! an outrage with an end ([`World::towns_forgive`], once a turn) gives back exactly what it took:
//! the creatures still outraged get their faction back, the shops still outraged open again. A
//! town already outraged is not turned again; its end moves to the new one's. Nothing here draws
//! at random.

use crate::content::{Content, FactionId, OutrageLength, Stance};
use crate::lang::{Msg, Phrase};
use crate::msg;
use crate::time::GameTime;
use crate::world::people::shop::ShopStatus;
use crate::world::{Actor, ActorId, ActorKind, World, WorldState, stance_between};
use serde::{Deserialize, Serialize};

/// A town's outrage (saved in `Progress::outraged_towns`, by the town's id).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Outrage {
    /// When it ends; `None`: never.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) until: Option<GameTime>,
    /// The creatures it turned, each with the faction override it had.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) turned: Vec<(ActorId, Option<FactionId>)>,
    /// The shops it outraged, by level id and index.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) shops: Vec<(String, usize)>,
}

impl Outrage {
    /// Whether it holds at `time`.
    fn holds(&self, time: GameTime) -> bool {
        self.until.is_none_or(|until| time < until)
    }
}

/// The outraged faction, if shops are in the game.
fn outraged(content: &Content) -> Option<FactionId> {
    content.shops().map(|s| s.outraged)
}

/// Whether `actor` is the player's own: the player, an ally, one the player or an ally of theirs
/// summoned, or a town's class helper (`world/classes/stipend.rs`).
fn players_own(state: &WorldState, content: &Content, actor: &Actor) -> bool {
    let own = |id: ActorId| {
        id == state.player || (state.actors.get(&id)).is_some_and(|a| a.ally.is_some())
    };
    let helper = |npc: &str| {
        (content.towns().iter())
            .flat_map(|t| &t.servants)
            .any(|s| s.speech.values().any(|n| n == npc))
    };
    actor.kind != ActorKind::Creature
        || own(actor.id)
        || actor.summoner.is_some_and(own)
        || actor.npc.as_deref().is_some_and(helper)
}

/// Whether creature `actor` turns with the town: not the player's own, not already hostile.
fn turns(state: &WorldState, content: &Content, actor: &Actor) -> bool {
    !players_own(state, content, actor)
        && stance_between(state, content, actor, state.player()) != Stance::Hostile
}

/// Creature `id`, just made with the faction `placed` its spawn gave it: on a level of a town
/// whose outrage holds, it joins the outraged faction unless it is the player's own or already
/// hostile (see the module docs). One placed on the player's faction is theirs (an ally, whose
/// `ally` is written after it is made).
pub(in crate::world) fn join_if_outraged(
    state: &mut WorldState,
    content: &Content,
    id: ActorId,
    placed: Option<FactionId>,
) {
    let Some(faction) = outraged(content) else {
        return;
    };
    let Some(actor) = state.actors.get(&id) else {
        return;
    };
    let Some(town) = content.town_at(&actor.level) else {
        return;
    };
    let holds = (state.progress.outraged_towns.get(&town.id)).is_some_and(|o| o.holds(state.time));
    if !holds || placed.is_some_and(|f| Some(f) == state.player().faction(content)) {
        return;
    }
    if !turns(state, content, actor) {
        return;
    }
    let was = actor.faction_override;
    if let Some(outrage) = state.progress.outraged_towns.get_mut(&town.id) {
        outrage.turned.push((id, was));
    }
    if let Some(actor) = state.actors.get_mut(&id) {
        actor.faction_override = Some(faction);
    }
}

impl World {
    /// The rite turned the town whose level the player is on, if it is one (see the module
    /// docs): its folk and shops turn on the player, and it is said.
    pub(in crate::world) fn outrage_town_here(&mut self) {
        let content = self.content.clone();
        let (Some(town), Some(faction), Some(rules)) = (
            content.town_at(&self.state.current().id),
            outraged(&content),
            content.prayer(),
        ) else {
            return;
        };
        let time = self.state.time;
        let until = match rules.rite.town {
            OutrageLength::Forever => None,
            OutrageLength::For(length) => Some(time + length),
        };
        if let Some(outrage) = self.state.progress.outraged_towns.get_mut(&town.id)
            && outrage.holds(time)
        {
            // The same length from now: never sooner than it was.
            outrage.until = until;
            return;
        }
        let mut outrage = Outrage {
            until,
            ..Outrage::default()
        };
        let state = &self.state;
        let folk: Vec<ActorId> = (town.levels.iter())
            .flat_map(|level| state.actors.on_level(level))
            .filter(|a| turns(state, &content, a))
            .map(|a| a.id)
            .collect();
        for id in folk {
            if let Some(actor) = self.state.actors.get_mut(&id) {
                outrage.turned.push((id, actor.faction_override));
                actor.faction_override = Some(faction);
            }
        }
        for level in &town.levels {
            let Some(state) = self.state.levels.get_mut(level) else {
                continue;
            };
            for (i, shop) in state.shops.iter_mut().enumerate() {
                if shop.status == ShopStatus::Open {
                    shop.status = ShopStatus::Outraged;
                    shop.unpaid.clear();
                    outrage.shops.push((level.clone(), i));
                }
            }
        }
        self.state
            .progress
            .outraged_towns
            .insert(town.id.clone(), outrage);
        let name = (town.levels.first())
            .and_then(|l| content.level_name_arg(l))
            .unwrap_or_else(|| Phrase::literal(&town.name).into());
        self.say(Msg::new(msg::people::TOWN_OUTRAGED).role("town", name));
    }

    /// Every town whose outrage has ended forgives (see the module docs): the creatures it
    /// turned that are still outraged get their faction back, and the shops it outraged that
    /// still are open again. Once a turn, from the schedule.
    pub(in crate::world) fn towns_forgive(&mut self) {
        let time = self.state.time;
        let towns = &mut self.state.progress.outraged_towns;
        if towns.values().all(|o| o.holds(time)) {
            return;
        }
        let ended: Vec<Outrage> = std::mem::take(towns)
            .into_iter()
            .filter_map(|(id, o)| match o.holds(time) {
                true => {
                    towns.insert(id, o);
                    None
                }
                false => Some(o),
            })
            .collect();
        let faction = outraged(&self.content);
        for outrage in ended {
            for (id, was) in outrage.turned {
                if let Some(actor) = self.state.actors.get_mut(&id)
                    && actor.faction_override == faction
                {
                    actor.faction_override = was;
                }
            }
            for (level, i) in outrage.shops {
                let shop = (self.state.levels.get_mut(&level)).and_then(|l| l.shops.get_mut(i));
                if let Some(shop) = shop.filter(|s| s.status == ShopStatus::Outraged) {
                    shop.status = ShopStatus::Open;
                }
            }
        }
    }
}
