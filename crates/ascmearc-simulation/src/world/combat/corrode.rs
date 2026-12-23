//! Harm to gear (the dread design §5.8): a creature type's
//! `corrodes = { chance, what, kind }` damages the player's gear in melee by item damage of
//! `kind` (acid, rust, or fire; `item_damage.rs`, the one damaged state the smith mends at an
//! anvil, `world/crafting/temper.rs`).
//!
//! - **`armour`** (the hezrou's filth): a melee hit of its that lands on the player rolls the
//!   chance; made, one piece the player wears (armour or a shield) is drawn: "The acid eats at
//!   your chain mail."
//! - **`weapon`** (the ember beetle's acid blood): a melee hit of the player's that strikes it
//!   rolls the chance on what struck (the weapon of the hand that struck, a grown one too, or the
//!   shield that bashed; nothing for a kick): "Your long sword comes away pitted."
//! - **`both`** (the rust monster's feelers and the black pudding): each of the two, at
//!   the chance.
//! - The chance is halved for a player who resists the damage type of the kind's id at all
//!   (acid, fire; rust has none). A stack of several is left be.
//! - The piece drawn then takes the harm ([`World::harm_item`]): its material withstands it by
//!   its `resists` chance of the kind (mithril and gold nearly always, iron seldom), else it is
//!   damaged, and one damaged already is destroyed: "The acid eats your chain mail away."
//!   Withstood, the first time in a life for each kind the player is told why: "The acid runs
//!   off your mithril chain mail." (`Progress::once`, [`Lines::once`]).
//!
//! Draws: the gameplay stream, one for the chance, then (made, with pieces to choose among) one
//! for the piece and one for the material's chance unless it is 0 or 100. None for a blow by or
//! at anything without `corrodes`.
//!
//! **A spell type's `corrodes`** (acid's, `data/spells.toml` `[types]`; the potions wave 2
//! design §9.3): a spell of the type that harms the player has the first piece they wear (the
//! body armour first, as above) take acid's item damage, after the type's rider: no chance
//! roll, only the material's draw ([`World::spell_eats_gear`]). Item damage is kept for the
//! player's pack alone, so a creature's gear is never eaten.

use super::item_damage::Harmed;
use super::powers::{CombatPower, Moments, Situation, Ways};
use crate::action::Event;
use crate::content::{Corrodes, CorrodesWhat, ItemHarm};
use crate::lang::{MessageId, Msg};
use crate::msg;
use crate::rng::draw;
use crate::world::World;

/// The chance in percent that harm of `chance` reaches the gear of one who resists its damage
/// type by `resistance` percent: halved (rounded down) for any resistance at all.
pub(super) fn chance(chance: u8, resistance: i32) -> u32 {
    let chance = u32::from(chance);
    if resistance > 0 { chance / 2 } else { chance }
}

/// What is said of harm of one kind to a piece (`messages/combat.toml`, the piece in `what`):
/// worn, struck with, destroyed, and withstood (that once in a life, by the flag `once`).
pub(super) struct Lines {
    pub(super) worn: MessageId,
    pub(super) struck: MessageId,
    pub(super) gone: MessageId,
    pub(super) withstood: MessageId,
    pub(super) once: &'static str,
}

/// The lines of harm `kind` (never [`ItemHarm::Work`], refused at load for a creature).
pub(super) const fn lines(kind: ItemHarm) -> Lines {
    match kind {
        ItemHarm::Rust => Lines {
            worn: msg::combat::RUST_SPREADS,
            struck: msg::combat::COMES_AWAY_RUSTED,
            gone: msg::combat::RUSTS_AWAY,
            withstood: msg::combat::TAKES_NO_RUST,
            once: "rust_takes_none",
        },
        ItemHarm::Fire => Lines {
            worn: msg::combat::HEAT_SCORCHES,
            struck: msg::combat::COMES_AWAY_SCORCHED,
            gone: msg::combat::BURNS_AWAY,
            withstood: msg::combat::HEAT_LEAVES_UNMARKED,
            once: "heat_leaves_unmarked",
        },
        ItemHarm::Acid | ItemHarm::Work | ItemHarm::Enchant => Lines {
            worn: msg::combat::ACID_EATS_AT,
            struck: msg::combat::COMES_AWAY_PITTED,
            gone: msg::combat::ACID_EATS_AWAY,
            withstood: msg::combat::ACID_RUNS_OFF,
            once: "acid_runs_off",
        },
    }
}

/// A creature type's harm to the player's gear.
#[derive(Debug)]
pub(super) struct Corrode(Corrodes);

