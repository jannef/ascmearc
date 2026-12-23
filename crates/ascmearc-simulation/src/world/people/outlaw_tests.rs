//! The outlaws: the `outlaws` faction, the footpads,
//! and the four wanted criminals. Each criminal spawns with its unique item wielded or worn (and
//! its power works for it as for the player); the outlaws are hostile to the player alone; named
//! monsters are called by their proper names.

use crate::content::Stance;
use crate::gear;
use crate::rng::Rng;
use crate::test_support::{CONTENT, afflict, first_of, scene, severity};
use crate::world::*;

/// The four criminals and the unique item each carries.
const CRIMINALS: [(&str, &str); 4] = [
    ("sallow", "widowmaker"),
    ("wystan", "high_toby"),
    ("osrick", "unhalwed_bedes"),
    ("herrick", "turncoat"),
];

fn stance(a: &str, b: &str) -> Stance {
    let id = |n: &str| CONTENT.creature_id(n).expect(n);
    CONTENT.stance(id(a), id(b))
}

#[test]
fn the_outlaws_hunt_only_the_player() {
    let outlaws = CONTENT.factions().id("outlaws").expect("the faction");
    let members = (CONTENT.creature_defs().iter()).filter(|d| d.faction == Some(outlaws));
    for def in members {
        let id = def.id.as_str();
        assert_eq!(stance(id, "player"), Stance::Hostile, "{id}");
        assert_eq!(stance("player", id), Stance::Hostile, "{id}");
    }
    // No faction lists the outlaws as hostile: they are hostile to the player alone.
    for (i, def) in CONTENT.creature_defs().iter().enumerate() {
        // The loosed (a miscast's gates) hate everyone, the outlaws too.
        let loosed = def
            .faction
            .is_some_and(|f| CONTENT.factions().def(f).hates_everyone());
        if def.id == "player" || def.faction == Some(outlaws) || loosed {
            continue;
        }
        let other = CONTENT.creature(crate::content::CreatureId(i as u16));
        assert_eq!(
            CONTENT.stance(
                CONTENT.creature_id("footpad").expect("footpad"),
                CONTENT.creature_id(&other.id).expect("id")
            ),
            Stance::Neutral,
            "the footpad and the {}",
            other.id
        );
    }
}

#[test]
fn each_criminal_spawns_with_its_unique_wielded_or_worn() {
    for (id, unique) in CRIMINALS {
        let creature = CONTENT.creature_id(id).expect(id);
        for seed in 0..20 {
            let pack = gear::roll(&CONTENT, &mut Rng::gear(seed, "outlaws"), creature, 12);
            let at = (pack.items.iter())
                .position(|s| s.magic().and_then(|m| m.unique.as_deref()) == Some(unique))
                .unwrap_or_else(|| panic!("{id} {seed}: no {unique}"));
            assert!(pack.equipment.holds(at), "{id} {seed}: {unique} not held");
            // Every piece that goes in a slot is wielded or worn, the quiver too.
            for (i, stack) in pack.items.iter().enumerate() {
                if CONTENT.object(stack.object).slot.is_some() {
                    let name = &CONTENT.object(stack.object).id;
                    assert!(pack.equipment.holds(i), "{id} {seed}: {name} not held");
                }
            }
        }
    }
}

/// A lit room of the Ascmearc (its campaign's types may stand only on its levels) with a footpad
/// and three of the criminals, the player shut away in a closet of their own.
fn den() -> World {
    scene("#########\n#W.O.H.f#\n#########\n#@#######")
        .legend('W', "creature = \"wystan\"")
        .legend('O', "creature = \"osrick\"")
        .legend('H', "creature = \"herrick\"")
        .legend('f', "creature = \"footpad\"")
        .in_campaign("ascmearc")
        .world()
}

#[test]
fn the_criminals_items_work_for_them() {
    let mut w = den();
    let content = w.content().clone();
    // Placed without a kit, he rolls his gear: Brother Osrick sees in the dark through the Bedes.
    let osrick = &w.state.actors[&first_of(&w, "osrick")];
    let def = content.creature(osrick.creature);
    let base = &content.vision_profiles()[def.vision];
    assert_eq!(base.darkvision, 0, "his own eyes are a man's");
    assert!(osrick.eyes(&content, base).darkvision > 0, "the Bedes'");
    // The Turncoat wards Sergeant Herrick off fear, which takes a footpad.
    for (id, frightened) in [("herrick", None), ("footpad", Some(1))] {
        let outlaw = first_of(&w, id);
        afflict(&mut w, outlaw, "frightened", 1);
        assert_eq!(severity(&w, outlaw, "frightened"), frightened, "{id}");
    }
}

#[test]
fn named_monsters_go_by_their_proper_names() {
    use crate::content::{the, the_start};
    for name in ["Mother Sallow", "Black Wystan"] {
        assert_eq!([the(name), the_start(name)], [name, name]);
    }
    assert_eq!(the("footpad"), "the footpad");
    assert_eq!(the_start("footpad archer"), "The footpad archer");
    let w = den();
    let called = |id: &str| w.called(&w.state.actors[&first_of(&w, id)]);
    assert_eq!(called("wystan"), "Black Wystan");
    assert_eq!(called("footpad"), "the footpad");
}
