//! Healing harms the undead (`world/health/heal_harm.rs`): Cure wounds and Mend aimed at an
//! undead beside the caster, Benison about them, and the creature healers that never heal one.

use crate::action::Action;
use crate::test_support::{
    Rolled, kobold_at, pond_hall, rig_blow, spell_id, times_said_part, wizard_in,
};
use crate::world::*;

/// The shipped kobold as `new`, still of the kobolds' side but undead, with `more` of its fields: a
/// kobold that died and walks, of no calling.
fn undead_kobold(new: &str, more: &str) -> String {
    let text = include_str!("../../../../../assets/data/creatures/kobold.toml");
    let (head, rest) = text.split_once("callings = [\n").expect("its callings");
    let (_, rest) = rest.split_once("\n]\n").expect("their end");
    format!("{head}{rest}")
        .replacen("id = \"kobold\"", &format!("id = \"{new}\"\n{more}"), 1)
        .replacen("name = \"kobold\"", &format!("name = \"{new}\""), 1)
        .replacen("\"sapient\", \"breathing\"", "\"undead\"", 1)
}

/// The spell types' lit hall, the player (a wizard) at (2, 3) knowing the healing spells, with
/// mana, and an undead kobold and kobold shaman among the creature types.
fn world(seed: u64) -> World {
    let casts = "combat = \"caster\"\nrange = 5\nspells = [\"mend\", \"spark\"]";
    let hall = (pond_hall())
        .file(
            "data/creatures/kobold_wight.toml",
            &undead_kobold("kobold_wight", ""),
        )
        .file(
            "data/creatures/wight_shaman.toml",
            &undead_kobold("wight_shaman", casts),
        );
    let mut w = wizard_in(hall, seed);
    for spell in ["cure_wounds", "mend", "benison", "grave_feast"] {
        w.player_mut()
            .spells
            .insert(spell_id(spell), crate::skills::Trained::at(10));
    }
    w
}

/// A creature of type `creature` `(dx, dy)` from the player with `hp` hit points.
fn put(w: &mut World, creature: &str, (dx, dy): (i32, i32), hp: i32) -> ActorId {
    let id = kobold_at(w, (dx, dy), hp);
    let kind = w.content().creature_id(creature).expect("a creature");
    w.edit_actor(id).expect("there").creature = kind;
    // Made one, it would know its type's spells.
    let knows = w.content.creature(kind).spells.clone().into_iter();
    w.state.actors.get_mut(&id).expect("there").spells =
        crate::world::magic::spell_value::learned(knows);
    *w.perception = w.computed_perception();
    id
}

/// The player, with mana, casts `spell` at `at` (none: about themselves).
fn cast(w: &mut World, spell: &str, at: Option<Pos>) {
    w.edit_player().mana_base = 400;
    w.player_mut().mana = 400;
    w.apply(&Action::Cast(spell.into(), at));
}

/// Cure wounds cast at a skeleton of a thousand hit points beside the player, its touch's attack
/// roll (`cast/strike/player/<skeleton>`) rigged to come to `rolled`: the world, and the
/// skeleton's hit points before and after.
fn touched_skeleton(rolled: Rolled) -> (World, i32, i32) {
    let mut w = world(3);
    let skeleton = put(&mut w, "skeleton", (1, 0), 1000);
    let label = format!("cast/strike/player/{}", w.state.actors.key(skeleton));
    let rolls = |r: &mut crate::rng::Rng| rolled.rolls(r);
    crate::test_support::rig_each(&mut w, &[(&label, &rolls)]);
    let before = w.state.actors[&skeleton].hp;
    cast(&mut w, "cure_wounds", Some(Pos::new(3, 3)));
    let after = w.state.actors[&skeleton].hp;
    (w, before, after)
}

#[test]
fn a_healing_touch_that_lands_on_an_undead_sears_it() {
    let (w, before, after) = touched_skeleton(Rolled::Hit);
    assert!(after < before);
    assert!(
        times_said_part(&w, "light of mending sears the skeleton") > 0,
        "said as harm"
    );
}

/// A touch on an undead is an attack: it may miss, and then nothing comes of it.
#[test]
fn a_healing_touch_that_misses_an_undead_does_nothing() {
    let (_, before, after) = touched_skeleton(Rolled::Miss);
    assert_eq!(after, before);
}

