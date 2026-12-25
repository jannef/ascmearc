//! Stiffening and the statues of the stoned (`statue.rs`; the status's `stages` and
//! `kills_at_max` in `status.rs`): three warnings and then death, a creature's statue holding
//! what it carried (laid, solid, seen past, dug, kicked, broken), the scroll of restoration and
//! the Heal skill ending it, and the basilisk's gaze that gives it.

use crate::stats::Stat;
use crate::test_support::{
    Scene, Wanted, first_of, gives, rig, rig_each, run, scene, texts, times_said, trained,
};
use crate::world::*;

// A lit hall: the player by a pick-axe and a scroll of restoration, a kobold east of them on a
// dagger, a deer far off, and a basilisk behind the wall (B) for the gaze.
const HALL: &str = "
############
#.@k.......#
#..........#
#..........#
############
";

fn stone_hall(scenario: &str) -> Scene {
    scene(HALL)
        .legend('@', "objects = [\"pick_axe\", \"scroll_of_restoration\"]")
        .legend('k', "creature = \"kobold\", objects = [\"dagger\"]")
        .start(scenario)
}

fn world(scenario: &str) -> World {
    stone_hall(scenario).world()
}

fn stiffening(w: &World) -> StatusId {
    w.content().status_id("stiffening").expect("stiffening")
}

fn severity(w: &World, id: ActorId) -> Option<u16> {
    crate::test_support::severity(w, id, "stiffening")
}

fn terrain_at(w: &World, p: Pos) -> String {
    let (level, _) = w.ground_truth();
    w.content()
        .terrain(level.terrain_at(p).expect("in bounds"))
        .id
        .clone()
}

fn pile_at(w: &World, p: Pos) -> Vec<String> {
    let (level, _) = w.ground_truth();
    (level.objects_at(p).iter())
        .map(|s| w.content().object(s.object).id.clone())
        .collect()
}

/// The kobold, stoned by the player: its cell.
fn stone_the_kobold(w: &mut World) -> Pos {
    let (player, id, s) = (w.state.player, first_of(w, "kobold"), stiffening(w));
    let at = w.state.actors[&id].pos;
    for degree in 1..=3 {
        w.afflict(id, s, 1, Some(player), &mut Vec::new());
        assert_eq!(severity(w, id), Some(degree), "a degree each, alive");
    }
    w.afflict(id, s, 1, Some(player), &mut Vec::new());
    assert!(!w.state.actors.contains_key(&id), "the fourth is stone");
    at
}

#[test]
fn three_warnings_then_stone_and_the_death_screen_says_so() {
    let mut w = world("");
    let player = w.state.player;
    for line in [
        "Your limbs stiffen.",
        "Your skin greys and hardens.",
        "You can barely move.",
    ] {
        run(&mut w, "afflict:stiffening");
        assert_eq!(times_said(&w, line), 1, "{:?}", texts(&w));
    }
    assert_eq!(severity(&w, player), Some(3));
    assert!(w.state.death.is_none());
    // Slow and clumsy from the second degree.
    let me = w.state.player();
    assert!(me.effects.slow(w.content(), 6000) > 6000);
    run(&mut w, "afflict:stiffening");
    let death = w.state.death.as_ref().expect("stone");
    let of = death.of.expect("of a status");
    assert_eq!(of, stiffening(&w));
    assert_eq!(
        w.content().status(of).death.as_deref(),
        Some("Turned to stone")
    );
}

#[test]
fn a_stoned_creature_is_a_statue_holding_what_it_carried() {
    let mut w = world("");
    let at = stone_the_kobold(&mut w);
    assert_eq!(terrain_at(&w, at), "petrified");
    let (level, _) = w.ground_truth();
    let statue = &level.statues()[&at];
    assert_eq!(w.content().creature(statue.of).id, "kobold");
    let held: Vec<&str> = (statue.holds.iter())
        .map(|s| w.content().object(s.object).id.as_str())
        .collect();
    assert!(held.contains(&"dagger"), "the pile it stood on: {held:?}");
    assert!(
        pile_at(&w, at).is_empty(),
        "no corpse, no pile: {:?}",
        pile_at(&w, at)
    );
    // Solid but seen past, and seen for what it was, never what it holds.
    assert!(!level.is_walkable(w.content(), at));
    let view = w.perception();
    assert_eq!(view.statue_at(at), Some(statue.of));
    assert!(view.is_visible(at.step(Dir::E)), "seen past");
    let truth = crate::dump::layer_rows(&w, crate::dump::Layer::Truth).join("\n");
    assert!(
        truth.contains(&format!(
            "statue (kobold) at {at}: holds {}",
            match statue.holds.len() {
                1 => "1 stack".to_string(),
                n => format!("{n} stacks"),
            }
        )),
        "{truth}"
    );
    // A step into it is refused.
    let from = w.player_pos();
    run(&mut w, "move:E");
    assert_eq!(w.player_pos(), from);
}

#[test]
fn a_statue_is_dug_through_and_falls_to_rubble_and_what_it_held() {
    let mut w = world("stats = { strength = 18 }");
    w.learn_mining();
    let at = stone_the_kobold(&mut w);
    run(&mut w, "pickup:a equip:tool:a dig:E");
    assert_eq!(terrain_at(&w, at), "rubble", "{:?}", texts(&w).last());
    assert!(pile_at(&w, at).contains(&"dagger".to_string()));
    let (level, _) = w.ground_truth();
    assert!(level.statues().is_empty());
}

