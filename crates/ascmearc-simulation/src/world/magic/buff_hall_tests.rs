//! What a run gives its caster and its creatures from the start (a scenario's `spells`, a legend's
//! `status`), what the glow of a spell is drawn from in perception, and that it sheds no light.

use crate::test_support::{Scene, act, actor_at, scene, severity, spell_id};
use crate::world::turn::light_tests::check_creature_sight;
use crate::world::*;

/// Where the marked rat stands, in line with the player.
const MARKED: (i32, i32) = (6, 1);

/// A hall lit by white `ambient` light alone: the player knows three spells, and a peaceful rat
/// has a buff and a hex (a rat: it carries no torch).
fn hall(ambient: u8) -> Scene {
    scene("######################\n#@....k..............#\n######################")
        .level(&format!("ambient = [{ambient}, {ambient}, {ambient}, 0]"))
        .legend(
            'k',
            "creature = \"rat\", faction = \"peaceful\", status = [\"barkskin\", \"ill_wished\"]",
        )
        .start(
            "mana = 300\nspells = [\"blessing\", \"sleep\", \"light\"]\n\
             stats = { intelligence = 24, willpower = 24, presence = 24 }",
        )
        .without_miscasts()
}

fn marked(w: &World) -> ActorId {
    actor_at(w, MARKED.0, MARKED.1)
}

#[test]
fn a_chosen_character_knows_the_scenarios_spells_too() {
    let w = hall(255).character("human,warrior").world();
    let me = w.state.player();
    assert!(me.knows_spell(&w.content, spell_id("sleep")));
    assert!(!me.knows_spell(&w.content, spell_id("haste")), "no other");
}

#[test]
fn a_creature_starts_with_its_legends_statuses_and_the_player_sees_them() {
    let w = hall(255).world();
    let rat = marked(&w);
    let seen: Vec<StatusId> = w.perception().effects_of(rat).collect();
    assert_eq!(seen.len(), 2);
    for status in ["barkskin", "ill_wished"] {
        assert_eq!(severity(&w, rat, status), Some(1), "{status}");
        assert!(seen.contains(&w.content.status_id(status).expect(status)));
    }
}

#[test]
fn a_buffed_creature_in_the_dark_sheds_no_light() {
    // Lit, the cell is seen; in the dark it is out of any darkvision's reach.
    for (ambient, seen) in [(255, true), (0, false)] {
        let mut w = hall(ambient).world();
        let rat = marked(&w);
        assert!(severity(&w, rat, "barkskin").is_some());
        let at = Pos::new(MARKED.0 + 12, MARKED.1);
        w.state.actors.get_mut(&rat).expect("there").pos = at;
        *w.perception = w.computed_perception();
        let view = w.perception();
        assert_eq!(
            (view.actor_at(at).is_some(), view.is_visible(at)),
            (seen, seen),
            "ambient {ambient}"
        );
        assert!(view.light_sources().is_empty());
        check_creature_sight(&w).expect("creature sight agrees");
    }
}

#[test]
fn a_cast_buff_or_hex_lights_nothing_and_light_does() {
    let mut w = hall(255).world();
    let lights = |w: &World| w.perception().light_sources().len();
    let (before, rat, player) = (lights(&w), marked(&w), w.player_id());
    act(&mut w, "use:blessing");
    assert!(severity(&w, player, "blessed").is_some(), "cast");
    act(&mut w, &format!("use:sleep:{},{}", MARKED.0, MARKED.1));
    assert!(severity(&w, rat, "drowsy").is_some(), "cast");
    assert_eq!(lights(&w), before);
    act(&mut w, "use:light");
    assert_eq!(lights(&w), before + 1);
}
