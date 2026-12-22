//! The disarming blow (a creature gimmick):
//! a creature type with `disarms = { chance, difficulty }` (`content/creature.rs`: the drow
//! blademaster and captain, the death knight, the ultroloth, Wælcyrge the Chooser) may knock
//! the weapon from the player's main hand as it fights them. Enemy-only: no creature disarms
//! another, and the player's own Disarm is trap work (`disarm.rs`), which shares nothing with it.
//!
//! **When** ([`KnockAway`], after a blow's riders): a melee hit of the creature's lands on
//! the player and leaves them alive, and the player's main hand (the first hand slot) holds a
//! weapon (a thing with an attack: a shield alone is not knocked away).
//! Then, in order, each from the gameplay stream:
//! - the chance, one draw; missed, nothing more;
//! - the open cells beside the player, in row order: walkable, no deep water (`swim`), no closed
//!   door, no one standing there. With none, nothing happens and nothing more is drawn: the
//!   weapon stays in hand;
//! - the player's Dexterity check against the type's `difficulty`, two draws ([`check::check`]),
//!   with [`hold`]'s modifier; made, the weapon stays and nothing is said (the player only
//!   feels a blow);
//! - failed, the cell, one draw with two or more to pick from.
//!
//! **What**: the whole stack leaves the pack and the hands (every slot it filled: a two-handed
//! weapon leaves both) and lies on top of the pile on that cell, where the player picks it up
//! as anything else (a turn, and the step to it). No noise of its own: the fight's is
//! heard already.
//!
//! **Words**: "The drow blademaster knocks your scimitar from your hand!" (by the type's name,
//! as a seen creature is said; "Something" for one the player does not see), then where it went:
//! "It lands beside you." The equipment screen shows the hand empty.

use super::powers::{CombatPower, Moments, Situation, Ways};
use crate::action::{AttackKind, Event};
use crate::check;
use crate::content::{Content, Disarms, Grip};
use crate::geom::Pos;
use crate::lang::{Msg, Phrase};
use crate::msg;
use crate::object;
use crate::rng::draw;
use crate::stats::Stat;
use crate::world::{ActorId, World};

/// The modifier `who` holds on to its main-hand weapon `weapon` with (module docs): its
/// Dexterity modifier and its talents' Dexterity checks, its value in the weapon's skill over
/// `[knock_away] skill_per` (rounded down), and its grip: the `[knock_away]` numbers of
/// `data/rules/tuning.toml` for a two-handed weapon and with a shield, its value in the style
/// of one weapon alone (Duelist) over `skill_per` when the other hand is empty.
pub fn hold(content: &Content, who: &crate::world::Actor, weapon: crate::content::ObjectId) -> i32 {
    let dexterity = who.check_modifier(content, Stat::Dexterity);
    let tuning = content.tuning().knock_away;
    let of = |skill| i32::from(who.weapon_skills.value(skill)) / tuning.skill_per;
    let skill = (content.object(weapon).skill).map_or(0, of);
    let grip = match who.grip(content) {
        Some((Grip::TwoHanded, _)) => tuning.two_handed,
        Some((Grip::WeaponAndShield, _)) => tuning.shield,
        Some((Grip::OneWeapon, _)) => (who.style(content, AttackKind::Melee, None)).map_or(0, of),
        _ => 0,
    };
    dexterity + skill + grip
}

/// A creature type's disarming blow.
#[derive(Debug)]
pub(super) struct KnockAway(pub(super) Disarms);

impl CombatPower for KnockAway {
    fn when(&self) -> Moments {
        Moments::WOUND_DEALT
    }

    fn how(&self) -> Ways {
        Ways::MELEE
    }

    fn act(&self, world: &mut World, on: &mut Situation, _: &mut Vec<Event>) {
        if on.other == world.state.player && on.owner != on.other {
            world.knock_away(on.owner, self.0);
        }
    }
}

impl World {
    /// The cells beside the player a knocked-away weapon may land on, in row order (module
    /// docs).
    fn knock_landings(&self) -> Vec<Pos> {
        let me = self.player_pos();
        (self.open_around(me).into_iter())
            .filter(|&p| p != me)
            .filter(|&p| (self.state.actor_at(&self.state.current_level, p)).is_none())
            .collect()
    }

    /// Cell `at` of the current level and the cells beside it that a thing may fall on, in row
    /// order: walkable, no closed door, no deep water (`swim`). A knocked-away weapon's
    /// landings, and a fallen torch's (`torch.rs`).
    pub(super) fn open_around(&self, at: Pos) -> Vec<Pos> {
        let level = self.state.current();
        let content = &self.content;
        (-1..=1)
            .flat_map(|dy| (-1..=1).map(move |dx| Pos::new(at.x + dx, at.y + dy)))
            .filter(|&p| level.is_walkable(content, p))
            .filter(|&p| !level.is_closed_door(content, p))
            .filter(|&p| (level.terrain_at(p)).is_some_and(|t| !content.terrain(t).swim))
            .collect()
    }

    /// Creature `foe`'s melee blow hit the player and left them alive: `blow` may knock their
    /// weapon away (module docs).
    fn knock_away(&mut self, foe: ActorId, blow: Disarms) {
        let content = self.content.clone();
        let Some(me) = self.state.actors.get(&foe) else {
            return;
        };
        let (pos, them) = (
            me.pos,
            super::fight::creature(content.creature(me.creature)),
        );
        let Some(hand) = content.hand_slots().next() else {
            return;
        };
        let held = self.state.player().equipment().get(hand);
        // A cursed weapon will not leave the hand (`curse.rs`).
        let Some(item) = held.filter(|&i| {
            (self.state.player().inventory.get(i))
                .is_some_and(|s| content.object(s.object).attack.is_some())
                && !self.bound(i)
        }) else {
            return;
        };
        // The blow's chance, the hold, and the landing: one stream (`knock_away/player`).
        let mut rng = draw!(self, "knock_away/player");
        if !rng.chance(u32::from(blow.chance)) {
            return;
        }
        let landings = self.knock_landings();
        if landings.is_empty() {
            return;
        }
        let weapon = self.state.player().inventory[item].object;
        let modifier = hold(&content, self.state.player(), weapon);
        if check::check(&mut rng, modifier, blow.difficulty) {
            return;
        }
        let at = match landings.len() {
            1 => landings[0],
            n => landings[rng.index(n)],
        };
        let who = match self.perception.sees_actors_at(pos) {
            true => them,
            false => crate::world::turn::phrase::something(),
        };
        let what = Phrase::id(format!("object:{}", content.object(weapon).id));
        let what = what.owned_by(self.you());
        let line = Msg::new(msg::combat::KNOCKED_FROM_HAND).role("who", who);
        self.say(line.role("what", what));
        let me = self.player_mut();
        let stack = me.edit(&content).inventory.remove_one(item, &content);
        let level = self.state.current_mut();
        let mut pile = level.objects_at(at).to_vec();
        object::add_to_pile(&mut pile, &[stack], &content);
        level.set_pile(at, pile);
        self.say(msg::combat::LANDS_BESIDE_YOU);
    }
}
