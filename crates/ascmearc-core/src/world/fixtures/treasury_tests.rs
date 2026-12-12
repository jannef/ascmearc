//! Treasure rooms in play (`world/fixtures/treasury.rs`): the hint on every
//! arrival until the room is entered, the enter line, one line however many rooms, and saving.

use crate::action::parse_actions;
use crate::content::ContentFiles;
use crate::test_support::run;
use crate::world::*;

/// A lit hall, its east part (x 9 on, walls included) a treasure room behind a closed door at
/// (9, 2).
const HALL: &str = "\
###############
#@.......#....#
#........+....#
#........#....#
###############
";

const LINE: &str = "Something tells you there is wealth hidden on this level.";

/// The built-in content with [`HALL`] as level `test_treasury` (its room a treasure room, or, with
/// `second`, a second one over the hall's west end too) and a plain level `other`.
fn world(rooms: &[[i32; 4]]) -> World {
    let mut files = ContentFiles::builtin();
    let rooms: String = (rooms.iter())
        .map(|[x0, y0, x1, y1]| {
            format!("[[room]]\neffect = \"treasury\"\narea = [{x0}, {y0}, {x1}, {y1}]\n")
        })
        .collect();
    let level = |name: &str, rooms: &str| {
        format!(
            "name = \"{name}\"\nambient = [120, 120, 120, 0]\nmap = '''\n{HALL}'''\n{rooms}\
             [legend]\n\"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
             \"+\" = \"door_closed\"\n"
        )
    };
    files.insert("levels/test_treasury.toml", &level("Test", &rooms));
    files.insert("levels/other.toml", &level("Other", ""));
    files.insert(
        "scenarios/test_treasury.toml",
        "name = \"T\"\nstart_level = \"test_treasury\"\n",
    );
    let content = Arc::new(Content::load(&files).expect("fixture content is valid"));
    World::new(content, "test_treasury", None).expect("world")
}

/// How many times a message starting with `start` was said.
fn told(w: &World, start: &str) -> u32 {
    (w.messages().iter())
        .filter(|m| m.text.starts_with(start))
        .map(|m| m.count)
        .sum()
}

#[test]
fn the_treasury_never_pervades_a_level() {
    let w = world(&[]);
    let effects = w.content().room_effects();
    let treasury = effects.get(effects.id("treasury").expect("treasury"));
    assert!(!treasury.can_pervade(), "never a whole level");
}

#[test]
fn the_hint_is_said_on_every_arrival_until_the_room_is_entered() {
    let mut w = world(&[[9, 0, 14, 4]]);
    assert_eq!(told(&w, LINE), 1, "at the start of a run");
    w.travel("other", None).expect("travels");
    assert_eq!(told(&w, LINE), 1, "not on a level without one");
    w.travel("test_treasury", None).expect("travels back");
    assert_eq!(told(&w, LINE), 2, "again on the way back");
    // Saved and loaded, it still nags.
    let bytes = crate::save::encode(&w);
    let mut w = crate::save::decode(&bytes, w.content().clone()).expect("loads");
    w.travel("other", None).expect("travels");
    w.travel("test_treasury", None).expect("travels back");
    assert_eq!(told(&w, LINE), 3);
    // In through the door: the enter line, and never the hint again.
    for action in parse_actions("move:SE move:E*7 open:E move:E move:E").expect("actions") {
        w.apply(&action);
    }
    assert!(
        w.state.current().rooms()[0].entered,
        "{:?}",
        w.state.player().pos
    );
    assert_eq!(
        told(
            &w,
            "Gold glints in the dust. No one has been here in a long time."
        ),
        1
    );
    w.travel("other", None).expect("travels");
    w.travel("test_treasury", None).expect("travels back");
    assert_eq!(told(&w, LINE), 3, "left once the room is entered");
}

/// A lit hall with a pick-axe by the player, walled off from a greater treasure room east of it
/// (x 5 on, walls included) with no door: its breach the wall at (5, 2).
const VAULT: &str = "\
#############
#@...#......#
#....#......#
#....#......#
#############
";

