//! Gorb: a unique dagger whose Devour power eats what it kills at once, whole, with
//! everything the corpse does, but never brings it up (`devour.rs`).

use crate::object::Stack;
use crate::rng::Rng;
use crate::test_support::{
    CONTENT, Rolled, Wanted, actor_at, blow_label, nutrition, outfit, rig_each, said, scene,
    set_nutrition,
};
use crate::world::*;

/// A lit room: the player with `weapon` alone, and a kobold of 1 hit point beside them.
fn larder(weapon: Stack) -> World {
    let room = scene("######\n#@k..#\n######").start("hp = 30");
    let mut w = room.legend('k', "creature = \"kobold\"").world();
    let me = w.state.player;
    outfit(&mut w, me, [weapon]);
    let kobold = actor_at(&w, 2, 1);
    w.state.actors.get_mut(&kobold).expect("the kobold").hp = 1;
    w
}

fn gorb() -> Stack {
    CONTENT.unique("gorb").expect("Gorb").stack.clone()
}

/// Rigs the player's next blow at the kobold to hit, and `meal` with it.
fn rig_kill(w: &mut World, meal: &[Wanted<'_>]) {
    let blow = blow_label(w, w.state.player, actor_at(w, 2, 1));
    let hit = |r: &mut Rng| Rolled::Hit.rolls(r);
    let mut wanted: Vec<Wanted<'_>> = vec![(&blow, &hit)];
    wanted.extend_from_slice(meal);
    rig_each(w, &wanted);
}

/// The player kills the kobold with what they wield: whether its corpse lies where it fell.
fn kill(w: &mut World) -> bool {
    let (player, foe) = (w.state.player, actor_at(w, 2, 1));
    w.attack(player, foe, &mut Vec::new());
    assert!(!w.state.actors.contains_key(&foe), "the kobold is dead");
    w.say_news();
    let lying = w.state.current().objects_at(Pos::new(2, 1));
    lying.iter().any(|s| s.object == corpse().object)
}

fn corpse() -> Stack {
    let kobold = CONTENT.creature_id("kobold").expect("kobold");
    Stack::one(CONTENT.corpse_of(kobold).expect("a kobold corpse"))
}

fn vomits(w: &World) -> bool {
    said(w).iter().any(|m| m.contains("You vomit!"))
}

#[test]
fn its_kill_is_eaten_whole_at_once_and_never_brought_up() {
    let max = CONTENT.hunger().max;
    let over = CONTENT.hunger().overeating;
    let sick = |r: &mut Rng| r.chance(40);
    let well = |r: &mut Rng| !r.chance(40);
    let burst = |r: &mut Rng| {
        let choked = over.choke > 0 && r.chance(u32::from(over.choke));
        !choked && r.chance(u32::from(over.vomit))
    };
    // The meat's own 40 % vomiting, and a full stomach's overeating.
    let meat: &[Wanted<'_>] = &[("eat/corpse/player", &sick)];
    let full: &[Wanted<'_>] = &[("eat/corpse/player", &well), ("eat/overeat/player", &burst)];
    for (before, draws) in [(100, meat), (max, full)] {
        let mut w = larder(gorb());
        set_nutrition(&mut w, before);
        rig_kill(&mut w, draws);
        // The same draws bring a plain meal up.
        let mut plain = w.clone();
        plain.consume(&corpse(), Burden::Unburdened, false, &mut Vec::new());
        assert!(vomits(&plain), "from {before}");
        assert!(!kill(&mut w), "eaten, from {before}");
        let said = said(&w);
        for line in ["whole", "This kobold meat tastes terrible!"] {
            assert!(said.iter().any(|m| m.contains(line)), "{line}: {said:?}");
        }
        assert!(!vomits(&w), "from {before}");
        assert!(w.state.death.is_none());
        let fed = nutrition(&w);
        assert!(fed > before || before == max, "{fed}");
        assert!(fed <= max, "what does not fit is lost: {fed}");
    }
}

#[test]
fn a_plain_daggers_kill_leaves_its_corpse() {
    let dagger = Stack::one(CONTENT.object_id("dagger").expect("dagger"));
    let mut w = larder(dagger);
    set_nutrition(&mut w, 100);
    rig_kill(&mut w, &[]);
    assert!(kill(&mut w));
    assert_eq!(nutrition(&w), 100);
}
