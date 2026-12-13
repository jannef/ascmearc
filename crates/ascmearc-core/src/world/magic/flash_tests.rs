//! A spell's flash (`world/magic/flash.rs`): a lightning bolt cast in a dark hall lights its path
//! and its caster for that turn and not the next; walls block it; a creature beside it is seen,
//! the caster is seen by a creature; light-blind eyes are dazzled; a save keeps it; an action
//! that takes no time keeps it too; its bounce light is any light's in the rules, and the
//! perception says which part of the base light it is, for the client to fade.

use crate::action::Action;
use crate::character::CharacterSpec;
use crate::content::ContentFiles;
use crate::light::Light;
use crate::perception::Perception;
use crate::sight;
use crate::stats::{PerStat, Stats};
use crate::test_support::run;
use crate::world::*;
use std::collections::BTreeMap;

/// A dark hall (no light at all), the player at (2, 3), a deer (plain eyes, no light of its own)
/// at (8, 2), and a sealed strip of floor below the wall at y 4.
const HALL: &str = "name = \"Hall\"\nambient = [0, 0, 0, 0]\nmap = '''\n\
    ####################\n#..................#\n#.......d..........#\n\
    #.@................#\n####################\n#..................#\n\
    ####################\n'''\n\
    [legend]\n\"@\" = { terrain = \"floor\", spawn = \"player\" }\n\
    \"d\" = { terrain = \"floor\", creature = \"deer\" }\n";

fn files() -> ContentFiles {
    let mut files = super::caster_tests::files();
    files.insert("levels/hall.toml", HALL);
    files.insert(
        "scenarios/hall.toml",
        "name = \"Hall\"\nstart_level = \"hall\"\n",
    );
    files
}

/// A `race` wizard in the dark hall who knows Lightning bolt and Ray of frost.
fn hall(race: &str) -> World {
    let content = Arc::new(Content::load(&files()).expect("content"));
    let spec: CharacterSpec = format!("{race},female,wizard")
        .parse()
        .expect("a character");
    // Creation's picks (a human's three: Versatile adds one).
    let mut picks = vec!["keen_ears".into(), "lean".into(), "pious".into()];
    picks.truncate(if race == "human" { 3 } else { 2 });
    let spec = spec.with_talents(picks);
    let w =
        World::start_run(content.clone(), "hall", Some(1), Some(&spec), None, true).expect("world");
    let mut state = w.state().clone();
    state.character.as_mut().expect("a character").sign = None;
    let mut w = World::from_state(content, state).expect("restores");
    w.edit_player().stats = Stats::new(PerStat::splat(10), PerStat::splat(40));
    for spell in ["lightning_bolt", "ray_of_frost"] {
        let id = w.content.spell_id(spell).expect("a spell");
        w.player_mut()
            .spells
            .insert(id, crate::skills::Trained::at(10));
    }
    w.edit_player().mana_base = 400;
    w.player_mut().mana = 400;
    w
}

/// The player casts `spell` at `at`.
fn cast(w: &mut World, spell: &str, at: Pos) {
    w.apply(&Action::Cast(spell.into(), Some(at)));
}

fn deer(w: &World) -> ActorId {
    let deer = w.content.creature_id("deer").expect("deer");
    (w.state.actors.values())
        .find(|a| a.creature == deer)
        .expect("the deer")
        .id
}

/// The light a plain eye finds on `p`.
fn light(w: &mut World, p: Pos) -> u16 {
    let World {
        state,
        content,
        lights,
        ..
    } = w;
    let normal = content.vision_index("normal").unwrap_or(0);
    let eye = &content.vision_profiles()[normal];
    sight::light(state, content, lights, p, eye, true).brightness()
}

#[test]
fn a_bolt_lights_its_path_for_that_turn_and_not_the_next() {
    let mut w = hall("human");
    let far = Pos::new(9, 3);
    assert!(!w.perception().is_visible(far), "the hall is dark");
    let here = w.player_pos();
    assert_eq!(light(&mut w, here), 0, "the wizard carries no light");
    cast(&mut w, "lightning_bolt", Pos::new(10, 3));
    assert!(w.perception().is_visible(far), "the bolt's path is lit");
    assert!(
        w.perception().is_visible(Pos::new(9, 1)),
        "two cells off too"
    );
    assert!(
        !w.perception().is_visible(Pos::new(15, 3)),
        "past its end and radius it is dark"
    );
    let memory = w.state.current().terrain.remembered(far);
    assert!(memory.is_some(), "what it showed is remembered");
    run(&mut w, "wait");
    assert!(w.state.current().flashes.is_empty());
    assert!(
        !w.perception().is_visible(far),
        "the next action is in the dark"
    );
}

