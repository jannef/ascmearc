//! Healing harms the undead (`world/health/heal_harm.rs`): Cure wounds and Mend aimed at an
//! undead beside the caster, Benison about them, and the creature healers that never heal one; and
//! necrotic harm, which heals them.

use crate::action::Action;
use crate::combat::Strike;
use crate::damage::Damage;
use crate::test_support::{
    Rolled, affixed, kobold_at, pond_hall, rig_blow, spell_id, times_said_part, wizard_in,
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
    let withers = "combat = \"caster\"\nrange = 5\nspells = [\"cause_wounds\"]";
    let flays = "combat = \"caster\"\nrange = 5\nspells = [\"flay\"]";
    let hall = (pond_hall())
        .file(
            "data/creatures/wight_withers.toml",
            &undead_kobold("wight_withers", withers),
        )
        .file(
            "data/creatures/wight_flays.toml",
            &undead_kobold("wight_flays", flays),
        )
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
fn nothing_is_said_to_sear_an_undead_that_fire_does_not_burn() {
    let mut w = world(3);
    let skull = put(&mut w, "burning_skull", (1, 0), 1000);
    let me = w.state.player;
    w.heal_by_magic((me, skull), 10, &mut Vec::new());
    assert_eq!(w.state.actors[&skull].hp, 1000);
    assert_eq!(times_said_part(&w, "sears"), 0);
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

/// The other half: necrotic harm heals the undead by what it would have done, whatever does it,
/// and no further than their maximum.
#[test]
fn necrotic_harm_heals_the_undead_whatever_does_it() {
    type Way = fn(&mut World, ActorId, Damage);
    let ways: [(&str, Way); 3] = [
        ("a spell", |w, id, harm| {
            let hit = (harm, Strike::Hit { critical: false });
            let (me, here) = (w.state.player, w.player_pos());
            let mut made = Vec::new();
            w.spell_strikes(me, id, (here, false), hit, true, &mut made);
            w.perceive(&mut made);
        }),
        ("a trap", |w, id, harm| {
            let trap = crate::content::TrapId(0);
            let from = (w.player_pos(), false);
            w.trap_hurts(trap, id, from, harm, &mut Vec::new());
        }),
        ("a place", |w, id, harm| {
            w.place_hurts(id, harm, &mut Vec::new());
        }),
    ];
    for (way, harms) in ways {
        for (creature, short, after) in [
            ("skeleton", 300, 290),
            ("skeleton", 5, 0),
            ("kobold_wight", 300, 290),
            ("kobold", 300, 310),
        ] {
            let mut w = world(3);
            let id = put(&mut w, creature, (1, 0), 1000);
            let most = w.state.actors[&id].max_hp();
            w.state.actors.get_mut(&id).expect("there").hp = most - short;
            let necrotic = w.content.damage_type_id("necrotic");
            harms(&mut w, id, Damage::new(10, necrotic));
            let left = most - w.state.actors[&id].hp;
            assert_eq!(left, after, "{way}: {creature} {short} short");
        }
    }
}

/// Of a withering dagger the point still wounds.
#[test]
fn a_withering_blade_wounds_and_heals_an_undead() {
    let lost = |affixes: &[(&str, i32)]| {
        let mut w = world(3);
        let id = put(&mut w, "skeleton", (1, 0), 1000);
        w.state.actors.get_mut(&id).expect("there").hp = 700;
        let me = w.state.player;
        let dagger = affixed(&w.content, "dagger", affixes);
        crate::test_support::outfit(&mut w, me, [dagger]);
        rig_blow(&mut w, (me, id), Rolled::Hit);
        let mut events = Vec::new();
        w.attack(me, id, &mut events);
        w.perceive(&mut events);
        (700 - w.state.actors[&id].hp, crate::test_support::said(&w))
    };
    let ((plain, _), (withering, said)) = (lost(&[]), lost(&[("withering", 2)]));
    assert!(plain > 0);
    assert!(
        (1..=2).contains(&(plain - withering)),
        "{plain}, {withering}"
    );
    let closes = said
        .iter()
        .position(|l| l == "The skeleton's wounds close.");
    assert!(closes.is_some_and(|at| at > 0), "after the blow: {said:?}");
}

#[test]
fn a_creature_casts_necrotic_harm_at_no_undead_but_a_hurt_friend() {
    let mut w = world(3);
    let caster = put(&mut w, "wight_withers", (8, 0), 30);
    let foe = put(&mut w, "kobold", (7, 0), 30);
    let withers = spell_id("cause_wounds");
    let chose = |w: &mut World| {
        w.state.actors.get_mut(&caster).expect("there").mana = 20;
        let at = w.state.actors[&foe].pos;
        w.creature_spell(caster, foe, at)
    };
    assert_eq!(chose(&mut w), Some((withers, foe)), "the living");
    let wight = w.content().creature_id("kobold_wight").expect("a wight");
    w.edit_actor(foe).expect("there").creature = wight;
    assert_eq!(chose(&mut w), None, "an undead foe");
    let friend = put(&mut w, "kobold_wight", (9, 0), 30);
    for id in [caster, friend] {
        w.state
            .actors
            .get_mut(&id)
            .expect("there")
            .rare_mut()
            .faction_override = None;
    }
    assert_eq!(chose(&mut w), None, "a friend unhurt");
    w.state.actors.get_mut(&friend).expect("there").hp = 1;
    assert_eq!(chose(&mut w), Some((withers, friend)), "a friend hurt");
}

/// What Flay lays, bleeding, would be the friend's too.
#[test]
fn a_creature_flays_no_hurt_undead_friend() {
    let mut w = world(3);
    let caster = put(&mut w, "wight_flays", (8, 0), 30);
    let friend = put(&mut w, "kobold_wight", (9, 0), 30);
    for id in [caster, friend] {
        let actor = w.state.actors.get_mut(&id).expect("there");
        actor.rare_mut().faction_override = None;
        actor.mana = 20;
    }
    w.state.actors.get_mut(&friend).expect("there").hp = 1;
    let (me, here) = (w.state.player, w.player_pos());
    let aimed = w.creature_spell(caster, me, here).map(|(_, at)| at);
    assert_ne!(aimed, Some(friend));
}
