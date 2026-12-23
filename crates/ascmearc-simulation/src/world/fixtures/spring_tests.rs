//! Healing springs (the design's §9.10; `world/fixtures/drink.rs`): Drink is
//! listed only beside a spring, a drink takes ten seconds, a broken one gives nothing, each
//! outcome's hook, the shares of the draw, and a spring running dry.

use crate::ability::Ability;
use crate::content::{Amount, OutcomeDef, OutcomeKind, OutcomeTable};
use crate::test_support::{peek, refused, refused_files, scene, times_said};
use crate::world::*;

/// A room with a spring at (5, 2), the player beside it at (4, 3), and at `k` a kobold (also
/// beside it), when asked for.
const ROOM: &str = "\
###########
#.........#
#....S....#
#...@k....#
#.........#
#.........#
###########
";

/// The spring.
const SPRING: Pos = Pos::new(5, 2);

/// The built-in content with [`ROOM`], a spring room; the kobold only with `kobold`.
fn world(kobold: bool) -> World {
    let k = if kobold {
        "creature = \"kobold\""
    } else {
        "terrain = \"floor\""
    };
    let mut w = scene(ROOM)
        .level("ambient = [120, 120, 120, 0]\n[[room]]\neffect = \"spring\"\narea = [0, 0, 10, 6]")
        .legend('S', "terrain = \"spring\"")
        .legend('k', k)
        .start("character = { race = \"human\", class = \"priest\" }")
        .world();
    // Everyone starts faithless; a prayer here is the Mynster's.
    crate::test_support::profess(&mut w, "mynster");
    w
}

fn table(w: &World) -> OutcomeTable {
    (w.content.outcomes().get("spring"))
        .expect("the spring's table")
        .clone()
}

fn outcome(w: &World, id: &str) -> OutcomeDef {
    let table = table(w);
    (table.outcomes.iter())
        .find(|o| o.id == id)
        .expect(id)
        .clone()
}

fn befall(w: &mut World, id: &str) {
    let outcome = outcome(w, id);
    w.befall(&outcome, SPRING, &mut Vec::new());
}

fn here(w: &World) -> Vec<Ability> {
    (w.perception().abilities().into_iter())
        .map(|a| a.ability)
        .filter(|a| a.source() == crate::ability::Source::Place)
        .collect()
}

#[test]
fn drink_is_listed_only_beside_a_spring() {
    let mut w = world(false);
    assert_eq!(here(&w), vec![Ability::Drink]);
    assert!(Ability::every(&w.content).contains(&Ability::Drink));
    w.apply(&Action::Move(Dir::S));
    assert!(here(&w).is_empty(), "two cells away");
    let before = w.state.time;
    w.apply(&Action::Drink);
    assert!(times_said(&w, "There is no spring here to drink from.") > 0);
    assert_eq!(w.state.time, before, "refused, no time");
    // Pray at a spring is the prayer, no altar's: unhurt, nothing to pray for.
    w.apply(&Action::Move(Dir::N));
    w.apply(&Action::Pray);
    assert!(times_said(&w, "You have nothing to pray for.") > 0);
}

#[test]
fn a_drink_takes_ten_seconds_and_a_broken_one_gives_nothing() {
    let mut w = world(false);
    let start = w.state.time;
    w.apply(&Action::Drink);
    assert_eq!(w.state.time.since(start).as_seconds(), 10);
    assert!(times_said(&w, "You cup your hands and drink from the spring.") > 0);
    let lines: Vec<String> = (table(&w).outcomes.iter())
        .flat_map(|o| o.messages.clone())
        .collect();
    assert!(
        lines.iter().any(|l| times_said(&w, l) > 0),
        "an outcome's line"
    );
    // Broken by the kobold beside the player, who attacks.
    let mut w = world(true);
    let start = w.state.time;
    w.apply(&Action::Drink);
    assert!(times_said(&w, "You stop drinking.") > 0);
    assert!(w.state.time.since(start).as_seconds() < 10);
    assert!(!lines.iter().any(|l| times_said(&w, l) > 0), "no outcome");
}

#[test]
fn refreshed_heals_but_never_past_the_maximum() {
    let max = world(false).state.player().max_hp();
    for hp in [1, max] {
        let mut w = world(false);
        w.player_mut().hp = hp;
        let heal = match outcome(&w, "refreshed").effect.heal {
            Some(Amount::Dice(dice)) => dice.roll(&mut peek(&w, "outcome/restore_hp/player")),
            other => panic!("a roll: {other:?}"),
        };
        befall(&mut w, "refreshed");
        assert_eq!(w.state.player().hp, (hp + heal).min(max), "from {hp}");
        assert!(times_said(&w, "The water is cold and good.") > 0);
    }
}

#[test]
fn clear_headed_gives_half_the_mana_but_never_past_the_maximum() {
    let mut w = world(false);
    let max = w.state.player().max_mana();
    assert!(max >= 2, "a priest has mana");
    w.player_mut().mana = 0;
    befall(&mut w, "clear_headed");
    assert_eq!(w.state.player().mana, max / 2);
    assert!(times_said(&w, "Your head clears.") > 0);
    befall(&mut w, "clear_headed");
    befall(&mut w, "clear_headed");
    assert_eq!(w.state.player().mana, max);
}

