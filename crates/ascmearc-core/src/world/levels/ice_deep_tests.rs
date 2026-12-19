//! Ice on deep water (#3375): a lake freezes over only after days of hard frost, a mild night
//! leaves it open, a fall through its ice leaves one swimming, and a creature that cannot swim
//! left in the water when the ice goes swims out (#3406).

use crate::content::{ContentFiles, Trait};
use crate::test_support::{run, texts};
use crate::world::*;
use std::sync::{Arc, LazyLock};

/// A mere at `temperature` (fixed, as a dungeon's): still water (~) beside deep water (D), thin
/// ice on deep water (t), and ice that holds a person on deep water (i).
fn mere(temperature: i32) -> String {
    format!(
        r#"
name = "Mere"
temperature = {temperature}
ambient = [255, 255, 255, 0]
map = '''
########
#@.....#
#.~DDti#
#......#
########
'''
[legend]
"@" = {{ terrain = "floor", spawn = "player" }}
"~" = "water"
"D" = "deep_water"
"t" = {{ terrain = "deep_water", ice = 20 }}
"i" = {{ terrain = "deep_water", ice = 100 }}
"#
    )
}

/// A lake at -10 °C: deep water (D) around ice that holds (i) in its middle, two cells from any
/// shore, and the player on the far shore.
const LAKE: &str = r#"
name = "Lake"
temperature = -10
ambient = [255, 255, 255, 0]
map = '''
##############
#.DDDDD......#
#.DDDDD......#
#.DDiDD.....@#
#.DDDDD......#
#.DDDDD......#
##############
'''
[legend]
"@" = { terrain = "floor", spawn = "player" }
"D" = "deep_water"
"i" = { terrain = "deep_water", ice = 100 }
"#;

/// The ice in the middle of [`LAKE`].
const MIDDLE: Pos = Pos::new(4, 3);

const STILL: Pos = Pos::new(2, 2);
const DEEP: Pos = Pos::new(3, 2);
const THIN: Pos = Pos::new(5, 2);
const HOLDS: Pos = Pos::new(6, 2);

static CONTENT: LazyLock<Arc<Content>> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    for (name, temperature) in [("hard_frost", -10), ("mild_night", -2)] {
        files.insert(&format!("levels/{name}.toml"), &mere(temperature));
        files.insert(
            &format!("scenarios/{name}.toml"),
            &format!("name = \"{name}\"\nstart_level = \"{name}\"\nhp = 100\n"),
        );
    }
    files.insert("levels/lake.toml", LAKE);
    files.insert(
        "scenarios/lake.toml",
        "name = \"lake\"\nstart_level = \"lake\"\nhp = 100\n",
    );
    Arc::new(Content::load(&files).expect("test content is valid"))
});

fn world(scenario: &str) -> World {
    World::new(CONTENT.clone(), scenario, None).expect("scenario starts")
}

fn terrain_id(w: &World, p: Pos) -> String {
    w.content().terrain(w.state.current().terrain[p]).id.clone()
}

/// Whether the ice at `p` holds a person with a pack (5 cm, Gold's formula).
fn holds_a_person(w: &World, p: Pos) -> bool {
    let um = w.state.current().ice_at(p).map_or(0, |i| i.um);
    crate::ice::holds(um) >= 87_500
}

#[test]
fn deep_water_freezes_over_only_after_days_of_hard_frost() {
    let mut w = world("hard_frost");
    run(&mut w, "skip:24h");
    // A day at -10 °C: still water holds a person, the lake not yet.
    assert!(holds_a_person(&w, STILL));
    assert!(!holds_a_person(&w, DEEP));
    // A few more days and it does: it looks like ice and bears one.
    run(&mut w, "skip:24h skip:24h skip:24h");
    assert!(holds_a_person(&w, DEEP));
    assert_eq!(terrain_id(&w, DEEP), "ice");
}

#[test]
fn a_mild_night_leaves_deep_water_open() {
    let mut w = world("mild_night");
    run(&mut w, "skip:12h");
    // A night at -2 °C skins a pond over, but not a lake.
    assert!(w.state.current().ice_at(STILL).is_some());
    assert_eq!(w.state.current().ice_at(DEEP), None);
    assert_eq!(terrain_id(&w, DEEP), "deep_water");
}

#[test]
fn a_fall_through_ice_on_deep_water_leaves_one_swimming() {
    let mut w = world("hard_frost");
    let out = run(&mut w, "move:E*3 move:SE");
    assert_eq!(w.player_pos(), THIN);
    let said = texts(&w);
    assert!(
        said.iter()
            .any(|t| t.starts_with("The ice cracks beneath you"))
    );
    assert!(
        !said.iter().any(|t| t == "You dive into the deep water."),
        "a plunge is no dive: {said:?}"
    );
    assert!(
        (out.iter().flat_map(|o| &o.events))
            .any(|e| matches!(e, Event::FellThroughIce { at, .. } if *at == THIN))
    );
    // A hole of open deep water: they swim in it, and its Swim check follows.
    assert_eq!(terrain_id(&w, THIN), "deep_water");
    assert!(w.swimming());
}

