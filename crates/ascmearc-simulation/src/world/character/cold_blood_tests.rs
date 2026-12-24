//! The lizardfolk's Cold-blooded (`cold_blood.rs`, `talents/cold_blooded.toml`): speed by the
//! temperature where they stand, told in words as they cross a band; water waded at a plain
//! step's price and noise; deep water still a Swim check; and their Swim from birth.

use crate::noise::{self, Act};
use crate::temperature::Temperature;
use crate::test_support::{draws, here_mut, scene, times_said};
use crate::world::*;

const DEEP: Pos = Pos::new(6, 1);

/// A `race` warrior in a mere at 15 degrees: water, running water, shallow water, deep water.
fn world(race: &str, seed: u64) -> World {
    let mere = scene("#########\n#@.wrsd.#\n#########").level("temperature = 15");
    let mere = (mere.legend('w', "terrain = \"water\""))
        .legend('r', "terrain = \"running_water\", flow = \"E\"")
        .legend('s', "terrain = \"shallow_water\"")
        .legend('d', "terrain = \"deep_water\"");
    let you = format!("{race},warrior");
    mere.start("hp = 100").character(&you).seed(seed).world()
}

fn lizard() -> World {
    world("lizardfolk", 1)
}

fn human() -> World {
    world("human", 1)
}

/// The level's air at `c` °C.
fn set_air(w: &mut World, c: i32) {
    here_mut(w).temperature = Some(Temperature::degrees(c));
}

fn step(w: &World) -> i64 {
    w.price_of(w.state.player, ActionKind::Step)
}

fn price_onto(w: &World, terrain: &str) -> i64 {
    let id = w.content().terrain_id(terrain).expect("terrain");
    w.step_price(w.state.player, w.content().terrain(id), false)
}

fn loudness_onto(w: &World, at: Pos) -> u16 {
    let player = w.state.player();
    let burden = crate::burden::load(player, w.content()).penalty();
    noise::plain_noise(
        w.content(),
        w.state.current(),
        player,
        burden,
        Act::Step(at),
    )
    .map_or(0, |n| n.loudness)
}

#[test]
fn lizardfolk_are_cold_blooded_and_humans_are_not() {
    let held = |w: &World| (w.state.player().rare().talents.iter()).any(|t| t.id == "cold_blooded");
    assert!(held(&lizard()));
    assert!(!held(&human()));
}

/// A step's price by the air: slower in the cold, plain where it is mild, quicker in the heat,
/// a band from its first degree to its last, each by its percent; a human the same in all.
#[test]
fn a_lizardfolks_speed_follows_the_air_and_a_humans_does_not() {
    let at = |w: &World, c| {
        let mut w = w.clone();
        set_air(&mut w, c);
        step(&w)
    };
    let (l, h) = (lizard(), human());
    let plain = at(&h, 15);
    let bands = [(-20, -1), (0, 9), (10, 24), (25, 34), (35, 40)].map(|(first, last)| {
        assert_eq!((at(&h, first), at(&h, last)), (plain, plain));
        let price = at(&l, first);
        assert_eq!(at(&l, last), price, "{first} to {last} °C");
        let mut w = l.clone();
        set_air(&mut w, first);
        let (_, percent) = w.warmth_band(w.state.player).expect("a band");
        assert_eq!(price, plain * 100 / i64::from(100 + percent));
        price
    });
    assert_eq!(bands[2], plain);
    assert!(bands.is_sorted_by(|a, b| a > b), "{bands:?}");
}

/// Crossing into another band says its line, slower or quicker; staying says nothing, nor does
/// the first band, nor anything a human.
#[test]
fn crossing_a_band_is_told() {
    let mut w = lizard();
    w.apply(&Action::Wait);
    let quiet = w.messages().len();
    w.apply(&Action::Wait);
    assert_eq!(w.messages().len(), quiet, "no crossing, no line");
    for (c, line) in [
        (5, "The cold creeps into your blood; you grow sluggish."),
        (
            -3,
            "The cold sinks deep into your blood; you grow numb and slow.",
        ),
        (
            8,
            "The worst of the cold leaves your blood, but you are still sluggish.",
        ),
        (
            20,
            "Warmth returns to your blood; the sluggishness leaves you.",
        ),
        (30, "The heat quickens you."),
        (38, "The fierce heat sets your blood racing."),
        (28, "The fierce heat ebbs, but your blood is still quick."),
        (12, "The heat ebbs from your blood."),
    ] {
        set_air(&mut w, c);
        w.apply(&Action::Wait);
        assert_eq!(
            w.messages().iter().last().map(|m| m.text.as_str()),
            Some(line),
            "at {c} °C"
        );
        let told = w.messages().len();
        w.apply(&Action::Wait);
        assert_eq!(w.messages().len(), told, "told once at {c} °C");
    }
    // Loaded, the band is kept: a crossing out of it is told.
    let mut again =
        crate::save::decode(&crate::save::encode(&w), w.content.clone()).expect("loads");
    set_air(&mut again, 5);
    again.apply(&Action::Wait);
    let cold = "The cold creeps into your blood; you grow sluggish.";
    assert_eq!(times_said(&again, cold), times_said(&w, cold) + 1);

    let mut h = human();
    h.apply(&Action::Wait);
    let before = h.messages().len();
    for c in [-10, 40] {
        set_air(&mut h, c);
        h.apply(&Action::Wait);
    }
    assert_eq!(h.messages().len(), before);
    assert_eq!(h.state.blood_band, None);
}

/// Still and running water and the shallows cost a lizardfolk a plain step and are as loud as
/// dry floor; a human pays the wading price and splashes.
#[test]
fn lizardfolk_wade_as_they_walk_and_quietly() {
    let (l, h) = (lizard(), human());
    let floor = Pos::new(2, 1);
    let (dry_l, dry_h) = (loudness_onto(&l, floor), loudness_onto(&h, floor));
    assert!(dry_l > 0);
    for (terrain, at) in [
        ("water", Pos::new(3, 1)),
        ("running_water", Pos::new(4, 1)),
        ("shallow_water", Pos::new(5, 1)),
    ] {
        assert_eq!(price_onto(&l, terrain), 6000, "a lizardfolk into {terrain}");
        assert!(price_onto(&h, terrain) > 6000, "a human into {terrain}");
        assert_eq!(loudness_onto(&l, at), dry_l, "a lizardfolk in {terrain}");
        assert_eq!(loudness_onto(&h, at), dry_h * 2, "a human in {terrain}");
    }
}

/// Deep water is no wading: a lizardfolk pays more than a step there, and every turn in it is a
/// Swim check, as for anyone.
#[test]
fn deep_water_is_still_a_swim_check() {
    let mut w = lizard();
    assert!(price_onto(&w, "deep_water") > 6000);
    w.player_mut().pos = DEEP;
    w.perceive(&mut Vec::new());
    for _ in 0..5 {
        let expected = draws(&w) + 1;
        w.apply(&Action::Wait);
        assert_eq!(draws(&w), expected, "a turn in deep water is a check");
    }
}
