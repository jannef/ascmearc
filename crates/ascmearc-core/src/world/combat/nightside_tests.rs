//! The Sonneles: a unique bone amulet whose Nightside power (`nightside.rs`) keeps strong
//! light from dazzling its wearer and a Flare's flash from stunning them, and makes their
//! attacks from a dark cell on a creature in bright light surer (+3) and flat-footed.

use crate::action::AttackKind;
use crate::combat::{Category, Defence, Profile, Target};
use crate::geom::Pos;
use crate::object::Stack;
use crate::test_support::{builtin, scene};
use crate::world::*;

/// A drow in a dark hall, wearing the Sonneles (or not): a blaze of burning webs (b) about the
/// west end, where a kobold stands in the middle of them, and the player far off in the dark at
/// the east end.
fn world(worn: bool) -> World {
    let hall = scene(
        "
##############################
#bbb.........................#
#bkb........................@#
#bbb.........................#
##############################",
    )
    .level("ambient = [0, 0, 0, 0]")
    .legend('k', "creature = \"kobold\"")
    .legend('b', "light = \"burning_web\"");
    let mut w = (hall.start("hp = 100").character("drow,thief").seed(5)).world();
    let content = builtin();
    let neck = content.slot_id("neck").expect("a neck");
    let me = w.player_mut();
    me.edit(&content).inventory.set_stacks(Vec::new(), &content);
    me.edit(&content)
        .inventory
        .set_equipment(Default::default(), &content);
    if worn {
        let amulet: Stack = (content.unique("sonneles").expect("the Sonneles").stack).clone();
        me.edit(&content).inventory.push(amulet, &content);
        me.edit(&content).inventory.put_on(&[neck], 0, &content);
    }
    w
}

fn kobold(w: &World) -> ActorId {
    let kobold = w.content().creature_id("kobold").expect("kobold");
    (w.state.actors.values())
        .find(|a| a.creature == kobold)
        .map(|a| a.id)
        .expect("the kobold")
}

/// The light on `p`, as a normal eye perceives it.
fn light(w: &mut World, p: Pos) -> u16 {
    let World {
        state,
        content,
        lights,
        ..
    } = w;
    let eye = &content.vision_profiles()[content.vision_index("normal").unwrap_or(0)];
    crate::sight::light(state, content, lights, p, eye).brightness()
}

#[test]
fn out_of_the_dark_at_the_lit_and_not_otherwise() {
    let mut w = world(true);
    let (player, foe) = (w.state.player, kobold(&w));
    let (here, there) = (w.player_pos(), w.state.actors[&foe].pos);
    assert!(light(&mut w, here) < 12, "the player stands in the dark");
    assert!(
        light(&mut w, there) >= 250,
        "the kobold stands in the blaze"
    );
    assert_eq!(w.out_of_the_dark(player, foe), Some(3));
    // The lit one striking at the dark: nothing.
    assert_eq!(w.out_of_the_dark(foe, player), None);
    // Stepped into the light, nothing.
    w.player_mut().pos = Pos::new(4, 2);
    assert_eq!(w.out_of_the_dark(player, foe), None);
    // Without it, nothing.
    let mut w = world(false);
    let (player, foe) = (w.state.player, kobold(&w));
    assert_eq!(w.out_of_the_dark(player, foe), None);
}

#[test]
fn the_lit_are_flat_footed() {
    let defence = Defence::from_bonuses([
        (Category::Dodge, 5),
        (Category::Dexterity, 2),
        (Category::Shield, 3),
    ]);
    let caught = World::caught_in_light(Some(3), Target::bare(defence)).defence;
    assert_eq!(
        (Category::ALL.map(|c| caught.bonus(c))),
        Category::ALL.map(|c| if c == Category::Shield { 3 } else { 0 })
    );
    assert_eq!(
        World::caught_in_light(None, Target::bare(defence)).defence,
        defence
    );
}

#[test]
fn a_shot_out_of_the_dark_hits_the_lit_more_often() {
    // Exhaustive over the attack roll: every roll that lands without the Sonneles lands with
    // it, and some that miss without it land with it.
    let lands = |base: &World, natural: i32| {
        let mut w = base.clone();
        let (player, foe) = (w.state.player, kobold(&w));
        let label = format!(
            "fight/strike/{}/{}",
            w.state.actors.key(player),
            w.state.actors.key(foe)
        );
        crate::test_support::rig(&mut w, &label, |r| {
            crate::combat::roll_natural(r) == natural
        });
        let content = w.content().clone();
        let mut profile: Profile = w.state.player().melee(&content);
        profile.to_hit -= 6;
        let blow = w.attack_with(
            player,
            foe,
            AttackKind::Ranged,
            Some(profile),
            &mut Vec::new(),
        );
        blow.is_some_and(|b| b.strike.is_hit())
    };
    let (worn, plain) = (world(true), world(false));
    let rolls: Vec<(bool, bool)> = (2..=24)
        .map(|n| (lands(&worn, n), lands(&plain, n)))
        .collect();
    assert!(
        rolls.iter().all(|&(dark, plain)| dark || !plain),
        "{rolls:?}"
    );
    assert!(
        rolls.iter().any(|&(dark, plain)| dark && !plain),
        "{rolls:?}"
    );
}

#[test]
fn its_wearer_is_never_dazzled_nor_flared() {
    let mut w = world(true);
    let content = w.content().clone();
    assert!(w.state.light_blind(&content, w.state.player()).is_none());
    assert!(!w.sees_flash(w.state.player(), true));
    // In the blaze, still not dazzled.
    w.player_mut().pos = Pos::new(4, 2);
    let mut profile = w.state.player().melee(&content);
    profile.to_hit = 0;
    assert_eq!(w.glared(w.state.player, profile).to_hit, 0);
    let w = world(false);
    assert!(w.state.light_blind(&content, w.state.player()).is_some());
    assert!(w.sees_flash(w.state.player(), true));
}
