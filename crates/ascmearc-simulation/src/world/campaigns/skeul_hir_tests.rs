//! The Skeul Hir: the deep gnomes' old long stair from Gimmwīc's arrival cave to Lytelscræf 2, a
//! floor of its own (`skeul_hir:1`) beside Gimmwīc, its `bottom`, joined to Lytelscræf 2, its
//! `above`, by a portal. Until Headman Peran gives the moot's answer (`gnome_reply`) its way from
//! Gimmwīc is plain wall and both ends of the portal are plain floor; the one reveal
//! (`world/levels/reveal.rs`) opens all three.

use crate::content::StairsLink;
use crate::test_support::{
    alone, ask, leads_to, level_of, placed_cell, quests_done, quiet, refused, run as act, stage,
    stairs_of, stand_and_look, texts,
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

/// The cell of the portal's end in `place` while it is hidden.
fn hidden_end(world: &World, place: &str) -> Pos {
    let level = level_of(world, place);
    (level.hidden.iter())
        .find_map(|(p, h)| (h.id == SKEUL_HIR && level.record_at(*p).id == place).then_some(*p))
        .expect("an end of the portal")
}

/// Whether the player walks from where they are to `end`, on the level they share.
fn walks_to(world: &World, end: Pos) -> bool {
    let grid = &world.state.current().terrain;
    let open = |p: Pos| (grid.get(p)).is_some_and(|t| world.content().terrain(*t).is_way());
    let mut seen = std::collections::BTreeSet::from([world.player_pos()]);
    let mut queue: Vec<Pos> = seen.iter().copied().collect();
    while let Some(p) = queue.pop() {
        queue.extend(
            (Dir::ALL.map(|d| p.step(d)).into_iter()).filter(|q| open(*q) && seen.insert(*q)),
        );
    }
    seen.contains(&end)
}

#[test]
fn before_the_moots_answer_nothing_finds_the_portal() {
    let mut w = quiet("gimmwic");
    assert_eq!(terrain_at(&w, "gimmwic", town_end(&w)), "wall");
    let far = hidden_end(&w, STAIR);
    assert!(!walks_to(&w, far), "shut");
    w.travel(FLOOR, None).expect("Lytelscræf 2");
    let near = hidden_end(&w, FLOOR);
    for (place, end, other) in [(FLOOR, near, STAIR), (STAIR, far, FLOOR)] {
        if place == STAIR {
            w.travel("gimmwic", None).expect("Gimmwīc");
        }
        assert_eq!(level_of(&w, place).terrain.remembered(end), None);
        stand_and_look(&mut w, end);
        let said = texts(&w).len();
        act(&mut w, "search:20 descend");
        let off = (Dir::ALL.into_iter())
            .find(|d| level_of(&w, place).is_walkable(w.content(), end.step(*d)))
            .expect("a way off it");
        w.apply(&crate::action::Action::Move(off));
        w.apply(&crate::action::Action::Move(off.opposite()));
        assert_eq!(w.player_pos(), end, "stepped on");
        assert_eq!(terrain_at(&w, place, end), "floor", "{place}");
        assert_eq!(leads_to(&w, end), None, "{place}");
        assert_eq!(way(&w, place, other), None, "{place}");
        assert_eq!(w.state.here().id, place);
        let told = texts(&w)[said..].join("\n");
        assert!(
            !told.contains("portal") && !told.contains("Skeul"),
            "{told}"
        );
    }
}

#[test]
fn the_moots_answer_opens_the_slab_and_both_ends_of_the_portal() {
    let mut w = quiet("gimmwic");
    let far = hidden_end(&w, STAIR);
    w.travel(FLOOR, None).expect("Lytelscræf 2");
    let near = hidden_end(&w, FLOOR);
    w.travel("gimmwic", None).expect("back down");
    ask_peran(&mut w);
    let words = texts(&w);
    assert!(words.iter().any(|m| m.contains("the Skeul Hir.")), "told");
    // The slab is a way through, onto the tunnel, and leads to no other level.
    assert_eq!(terrain_at(&w, "gimmwic", town_end(&w)), "floor");
    assert_eq!(way(&w, "gimmwic", STAIR), None);
    assert!(walks_to(&w, far));
    // Stored while the player was below, Lytelscræf 2 opens its end as it is come back to.
    w.travel(FLOOR, None).expect("Lytelscræf 2 again");
    for (place, end, other) in [(FLOOR, near, STAIR), (STAIR, far, FLOOR)] {
        if place == STAIR {
            w.travel("gimmwic", None).expect("Gimmwīc");
        }
        assert_eq!(terrain_at(&w, place, end), "crystal_portal");
        assert!(level_of(&w, place).terrain.remembered(end).is_some());
        assert_eq!(way(&w, place, other).expect("the portal").pos, end);
    }
    // The dev `travel:`, with no stairs back to where they were, arrives on its one way.
    w.travel(STAIR, None).expect("the Skeul Hir");
    assert_eq!(w.player_pos(), far);
}

/// The portal taken from Lytelscræf 2 and back, by a player with a wolf at heel and a kobold after
/// them, and again from a save made beside it.
#[test]
fn the_portal_leads_there_and_back_with_friend_and_foe() {
    let mut w = quiet("gimmwic");
    ask_peran(&mut w);
    let far = way(&w, STAIR, FLOOR).expect("the far end").pos;
    // Made after the reveal, the floor has its end open.
    w.travel(FLOOR, None).expect("Lytelscræf 2");
    let near = way(&w, FLOOR, STAIR).expect("the near end").pos;
    stand_and_look(&mut w, near);
    alone(&mut w);
    act(&mut w, "ally:wolf");
    let level = level_of(&w, FLOOR);
    let kobold = (Dir::ALL.map(|d| near.step(d)).into_iter())
        .find(|p| level.is_walkable(w.content(), *p) && w.state.actor_at(level.id(), *p).is_none())
        .expect("room beside it");
    act(&mut w, &format!("summon:kobold@{},{}", kobold.x, kobold.y));
    crate::test_support::noticed(&mut w);
    let saved = crate::save::encode(&w);
    let mut loaded = crate::save::decode(&saved, w.content().clone()).expect("loaded");
    for w in [&mut w, &mut loaded] {
        act(w, "levelup:auto descend");
        assert_eq!((w.state.here().id, w.player_pos()), (STAIR.into(), far));
        let wolf = w.state.actors.allied().next().expect("the wolf");
        assert_eq!(wolf.level, w.state.current_level);
        let words = texts(w);
        for line in [
            "You step through the portal to the Skeul Hir.",
            "The kobold follows you through the portal.",
        ] {
            assert!(words.iter().any(|m| m == line), "{line}: {words:?}");
        }
        act(w, "descend");
        assert_eq!((w.state.here().id, w.player_pos()), (FLOOR.into(), near));
        let words = texts(w);
        let back = "You step through the portal to Lytelscræf 2.";
        assert!(words.iter().any(|m| m == back), "{words:?}");
    }
}

#[test]
fn opened_while_the_player_stands_on_it_the_end_opens_there() {
    let mut w = quiet("gimmwic");
    w.travel(FLOOR, None).expect("Lytelscræf 2");
    let end = hidden_end(&w, FLOOR);
    stand_and_look(&mut w, end);
    // The dev reveal stands in for Peran's word, heard while the player is up here.
    act(&mut w, &format!("reveal:{SKEUL_HIR}"));
    assert_eq!(leads_to(&w, end).as_deref(), Some("the Skeul Hir"));
    act(&mut w, "levelup:auto descend");
    assert_eq!(w.state.here().id, STAIR);
}

#[test]
fn the_portal_needs_both_its_ends() {
    let cave = "campaigns/ascmearc/data/dungeons/lytelscraef.toml";
    let stair = "campaigns/ascmearc/data/dungeons/skeul_hir.toml";
    let no_way_down = "keeping a hidden portal";
    let (above, bottom) = ("above = \"lytelscraef:2\"", "bottom = \"gimmwic\"");
    refused(&[
        // Led elsewhere, the stair's floor above it has no portal into it.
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
            "is no end of a portal",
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
        // Its `above` must keep a hidden portal into it, its `bottom` a way back.
        (stair, above, "above = \"lytelscraef:1\"", no_way_down),
        (stair, bottom, "bottom = \"ceaptun\"", "with a `<` back"),
    ]);
}
