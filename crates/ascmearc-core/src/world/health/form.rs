//! Forms (docs/design/polymorph.md §1, docs/dev/status-effects.md "Forms"): a status with a
//! `form` gives its bearer that creature type's body while it lasts.
//!
//! - **The body** is [`Actor::creature`]: the form's type, so everything that reads the body
//!   (speed, attacks, glyph, hide, ears, weight) follows it. The actor's own self is kept in
//!   [`Actor::underneath`]: its true type, which its faction and its side of good and evil still
//!   read ([`Actor::true_type`]), so a bear-shaped player is still the kobolds' enemy.
//! - **One form at a time**: the one begun last shapes it until it ends; then another it still
//!   holds (the last in status order), else its own body ([`World::reshape`]).
//! - **Scores**: the form's table stands in for its own species' (`Content::species`): each
//!   effective score is the score less its own table's adjustment, plus the form's (a dice
//!   adjustment at its average, rounded half up). Only the effective scores change
//!   ([`Underneath::shift`]); the stored ones, and what a level adds, stay its own.
//! - **Hit points** keep their share of the maximum as the body changes, both ways.
//! - **A beast's body** (a type without [`SAPIENT`]) cannot take the `[beast] blocks` actions
//!   ([`World::refuse_in_body`]); every body takes the stairs.

use crate::content::{ActionKind, Content, CreatureId, RaceDef, SAPIENT, Species, StatusId};
use crate::dice::Dice;
use crate::lang::{Msg, Phrase};
use crate::msg;
use crate::stats::{PerStat, Stat};
use crate::world::{Actor, ActorId, ActorKind, Spent, World, WorldState};
use serde::{Deserialize, Serialize};

/// What lies under an actor's form ([`Actor::underneath`]): `None` in its own body.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Underneath {
    /// Its true type.
    pub creature: CreatureId,
    /// The form status that shapes it.
    pub status: StatusId,
    /// What the form's table adds to each effective score beyond its own table: the form's
    /// adjustment less its own species'.
    pub shift: PerStat<i32>,
}

/// A table's adjustment to `stat`: dice at their average, rounded half up.
pub(in crate::world) fn adjustment(table: Option<&RaceDef>, stat: Stat) -> i32 {
    table.map_or(0, |t| average(t.stats[stat]))
}

fn average(dice: Dice) -> i32 {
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

impl WorldState {
    /// The table of `actor`'s own species, under any form: the player's race when the run has a
    /// character, else its true type's (`Content::species`).
    pub(crate) fn species_of<'c>(
        &self,
        content: &'c Content,
        actor: &Actor,
    ) -> Option<&'c RaceDef> {
        match self
            .character
            .as_ref()
            .filter(|_| actor.kind == ActorKind::Player)
        {
            Some(c) => c.table(content),
            None => content.species(Species::Type(actor.true_type())),
        }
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
                (actor.underneath.as_ref())
                    .map(|u| u.status)
                    .filter(|&s| form(s).is_some())
            })
            .or_else(|| {
                (actor.effects.iter())
                    .map(|e| e.status)
                    .filter(|&s| form(s).is_some())
                    .last()
            });
        if shaping == actor.underneath.as_ref().map(|u| u.status) {
            return;
        }
        let own = actor.true_type();
        let table = self.state.species_of(&content, actor);
        let underneath = shaping.map(|status| {
            let body = content.species(Species::Type(form(status).expect("a form")));
            let mut shift = PerStat::splat(0);
            for stat in Stat::ALL {
                shift[stat] = adjustment(body, stat) - adjustment(table, stat);
            }
            Underneath {
                creature: own,
                status,
                shift,
            }
        });
        let before = actor.max_hp(&content);
        let Some(actor) = self.state.actors.get_mut(&id) else {
            return;
        };
        actor.creature = shaping.and_then(|s| content.status(s).form).unwrap_or(own);
        actor.underneath = underneath;
        let after = actor.max_hp(&content);
        actor.hp = kept_share(actor.hp, before, after);
    }

    /// Refuses the player's action of `kind` when their body is a beast's and `[beast] blocks`
    /// it ("You cannot read as a bear."), taking no time; `None` lets it go ahead.
    pub(in crate::world) fn refuse_in_body(&mut self, kind: ActionKind) -> Option<Spent> {
        let body = self.state.player().creature;
        if self.content.has_tag(body, SAPIENT) || !self.content.beast_blocks().contains(&kind) {
            return None;
        }
        let body = Phrase::id(format!("creature:{}", self.content.creature(body).id));
        self.say(
            Msg::new(msg::health::CANNOT_IN_BODY)
                .role("doing", kind.doing())
                .role("body", body),
        );
        Some(Spent::Nothing)
    }
}
