//! Roads run straight: a road the map draws straight through a square crosses it in one
//! line, and keeps its line on into the next square, bending only where water pushes its port
//! off the middle of a side.

use super::*;
use crate::content::local_area_id;
use crate::test_support::CONTENT;

/// The continuous world's square.
const SQUARE: (i32, i32) = (120, 120);

/// How far, across its way, a road may stray from its line: the road is two cells wide.
const STRAY: i32 = 2;

/// Every square of the Ascmearc's surface whose map cell is a road with road (or a location) on
/// two opposite sides and on neither of the other two, for two seeds: its road runs on those two
/// sides alone (no diagonal round a crossroads); its two ports lie within a tenth of the side of
/// each other across the way (a road end of a placed level may pull one a little off the middle)
/// unless water lies in the middle half of either side's rim (a band the port keeps off); and
/// every cell of the line between the ports has road or bridge within [`STRAY`] across it. So
/// the road neither zigzags from square to square nor bends inside one.
#[test]
fn roads_run_straight_through_their_squares() {
    let campaign = "ascmearc";
    let map = CONTENT.overworld_of(campaign).expect("the overworld");
    let id = |name: &str| CONTENT.terrain_id(name).expect(name);
    let (road, bridge) = (id("dirt_road"), id("bridge"));
    let wet = ["shallow_water", "water", "running_water", "deep_water"].map(id);
    let on_map = |p: Pos| {
        (map.terrain.get(p)).is_some_and(|t| {
            let d = CONTENT.terrain(*t);
            d.stairs.is_some() || d.landscape == Some(Landscape::Road)
        })
    };
    let mut checked = 0;
    let mut faults = Vec::new();
    for seed in 1..=2 {
        let fall = Fall::of_world(&CONTENT, campaign, seed).expect("a fall");
        for (cell, &t) in map.terrain.iter() {
            if t != id("road") {
                continue;
            }
            let sides: Vec<Dir> = ([Dir::W, Dir::N, Dir::S, Dir::E].into_iter())
                .filter(|d| on_map(cell.step(*d)))
                .collect();
            if !matches!(sides[..], [Dir::N, Dir::S] | [Dir::W, Dir::E]) {
                continue;
            }
            let area = world_area(&CONTENT, campaign, cell).expect("a road's square");
            let setting = Setting::read(&CONTENT, &area, seed, SQUARE);
            let mut ways = setting.roads.clone();
            ways.sort_by_key(|d| d.delta());
            if ways != sides {
                faults.push(format!("{cell}: roads {ways:?}"));
                continue;
            }
            let ports = ports::route_in(&CONTENT, &area, &setting, &fall.at(cell), Some(campaign));
            let roads: Vec<Port> = (ports.into_iter())
                .filter(|p| p.kind == PortKind::Road)
                .collect();
            let [a, b] = roads[..] else {
                faults.push(format!("{cell}: road ports {roads:?}"));
                continue;
            };
            let made = crate::mapgen::square_terrain(
                &CONTENT,
                (campaign, seed),
                &local_area_id(cell),
                SQUARE,
                (&fall, None, None),
            )
            .expect("a square");
            let t = &made.template().terrain;
            checked += 1;
            let len = ports::length(SQUARE, a.side);
            let watered = |side: Dir| {
                (len / 4..len - len / 4).any(|o| wet.contains(&t[ports::rim_cell(SQUARE, side, o)]))
            };
            if (a.at - b.at).abs() > len / 10 && !watered(a.side) && !watered(b.side) {
                faults.push(format!(
                    "{cell} seed {seed}: ports at {} and {}",
                    a.at, b.at
                ));
                continue;
            }
            let across = match a.side {
                Dir::N | Dir::S => (1, 0),
                _ => (0, 1),
            };
            let (from, to) = (a.cells(SQUARE)[0], b.cells(SQUARE)[0]);
            let near = |p: Pos| {
                (-STRAY..=STRAY + 1).any(|k| {
                    let q = Pos::new(p.x + across.0 * k, p.y + across.1 * k);
                    t.get(q).is_some_and(|x| *x == road || *x == bridge)
                })
            };
            if let Some(p) = water::line(from, to).into_iter().find(|p| !near(*p)) {
                faults.push(format!(
                    "{cell} seed {seed}: no road near {p} ({from} to {to})"
                ));
            }
        }
    }
    assert!(checked > 50, "{checked} squares");
    faults.truncate(30);
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
