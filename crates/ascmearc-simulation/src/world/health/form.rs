//! Forms (docs/dev/character.md "Statuses, healing, and diseases"): a status with a
//! `form` gives its bearer that creature type's body while it lasts.
//!
//! - **The body** is [`Inputs::creature`](crate::world::turn::actor_derived::Inputs::creature): the
//!   form's type, so everything that reads the body (speed, attacks, glyph, hide, ears, weight)
//!   follows it. The actor's own self is kept in
//!   [`RareInputs::underneath`](crate::world::turn::actor_derived::RareInputs::underneath): its
//!   true type, which its faction and its side of good and evil still read ([`Actor::true_type`]),
//!   so a bear-shaped player is still the kobolds' enemy.
//! - **One form at a time**: the one begun last shapes it until it ends; then another it still
//!   holds (the last in status order), else its own body ([`World::reshape`]).
//! - **Scores**: the form's table stands in for its own species' (`Content::people`): each
//!   effective score is the score less its own table's adjustment, plus the form's (a dice
//!   adjustment at its average, rounded half up). Only the effective scores change
//!   ([`Underneath::shift`]); the stored ones, and what a level adds, stay its own.
//! - **Hit points** keep their share of the maximum as the body changes, both ways.
//! - **A beast's body** (a type not `sapient`) cannot take the `[beast] blocks` actions
//!   ([`World::why_not_in_body`]), but that the body of a type that casts may cast, and its
//!   talents' effects that need equipment slots lie dormant (`TalentDef::needs_slots`:
//!   Three-armed's third hand); every body takes the stairs.
//! - **Melded**: everything carried, worn, wielded, and the pack,
//!   goes into [`Underneath`] as a form begins and gives nothing while it lasts; no form takes
//!   the `[temporary] blocks` actions (picking up, dropping, drinking). As the actor takes back
//!   its own body, it all comes back where it was, anything gained in the form joined to it, and
//!   for the player what its own body has no slot for then falls, once (`World::shed_unfitting`:
//!   a gift given in the form, or a change of species to a beast's type). Death in a form is death; a creature's melded gear falls with it.

use crate::action::Event;
use crate::content::{ActionKind, Combat, Content, CreatureId, RaceDef, StatusId, Trait};
use crate::dice::Dice;
use crate::equipment::Equipment;
use crate::lang::{Msg, Phrase};
use crate::msg;
use crate::object::Stack;
use crate::stats::{PerStat, Stat};
use crate::world::{Actor, ActorId, Spent, World};
use serde::{Deserialize, Serialize};

/// What lies under an actor's form
/// ([`RareInputs::underneath`](crate::world::turn::actor_derived::RareInputs::underneath)): `None`
/// in its own body.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Underneath {
    /// Its true type.
    pub creature: CreatureId,
    /// The form status that shapes it.
    pub status: StatusId,
    /// What the form's table adds to each effective score beyond its own table: the form's
    /// adjustment less its own species'.
    pub shift: PerStat<i32>,
    /// What it carries, melded into the form: its pack as it was, lettered as it was.
    pub inventory: Vec<Stack>,
    /// What of `inventory` it wears and wields, by slot, melded with it.
    pub equipment: Equipment,
}

/// `actor`'s melded pack and gear back on it: as they were, and what it gained in the form
/// joined to them after.
fn unmeld(actor: &mut Actor, inventory: Vec<Stack>, equipment: Equipment, content: &Content) {
    let mut edit = actor.edit(content);
    let (gained, _) = edit.inventory.replace(inventory, equipment, content);
    for stack in gained {
        edit.inventory.add(stack, content);
    }
}

impl Actor {
    /// Whether a form it took itself shapes it (Bear shape, cast on oneself): one it may leave
    /// at will ([`crate::ability::Ability::Resume`]); never one another gave it (a hex).
    pub fn shaped_by_itself(&self) -> bool {
        (self.rare().underneath.as_ref())
            .and_then(|u| self.effects.get(u.status))
            .is_some_and(|e| e.by == Some(self.id))
    }

