//! Stiffening and the statues of the stoned (`statue.rs`; the status's `stages` and
//! `kills_at_max` in `status.rs`): three warnings and then death, a creature's statue holding
//! what it carried (laid, solid, seen past, dug, kicked, broken), the scroll of restoration and
//! the Heal skill ending it, and the basilisk's gaze that gives it.

use crate::content::ContentFiles;
use crate::skills::{SkillId, Trained};
use crate::stats::Stat;
use crate::test_support::{Wanted, rig, rig_each, run, texts};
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

fn files(scenario: &str) -> ContentFiles {
    let mut files = ContentFiles::builtin();
    files.insert(
        "levels/stone_hall.toml",
        &format!(
            "name = \"Stone hall\"\nambient = [255, 255, 255, 0]\nmap = '''{HALL}'''\n[legend]\n\
             \"@\" = {{ terrain = \"floor\", spawn = \"player\", objects = [\"pick_axe\", \
             \"scroll_of_restoration\"] }}\n\
             \"k\" = {{ terrain = \"floor\", creature = \"kobold\", objects = [\"dagger\"] }}\n"
        ),
    );
    files.insert(
        "scenarios/stone_hall.toml",
        &format!("name = \"Stone hall\"\nstart_level = \"stone_hall\"\nhp = 1000\n{scenario}\n"),
    );
    files
}

fn world(scenario: &str) -> World {
    let content = Arc::new(Content::load(&files(scenario)).expect("test content is valid"));
    World::new(content, "stone_hall", None).expect("world")
}

fn stiffening(w: &World) -> StatusId {
    w.content().status_id("stiffening").expect("stiffening")
}

fn severity(w: &World, id: ActorId) -> Option<u16> {
    let s = stiffening(w);
    (w.state.actors.get(&id)).and_then(|a| a.effects.get(s).map(|e| e.severity))
}

