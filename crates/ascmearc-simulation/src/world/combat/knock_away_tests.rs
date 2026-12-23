//! The disarming blow: `knock_away.rs`, with the bearers' rows.

use crate::action::AttackKind;
use crate::content::{PowerDef, PowerDoes};
use crate::geom::{Dir, Pos};
use crate::object::Stack;
use crate::rng::Rng;
use crate::test_support::{
    CONTENT, Noticed, Scene, actor_at, beside, object, outfit, replays_and_saves, rig_each, said,
    scene,
};
use crate::world::*;

/// A human warrior in a lit room, `foe` beside them in the east.
fn room(foe: &str) -> Scene {
    scene("#######\n#.....#\n#..@f.#\n#.....#\n#######")
        .character("human,warrior")
        .legend('f', &format!("creature = \"{foe}\""))
}

/// The player with `weapon` and nothing else.
fn wield(w: &mut World, weapon: &str) {
    let (player, weapon) = (w.state.player, object(w, weapon));
    outfit(w, player, [Stack::one(weapon)]);
}

fn main_hand(w: &World) -> Option<usize> {
    let hand = w.content().hand_slots().next().expect("a hand");
    w.state.player().equipment().get(hand)
}

/// The chance of the ultroloth's disarming blow, and the difficulty to hold on.
fn disarms() -> (u8, i32) {
    let ultroloth = CONTENT.creature_id("ultroloth").expect("the ultroloth");
    match CONTENT.creature(ultroloth).powers[..] {
        [
            PowerDef {
                chance,
                effect: PowerDoes::Disarm { difficulty },
                ..
            },
        ] => (chance, difficulty),
        ref other => panic!("it disarms: {other:?}"),
    }
}

/// Rigs the next disarming blow's streams: the ultroloth's chance comes up or not (`chance`), and
/// the player's hold of their long sword against its difficulty is made or not (`held`).
fn rig_knock(w: &mut World, chance: bool, held: bool) {
    let (percent, difficulty) = disarms();
    let sword = object(w, "long_sword");
    let modifier = super::knock_away::hold(w.content(), w.state.player(), sword);
    let up = |r: &mut Rng| r.chance(u32::from(percent)) == chance;
    let holds = |r: &mut Rng| crate::check::check(r, modifier, difficulty) == held;
    let foe = w.state.actors.key(actor_at(w, 4, 2)).to_string();
    rig_each(
        w,
        &[
            (&format!("power/ultroloth/{foe}"), &up),
            ("knock_away/player", &holds),
        ],
    );
}

/// The player with a long sword, and the ultroloth beside them.
fn beside_the_ultroloth() -> (World, ActorId) {
    let mut w = room("ultroloth").world();
    wield(&mut w, "long_sword");
    let foe = actor_at(&w, 4, 2);
    (w, foe)
}

/// The ultroloth's blow knocks at the player's weapon once.
fn knock(w: &mut World, foe: ActorId) {
    let player = w.state.player;
    w.wound(foe, player, AttackKind::Melee, &mut Vec::new());
}

/// Where on the level a long sword lies, as (cell, count).
fn swords_on_floor(w: &World) -> Vec<Pos> {
    let sword = object(w, "long_sword");
    let level = w.state.current();
    (level.objects.iter())
        .filter(|(_, pile)| pile.iter().any(|s| s.object == sword))
        .map(|(&p, _)| p)
        .collect()
}

#[test]
fn a_failed_hold_drops_the_weapon_on_an_open_cell_beside_the_player() {
    let (mut w, foe) = beside_the_ultroloth();
    let me = w.player_pos();
    rig_knock(&mut w, true, false);
    knock(&mut w, foe);
    let lying = swords_on_floor(&w);
    assert_eq!(lying.len(), 1);
    let at = lying[0];
    assert_eq!(at.chebyshev(me), 1, "beside the player");
    assert_ne!(at, me.step(Dir::E), "never under the ultroloth");
    assert!(w.state.current().is_walkable(w.content(), at));
    assert!(w.state.player().inventory.is_empty(), "out of the pack");
    assert!(w.state.player().equipment().is_empty());
    let said = said(&w);
    let knocked = "The ultroloth knocks your long sword from your hand!";
    assert!(
        said.ends_with(&[knocked.into(), "It lands beside you.".into()]),
        "{said:?}"
    );
}