    /// Its melded pack and gear back on it as it dies in a form, so that what it carried falls
    /// with it (`World::creature_dies`); nothing in its own body.
    pub(in crate::world) fn unmeld_at_death(&mut self, content: &Content) {
        let mut edit = self.edit(content);
        let Some(under) = edit.rare_held().and_then(|r| r.underneath.as_mut()) else {
            return;
        };
        let (inventory, equipment) = (
            std::mem::take(&mut under.inventory),
            std::mem::take(&mut under.equipment),
        );
        drop(edit);
        unmeld(self, inventory, equipment, content);
    }
}

/// A table's adjustment to `stat`: dice at their average, rounded half up.
pub(in crate::world) fn adjustment(table: &RaceDef, stat: Stat) -> i32 {
    average(table.stats[stat])
}

pub(in crate::world) fn average(dice: Dice) -> i32 {
    (dice.min() + dice.max() + 1).div_euclid(2)
}

/// `hp` of `before` as the same share of `after`, rounded to the nearest (a half up); a living
/// actor keeps at least 1.
pub(in crate::world) fn kept_share(hp: i32, before: i32, after: i32) -> i32 {
    if before <= 0 || hp <= 0 {
        return hp;
    }
    let share = (2 * i64::from(hp) * i64::from(after) + i64::from(before))
        .div_euclid(2 * i64::from(before));
    i32::try_from(share).unwrap_or(after).clamp(1, after.max(1))
}

/// Whether `actor`'s body refuses an action of `kind`: a beast's body the `[beast] blocks`, any
/// form the `[temporary] blocks` (`World::why_not_in_body`; the abilities menu greys what it
/// refuses, [`crate::ability::Unavailable::InBody`]).
pub(crate) fn body_refuses(content: &Content, actor: &Actor, kind: ActionKind) -> bool {
    // The body of a type that casts (a lich, a will-o'-the-wisp) is no beast's to a spell.
    let casts =
        kind == ActionKind::Cast && content.creature(actor.creature).combat == Combat::Caster;
    let beast = !content.kind_has(actor.creature, Trait::Sapient)
        && content.beast_blocks().contains(&kind)
        && !casts;
    beast || (actor.rare().underneath.is_some() && content.temporary_blocks().contains(&kind))
}

impl Actor {
    /// The table of its own people, under any form.
    pub fn own_people<'c>(&self, content: &'c Content) -> &'c RaceDef {
        content.people(self.people)
    }

    /// The table of its body's people: its own, or a form's while one shapes it.
    pub(crate) fn body_people<'c>(&self, content: &'c Content) -> &'c RaceDef {
        match self.rare().underneath {
            Some(_) => content.people(content.people_of(self.creature)),
            None => self.own_people(content),
        }
    }

    /// The race it is of now, by id: the lineage whose template it holds (a half-elf, a human
    /// holding it), else its people. The one answer for whatever names a race.
    pub fn lineage<'c>(&self, content: &'c Content) -> &'c str {
        let talents = &self.rare().talents;
        (content.races()).lineage_of(&self.own_people(content).id, |t| talents.has(t))
    }

    /// The size of its body, an index into [`Content::sizes`]: its type's own, else its people's.
    pub(crate) fn size(&self, content: &Content) -> usize {
        (content.creature(self.creature).size).unwrap_or(self.body_people(content).size)
    }
}

