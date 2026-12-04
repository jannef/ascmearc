//! Loops that cut a detour (#2684): the pass on a drawn floor, and the check the kinds' tests
//! (`rooms_tests.rs`, `tunnels_tests.rs`) run on their own floors.

use super::*;
use crate::content::{Content, Loops};
use crate::mapgen::Palette;
use crate::mapgen::connect::longest_walk;
use crate::test_support::CONTENT;

/// Replays `opened` on `before`, the floor as it was before the loops, in order, and checks
/// each: its cells were rock, and its two sides were at least `min_detour` percent of the floor's
/// longest walk (`connect::longest_walk` from `up`) more apart on foot, by a true walk, than
/// through the opening.
pub(in crate::mapgen) fn detours_hold(
    mut before: Canvas,
    up: Pos,
    opened: &[Opening],
    p: &Loops,
) -> Result<(), String> {
    let (w, h) = (before.width(), before.height());
    for (n, o) in opened.iter().enumerate() {
        let passable = |q: Pos| before.is_passable(q);
        let most = longest_walk(w, h, up, passable);
        let (a, b) = o.sides();
        let walk = walks(w, h, a, passable)[b];
        let least = most * p.min_detour / 100 + o.cells.len() as u32 + 1;
        if walk < least || walk == u32::MAX {
            return Err(format!(
                "loop {n} at {:?}: its sides {a} and {b} {walk} steps apart, {least} wanted",
                o.cells
            ));
        }
        if !o.cells.iter().all(|q| before.is_rock(*q)) {
            return Err(format!("loop {n} at {:?} not through rock", o.cells));
        }
        for &q in &o.cells {
            let floor = before.pal.floor;
            before.set(q, floor);
        }
    }
    Ok(())
}

/// An empty canvas of `size`, all rock.
fn rock(content: &Content, size: (i32, i32)) -> Canvas<'_> {
    let pal = Palette::resolve(content).expect("palette");
    let depths = content.dungeon("depths").expect("depths");
    let odds = depths.room_odds(1).expect("odds");
    Canvas::new(content, pal, (odds, None), Vec::new(), size)
}

/// A corridor bent like a U, its arms two cells of rock apart: the loop goes where the arms are
/// farthest apart on foot, at their open ends; then the next ones where the ring is still long
/// round, each `gap` steps from the last; none where the detour asked is longer than the floor.
#[test]
fn a_loop_opens_where_the_walk_round_is_longest() {
    let mut canvas = rock(&CONTENT, (30, 9));
    let floor = canvas.pal.floor;
    for x in 2..=27 {
        canvas.set(Pos::new(x, 2), floor);
        canvas.set(Pos::new(x, 5), floor);
    }
    for y in 2..=5 {
        canvas.set(Pos::new(27, y), floor);
    }
    let up = Pos::new(2, 2);
    let once = Loops {
        most: 1,
        min_detour: 50,
        gap: 0,
        reach: 2,
    };
    let opened = open(&mut canvas.clone(), up, &once, |_, _| true, |_, _| {});
    let wanted = Opening {
        cells: vec![Pos::new(2, 3), Pos::new(2, 4)],
        dir: Dir::S,
    };
    assert_eq!(opened, [wanted]);
    detours_hold(canvas.clone(), up, &opened, &once).expect("the detour");
    let cut = |c: &mut Canvas, o: &Opening| {
        for &q in &o.cells {
            c.set(q, floor);
        }
    };
    // The ring then is cut across its middle, and no more: the quarters left are short.
    let more = Loops {
        most: 4,
        gap: 6,
        ..once
    };
    let opened = open(&mut canvas.clone(), up, &more, |_, _| true, cut);
    assert_eq!(opened.len(), 2, "{opened:?}");
    assert!((10..=19).contains(&opened[1].cells[0].x), "{opened:?}");
    detours_hold(canvas.clone(), up, &opened, &more).expect("the detours");
    // Asked for more than the floor's longest walk, none.
    let none = Loops {
        min_detour: 101,
        ..once
    };
    assert!(open(&mut canvas.clone(), up, &none, |_, _| true, cut).is_empty());
    // Where the kind refuses it, the next best.
    let not_there = |_: &Canvas, o: &Opening| o.cells[0].x != 2;
    let opened = open(&mut canvas, up, &once, not_there, cut);
    assert_eq!(opened[0].cells[0], Pos::new(3, 3));
}