#[test]
fn fouled_gives_marsh_ague_which_a_prayer_cures() {
    let mut w = world(false);
    let ague = w.content.disease_id("marsh_ague").expect("marsh ague");
    befall(&mut w, "fouled");
    assert!(w.state.player().rare().diseases.has(ague));
    assert!(times_said(&w, "The water tastes foul.") > 0);
    let means = &w.content.disease(ague).cured_by;
    assert!(means.iter().any(|m| m == "prayer"), "{means:?}");
}

#[test]
fn water_that_tastes_of_stone_does_nothing() {
    let mut w = world(false);
    let before = w.state.player().clone();
    befall(&mut w, "stone");
    assert!(times_said(&w, "It tastes of stone.") > 0);
    assert_eq!(w.state.player(), &before);
}

#[test]
fn the_kind_is_drawn_by_the_springs_kind_weights() {
    // Each kind's band of the kind draw's `below(total)` (`Rng::weighted` over boon, nothing,
    // bane): its first and its last index draw it.
    let fresh = world(false);
    let table = table(&fresh);
    let total: u32 = table.kinds.iter().sum();
    let mut at = 0;
    for kind in OutcomeKind::ALL {
        let weight = table.weight(kind);
        for drawn in [at, at + weight.max(1) - 1]
            .into_iter()
            .filter(|_| weight > 0)
        {
            let mut w = fresh.clone();
            crate::test_support::rig(&mut w, "outcome/kind/player", |r| r.below(total) == drawn);
            let o = w.draw_outcome(&table, table.kinds).expect("an outcome");
            assert_eq!(o.kind, kind, "{kind:?} at {drawn}");
        }
        at += weight;
    }
}

/// The player drinks, the answer rigged to be of the kind "nothing" and the spring's
/// exhaustion draw to `drawn`.
fn drink_drawing(w: &mut World, drawn: u32) {
    let table = table(w);
    let nothing = table.kinds[..OutcomeKind::Nothing as usize]
        .iter()
        .sum::<u32>();
    let total: u32 = table.kinds.iter().sum();
    let end = w.state.time.seconds() + u64::from(table.seconds);
    let exhaust = format!("drink/exhaust/{},{}", SPRING.x, SPRING.y);
    crate::test_support::rig_all_at(
        w,
        end,
        ["outcome/kind/player", &exhaust],
        |[mut k, mut e]| k.below(total) == nothing && e.below(100) == drawn,
    );
    w.apply(&Action::Drink);
}

#[test]
fn a_drink_runs_the_spring_dry_on_a_draw_under_its_exhaust() {
    let mut w = world(false);
    let exhaust = u32::from(table(&w).exhaust);
    drink_drawing(&mut w, exhaust);
    assert_eq!(
        here(&w),
        vec![Ability::Drink],
        "at the exhaust, it flows on"
    );
    drink_drawing(&mut w, exhaust - 1);
    assert_eq!(w.state.current().terrain_at(SPRING), table(&w).spent);
    assert!(
        times_said(
            &w,
            "The water sinks into the stone, and the basin runs dry."
        ) > 0
    );
    assert!(here(&w).is_empty());
}

#[test]
fn a_changed_spring_loses_the_light_placed_on_it() {
    let lamplit = || {
        (scene(ROOM).legend('S', "terrain = \"spring\", light = \"lamp\""))
            .legend('k', "terrain = \"floor\"")
            .world()
    };
    let unlit = |w: &World, how: &str| {
        assert_eq!(w.state.current().terrain_at(SPRING), table(w).spent);
        let loaded = World::from_state(w.content.clone(), w.state().clone()).expect("loaded");
        let light = |w: &World| w.perception().light(SPRING).map(|l| l.rgb);
        assert_eq!(light(w), light(&loaded), "{how}");
    };
    let mut w = lamplit();
    let exhaust = u32::from(table(&w).exhaust);
    drink_drawing(&mut w, exhaust - 1);
    unlit(&w, "run dry");
    // What an outcome's `becomes` makes of it.
    let mut w = lamplit();
    let mut changed = outcome(&w, "stone");
    changed.effect.becomes = table(&w).spent;
    w.befall(&changed, SPRING, &mut Vec::new());
    w.apply(&Action::Wait);
    unlit(&w, "an outcome's change");
}

#[test]
fn a_bad_spring_is_refused() {
    let sniffles = "seconds = 10\nkinds = { bane = 1 }\nexhaust = 0\n[[outcome]]\n\
                    kind = \"bane\"\ntier = \"minor\"\nid = \"x\"\nweight = 1\n\
                    message = \"X.\"\neffect = { catch = \"the_sniffles\" }\n";
    refused_files(&[("data/outcomes/bad.toml", sniffles, "unknown disease")]);
    // `offers` names one thing, not two.
    let drink = "offers = { drink = \"spring\" }";
    let both = "offers = { drink = \"spring\", pray = \"dead_altar\" }";
    refused(&[("room_effects", drink, both, "names one thing")]);
}