#[test]
fn walls_block_a_flash_as_any_light() {
    let mut w = hall("human");
    cast(&mut w, "lightning_bolt", Pos::new(10, 3));
    assert!(light(&mut w, Pos::new(6, 2)) > 0);
    // The strip below the wall is within the flash's reach of the path, behind the wall.
    assert_eq!(light(&mut w, Pos::new(6, 5)), 0);
}

#[test]
fn a_creature_in_the_dark_beside_the_path_is_seen_and_the_caster_is_lit() {
    let mut w = hall("human");
    let deer = deer(&w);
    let me = w.state.player;
    assert!(!w.perception().actors().iter().any(|a| a.id == deer));
    assert!(
        !w.sees_now(deer, me),
        "the deer does not see the wizard in the dark"
    );
    cast(&mut w, "lightning_bolt", Pos::new(10, 3));
    // It may have bolted, but not out of the flash in one turn.
    assert!(
        w.perception().actors().iter().any(|a| a.id == deer),
        "the flash shows the deer"
    );
    let here = w.player_pos();
    assert!(light(&mut w, here) >= 40, "the caster's cell is lit");
    assert!(w.sees_now(deer, me), "and the deer sees them by it");
}

#[test]
fn a_type_without_a_flash_lights_nothing() {
    let mut w = hall("human");
    cast(&mut w, "ray_of_frost", Pos::new(10, 3));
    assert!(w.state.current().flashes.is_empty());
    assert!(!w.perception().is_visible(Pos::new(9, 3)));
}

#[test]
fn a_flash_on_their_own_cell_dazzles_light_blind_eyes() {
    let mut w = hall("drow");
    assert!(!w.perception().dazzled());
    cast(&mut w, "lightning_bolt", Pos::new(10, 3));
    assert!(w.perception().dazzled(), "the flash dazzles a drow");
    run(&mut w, "wait");
    assert!(!w.perception().dazzled(), "and is gone the next turn");
}

#[test]
fn a_save_keeps_the_flash_and_an_action_that_takes_no_time_does_too() {
    let mut w = hall("human");
    cast(&mut w, "lightning_bolt", Pos::new(10, 3));
    let far = Pos::new(9, 3);
    let state = w.state().clone();
    let text = serde_json::to_string(&state).expect("saves");
    let state: WorldState = serde_json::from_str(&text).expect("loads");
    let mut loaded = World::from_state(w.content.clone(), state).expect("restores");
    assert!(
        loaded.perception().is_visible(far),
        "a load perceives the flash"
    );
    // The dev action shows an effect and takes no time: no action of the turn's.
    run(&mut loaded, "effect:lightning_bolt@2,3>5,3");
    assert!(loaded.perception().is_visible(far));
    run(&mut loaded, "wait");
    assert!(!loaded.perception().is_visible(far));
}

/// A long action of up to ten turns of waiting in the hall whose third turn ends with a lightning
/// flash on `at` (as if someone cast there): how it ended, after how many turns, and whether the
/// player remembers the cell (the flash was perceived).
fn flash_while_waiting(at: Pos) -> (crate::world::turn::rest::Ended, u8, bool) {
    let mut w = hall("human");
    let kind = w.content.damage_type_id("electricity");
    let wait = w.price_of(w.state.player, crate::content::ActionKind::Wait);
    let done = std::cell::Cell::new(0u8);
    let ended = w.keep_at(
        &mut Vec::new(),
        |_| done.get() < 10,
        |w, _| {
            done.set(done.get() + 1);
            if done.get() == 3 {
                w.flash(kind, at, &[]);
            }
            wait
        },
    );
    let remembered = w.state.current().terrain.remembered(at);
    (ended, done.get(), remembered.is_some())
}

#[test]
fn a_flash_seen_close_stops_a_long_action_on_its_turn_and_one_unseen_or_far_does_not() {
    use crate::world::turn::rest::Ended;
    // Four cells off, in the player's line of sight: it stops on that turn, the flash perceived.
    assert_eq!(flash_while_waiting(Pos::new(6, 3)), (Ended::Said, 3, true));
    // Behind the wall: it goes on.
    assert_eq!(
        flash_while_waiting(Pos::new(6, 5)),
        (Ended::Done, 10, false)
    );
    // Seven cells off, past `stop_within`: perceived on its turn (remembered), and it goes on,
    // as for a fight seen far off.
    assert_eq!(flash_while_waiting(Pos::new(9, 3)), (Ended::Done, 10, true));
}

