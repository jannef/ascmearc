//! The Skeul Hir: the deep gnomes' old long stair from Gimmwīc's arrival cave up
//! to Lytelscræf 2, a hidden way with two ends (`world/levels/reveal.rs`, `mapgen/hidden.rs`) and
//! a floor of its own between them (`skeul_hir:1`, beside its `bottom`, Gimmwīc, and with
//! Lytelscræf 2 its `above`). The one end is plain wall and the other plain floor until Headman
//! Peran gives the moot's answer (`gnome_reply`); then Gimmwīc's is open onto the tunnel to the
//! stair's floor and Lytelscræf 2's is stairs down into it, whose `<` leads back up. Lytelscræf 2
//! keeps its end on the cell its own generation picks, the same for the same seed, whether the
//! floor was made before the reveal or after.

use crate::content::{StairsDir, StairsLink};
use crate::test_support::{
    ask, level_of, placed_cell, quests_done, quiet, refused, run as act, stage, stairs_of,
    stand_and_look, texts,
};
use crate::world::*;

const SKEUL_HIR: &str = "skeul_hir";
const FLOOR: &str = "lytelscraef:2";
/// The stair itself, the one floor between.
const STAIR: &str = "skeul_hir:1";

/// The letter delivered, Peran gives the moot's answer.
fn ask_peran(world: &mut World) {
    quests_done(world, &["gnome_letter"]);
    ask(world, "peran", "quest-gnome_reply");
    assert_eq!(stage(world, "gnome_reply"), Some(Stage::Active));
}

/// Gimmwīc's end, in the arrival cave's west wall.
fn town_end(world: &World) -> Pos {
    placed_cell(world, "gimmwic", Pos::new(1, 3))
}

fn terrain_at(world: &World, place: &str, at: Pos) -> String {
    let t = level_of(world, place).terrain[at];
    world.content().terrain(t).id.clone()
}

/// The staircase of `place` that leads to `to`, if there is one.
fn way(world: &World, place: &str, to: &str) -> Option<StairsLink> {
    let mut stairs = stairs_of(world, place).into_iter();
    stairs.find(|s| s.to.as_deref() == Some(to))
}

/// Where Lytelscræf 2 keeps the far end while it is hidden.
fn hidden_end(world: &World) -> Pos {
    let level = level_of(world, FLOOR);
    (level.hidden.iter())
        .find_map(|(p, h)| (h.id == SKEUL_HIR).then_some(*p))
        .expect("Lytelscræf 2 keeps the Skeul Hir's end")
}

/// Whether the player walks from where they are to the stair's `<`, on the level they share.
fn walks_to_the_stair(world: &World) -> bool {
    let up = way(world, STAIR, FLOOR).expect("the stair's top").pos;
    let grid = &world.state.current().terrain;
    let open = |p: Pos| (grid.get(p)).is_some_and(|t| world.content().terrain(*t).is_way());
    let mut seen = std::collections::BTreeSet::from([world.player_pos()]);
    let mut queue: Vec<Pos> = seen.iter().copied().collect();
    while let Some(p) = queue.pop() {
        queue.extend(
            (Dir::ALL.map(|d| p.step(d)).into_iter()).filter(|q| open(*q) && seen.insert(*q)),
        );
    }
    seen.contains(&up)
}

#[test]
fn both_ends_are_plain_and_lead_nowhere_before_the_moots_answer() {
    let mut w = quiet("gimmwic");
    assert_eq!(terrain_at(&w, "gimmwic", town_end(&w)), "wall");
    assert!(!walks_to_the_stair(&w), "shut");
    w.travel(FLOOR, None).expect("Lytelscræf 2");
    let end = hidden_end(&w);
    assert_eq!(terrain_at(&w, FLOOR, end), "floor");
    assert_eq!(way(&w, FLOOR, STAIR), None);
    let known = level_of(&w, FLOOR).terrain.remembered(end);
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
    // The slab is a way through, onto the tunnel, and leads to no other level.
    assert_eq!(terrain_at(&w, "gimmwic", town_end(&w)), "floor");
    assert_eq!(way(&w, "gimmwic", STAIR), None);
    assert!(walks_to_the_stair(&w));
    // Stored while the player was below, the floor opens its end as it is come back to.
    w.travel(FLOOR, None).expect("Lytelscræf 2 again");
    let level = level_of(&w, FLOOR);
    assert!(level.hidden.is_empty());
    assert_eq!(terrain_at(&w, FLOOR, end), "stairs_down");
    assert!(level.terrain.remembered(end).is_some(), "marked on the map");
    let down = way(&w, FLOOR, STAIR).expect("the stairs down");
    assert_eq!((down.dir, down.pos), (StairsDir::Down, end));
}

#[test]
fn walked_into_from_the_town_the_stair_leads_up_to_its_end_and_back() {
    // Lytelscræf 2 made before the reveal keeps its end where one made after it does.
    let mut before = quiet("gimmwic");
    before.travel(FLOOR, None).expect("Lytelscræf 2");
    let end = hidden_end(&before);

    let mut w = quiet("gimmwic");
    ask_peran(&mut w);
    let up = way(&w, STAIR, FLOOR).expect("the stair's top").pos;
    stand_and_look(&mut w, up);
    // The levels the first arrivals' XP gave are taken first.
    act(&mut w, "levelup:auto ascend");
    assert_eq!(w.state.here().id, FLOOR);
    assert_eq!(w.player_pos(), end, "arrives on the far end");
    let words = texts(&w);
    assert!(
        words
            .iter()
            .any(|m| m == "You climb the stairs to Lytelscræf 2."),
        "{words:?}"
    );
    act(&mut w, "levelup:auto descend");
    assert_eq!(w.state.here().id, STAIR);
    assert_eq!(w.player_pos(), up);

    // Lytelscræf 2's own stairs are as ever: its `<` to the first floor, its `>` to the third.
    let stairs = stairs_of(&w, FLOOR);
    let ways: Vec<(StairsDir, Option<&str>)> =
        (stairs.iter()).map(|s| (s.dir, s.to.as_deref())).collect();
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
    act(&mut w, "levelup:auto descend");
    assert_eq!(w.state.here().id, STAIR);
    let up = way(&w, STAIR, FLOOR).expect("the stair's top").pos;
    assert_eq!(w.player_pos(), up, "on the stair's top");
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