const GREAT: &str = "Something tells you a fortune lies walled up on this level.";
const BREACH: Pos = Pos { x: 5, y: 2 };

/// The built-in content with [`VAULT`] as level `test_vault`, its room a greater treasure room
/// with `room` added to its `[[room]]` table (its breach, by default), and a plain level `other`;
/// or why it is refused.
fn vault_content(room: &str) -> Result<Arc<Content>, crate::content::ContentError> {
    let mut files = ContentFiles::builtin();
    let level = format!(
        "name = \"Vault\"\nambient = [120, 120, 120, 0]\nmap = '''\n{VAULT}'''\n\
         [[room]]\neffect = \"great_treasury\"\narea = [5, 0, 12, 4]\n{room}\n\
         [legend]\n\"@\" = {{ terrain = \"floor\", spawn = \"player\", objects = [\"pick_axe\"] }}\n"
    );
    files.insert("levels/test_vault.toml", &level);
    files.insert(
        "levels/other.toml",
        "name = \"Other\"\nambient = [120, 120, 120, 0]\nmap = '''\n#####\n#@..#\n#####\n'''\n\
         [legend]\n\"@\" = { terrain = \"floor\", spawn = \"player\" }\n",
    );
    files.insert(
        "scenarios/test_vault.toml",
        "name = \"V\"\nstart_level = \"test_vault\"\n",
    );
    Content::load(&files).map(Arc::new)
}

fn vault() -> World {
    let content = vault_content("breach = [5, 2]").expect("fixture content is valid");
    World::new(content, "test_vault", None).expect("world")
}

/// The player put beside the breach at (4, 2), searching one turn under a run seed rigged so
/// that it finds the breach.
fn search_out(w: &mut World) {
    crate::test_support::stand_at(w, Pos::new(4, 2));
    crate::test_support::rig_trial(
        w,
        |w| drop(run(w, "search:1")),
        |w, ()| w.state.current().hollows.contains(&BREACH),
    );
    run(w, "search:1");
}

/// [`vault`], the breach found.
fn found() -> World {
    let mut w = vault();
    search_out(&mut w);
    w
}

#[test]
fn the_greater_treasury_never_pervades_and_is_breached_where_set() {
    let w = vault();
    let effects = w.content().room_effects();
    let great = effects.get(effects.id("great_treasury").expect("greater"));
    assert!(!great.can_pervade(), "never a whole level");
    assert_eq!(w.state.current().rooms()[0].breach, Some(BREACH));
}

#[test]
fn a_level_file_s_sealed_room_needs_a_breach() {
    let refused = |room: &str| {
        let err = vault_content(room).expect_err("refused");
        err.message
    };
    assert!(refused("").contains("needs a `breach`"));
    // Another effect has no breach.
    let mut files = ContentFiles::builtin();
    files.insert(
        "levels/test_vault.toml",
        &format!(
            "name = \"Vault\"\nmap = '''\n{VAULT}'''\n[[room]]\neffect = \"treasury\"\n\
             area = [5, 0, 12, 4]\nbreach = [5, 2]\n[legend]\n\
             \"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n"
        ),
    );
    let err = Content::load(&files).expect_err("refused");
    assert!(err.message.contains("not `sealed`"), "{}", err.message);
}

#[test]
fn the_hint_is_said_at_the_start() {
    let w = vault();
    assert_eq!(told(&w, GREAT), 1);
    assert!(!w.perception().hollow(BREACH));
}

#[test]
fn nothing_is_found_from_across_the_hall() {
    let mut w = vault();
    run(&mut w, "search:5");
    assert!(w.state.current().hollows.is_empty());
}

#[test]
fn a_search_that_finds_the_breach_says_it_sounds_hollow() {
    let w = found();
    assert_eq!(told(&w, "The wall here sounds hollow."), 1);
}

