//! Races' gifts and flaws in the world: a race's natural armour
//! adds to what the player wears, and so do its resistances; strong light dazzles light-blind
//! eyes; a disease bonus wins disease checks; a stomach for rotten food eats it unharmed; an
//! eye for traps notices them in passing.

use crate::combat::Category;
use crate::test_support::{CONTENT, Scene, draws, run, scene};
use crate::world::test_actors::creature_at;
use crate::world::*;

/// Test races beside the built-in ones, each with one gift.
const RACES: &str = r##"

[[race]]
id = "scaled"
name = "Scaled"
description = "Scaly."
vision = "normal"
age = [20, 30]
faith = "mynster"
natural = { protection = 1, defence = 2, name = "scales" }

[[race]]
id = "hardy"
name = "Hardy"
description = "Hard to poison."
vision = "normal"
age = [20, 30]
faith = "mynster"
resist = { poison = 50 }

[[race]]
id = "blind"
name = "Light-blind"
description = "Dazzled by strong light."
vision = "normal"
age = [20, 30]
faith = "mynster"
light_blind = { glare = 200, sight = 3, to_hit = -2 }

[[race]]
id = "gutsy"
name = "Gutsy"
description = "Shrugs diseases off."
vision = "normal"
age = [20, 30]
faith = "mynster"
disease_check = 10

[[race]]
id = "scavenger"
name = "Scavenger"
description = "Eats anything."
vision = "normal"
age = [20, 30]
faith = "mynster"
eats_rotten = true

[[race]]
id = "trapwise"
name = "Trapwise"
description = "Notices traps."
vision = "normal"
age = [20, 30]
faith = "mynster"
passive_search = "traps"
"##;

/// A dim corridor (ambient 60, enough for normal eyes) with a brazier at its east end: its light
/// reaches 200 within about five cells of it.
const CORRIDOR: &str = "\
###############
#@...........B#
###############
";

/// A lit room: the player on a loaf of bread (it keeps five days), and nothing else.
const ROOM: &str = "\
#######
#.....#
#..@..#
#.....#
#######
";

/// `map` beside the test races, who start as humans do: the raced rows (the wizard's; the
/// bard's) name every race.
fn raced(map: &str) -> Scene {
    let ids: Vec<String> = (RACES.lines())
        .filter_map(|l| l.strip_prefix("id = "))
        .map(|id| format!(", {id}"))
        .collect();
    let human = format!("races = [\"human\"{}", ids.concat());
    let raced = scene(map.trim_end()).edit("classes", "races = [\"human\"", &human);
    let races = crate::content::ContentFiles::builtin().table_text("races") + RACES;
    raced.file("data/races.toml", &races).start("hp = 30")
}

fn room() -> Scene {
    raced(ROOM).legend('@', "objects = [\"bread\"]")
}

fn glare() -> Scene {
    let corridor = raced(CORRIDOR).level("ambient = [60, 60, 60, 0]");
    corridor.legend('B', "light = \"brazier\"")
}

/// A secret door west of the player, a hidden alarm trap east.
fn trap() -> Scene {
    let hall = raced("#####\n#S@a#\n#####").legend('S', "terrain = \"door_closed\", secret = 1");
    hall.legend('a', "trap = \"alarm\"")
}

/// A run in the room as a `race` warrior.
fn world(race: &str) -> World {
    world_in(room(), race)
}

/// A run of `scene` as a `race` warrior, born under no sign (so a sign's gifts leave the
/// race's rules alone).
fn world_in(scene: Scene, race: &str) -> World {
    let mut w = scene.character(&format!("{race},warrior")).seed(1).world();
    crate::test_support::born_under(&mut w, None);
    w
}

fn said(w: &World, text: &str) -> bool {
    w.messages().iter().any(|m| m.display().contains(text))
}

#[test]
fn a_races_natural_armour_adds_to_defence_and_protection() {
    let (human, scaled) = (world("human"), world("scaled"));
    let me = |w: &World| w.state.player;
    assert_eq!(human.protection_of(me(&human)).base, 0);
    assert_eq!(scaled.protection_of(me(&scaled)).base, 1);
    let natural = |w: &World| w.defence_of(me(w)).bonus(Category::Natural);
    assert_eq!((natural(&human), natural(&scaled)), (0, 2));
    // The perception shows the player the total, and a blow it soaks glances off the scales.
    assert_eq!(scaled.perception().own_protection(), 1);
    let soak = scaled.state.player().soaked_by(scaled.content());
    assert_eq!(soak, Some("scales"));
    // Without a character, the player goes by their creature type: no hide.
    let plain = room().seed(1).world();
    assert_eq!(plain.protection_of(plain.state.player).base, 0);
}

/// Beside the brazier, eleven cells from the player in the dim end: a kobold archer's eyes reach
/// them, a drow sharpshooter's, dazzled, only ten cells, and the drow fights worse. The dead drow's eyes
/// are its undeath's, and nothing dazzles them.
#[test]
fn a_creature_of_a_light_blind_people_is_dazzled_too() {
    let met = |kind: &str| {
        let mut w = world_in(glare(), "human");
        let (me, id) = (
            w.state.player,
            creature_at(&mut w, kind, Pos::new(12, 1), Vec::new()),
        );
        let profile = w.state.actors[&id].melee(&w.content);
        let worse = w.glared(id, profile.clone()).to_hit - profile.to_hit;
        (w.sight_reaches(id, me), worse)
    };
    assert_eq!(met("kobold+archer"), (true, 0));
    assert_eq!(met("drow+sharpshooter"), (false, -1));
    assert_eq!(met("drow+sharpshooter+skeleton").1, 0);
}

