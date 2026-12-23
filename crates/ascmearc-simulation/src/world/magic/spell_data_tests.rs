//! The data-only spells (the spell types design §7): Bleeding refusing the bloodless,
//! Flay's degrees on a damage spell's status, Renewal's quickened healing beside the statuses
//! that slow it, Bind and Unbinding.

use crate::stats::Stat;
use crate::test_support::{
    cast_untrained, kobold_at, learn, pond_hall, put_back, severity, status, wizard_in,
};
use crate::world::*;

fn hall() -> World {
    let content = crate::test_support::builtin();
    let mut w = wizard_in(pond_hall(), 7);
    for spell in ["flay", "bind", "renewal", "unbinding", "barkskin"] {
        learn(&mut w, spell);
    }
    // Mana enough for every cast here: a human's own is less than a wizard's.
    let me = w.player_mut();
    me.edit(&content).mana_base += 50;
    me.mana += 50;
    w
}

/// The kobold at `at` made a creature of type `creature`.
fn make(w: &mut World, target: ActorId, creature: &str) {
    let id = w.content().creature_id(creature).expect("a creature");
    w.edit_actor(target).expect("there").creature = id;
}

/// The degrees of status `id` on `who`, 0 without it.
fn laid(w: &World, who: ActorId, id: &str) -> u16 {
    severity(w, who, id).unwrap_or(0)
}

#[test]
fn bleeding_is_refused_by_the_bloodless_and_taken_by_the_rest() {
    let mut w = hall();
    let kobold = kobold_at(&mut w, (4, 0), 1000);
    let skeleton = kobold_at(&mut w, (6, 0), 1000);
    make(&mut w, skeleton, "skeleton");
    assert!(
        w.content()
            .creature(w.content().creature_id("skeleton").unwrap())
            .blood
            .is_none()
    );
    let bleeding = status(&w, "bleeding");
    for id in [kobold, skeleton] {
        w.afflict(id, bleeding, 2, None, &mut Vec::new());
    }
    assert_eq!(laid(&w, kobold, "bleeding"), 2);
    assert_eq!(laid(&w, skeleton, "bleeding"), 0, "no blood, no bleeding");
    // Another status takes on the skeleton as ever: only a wound's needs blood.
    let pinned = status(&w, "pinned");
    w.afflict(skeleton, pinned, 2, None, &mut Vec::new());
    assert!(w.state.actors[&skeleton].effects.has(pinned));
}

/// A harm that leaves its victim bleeding (Flay's shape) by a caster of `presence`: the degrees it
/// left on a `creature`.
fn flayed(presence: u8, creature: &str) -> u16 {
    let hall = pond_hall().file(
        "data/spells/zz_flay.toml",
        "[[spell]]\ncomponents = [\"verbal\", \"somatic\"]\nid = \"zz_flay\"\nname = \"Flay\"\n\
         description = \"x\"\ndifficulty = 9\nschool = \"necromancy\"\nkind = \"damage\"\n\
         shape = \"ray\"\nresolution = \"auto\"\ndamage_type = \"cold\"\nrange = 8\ndamage = \"1d4\"\n\
         effect = { status = \"bleeding\", severity = 1 }\n\
         [spell.grows]\ndegrees = \"presence 14 3, 18 5\"\n",
    );
    let mut w = wizard_in(hall, 7);
    learn(&mut w, "zz_flay");
    super::cast_tests::scores(&mut w, &[(Stat::Presence, presence)]);
    let at = Pos::new(8, 3);
    let target = kobold_at(&mut w, (6, 0), 1000);
    make(&mut w, target, creature);
    put_back(&mut w, target, at);
    let struck = cast_untrained(&mut w, "zz_flay", at, Some(target));
    assert_eq!(struck.len(), 1, "an auto ray always strikes");
    laid(&w, target, "bleeding")
}

#[test]
fn a_harms_status_grows_by_the_casters_presence() {
    let degrees = [10, 14, 18].map(|presence| flayed(presence, "kobold"));
    assert_eq!(degrees, [1, 3, 5]);
}

#[test]
fn a_harm_that_bleeds_leaves_the_bloodless_unbled() {
    assert_eq!(flayed(18, "skeleton"), 0);
}

#[test]
fn renewal_quickens_healing_and_a_slowing_status_still_slows_it() {
    let mut w = hall();
    let player = w.player_id();
    let plain = w.healing_rate(player);
    w.apply(&Action::Cast("renewal".into(), None));
    assert!(w.state.player().effects.has(status(&w, "renewing")));
    let quick = w.healing_rate(player);
    assert!(quick > plain);
    // A buff that leaves the pace alone does not hold it back.
    w.apply(&Action::Cast("barkskin".into(), None));
    assert_eq!(w.healing_rate(player), quick);
    // Bleeding still stops it, and Renewal waits it out.
    let bleeding = status(&w, "bleeding");
    w.afflict(player, bleeding, 1, None, &mut Vec::new());
    assert_eq!(w.healing_rate(player), 0);
}

#[test]
fn bind_pins_a_foe_and_unbinding_ends_the_hexes_on_oneself() {
    let mut w = hall();
    let at = Pos::new(8, 3);
    let target = kobold_at(&mut w, (6, 0), 1000);
    put_back(&mut w, target, at);
    // It does not act before it is looked at: a pinned creature struggles free.
    w.state.actors.get_mut(&target).expect("there").energy = -1_000_000;
    cast_untrained(&mut w, "bind", at, Some(target));
    assert!(laid(&w, target, "pinned") >= 2, "pinned for its actions");
    let player = w.player_id();
    for (id, n) in [("pinned", 2), ("frightened", 1), ("ill_wished", 1)] {
        let s = status(&w, id);
        w.afflict(player, s, n, None, &mut Vec::new());
    }
    w.apply(&Action::Cast("unbinding".into(), None));
    for id in ["pinned", "frightened", "ill_wished"] {
        assert_eq!(laid(&w, player, id), 0, "{id} ended");
    }
}
