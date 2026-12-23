//! The Skeul Hir: the deep gnomes' old long stair from Gimmwīc's arrival cave up
//! to Lytelscræf 2, a hidden way with two ends (`world/levels/reveal.rs`, `mapgen/hidden.rs`) and
//! a floor of its own between them (`skeul_hir:1`, a passage whose `bottom` is Gimmwīc and whose
//! `above` is Lytelscræf 2). The one end is plain wall and the other plain floor until Headman Peran gives the moot's answer
//! (`gnome_reply`); then Gimmwīc's is stairs up and Lytelscræf 2's stairs down, each leading to
//! the stair's floor, whose `>` leads down to the town and `<` up to Lytelscræf 2 however it was
//! entered. Lytelscræf 2 keeps its end on the cell its own generation picks, the same for the
//! same seed, whether the floor was made before the reveal or after.

use crate::content::{StairsDir, StairsLink};
use crate::test_support::{
    ask, quests_done, quiet, refused, run as act, stage, stand_and_look, texts,
};
use crate::world::*;

const SKEUL_HIR: &str = "skeul_hir";
const FLOOR: &str = "lytelscraef:2";
/// The stair itself, the one floor between.
const STAIR: &str = "skeul_hir:1";
/// Gimmwīc's end, in the arrival cave's west wall.
const TOWN_END: Pos = Pos::new(1, 3);

/// The letter delivered, Peran gives the moot's answer.
fn ask_peran(world: &mut World) {
    quests_done(world, &["gnome_letter"]);
    ask(world, "peran", "quest-gnome_reply");
    assert_eq!(stage(world, "gnome_reply"), Some(Stage::Active));
}

fn terrain_at(world: &World, level: &str, at: Pos) -> String {
    let t = world.state.levels[level].terrain[at];
    world.content().terrain(t).id.clone()
}

/// The staircase link on cell `at` of `level`, if there is one.
fn link(world: &World, level: &str, at: Pos) -> Option<StairsLink> {
    (world.state.levels[level].stairs())
        .find(|s| s.pos == at)
        .cloned()
}

/// Where Lytelscræf 2 keeps the far end while it is hidden.
fn hidden_end(world: &World) -> Pos {
    let level = &world.state.levels[FLOOR];
    (level.hidden.iter())
        .find_map(|(p, h)| (h.id == SKEUL_HIR).then_some(*p))
        .expect("Lytelscræf 2 keeps the Skeul Hir's end")
}

#[test]
fn both_ends_are_plain_and_lead_nowhere_before_the_moots_answer() {
    let mut w = quiet("gimmwic");
    assert_eq!(terrain_at(&w, "gimmwic", TOWN_END), "wall");
    assert!(link(&w, "gimmwic", TOWN_END).is_none(), "no way to take");
    stand_and_look(&mut w, TOWN_END.step(Dir::E));
    act(&mut w, "ascend");
    assert_eq!(w.state.current_level, "gimmwic", "nothing to climb");
    w.travel(FLOOR, None).expect("Lytelscræf 2");
    let end = hidden_end(&w);
    assert_eq!(terrain_at(&w, FLOOR, end), "floor");
    assert!(link(&w, FLOOR, end).is_none());
    let known = w.state.levels[FLOOR].terrain.remembered(end);
    assert_eq!(known, None, "not on the map");
}

#[test]
fn the_moots_answer_opens_both_ends_one_of_them_on_a_floor_made_already() {
    let mut w = quiet("gimmwic");
    w.travel(FLOOR, None).expect("Lytelscræf 2");
    let end = hidden_end(&w);
    w.travel("gimmwic", None).expect("back down");
    ask_peran(&mut w);
    let words = texts(&w);
    assert!(words.iter().any(|m| m.contains("the Skeul Hir.")), "told");
    assert_eq!(terrain_at(&w, "gimmwic", TOWN_END), "stairs_up");
    let up = link(&w, "gimmwic", TOWN_END).expect("the stairs up");
    assert_eq!((up.dir, up.to.as_deref()), (StairsDir::Up, Some(STAIR)));
    // A way between levels goes by the level it leads to.
    assert_eq!(up.name, None);
    let level = &w.state.levels[FLOOR];
    assert!(level.hidden.is_empty());
    assert_eq!(terrain_at(&w, FLOOR, end), "stairs_down");
    assert!(level.terrain.remembered(end).is_some(), "marked on the map");
    let down = link(&w, FLOOR, end).expect("the stairs down");
    let leads = (down.dir, down.to.as_deref());
    assert_eq!(leads, (StairsDir::Down, Some(STAIR)));
}

/// The stair's own staircases: their direction, where each leads, and where each stands.
fn stair_ways(world: &World) -> Vec<(StairsDir, Option<&str>, Pos)> {
    (world.state.levels[STAIR].stairs())
        .map(|s| (s.dir, s.to.as_deref(), s.pos))
        .collect()
}