#[test]
fn a_races_resistances_shrink_what_the_player_takes_and_are_told_in_words() {
    let (human, hardy) = (world("human"), world("hardy"));
    let poison = CONTENT.damage_type_id("poison").expect("poison");
    let resisted = |w: &World| w.resistances_of(w.state.player).get(Some(poison));
    assert_eq!((resisted(&human), resisted(&hardy)), (0, 50));
    let harm = crate::damage::Damage {
        amount: 10,
        kind: Some(poison),
    };
    assert_eq!(
        human.resistances_of(human.state.player).meets(harm).harm,
        10
    );
    assert_eq!(hardy.resistances_of(hardy.state.player).meets(harm).harm, 5);
    let words = hardy.perception().own_resistances();
    assert_eq!(words, [(poison, crate::damage::ResistanceWord::Resistant)]);
    assert!(human.perception().own_resistances().is_empty());
}

#[test]
fn strong_light_dazzles_light_blind_eyes_cutting_sight_and_to_hit() {
    let mut w = world_in(glare(), "blind");
    let me = w.state.player;
    let far = Pos::new(1, 1);
    // In the dim end, the corridor is seen to the brazier.
    assert!(!w.perception().dazzled());
    assert!(w.perception().is_visible(Pos::new(13, 1)));
    let profile = w.state.player().melee(w.content());
    assert_eq!(w.glared(me, profile.clone()).to_hit, profile.to_hit);
    // Four cells from the brazier its light dazzles them: they see three cells, no more, and
    // fight worse; they are told, never by how much.
    run(&mut w, "move:E*8");
    assert_eq!(w.player_pos(), Pos::new(9, 1));
    assert!(w.perception().dazzled());
    assert!(said(&w, "The bright light dazzles you."));
    assert!(w.perception().is_visible(Pos::new(6, 1)), "three cells off");
    assert!(!w.perception().is_visible(Pos::new(5, 1)), "four cells off");
    assert!(!w.perception().is_visible(far));
    assert_eq!(w.glared(me, profile.clone()).to_hit, profile.to_hit - 2);
    // Back in the dim end their eyes adjust.
    run(&mut w, "move:W*6");
    assert!(!w.perception().dazzled());
    assert!(said(&w, "Your eyes adjust to the dimmer light."));
    assert!(w.perception().is_visible(Pos::new(13, 1)));
    // Other eyes are never dazzled.
    let mut human = world_in(glare(), "human");
    run(&mut human, "move:E*8");
    assert!(!human.perception().dazzled());
    assert!(human.perception().is_visible(far));
    let me = human.state.player;
    let profile = human.state.player().melee(human.content());
    assert_eq!(human.glared(me, profile.clone()).to_hit, profile.to_hit);
}

#[test]
fn a_races_disease_bonus_is_added_to_the_check_against_catching_one() {
    let fever = CONTENT.disease_id("filth_fever").expect("filth fever");
    let difficulty = CONTENT.disease(fever).difficulty;
    for (race, bonus) in [("human", 0), ("gutsy", 10)] {
        for made in [true, false] {
            let mut w = world(race);
            // Average, so the check is the die and the race's bonus.
            w.edit_player().stats = crate::stats::Stats::default();
            let me = w.state.player;
            let label = format!("disease/expose/{}", w.state.actors.key(me));
            crate::test_support::rig_check(&mut w, &label, bonus, difficulty, made);
            assert_eq!(w.expose(me, fever, None), !made, "{race}");
        }
    }
}

#[test]
fn a_stomach_for_rotten_food_eats_it_unharmed() {
    let eat = |race: &str| {
        let mut w = world(race);
        // Five days on, the bread underfoot has rotted.
        run(&mut w, "skip:120h");
        let before = w.state.player().rare().satiation.expect("hunger").nutrition;
        w.apply(&Action::Eat(crate::action::Meal::Floor(0)));
        let fed = w.state.player().rare().satiation.expect("hunger").nutrition - before;
        (w, fed)
    };
    let (scavenger, fed) = eat("scavenger");
    assert!(said(
        &scavenger,
        "The loaf of bread was rotten, but your stomach does not mind."
    ));
    assert!(!said(&scavenger, "Ugh!"));
    assert!(!said(&scavenger, "You feel sick."));
    assert!(scavenger.state.player().effects.is_empty(), "never sick");
    assert!(
        scavenger.state.player().rare().diseases.is_empty(),
        "nor diseased"
    );
    assert!(fed > 700, "it feeds, as bread does");
    let (human, _) = eat("human");
    assert!(said(&human, "Ugh! The loaf of bread was rotten."));
}

#[test]
fn an_eye_for_traps_notices_traps_in_passing_but_not_secret_doors() {
    // One check a turn for the trap beside them, none for the secret door.
    let mut w = world_in(trap(), "trapwise");
    let checked = |w: &World| draws(w) + 1;
    let once = checked(&w);
    // A turn of rest: a wait would search.
    w.rest_until(
        w.time() + crate::time::Duration::seconds(6),
        &mut Vec::new(),
    );
    assert_eq!(draws(&w), once, "one check, for the trap");
    // A warrior of a race without the eye notices neither.
    let mut human = world_in(trap(), "human");
    // Untrained, whatever their birth sign trains.
    human.edit_player().skills = Default::default();
    let before = draws(&human);
    human.rest_until(
        human.time() + crate::time::Duration::seconds(6),
        &mut Vec::new(),
    );
    assert_eq!(draws(&human), before, "no check at all");
}