#[test]
fn a_long_action_that_runs_no_turn_keeps_the_flash() {
    let mut w = hall("human");
    cast(&mut w, "lightning_bolt", Pos::new(10, 3));
    let far = Pos::new(9, 3);
    w.apply(&Action::Search(0));
    assert!(!w.state.current().flashes.is_empty());
    assert!(w.perception().is_visible(far));
    w.apply(&Action::Search(2));
    assert!(w.state.current().flashes.is_empty());
    assert!(
        !w.perception().is_visible(far),
        "two turns of searching pass it"
    );
}

/// Every eye's light on every cell of the level, as the rules read it.
fn rules_light(w: &mut World) -> Vec<(String, Pos, Light)> {
    let World {
        state,
        content,
        lights,
        ..
    } = w;
    let level = state.current();
    let (width, height) = (level.width(), level.height());
    let mut found = Vec::new();
    for eye in content.vision_profiles() {
        for y in 0..height {
            for x in 0..width {
                let p = Pos::new(x, y);
                let light = sight::light(state, content, lights, p, eye, true);
                found.push((eye.id.clone(), p, light));
            }
        }
    }
    found
}

/// The perception once more, with or without the flash bounce, and every eye's light on every
/// cell as the rules read it with the switch the same way.
fn perceive_with_layer(w: &mut World, layer: bool) -> (Perception, Vec<(String, Pos, Light)>) {
    crate::perception::FLASH_LAYER.with(|l| l.set(layer));
    w.perceive(&mut Vec::new());
    let rules = rules_light(w);
    crate::perception::FLASH_LAYER.with(|l| l.set(true));
    ((*w.perception).clone(), rules)
}

/// How many times perceiving once more finds the base light without the flashes' bounce.
fn steady_passes(w: &mut World) -> u32 {
    let passes = || crate::perception::STEADY_PASSES.with(std::cell::Cell::get);
    let before = passes();
    w.perceive(&mut Vec::new());
    passes() - before
}

#[test]
fn a_flash_bounces_in_the_rules_and_the_perception_marks_its_bounce_for_the_client() {
    // An elf (low-light eyes) bolts north along the hall's west end: the cells three off the path
    // are lit only by the flash's bounce, yet enough for her eyes (regression guard: a flash left
    // out of the bounce would hide them).
    let mut w = hall("elf");
    cast(&mut w, "lightning_bolt", Pos::new(2, 1));
    let low = w.content.vision_index("low_light").expect("low-light eyes");
    let eye = w.content.vision_profiles()[low].clone();
    let layer: BTreeMap<Pos, Light> = w.perception().flash_bounce().iter().copied().collect();
    for p in [Pos::new(5, 1), Pos::new(5, 2), Pos::new(5, 3)] {
        assert!(
            w.perception().is_visible(p),
            "{p:?} is seen by the flash's bounce"
        );
        let bounce = layer.get(&p).copied().expect("the flash bounce is marked");
        let World {
            state,
            content,
            lights,
            ..
        } = &mut w;
        let found = sight::light(state, content, lights, p, &eye, true);
        assert!(
            eye.lit_enough(found),
            "{p:?} is lit enough for low-light eyes"
        );
        assert!(
            !eye.lit_enough(found.saturating_sub(bounce)),
            "{p:?} only by the bounce"
        );
    }
    assert_eq!(
        steady_passes(&mut w),
        1,
        "a seen flash's bounce is found apart"
    );

    // The flash bounce changes nothing the rules read: the perception without it is the same
    // (but for the layer), and so is every eye's light on every cell.
    let (without, rules_without) = perceive_with_layer(&mut w, false);
    let (with, rules_with) = perceive_with_layer(&mut w, true);
    let (with, layer) = with.take_flash_bounce();
    let (without, none) = without.take_flash_bounce();
    assert!(!layer.is_empty());
    assert!(none.is_empty());
    assert_eq!(with, without);
    assert_eq!(rules_with, rules_without);

    // The next action is in the dark: no flash, no flash bounce.
    run(&mut w, "wait");
    assert!(w.perception().flash_bounce().is_empty());
}

#[test]
fn a_flash_out_of_sight_marks_no_flash_bounce() {
    // A flash along the sealed strip behind the wall: within bounce reach of the hall in view,
    // but it lights no cell the player sees.
    let mut w = hall("elf");
    let kind = w.content.damage_type_id("electricity");
    let strip: Vec<Pos> = (3..10).map(|x| Pos::new(x, 5)).collect();
    w.flash(kind, Pos::new(2, 5), &strip);
    assert!(!w.state.current().flashes.is_empty());
    assert_eq!(
        steady_passes(&mut w),
        0,
        "no second pass for an unseen flash"
    );
    assert!(w.perception().flash_bounce().is_empty());
}