#[test]
fn an_undead_at_full_health_is_still_seared() {
    let mut w = world(5);
    let skeleton = put(&mut w, "skeleton", (1, 0), 1000);
    let mana = |w: &World| w.state.player().mana;
    cast(&mut w, "mend", Some(Pos::new(3, 3)));
    assert!(mana(&w) < 400, "not refused as not hurt: the mana is spent");
    assert!(w.state.actors.contains_key(&skeleton));
}

#[test]
fn a_healing_touch_on_a_living_creature_heals_it() {
    let mut w = world(3);
    let kobold = put(&mut w, "kobold", (1, 0), 1000);
    w.state.actors.get_mut(&kobold).expect("there").hp = 1;
    cast(&mut w, "cure_wounds", Some(Pos::new(3, 3)));
    assert!(
        w.state.actors[&kobold].hp > 1,
        "the living are healed, friend or foe"
    );
    assert!(times_said_part(&w, "sears") == 0);
}

#[test]
fn benison_sears_the_undead_about_the_caster_and_heals_the_caster() {
    let mut w = world(3);
    let skeleton = put(&mut w, "skeleton", (1, 0), 1000);
    let far = put(&mut w, "skeleton", (5, 0), 1000);
    let max = w.state.player().max_hp();
    w.player_mut().hp = max - 1;
    // Its own blow after the cast hurts no one.
    let me = w.state.player;
    rig_blow(&mut w, (skeleton, me), Rolled::Miss);
    cast(&mut w, "benison", None);
    assert!(
        w.state.actors[&skeleton].hp < 1000,
        "the undead beside is seared"
    );
    assert_eq!(w.state.actors[&far].hp, 1000, "one out of the burst is not");
    assert_eq!(w.state.player().hp, max, "the caster is healed");
}

#[test]
fn benison_goes_off_with_only_undead_about() {
    let mut w = world(3);
    let skeleton = put(&mut w, "skeleton", (0, 1), 1000);
    cast(&mut w, "benison", None);
    assert!(w.state.actors[&skeleton].hp < 1000);
}

#[test]
fn a_creature_healer_never_heals_an_undead() {
    let mut w = world(3);
    let shaman = put(&mut w, "kobold+shaman", (8, 0), 30);
    let friend = put(&mut w, "kobold", (9, 0), 30);
    for id in [shaman, friend] {
        let a = w.state.actors.get_mut(&id).expect("there");
        a.rare_mut().faction_override = None;
        a.mana = 20;
    }
    w.state.actors.get_mut(&friend).expect("there").hp = 1;
    let player = w.state.player;
    let here = w.player_pos();
    let mend = w.content().spell_id("mend").expect("mend");
    assert_eq!(w.creature_spell(shaman, player, here), Some((mend, friend)));
    // The friend an undead: left alone.
    let wight = w.content().creature_id("kobold_wight").expect("a wight");
    w.edit_actor(friend).expect("there").creature = wight;
    assert_ne!(w.creature_spell(shaman, player, here), Some((mend, friend)));
}

/// Its AI never chooses to; the spell itself is anyone's.
#[test]
fn a_creatures_heal_on_an_undead_sears_it() {
    let mut w = world(3);
    let shaman = put(&mut w, "kobold+shaman", (8, 0), 30);
    let skeleton = put(&mut w, "skeleton", (9, 0), 1000);
    w.state.actors.get_mut(&shaman).expect("there").mana = 20;
    w.state.actors.get_mut(&skeleton).expect("there").hp = 500;
    let label = format!(
        "cast/strike/{}/{}",
        w.state.actors.key(shaman),
        w.state.actors.key(skeleton)
    );
    let hits = |r: &mut crate::rng::Rng| Rolled::Hit.rolls(r);
    crate::test_support::rig_each(&mut w, &[(&label, &hits)]);
    let at = crate::action::ReadTarget::Cell(w.state.actors[&skeleton].pos);
    w.cast_at(shaman, (spell_id("mend"), at), &mut Vec::new());
    assert!(w.state.actors[&skeleton].hp < 500);
}

#[test]
fn an_undead_caster_heals_no_one_not_even_itself() {
    let mut w = world(3);
    let shaman = put(&mut w, "wight_shaman", (8, 0), 30);
    let a = w.state.actors.get_mut(&shaman).expect("there");
    a.mana = 20;
    a.hp = 1;
    let player = w.state.player;
    let here = w.player_pos();
    let mend = w.content().spell_id("mend").expect("mend");
    assert!(w.state.actors[&shaman].knows_spell(&w.content, mend));
    let chose = w.creature_spell(shaman, player, here).map(|(s, _)| s);
    assert_ne!(chose, Some(mend));
}