#[test]
fn a_swimmer_climbs_out_onto_ice_that_holds() {
    let mut w = world("hard_frost");
    run(&mut w, "move:E*3 move:SE");
    assert!(w.swimming());
    // The stroke out is made (the Swim check's natural 24).
    crate::test_support::rig(&mut w, "swim/player", |r| {
        crate::combat::roll_natural(r) == 24
    });
    run(&mut w, "move:E");
    assert_eq!(w.player_pos(), HOLDS);
    assert!(!w.swimming());
    assert!(texts(&w).iter().any(|t| t == "You climb out onto the ice."));
}

#[test]
fn a_lake_freezing_under_a_swimmer_bears_them() {
    // What stood in the water stands on its ice (`docs/dev/temperature.md`): a swimmer too.
    let mut w = world("hard_frost");
    run(&mut w, "move:E move:SE");
    assert_eq!(w.player_pos(), DEEP);
    assert!(w.swimming());
    run(&mut w, "skip:24h");
    assert_eq!(w.player_pos(), DEEP);
    assert_ne!(terrain_id(&w, DEEP), "deep_water");
    assert!(!w.swimming());
}

#[test]
fn heat_through_lake_ice_puts_out_the_light() {
    // The ice melts away under one who stood on it: in deep water their light goes out, as on a
    // dive.
    let mut w = world("hard_frost");
    let content = w.content().clone();
    let mut lantern = crate::object::Stack::new(content.object_id("lantern").expect("lantern"), 1);
    lantern.set_light_mode(crate::object::LightMode::Lit);
    w.edit_player().inventory.push(lantern, &content);
    let item = w.state.player().inventory.len() - 1;
    w.apply(&Action::Equip {
        slot: "tool".into(),
        item,
    });
    let lit = |w: &World| {
        let me = w.state.player();
        (me.ready_light(w.content())).map(|i| me.inventory[i].light_mode())
    };
    assert_eq!(lit(&w), Some(crate::object::LightMode::Lit));
    run(&mut w, "move:E*5 move:S");
    assert_eq!(w.player_pos(), HOLDS);
    run(&mut w, "thaw:6,2,0");
    assert!(w.swimming());
    assert_eq!(lit(&w), Some(crate::object::LightMode::Unlit));
}

#[test]
fn diving_into_deep_water_puts_out_burning() {
    // Deep water is water that freezes now: going in ends what water ends, as wading does.
    let mut w = world("hard_frost");
    let burning = w.content().status_id("burning").expect("burning");
    let me = w.state.player;
    w.afflict(me, burning, 1, None, &mut Vec::new());
    assert!(w.state.player().effects.has(burning));
    run(&mut w, "move:E move:SE");
    assert!(w.swimming());
    assert!(!w.state.player().effects.has(burning));
}

#[test]
fn an_ally_left_in_a_lake_by_a_thaw_swims_out() {
    // A wolf, which cannot swim, follows the player onto the ice; the ice melts from under it in
    // the middle of the lake. It swims out to its leader as any creature afloat would.
    let mut w = world("lake");
    run(&mut w, "ally:wolf");
    let wolf = w.content().creature_id("wolf").expect("wolf");
    let id = (w.state.actors.values())
        .find(|a| a.creature == wolf)
        .map(|a| a.id)
        .expect("the wolf");
    assert!(!w.has_trait(id, Trait::Aquatic));
    w.state.actors.set_pos(id, MIDDLE);
    run(&mut w, "thaw:4,3,0");
    assert_eq!(terrain_id(&w, MIDDLE), "deep_water");
    run(&mut w, "wait*20");
    let at = w.state.actors[&id].pos;
    let level = w.state.current();
    assert!(
        level.is_walkable(w.content(), at),
        "the wolf is still in the water at {at:?}"
    );
}

#[test]
fn a_replay_of_a_creature_swimming_out_of_a_thawed_lake_verifies() {
    // A wolf summoned onto the ice in the middle of the lake, the ice melted under it, and the
    // turns it swims out in.
    let mut a = world("lake");
    let mut replay = crate::replay::Replay::new(&a);
    let text = "summon:wolf@4,3 thaw:4,3,0 wait*20";
    for action in &crate::action::parse_actions(text).expect("actions") {
        a.apply(action);
        replay.push(action, &a);
    }
    let replayed = replay.run(CONTENT.clone()).expect("the replay verifies");
    assert_eq!(replayed.state_hash(), a.state_hash());
}