#[test]
fn the_stairs_floor_leads_up_to_lytelscraef_however_it_is_entered() {
    // Entered from the town, it was made with its `<` to Lytelscræf 2 all the same.
    let mut w = quiet("gimmwic");
    ask_peran(&mut w);
    stand_and_look(&mut w, TOWN_END);
    act(&mut w, "ascend");
    assert_eq!(w.state.current_level, STAIR);
    let ways = stair_ways(&w);
    let [
        (StairsDir::Up, Some(FLOOR), up),
        (StairsDir::Down, Some("gimmwic"), down),
    ] = ways[..]
    else {
        panic!("the stair's ways: {ways:?}");
    };
    assert_eq!(w.player_pos(), down, "arrives at the stair's foot");
    assert!(
        texts(&w)
            .iter()
            .any(|m| m == "You climb the stairs to Skeul Hir."),
        "{:?}",
        texts(&w)
    );
    // Entered from the top, the same floor.
    let mut top = quiet("gimmwic");
    ask_peran(&mut top);
    top.travel(FLOOR, None).expect("Lytelscræf 2");
    let end = (top.state.levels[FLOOR].stairs())
        .find(|s| s.to.as_deref() == Some(STAIR))
        .expect("open from the start")
        .pos;
    stand_and_look(&mut top, end);
    act(&mut top, "descend");
    assert_eq!(top.state.current_level, STAIR);
    assert_eq!(top.player_pos(), up, "arrives at the stair's top");
    assert_eq!(stair_ways(&top), ways, "the same floor either way in");
}

#[test]
fn the_long_stair_goes_both_ways_and_its_end_is_the_seeds() {
    // Made before the reveal.
    let mut before = quiet("gimmwic");
    before.travel(FLOOR, None).expect("Lytelscræf 2");
    let end = hidden_end(&before);

    // Made after it, by the climb itself (through the stair's floor): open from the start, on
    // the same cell.
    let mut w = quiet("gimmwic");
    ask_peran(&mut w);
    assert!(!w.state.levels.contains_key(FLOOR), "not made yet");
    stand_and_look(&mut w, TOWN_END);
    act(&mut w, "ascend");
    assert_eq!(w.state.current_level, STAIR);
    let up = stair_ways(&w)[0].2;
    stand_and_look(&mut w, up);
    act(&mut w, "ascend");
    assert_eq!(w.state.current_level, FLOOR);
    assert_eq!(w.player_pos(), end, "arrives on the far end");
    assert!(w.state.levels[FLOOR].hidden.is_empty());
    assert!(
        texts(&w)
            .iter()
            .any(|m| m == "You climb the stairs to Lytelscræf 2."),
        "{:?}",
        texts(&w)
    );

    // And back down, through the stair to the town.
    act(&mut w, "descend");
    assert_eq!(w.state.current_level, STAIR);
    assert_eq!(w.player_pos(), up);
    let down = stair_ways(&w)[1].2;
    stand_and_look(&mut w, down);
    act(&mut w, "descend");
    assert_eq!(w.state.current_level, "gimmwic");
    assert_eq!(w.player_pos(), TOWN_END);
    assert!(
        texts(&w)
            .iter()
            .any(|m| m == "You descend the stairs to Gimmwīc.")
    );

    // Lytelscræf 2's own stairs are as ever: its `<` to the first floor, its `>` to the third.
    let ways: Vec<(StairsDir, Option<&str>)> = (w.state.levels[FLOOR].stairs())
        .map(|s| (s.dir, s.to.as_deref()))
        .collect();
    assert_eq!(
        ways,
        [
            (StairsDir::Up, Some("lytelscraef:1")),
            (StairsDir::Down, Some("lytelscraef:3")),
            (StairsDir::Down, Some(STAIR)),
        ]
    );
}

#[test]
fn revealed_while_on_the_floor_the_end_opens_there() {
    let mut w = quiet("gimmwic");
    w.travel(FLOOR, None).expect("Lytelscræf 2");
    let end = hidden_end(&w);
    // The dev reveal stands in for Peran's word, heard while the player is up here.
    act(&mut w, &format!("reveal:{SKEUL_HIR}"));
    assert_eq!(terrain_at(&w, FLOOR, end), "stairs_down");
    stand_and_look(&mut w, end);
    act(&mut w, "descend");
    assert_eq!(w.state.current_level, STAIR);
    assert_eq!(w.player_pos(), stair_ways(&w)[0].2, "on the stair's top");
}

#[test]
fn a_hidden_stair_needs_both_its_ends() {
    let cave = "campaigns/ascmearc/data/dungeons/lytelscraef.toml";
    let stair = "campaigns/ascmearc/data/dungeons/skeul_hir.toml";
    let no_way_down = "keeping a hidden way down";
    let (above, bottom) = ("above = \"lytelscraef:2\"", "bottom = \"gimmwic\"");
    refused(&[
        // Led elsewhere, the stair's floor above it has no way down into it.
        (
            cave,
            "to = \"skeul_hir:1\"",
            "to = \"ceaptun\"",
            no_way_down,
        ),
        (
            cave,
            "id = \"skeul_hir\"",
            "id = \"elsewhere\"",
            "is no far end",
        ),
        (
            cave,
            "name = \"the Skeul Hir\"",
            "name = \"x\", opens = \"y\"",
            "no `opens`",
        ),
        (
            cave,
            "from = 2\nhidden",
            "from = 1\nto = 2\nhidden",
            "a row of one level",
        ),
        // Its `above` must keep a hidden way down into it, its `bottom` a way back up.
        (stair, above, "above = \"lytelscraef:1\"", no_way_down),
        (stair, bottom, "bottom = \"ceaptun\"", "with a `<` back"),
    ]);
}