impl World {
    /// Gives actor `id` the body of the form it holds, or back its own: `began` is a form status
    /// it has just begun to suffer, which wins; else the form that shapes it stays while held,
    /// else the last form it holds in status order. Its hit points keep their share of the
    /// maximum. Run as a form begins (`World::afflict`) and ends (`World::ended`).
    pub(in crate::world) fn reshape(&mut self, id: ActorId, began: Option<StatusId>) {
        let content = self.content.clone();
        let Some(actor) = self.state.actors.get(&id) else {
            return;
        };
        let form = |s: StatusId| content.status(s).form.filter(|_| actor.effects.has(s));
        let shaping = (began.filter(|&s| form(s).is_some()))
            .or_else(|| {
                (actor.rare().underneath.as_ref())
                    .map(|u| u.status)
                    .filter(|&s| form(s).is_some())
            })
            .or_else(|| {
                (actor.effects.iter())
                    .map(|e| e.status)
                    .filter(|&s| form(s).is_some())
                    .last()
            });
        if shaping == actor.rare().underneath.as_ref().map(|u| u.status) {
            return;
        }
        let own = actor.true_type();
        let table = actor.own_people(&content);
        let underneath = shaping.map(|status| {
            let body = content.people(content.people_of(form(status).expect("a form")));
            let mut shift = PerStat::splat(0);
            for stat in Stat::ALL {
                shift[stat] = adjustment(body, stat) - adjustment(table, stat);
            }
            Underneath {
                creature: own,
                status,
                shift,
                inventory: Vec::new(),
                equipment: Equipment::default(),
            }
        });
        let before = actor.max_hp();
        let Some(actor) = self.state.actors.get_mut(&id) else {
            return;
        };
        // What is melded: kept from the form before, else everything carried now.
        let old = actor.edit(&content).rare().underneath.take();
        let (inventory, equipment) = match old {
            Some(old) => (old.inventory, old.equipment),
            None => {
                (actor.edit(&content).inventory).replace(Vec::new(), Equipment::default(), &content)
            }
        };
        let back = underneath.is_none();
        match underneath {
            Some(u) => {
                actor.edit(&content).rare().underneath = Some(Underneath {
                    inventory,
                    equipment,
                    ..u
                });
            }
            None => unmeld(actor, inventory, equipment, &content),
        }
        actor.edit(&content).creature = shaping.and_then(|s| content.status(s).form).unwrap_or(own);
        let after = actor.max_hp();
        actor.hp = kept_share(actor.hp, before, after);
        let max_mana = actor.max_mana();
        actor.mana = actor.mana.min(max_mana);
        // A gift given in the form, or a change of species, settles on the way back: what the
        // own body has no slot for falls (`body_slots.rs`, `character/polymorph.rs`).
        if back && id == self.state.player {
            self.shed_unfitting(own);
        }
    }

    /// Resume your shape ([`crate::action::Action::Resume`]): the form the player took
    /// themselves ends as if it wore off, in a `wait`'s time; refused, taking no time, in their own
    /// body or a form another gave them.
    pub(in crate::world) fn resume_shape(&mut self, events: &mut Vec<Event>) -> Spent {
        let player = self.state.player;
        let me = self.state.player();
        let shaping =
            (me.rare().underneath.as_ref()).and_then(|u| me.effects.get(u.status).copied());
        let Some(effect) = shaping.filter(|_| me.shaped_by_itself()) else {
            return self.refuse(msg::health::NO_SHAPE_TO_RESUME);
        };
        self.end_statuses(player, &[effect.status], events);
        Spent::Turn(self.price_of(player, ActionKind::Wait))
    }

    /// Why the player's action of `kind` is refused: their body is a beast's and `[beast] blocks`
    /// it ("You cannot read as a bear."), or they are in a form and `[temporary] blocks` it
    /// ("You cannot pick things up as a kobold."); `None` lets it go ahead.
    pub(in crate::world) fn why_not_in_body(&self, kind: ActionKind) -> Option<Msg> {
        let me = self.state.player();
        let body = me.creature;
        if !body_refuses(&self.content, me, kind) {
            return None;
        }
        let body = Phrase::id(format!("creature:{}", self.content.creature(body).id));
        Some(
            Msg::new(msg::health::CANNOT_IN_BODY)
                .role("doing", kind.doing())
                .role("body", body),
        )
    }
}
