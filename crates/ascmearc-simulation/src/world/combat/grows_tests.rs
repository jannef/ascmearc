//! The Stick: a unique club whose Grows power (`grows.rs`) sets its damage dice and
//! to-hit by its wielder's level: 1d4 below 5, a rung every five levels to 6d12 at 60, +1 to hit
//! every ten levels; the player's own level, a creature's type's.

use crate::action::AttackKind;
use crate::combat::{Profile, Strike};
use crate::content::{Power, WeaponGrowth};
use crate::dice::Roll;
use crate::magic::Numbers;
use crate::object::Stack;
use crate::test_support::{CONTENT, outfit, scene};
use crate::world::*;

/// A lit room: the player, and a kobold beside them; it has looked and noticed the player
/// (`notice.rs`): no blow is a sneak attack.
fn world() -> World {
    let yard = scene("######\n#@k..#\n######").legend('k', "creature = \"kobold\"");
    crate::test_support::noticing(yard.start("hp = 30").seed(1).world())
}

/// The Stick, identified (the character sheet shows what the player knows).
fn stick() -> Stack {
    let mut stack = (CONTENT.unique("stick").expect("the Stick").stack).clone();
    stack.identify();
    stack
}

/// The Stick's own ladder.
fn ladder() -> WeaponGrowth {
    match &CONTENT.unique("stick").expect("the Stick").power {
        Some(Power::Grows(growth)) => growth.clone(),
        _ => panic!("the Stick grows"),
    }
}

fn roll(text: &str) -> Roll {
    text.parse().expect("dice")
}

fn kobold(w: &World) -> ActorId {
    let kobold = w.content().creature_id("kobold").expect("kobold");
    (w.state.actors.values())
        .find(|a| a.creature == kobold)
        .map(|a| a.id)
        .expect("the kobold")
}

/// The player at character level `level`.
fn reach(w: &mut World, level: u8) {
    let factor = w.experience_factor();
    w.state.experience = w.content().experience().threshold_for(level, factor);
    assert_eq!(w.player_level(), level);
}

/// Actor `id`'s blow with what it wields, as `resolve` works it before its roll.
fn blow(w: &World, id: ActorId) -> Profile {
    w.grown_blow(id, w.state.actors[&id].melee(w.content()))
}

#[test]
fn a_ladder_gives_a_rung_each_step_the_last_from_there_on_and_its_to_hit() {
    let growth = WeaponGrowth {
        steps: ["1d4", "1d6", "2d8"].map(roll).to_vec(),
        every: 5,
        to_hit_every: 10,
    };
    for (level, dice, to_hit) in [
        (0, "1d4", 0),
        (4, "1d4", 0),
        (5, "1d6", 0),
        (9, "1d6", 0),
        (10, "2d8", 1),
        (99, "2d8", 9),
    ] {
        assert_eq!(growth.at(level), (roll(dice), to_hit), "level {level}");
    }
}

#[test]
fn the_players_blow_grows_with_their_level() {
    let mut w = world();
    let player = w.state.player;
    outfit(&mut w, player, [stick()]);
    let plain = w.state.player().melee(w.content());
    assert!(
        matches!(plain.power, Some(Power::Grows(_))),
        "the Stick marks its blow"
    );
    for level in [1, 5, 12, 20] {
        reach(&mut w, level);
        let (dice, to_hit) = ladder().at(u32::from(level));
        let grown = blow(&w, player);
        assert_eq!(grown.damage, dice, "level {level}");
        assert_eq!(grown.to_hit, plain.to_hit + to_hit, "level {level}");
        // Strength and everything else that adds to damage adds as ever.
        assert_eq!(grown.bonus, plain.bonus);
        assert!(grown.power.is_none(), "worked once");
        // The character sheet shows the blow as it strikes.
        let own = w
            .state
            .player()
            .known_attacks(w.content(), u32::from(level));
        let main = own.first().expect("the main hand's blow");
        assert_eq!(main.damage, dice.plus(plain.bonus), "level {level}");
        assert_eq!(main.to_hit, plain.to_hit + to_hit);
    }
}

#[test]
fn a_creature_wielding_it_strikes_at_its_own_level() {
    let mut w = world();
    let foe = kobold(&w);
    outfit(&mut w, foe, [stick()]);
    reach(&mut w, 20);
    let level = u32::from(w.content().creature(w.state.actors[&foe].creature).level);
    assert_eq!(blow(&w, foe).damage, ladder().at(level).0);
}

#[test]
fn a_hit_rolls_the_rungs_dice() {
    // At level 20 the stick's rung is 1d12: a plain hit (a 12, threat 24) whose die comes up 12
    // does more than the club's 1d6 ever could.
    let mut w = world();
    let player = w.state.player;
    outfit(&mut w, player, [stick()]);
    reach(&mut w, 20);
    let foe = kobold(&w);
    let mut profile = w.state.player().melee(w.content());
    profile.to_hit += 100;
    profile.bonus = 0;
    profile.threat = 24;
    let grown = blow(&w, player);
    let label = format!(
        "fight/strike/{}/{}",
        w.state.actors.key(player),
        w.state.actors.key(foe)
    );
    crate::test_support::rig(&mut w, &label, |r| {
        crate::combat::roll_natural(r) == 12 && grown.damage.roll(r, 0) == 12
    });
    let hp = w.state.actors[&foe].max_hp();
    w.state.actors.get_mut(&foe).expect("the kobold").hp = hp + 100;
    let blow = w.attack_with(player, foe, AttackKind::Melee, profile, &mut Vec::new());
    let blow = blow.expect("a blow");
    assert_eq!(blow.strike, Strike::Hit { critical: false });
    assert!((7..=12).contains(&blow.damage), "{}", blow.damage);
}

#[test]
fn its_card_shows_the_first_rung() {
    let numbers = Numbers::of(&stick(), &CONTENT);
    let attack = numbers.attack.expect("a weapon's numbers");
    assert_eq!(attack.damage, ladder().at(0).0);
}