/// The kobold stoned, and the player's next kick at its statue rigged to break it or not: its
/// one draw, below the statue's sturdiness, against the kick's force (`door::kick_breaks`).
fn statue_kicked(scenario: &str, breaks: bool) -> (World, Pos) {
    let mut w = world(scenario);
    let at = stone_the_kobold(&mut w);
    let force = w.kick_force(w.state.player);
    let petrified = w.content().terrain_id("petrified").expect("petrified");
    let sturdiness = w.content().terrain(petrified).statue.expect("a statue");
    let label = format!("statue/kick/{},{}", at.x, at.y);
    rig(&mut w, &label, |rng| {
        crate::door::kick_breaks(force, sturdiness, rng) == breaks
    });
    run(&mut w, "kick:E");
    (w, at)
}

#[test]
fn a_kick_breaks_a_statue_or_leaves_it_standing_by_its_draw() {
    let (w, at) = statue_kicked("stats = { strength = 12 }", false);
    assert_eq!(terrain_at(&w, at), "petrified");
    let (w, at) = statue_kicked("stats = { strength = 12 }", true);
    assert_eq!(terrain_at(&w, at), "rubble");
    assert!(pile_at(&w, at).contains(&"dagger".to_string()));
    let line = "The statue cracks and falls to pieces!";
    assert_eq!(times_said(&w, line), 1);
}

#[test]
fn a_kick_at_a_statue_earns_strength_marks() {
    // Every use's stat mark sure (`data/stats.toml`'s chances at 100): no draw decides it.
    let sure = |text: &str| {
        let lines = text.lines().map(|l| match l.starts_with("chance = ") {
            true => "chance = 100",
            false => l,
        });
        lines.collect::<Vec<_>>().join("\n")
    };
    let mut w = (stone_hall("stats = { strength = 12 }").rewrite("stats", sure)).world();
    stone_the_kobold(&mut w);
    let marks = w.state.player().rare().stat_marks[Stat::Strength];
    run(&mut w, "kick:E");
    assert!(w.state.player().rare().stat_marks[Stat::Strength] > marks);
}

#[test]
fn the_scroll_of_restoration_ends_it() {
    let mut w = (stone_hall("").without_decipher()).world();
    run(&mut w, "afflict:stiffening*3");
    let scroll = gives(&mut w, "scroll_of_restoration", 1);
    run(&mut w, &format!("read:{scroll}"));
    assert_eq!(severity(&w, w.state.player), None);
    let said = times_said(&w, "Your limbs move freely again.");
    assert_eq!(said, 1, "{:?}", texts(&w));
}

#[test]
fn a_heal_check_made_eases_it_a_degree_and_one_failed_leaves_it() {
    for (value, made, left) in [(100, true, 1), (1, false, 2)] {
        let mut w = world("stats = { intelligence = 18 }");
        trained(&mut w, "heal", Some(value));
        run(&mut w, "afflict:stiffening*2");
        rig(&mut w, "heal/player", |rng| {
            crate::combat::roll_natural(rng) == natural(made)
        });
        run(&mut w, "heal:stiffening");
        assert_eq!(severity(&w, w.state.player), Some(left), "{made}");
    }
}

/// A natural roll that makes (24) or fails (2) every check these tests roll.
fn natural(made: bool) -> i32 {
    use crate::combat::{FUMBLE, HIGHEST};
    if made { HIGHEST } else { FUMBLE }
}

/// The player's next Toughness check against what a creature put on them (`drain/resist`)
/// rigged to be `made`, beside `also`, other draws' labels and what their streams must satisfy.
fn rig_resist(w: &mut World, also: &[Wanted<'_>], made: bool) {
    use crate::combat::roll_natural;
    let resist = format!("drain/resist/{}", w.state.actors.key(w.state.player));
    let check = move |rng: &mut crate::rng::Rng| roll_natural(rng) == natural(made);
    let mut wanted: Vec<Wanted<'_>> = vec![(&resist, &check)];
    wanted.extend_from_slice(also);
    rig_each(w, &wanted);
}

/// The hall with the kobold made a `creature`.
fn hall_of(creature: &str) -> (World, ActorId) {
    let mut w = world("");
    let id = first_of(&w, "kobold");
    let kind = w.content().creature_id(creature).expect(creature);
    w.edit_actor(id).expect("it").creature = kind;
    w.perceive(&mut Vec::new());
    (w, id)
}

#[test]
fn a_gaze_that_catches_and_a_failed_check_stiffen_the_player() {
    for (caught, made, stiff) in [
        (true, false, Some(1)),
        (true, true, None),
        (false, false, None),
    ] {
        let (mut w, basilisk) = hall_of("basilisk");
        let player = w.state.player;
        assert!(w.averted(player), "in its sight they avert their eyes");
        let gaze = (w
            .content()
            .creature(w.state.actors[&basilisk].creature)
            .gaze
            .clone())
        .expect("a gaze");
        let chance = u32::from(gaze.chance_against(true));
        let catch = format!("gaze/{}", w.state.actors.key(basilisk));
        let caught_by = move |rng: &mut crate::rng::Rng| rng.chance(chance) == caught;
        rig_resist(&mut w, &[(&catch, &caught_by)], made);
        w.creature_gazes(basilisk, player, &mut Vec::new());
        assert_eq!(severity(&w, player), stiff, "caught {caught}, made {made}");
    }
}

/// A breath's riders fall on those it harmed, behind their check.
#[test]
fn the_gorgons_breath_stiffens_one_who_fails_the_check() {
    for (made, stiff) in [(false, Some(1)), (true, None)] {
        let (mut w, gorgon) = hall_of("gorgon");
        rig_resist(&mut w, &[], made);
        w.creature_breathes(gorgon, w.player_pos(), &mut Vec::new());
        assert_eq!(severity(&w, w.state.player), stiff);
        assert_eq!(times_said(&w, "The gorgon breathes a grey vapour!"), 1);
    }
}
