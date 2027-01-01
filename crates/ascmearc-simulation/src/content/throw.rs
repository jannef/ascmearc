//! A creature type's throw: a natural ranged
//! attack, `[creature.throw]`, that needs no ammunition. A giant hurls boulders: what flies is an
//! object (for its look only; it never lands), the attack is a natural attack's. A throw whose
//! object is a flask (a bomber's, the potions wave 2 design §5) has no `damage`: the flask's
//! splash is the attack (`world/combat/hurl.rs`).
//!
//! Two limits, each optional: a `cooldown` (seconds), a status as every ability
//! limit's (`ability.rs`): [`STATUS`], given `ceil(cooldown / eases)` degrees, as a spinning's
//! (`spin.rs`); and a `supply` (dice), the throw's object a creature of the type is made carrying
//! (`gear.rs`), one spent by each throw, none left none thrown. A bomber of several kinds of flask
//! names the rest in `also`: it is made with a supply of each, and throws the kind it has most of.

use super::Content;
use super::creature::{NaturalAttack, NaturalAttackSpec};
use super::object::{ObjectDef, ObjectId};
use super::status::{OnHitSpec, StatusId};
use super::table::Ref;
use crate::damage::Kinds;
use crate::dice::Dice;
use serde::Deserialize;

/// The cooldown status a throw with a `cooldown` gives (`data/status/`).
pub const STATUS: &str = "thrown";

/// A throw as written: `[creature.throw]` with `object` (what flies), `damage`, `damage_type`,
/// `range`, `verb` (what the thrower does: "hurls"), and optionally `name` (what it is called;
/// default the object's name), `cost` (its energy; default `throw` in `data/actions.toml`), and
/// `to_hit`, `threat`, `crit`, and `on_hit` as for a natural attack, `cooldown` (seconds), and
/// `supply` (dice: how many of `object` it is made carrying). `damage` may be left out only when
/// `object` is a flask, and `also` (more flasks) is given only with a `supply` and no `damage`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ThrowSpec {
    pub object: Ref<ObjectDef>,
    #[serde(default)]
    pub also: Vec<Ref<ObjectDef>>,
    pub name: Option<String>,
    pub damage: Option<Dice>,
    #[serde(default, deserialize_with = "super::object::kinds")]
    pub damage_type: Kinds,
    pub verb: String,
    pub range: i32,
    pub cost: Option<u32>,
    pub threat: Option<u8>,
    pub crit: Option<u8>,
    #[serde(default)]
    pub to_hit: i32,
    #[serde(default)]
    pub on_hit: Vec<OnHitSpec>,
    pub cooldown: Option<u32>,
    pub supply: Option<Dice>,
}

/// A creature type's throw: the attack (its `name` what flies, its `verb` what the thrower does
/// as it throws), what flies, how far, and what a throw costs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Throw {
    /// What a hit does, and the words: `name` "boulder" ("The boulder strikes you."), `verb`
    /// "hurls" ("The hill giant hurls a boulder.").
    pub attack: NaturalAttack,
    /// What flies, for its look ([`crate::action::Event::Missile`]).
    pub object: ObjectId,
    /// The other flasks it is made carrying a supply of, and throws in turn with `object`.
    pub also: Vec<ObjectId>,
    /// How far it flies, in cells.
    pub range: i32,
    /// What a throw costs in energy, if its type says; `None`: the `throw` action's cost.
    pub cost: Option<u32>,
    /// Its cooldown, if it has one: the seconds, the status ([`STATUS`]), and the degrees of it a
    /// throw gives.
    pub cooldown: Option<(u32, StatusId, u16)>,
    /// How many of `object` a creature of the type is made carrying, if its throws are limited
    /// to them; `None`: its supply is endless.
    pub supply: Option<Dice>,
}

impl Throw {
    /// Everything it throws: its `object`, then what it throws `also`.
    pub fn objects(&self) -> impl Iterator<Item = ObjectId> + '_ {
        [self.object].into_iter().chain(self.also.iter().copied())
    }
}

impl ThrowSpec {
    /// Checks the throw and resolves it.
    pub(super) fn resolve(self, content: &Content) -> Result<Throw, String> {
        let object = content.object(self.object.id());
        if self.damage.is_none() && object.flask.is_none() {
            let id = &object.id;
            return Err(format!("throw: no `damage`, and `{id}` is no flask"));
        }
        let also: Vec<_> = self.also.iter().map(|o| o.id()).collect();
        if !also.is_empty() {
            if self.supply.is_none() || self.damage.is_some() {
                return Err("throw: `also` needs a `supply` and no `damage`".into());
            }
            if let Some(odd) = also.iter().find(|&&o| content.object(o).flask.is_none()) {
                return Err(format!(
                    "throw: also `{}`, which is no flask",
                    content.object(*odd).id
                ));
            }
        }
        let cooldown = (self.cooldown)
            .map(|secs| {
                super::theft::cooldown(content, "throw", STATUS, secs).map(|(s, d)| (secs, s, d))
            })
            .transpose()?;
        if let Some(supply) = self.supply
            && (supply.min() < 1 || supply.max() > 100)
        {
            return Err(format!("throw: a `supply` of {supply} is not 1 to 100"));
        }
        let supply = self.supply;
        let attack = NaturalAttackSpec {
            share: 0,
            armed: false,
            damage: self.damage.unwrap_or_default(),
            damage_type: self.damage_type,
            name: self.name.unwrap_or_else(|| object.name.clone()),
            verb: self.verb,
            threat: self.threat,
            crit: self.crit,
            to_hit: self.to_hit,
            on_hit: self.on_hit,
        }
        .resolve(content)
        .map_err(|m| m.replacen("attack:", "throw:", 1))?;
        Ok(Throw {
            attack,
            object: self.object.id(),
            also,
            range: self.range,
            cost: self.cost,
            cooldown,
            supply,
        })
    }
}