#[test]
fn the_breach_found_is_seen_and_known_as_hollow() {
    let w = found();
    assert!(w.perception().hollow(BREACH));
    assert_eq!(w.perception().known_hollows(), [BREACH]);
}

#[test]
fn the_breach_found_is_remembered_as_the_wall_it_is() {
    // Only look mode's word and the memory know it.
    let w = found();
    assert_eq!(
        w.state.current().terrain.remembered(BREACH),
        Some(w.state.current().terrain[BREACH])
    );
}

#[test]
fn searching_on_finds_the_breach_no_more() {
    let mut w = found();
    run(&mut w, "search:10");
    assert_eq!(told(&w, "The wall here sounds hollow."), 1);
}

#[test]
fn the_breach_found_is_still_known_after_a_save() {
    let w = found();
    let bytes = crate::save::encode(&w);
    let w = crate::save::decode(&bytes, w.content().clone()).expect("loads");
    assert!(w.perception().hollow(BREACH));
}

#[test]
fn the_hint_still_nags_on_arrival_once_the_breach_is_found() {
    let mut w = found();
    w.travel("other", None).expect("travels");
    w.travel("test_vault", None).expect("travels back");
    assert_eq!(told(&w, GREAT), 2);
}

/// [`found`], the breach dug through with the pick-axe the player stood on.
fn dug() -> World {
    let mut w = vault();
    w.learn_mining();
    run(&mut w, "pickup");
    let pick = (w.state.player().inventory.iter())
        .position(|s| w.content().object(s.object).id == "pick_axe")
        .expect("a pick-axe");
    run(&mut w, &format!("equip:tool:{pick}"));
    search_out(&mut w);
    run(&mut w, "dig:E");
    w
}

#[test]
fn digging_the_breach_opens_the_wall() {
    let w = dug();
    let (level, _) = w.ground_truth();
    assert!(level.is_walkable(w.content(), BREACH));
}

#[test]
fn a_broken_breach_is_no_hollow_wall() {
    let w = dug();
    assert!(w.ground_truth().0.hollows.is_empty());
    assert!(!w.perception().hollow(BREACH));
}

#[test]
fn through_the_breach_the_player_enters_the_room() {
    let mut w = dug();
    run(&mut w, "move:E move:E");
    assert!(w.state.current().rooms()[0].entered);
}

#[test]
fn entering_the_room_says_its_air() {
    let mut w = dug();
    run(&mut w, "move:E move:E");
    assert_eq!(
        told(&w, "The air is stale and heavy with the smell of old gold."),
        1
    );
}

#[test]
fn the_hint_is_never_said_again_once_the_room_is_entered() {
    let mut w = dug();
    run(&mut w, "move:E move:E");
    w.travel("other", None).expect("travels");
    w.travel("test_vault", None).expect("travels back");
    assert_eq!(told(&w, GREAT), 1);
}

#[test]
fn a_blast_opens_the_breach_too() {
    let mut w = vault();
    // A scroll of fireball's burst (1000) beats a stone wall's 600.
    w.blast(Pos::new(4, 2), 1, 1000, &mut Vec::new());
    let (level, _) = w.ground_truth();
    assert!(level.is_walkable(w.content(), BREACH));
    assert!(!level.breach_at(w.content(), BREACH), "no breach standing");
    // Nothing is left to find.
    run(&mut w, "move:SE move:E*2 search:20");
    assert_eq!(told(&w, "The wall here sounds hollow."), 0);
}

#[test]
fn the_rooms_dump_names_the_breach() {
    let w = vault();
    let rows = crate::dump::layer_rows(&w, crate::dump::Layer::Rooms).join("\n");
    assert!(
        rows.contains("G greater treasure room at (5, 0)-(12, 4), breach (5, 2)"),
        "{rows}"
    );
}

#[test]
fn two_treasure_rooms_say_it_once() {
    let w = world(&[[9, 0, 14, 4], [4, 2, 7, 4]]);
    assert_eq!(told(&w, LINE), 1);
}