#[test]
fn a_blow_whose_chance_does_not_come_up_knocks_nothing_away() {
    let (mut w, foe) = beside_the_ultroloth();
    rig_knock(&mut w, false, false);
    knock(&mut w, foe);
    assert!(main_hand(&w).is_some());
}

#[test]
fn a_hold_made_keeps_the_weapon_in_hand() {
    let (mut w, foe) = beside_the_ultroloth();
    rig_knock(&mut w, true, true);
    knock(&mut w, foe);
    assert!(main_hand(&w).is_some());
}

#[test]
fn with_the_hand_empty_nothing_more_is_knocked_away() {
    let (mut w, foe) = beside_the_ultroloth();
    rig_knock(&mut w, true, false);
    knock(&mut w, foe);
    let lying = swords_on_floor(&w);
    rig_knock(&mut w, true, false);
    knock(&mut w, foe);
    assert_eq!(swords_on_floor(&w), lying);
}

#[test]
fn a_disarming_fight_replays_exactly() {
    // A kobold whose every hit knocks the weapon away, whatever the hold.
    let disarms = "id = \"kobold\"\npowers = [{ when = \"wounds\", how = \"melee\", \
                   effect = { kind = \"disarm\", difficulty = 60 } }]\n";
    let fight = (room("kobold").kit().start("hp = 300")).edit(
        "data/creatures/kobold.toml",
        "id = \"kobold\"\n",
        disarms,
    );
    let w = fight.world();
    assert!(main_hand(&w).is_some());
    let (w, _) = replays_and_saves(w, "wait*8");
    let knocked = |m: &String| m.contains("from your hand!");
    assert!(said(&w).iter().any(knocked), "{:?}", said(&w));
    assert_eq!(main_hand(&w), None);
}

#[test]
fn with_no_open_cell_beside_the_player_the_weapon_stays_in_hand() {
    let (mut w, foe) = beside_the_ultroloth();
    let me = w.player_pos();
    let wall = w.content().terrain_id("wall").expect("wall");
    for dir in Dir::ALL {
        if dir != Dir::E {
            w.set_terrain(me.step(dir), wall);
        }
    }
    w.perceive(&mut Vec::new());
    rig_knock(&mut w, true, false);
    knock(&mut w, foe);
    assert!(swords_on_floor(&w).is_empty());
    assert!(main_hand(&w).is_some());
}

#[test]
fn only_a_bearer_s_melee_hit_disarms() {
    // Each draw rigged as a bearer's would knock the sword away.
    let (mut w, foe) = beside_the_ultroloth();
    let kobold = beside(&mut w, "kobold", Dir::SE, 10, Noticed::ByPlayer);
    let player = w.state.player;
    for (by, at, kind) in [
        (kobold, player, AttackKind::Melee),
        (foe, player, AttackKind::Ranged),
        (player, foe, AttackKind::Melee),
    ] {
        rig_knock(&mut w, true, false);
        w.wound(by, at, kind, &mut Vec::new());
        assert!(main_hand(&w).is_some(), "{by:?} {kind:?}");
    }
}

#[test]
fn a_two_handed_grip_holds_better_than_one_hand() {
    let content = &*CONTENT;
    let (mut w, _) = beside_the_ultroloth();
    let rank = |w: &World, skill: Option<_>| {
        let per = w.content().tuning().knock_away.skill_per;
        skill.map_or(0, |s| {
            i32::from(w.state.player().weapon_skills.value(s)) / per
        })
    };
    let sword = object(&w, "long_sword");
    let me = w.state.player();
    let lone = rank(&w, me.style(content, AttackKind::Melee, None));
    let one = super::knock_away::hold(content, me, sword) - rank(&w, content.object(sword).skill);
    let great = object(&w, "great_sword");
    wield(&mut w, "great_sword");
    let two = super::knock_away::hold(content, w.state.player(), great)
        - rank(&w, content.object(great).skill);
    assert_eq!(two, one - lone + w.content().tuning().knock_away.two_handed);
}