impl Corrode {
    /// `harm`, if it reaches the gear at `moment`: its filth after its own hit, its blood after a
    /// hit on it.
    pub(super) fn at(harm: Corrodes, moment: Moments) -> Option<Self> {
        let other = match moment {
            Moments::HARM_DONE => CorrodesWhat::Weapon,
            _ => CorrodesWhat::Armour,
        };
        (harm.what != other).then_some(Self(harm))
    }
}

impl CombatPower for Corrode {
    const WHEN: Moments = Moments::HARM_DONE.and(Moments::HARM_TAKEN);
    const HOW: Ways = Ways::MELEE;

    fn act(&self, world: &mut World, on: &mut Situation, _: &mut Vec<Event>) {
        if on.other == world.state.player && on.owner != on.other {
            world.corrode(self.0, on);
        }
    }
}

impl World {
    /// `harm` of `on`'s owner reaches the player's gear, by the melee hit `on` (module docs).
    fn corrode(&mut self, harm: Corrodes, on: &Situation) {
        let player = self.state.player;
        let what = match on.moment {
            Moments::HARM_DONE => CorrodesWhat::Armour,
            _ => CorrodesWhat::Weapon,
        };
        let resistance = (self.content.damage_type_id(harm.kind.id()))
            .map_or(0, |t| self.resistances_of(player).get(Some(t)));
        let mut rng = draw!(self, "corrode/{}", self.state.actors.key(on.owner));
        if !rng.chance(chance(harm.chance, resistance)) {
            return;
        }
        let struck = (self.state.player()).struck_with(on.made.hand);
        let exposed = self.exposed(what, struck);
        if exposed.is_empty() {
            return;
        }
        let item = exposed[rng.index(exposed.len())];
        self.gear_harmed(item, harm.kind, what);
    }

    /// A spell of a type that `corrodes` harmed the player (module docs): the first piece they
    /// wear takes acid's item damage, said as a corroding creature's touch is.
    pub(in crate::world) fn spell_eats_gear(&mut self) {
        let Some(&item) = self.exposed(CorrodesWhat::Armour, None).first() else {
            return;
        };
        self.gear_harmed(item, ItemHarm::Acid, CorrodesWhat::Armour);
    }

    /// The player's piece at pack position `item`, reached by `kind` from side `what`, takes
    /// it, and what came of it is said.
    fn gear_harmed(&mut self, item: usize, kind: ItemHarm, what: CorrodesWhat) {
        let stack = &self.state.player().inventory[item];
        // Named as made, one of it, theirs: "your long sword".
        let piece = stack.made_phrase(&self.content).owned_by(self.you());
        let lines = lines(kind);
        let line = match self.harm_item(item, kind) {
            Harmed::Withstood if self.state.progress.happened(lines.once) => return,
            Harmed::Withstood => {
                self.state.progress.once.insert(lines.once.to_string());
                lines.withstood
            }
            Harmed::Damaged => match what {
                CorrodesWhat::Armour | CorrodesWhat::Both => lines.worn,
                CorrodesWhat::Weapon => lines.struck,
            },
            Harmed::Destroyed => lines.gone,
        };
        self.say(Msg::new(line).role("what", piece));
    }

    /// Where in the player's pack lies what acid of `what` may reach, the body armour first: what
    /// they wear (armour and shields) for `armour`, the piece that `struck` for `weapon`. Never a
    /// stack of several.
    fn exposed(&self, what: CorrodesWhat, struck: Option<usize>) -> Vec<usize> {
        let content = &self.content;
        let me = self.state.player();
        let mut items: Vec<usize> = match what {
            // `what` is the side struck, never `Both` (that is the creature's, `corrode`).
            CorrodesWhat::Armour | CorrodesWhat::Both => {
                let mut worn: Vec<usize> = Vec::new();
                for (_, item) in me.equipment().items() {
                    let kind = (me.inventory.get(item)).and_then(|s| content.object(s.object).kind);
                    let protects = kind
                        .is_some_and(|k| k.is_armour() || k == crate::content::ItemKind::Shield);
                    if protects && !worn.contains(&item) {
                        worn.push(item);
                    }
                }
                // The body armour first: the piece the runoff line names.
                let body = |i: &usize| {
                    let kind = content.object(me.inventory[*i].object).kind;
                    kind != Some(crate::content::ItemKind::Body)
                };
                worn.sort_by_key(body);
                worn
            }
            CorrodesWhat::Weapon => struck.into_iter().collect(),
        };
        items.retain(|&item| {
            let stack = &me.inventory[item];
            stack.count == 1
        });
        items
    }
}
