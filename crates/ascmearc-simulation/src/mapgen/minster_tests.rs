//! The minster generator (`minster.rs`) on Fennmynster's floors: snapshots of its
//! first, fourth, and bottom floor; the central room with its altar of the floor's faith and its
//! four corridors; the sunken crypt in one quarter; and no deep water on the top floor.

use super::floors_tests::{Made, swept};
use super::tests::describe;
use super::*;
use crate::test_support::{CONTENT, stamps};

const MINSTER: &str = "fennmynster";

#[test]
fn first_fourth_and_bottom_floor_snapshots() {
    for depth in [1, 4, 8] {
        let id = format!("fennmynster:{depth}");
        insta::assert_snapshot!(
            format!("minster_seed_1_depth_{depth}"),
            describe(&generate(&CONTENT, ("ascmearc", 1), &id, Some("ascmearc")).expect("made"))
        );
    }
}

/// Whether `p` is open and dry in `level`: not its rock and not deep water (a chest, candles, or
/// a sconce may stand in the way: they are walked round).
fn dry(level: &LevelTemplate, p: Pos) -> bool {
    let (deep, rock) = (
        CONTENT.terrain_id("deep_water"),
        level.terrain.get(Pos::new(0, 0)),
    );
    (level.terrain.get(p)).is_some_and(|t| Some(*t) != deep && Some(t) != rock)
}

/// The four corridors from `at`: each way, the cells walked dry from it in a straight line, and
/// the share (percent) of the cells either side of that line walked dry too (three wide).
fn corridors(level: &LevelTemplate, at: Pos) -> [(i32, i32); 4] {
    [Dir::N, Dir::E, Dir::S, Dir::W].map(|d| {
        let side = match d {
            Dir::N | Dir::S => Dir::E,
            _ => Dir::S,
        };
        let (mut p, mut length, mut wide) = (at, 0, 0);
        while dry(level, p.step(d)) {
            p = p.step(d);
            length += 1;
            wide += i32::from(dry(level, p.step(side)))
                + i32::from(dry(level, p.step(side.opposite())));
        }
        (length, wide * 50 / length.max(1))
    })
}

/// The central room's altar: the one altar the four corridors run from (`None` if none does).
fn centre(level: &LevelTemplate) -> Option<Pos> {
    let (w, h) = (level.terrain.width(), level.terrain.height());
    let ends = [h / 2 - 8, w / 2 - 12, h / 2 - 8, w / 2 - 12];
    let mut found = (level.altars.keys().copied()).filter(|at| {
        let ways = corridors(level, *at);
        (ways.iter().zip(ends)).all(|(&(length, wide), end)| length >= end && wide >= 90)
    });
    let at = found.next()?;
    found.next().is_none().then_some(at)
}

/// The top floor's flood (10) never drowns a cell.
#[test]
fn deep_water_lies_below_the_top_floor_only() {
    let deep = CONTENT.terrain_id("deep_water").expect("deep water");
    let drowned = |f: &Made| f.level.terrain.cells().contains(&deep);
    assert!(!swept(MINSTER).filter(|f| f.depth == 1).any(drowned));
    assert!(swept(MINSTER).any(drowned));
}

#[test]
fn the_central_room_holds_the_floors_altar() {
    for f in swept(MINSTER) {
        let at = centre(&f.level).unwrap_or_else(|| panic!("{} seed {}", f.level.id, f.seed));
        let (w, h) = (f.level.terrain.width(), f.level.terrain.height());
        let central = (at.x - w / 2).abs() <= 4 && (at.y - h / 2).abs() <= 2;
        assert!(central, "{}: {at}", f.level.id);
        let want = if f.depth < 5 { "mynster" } else { "dark" };
        let faith = f.level.altars[&at].faith;
        assert_eq!(faith, CONTENT.faiths().id(want), "{}", f.level.id);
    }
}

/// The corridors from the central altar reach within a few cells of the edge: north and south
/// within 6, east and west within 8, one of these past its end at its sunk drain.
#[test]
fn four_corridors_run_from_the_central_altar_to_the_edges() {
    for f in swept(MINSTER) {
        let at = centre(&f.level).expect("the central room");
        let (w, h) = (f.level.terrain.width(), f.level.terrain.height());
        let [n, e, s, west] = corridors(&f.level, at).map(|(length, _)| length);
        let near = at.y - n <= 6 && at.y + s >= h - 7 && at.x - west <= 8 && at.x + e >= w - 9;
        assert!(near, "{} seed {}", f.level.id, f.seed);
    }
}

/// A cloister left out as rock takes its arcade with it (a pillar left behind fell to rubble that
/// no way reaches, and `rejoin` refused the floor).
#[test]
fn every_floor_is_made_on_its_first_attempt() {
    for f in swept(MINSTER) {
        assert_eq!(f.effort.attempts, 1, "{} seed {}", f.level.id, f.seed);
    }
}

/// The sunken crypt lies in one quarter of the bottom: clear of both lines of corridors through
/// the central room.
#[test]
fn the_sunken_crypt_lies_in_one_quarter_of_the_bottom() {
    let v = CONTENT.vault("sunken_crypt").expect("the sunken crypt");
    for f in swept(MINSTER).filter(|f| f.depth == f.def.depth) {
        let (at, _) = *stamps(&f.level, v).first().expect("the crypt whole");
        let c = centre(&f.level).expect("the central room");
        let off = |lo: i32, hi: i32, c: i32| hi < c - 2 || lo > c + 2;
        let quarter = off(at.x, at.x + v.width() - 1, c.x) && off(at.y, at.y + v.height() - 1, c.y);
        assert!(quarter, "seed {}: {at}", f.seed);
    }
}