fn kobold(w: &World) -> ActorId {
    let kobold = w.content().creature_id("kobold").expect("kobold");
    (w.state.actors.values())
        .find(|a| a.creature == kobold)
        .map(|a| a.id)
        .expect("the kobold")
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
    let (player, id, s) = (w.state.player, kobold(w), stiffening(w));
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
    let def = w.content().status(stiffening(&w)).clone();
    assert_eq!((def.max, def.kills_at_max, def.statue), (4, true, true));
    assert_eq!(
        def.start.as_deref(),
        Some("Your limbs stiffen."),
        "the first stage"
    );
    let before = w.messages().len();
    run(&mut w, "afflict:stiffening*3");
    let lines: Vec<String> = texts(&w).split_off(before);
    for line in [
        "Your limbs stiffen.",
        "Your skin greys and hardens.",
        "You can barely move.",
    ] {
        assert!(lines.iter().any(|l| l == line), "{line}: {lines:?}");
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
    let force = w.kick_force();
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
fn a_kick_that_fails_its_draw_leaves_the_statue_standing() {
    let (w, at) = statue_kicked("stats = { strength = 12 }", false);
    assert_eq!(terrain_at(&w, at), "petrified");
}

#[test]
fn a_kick_that_makes_its_draw_breaks_the_statue_to_rubble() {
    let (w, at) = statue_kicked("stats = { strength = 12 }", true);
    assert_eq!(terrain_at(&w, at), "rubble");
}

#[test]
fn a_broken_statue_leaves_what_it_held() {
    let (w, at) = statue_kicked("stats = { strength = 12 }", true);
    assert!(pile_at(&w, at).contains(&"dagger".to_string()));
}

#[test]
fn a_broken_statue_is_said_to_fall() {
    let (w, _) = statue_kicked("stats = { strength = 12 }", true);
    let line = "The statue cracks and falls to pieces!";
    assert!(texts(&w).iter().any(|l| l == line));
}

#[test]
fn a_kick_seldom_breaks_a_statue() {
    let mut w = world("stats = { strength = 12 }");
    let petrified = w.content().terrain_id("petrified").expect("petrified");
    let sturdiness = w.content().terrain(petrified).statue.expect("a statue");
    stone_the_kobold(&mut w);
    let chance = crate::door::break_chance(w.kick_force(), sturdiness);
    assert!(chance < 100, "{chance} %");
}

#[test]
fn a_kick_at_a_statue_earns_strength_marks() {
    // Every use's stat mark sure (`data/stats.toml`'s chances at 100): no draw decides it.
    let stats: String = (include_str!("../../../../../assets/data/stats.toml").lines())
        .map(|l| match l.starts_with("chance = ") {
            true => "chance = 100\n".to_string(),
            false => format!("{l}\n"),
        })
        .collect();
    let mut files = files("stats = { strength = 12 }");
    files.insert("data/stats.toml", &stats);
    let content = Arc::new(Content::load(&files).expect("test content is valid"));
    let mut w = World::new(content, "stone_hall", None).expect("world");
    stone_the_kobold(&mut w);
    let marks = w.state.player().stat_marks[Stat::Strength];
    run(&mut w, "kick:E");
    assert!(w.state.player().stat_marks[Stat::Strength] > marks);
}

/// The player stiffened three degrees reads the scroll of restoration, its writing made out
/// (the read's decipher check rigged to be made); the messages before the read.
fn restored() -> (World, usize) {
    let mut w = world("");
    run(&mut w, "pickup afflict:stiffening*3");
    let scroll = w
        .content()
        .object_id("scroll_of_restoration")
        .expect("scroll");
    let at = (w.state.player().inventory.iter())
        .position(|s| s.object == scroll)
        .expect("carried");
    let before = w.messages().len();
    rig(&mut w, "decipher/player", |rng| {
        crate::combat::roll_natural(rng) == natural(true)
    });
    run(&mut w, &format!("read:{at}"));
    (w, before)
}

#[test]
fn the_scroll_of_restoration_ends_it() {
    let (w, _) = restored();
    assert_eq!(severity(&w, w.state.player), None);
}

#[test]
fn the_scroll_of_restorations_end_of_it_is_said() {
    let (w, before) = restored();
    let said = &texts(&w)[before..];
    assert!(
        said.iter().any(|l| l == "Your limbs move freely again."),
        "{said:?}"
    );
}

/// The player, of `value` in Heal, stiffened two degrees, tries to treat it once, the check
/// rigged to be `made`.
fn treated(value: u16, made: bool) -> World {
    let mut w = world("stats = { intelligence = 18 }");
    let player = w.state.player;
    let heal: SkillId = w.content().skill_id("heal").expect("Heal");
    let skills = &mut w.state.actors.get_mut(&player).expect("player").skills;
    let mut all: Vec<(SkillId, Trained)> = skills.iter().filter(|(s, _)| *s != heal).collect();
    all.push((heal, Trained { value, marks: 0 }));
    *skills = all.into_iter().collect();
    run(&mut w, "afflict:stiffening*2");
    rig(&mut w, "heal/player", |rng| {
        crate::combat::roll_natural(rng) == natural(made)
    });
    run(&mut w, "heal:stiffening");
    w
}

#[test]
fn a_heal_check_made_eases_it_a_degree() {
    let w = treated(100, true);
    assert_eq!(severity(&w, w.state.player), Some(1), "eased, not ended");
}

#[test]
fn a_heal_check_failed_leaves_it() {
    let w = treated(1, false);
    assert_eq!(severity(&w, w.state.player), Some(2));
}

#[test]
fn the_basilisk_gazes_stiffening_resisted_by_toughness() {
    let w = world("");
    let content = w.content();
    let basilisk = content.creature(content.creature_id("basilisk").expect("basilisk"));
    let gaze = basilisk.gaze.as_ref().expect("a gaze");
    assert!(basilisk.dread && gaze.averted);
    assert_eq!((gaze.range, gaze.glance), (6, 25));
    assert_eq!(basilisk.speed, 600, "slow: walking away works");
    let stone = gaze.riders.iter().find_map(|r| match r.what {
        crate::content::Affliction::Status {
            status,
            severity,
            check,
        } if status == stiffening(&w) => Some((severity, check)),
        _ => None,
    });
    assert_eq!(stone, Some((1, Some((Stat::Toughness, 15)))));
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

/// The basilisk (the kobold made one) stares at the player once, its averted-eyes catch rigged
/// to `caught` and the player's check against its stiffening to `made`.
fn stared_once(caught: bool, made: bool) -> World {
    let mut w = world("");
    let player = w.state.player;
    let kobold = kobold(&w);
    let basilisk = w.content().creature_id("basilisk").expect("basilisk");
    w.state.actors.get_mut(&kobold).expect("kobold").creature = basilisk;
    w.perceive(&mut Vec::new());
    let gaze = w.content().creature(basilisk).gaze.clone().expect("a gaze");
    let chance = u32::from(gaze.chance_against(true));
    let catch = format!("gaze/{}", w.state.actors.key(kobold));
    let caught_by = move |rng: &mut crate::rng::Rng| rng.chance(chance) == caught;
    rig_resist(&mut w, &[(&catch, &caught_by)], made);
    w.creature_gazes(kobold, player, &mut Vec::new());
    w
}

#[test]
fn the_basilisk_in_sight_makes_the_player_avert_their_eyes() {
    let w = stared_once(false, true);
    assert!(w.averted(w.state.player));
}

#[test]
fn a_gaze_that_catches_and_a_failed_check_stiffen_the_player() {
    let w = stared_once(true, false);
    assert_eq!(severity(&w, w.state.player), Some(1));
}

#[test]
fn a_made_check_keeps_the_gazes_stiffening_off() {
    let w = stared_once(true, true);
    assert_eq!(severity(&w, w.state.player), None);
}

#[test]
fn a_gaze_averted_eyes_escape_stiffens_nothing() {
    let w = stared_once(false, false);
    assert_eq!(severity(&w, w.state.player), None);
}

/// The gorgon (the kobold made one) breathes at the player once, their Toughness check against
/// its stiffening rigged to be `made` (#1138: a breath's riders fall on those it harmed,
/// behind their check).
fn breathed_once(made: bool) -> World {
    let mut w = world("");
    let player = w.state.player;
    let kobold = kobold(&w);
    let gorgon = w.content().creature_id("gorgon").expect("gorgon");
    w.state.actors.get_mut(&kobold).expect("kobold").creature = gorgon;
    w.perceive(&mut Vec::new());
    rig_resist(&mut w, &[], made);
    let at = w.state.actors[&player].pos;
    w.creature_breathes(kobold, at, &mut Vec::new());
    w
}

#[test]
fn the_gorgons_breath_stiffens_one_who_fails_the_check() {
    let w = breathed_once(false);
    assert_eq!(severity(&w, w.state.player), Some(1));
}

#[test]
fn a_made_check_keeps_the_breaths_stiffening_off() {
    let w = breathed_once(true);
    assert_eq!(severity(&w, w.state.player), None);
}

#[test]
fn the_gorgons_breath_is_said() {
    let w = breathed_once(true);
    let line = "The gorgon breathes a grey vapour!";
    assert!(texts(&w).iter().any(|l| l == line), "{:?}", texts(&w));
}
