//! Which sides keep a way out, and the corner rule.

use super::tests::redrawn;
use super::*;
use crate::content::{Content, local_area_id};
use crate::test_support::{CONTENT, open_ground, walked};

const STRAIGHT: [Dir; 4] = [Dir::N, Dir::E, Dir::S, Dir::W];
const CORNERS: [Dir; 4] = [Dir::NE, Dir::SE, Dir::SW, Dir::NW];

fn area(content: &Content, campaign: &str, seed: u64, cell: Pos) -> LevelTemplate {
    crate::mapgen::generate(content, (campaign, seed), &local_area_id(cell), None)
        .unwrap_or_else(|e| panic!("{campaign} {cell} seed {seed}: {e}"))
}

/// Whether overworld cell `p` of `campaign` can be walked onto.
fn walkable_cell(content: &Content, campaign: &str, p: Pos) -> bool {
    let map = content.overworld_of(campaign).expect("an overworld");
    (map.terrain.get(p)).is_some_and(|t| content.terrain(*t).walkable)
}

/// Whether way `port` lies within the quarter of its side at corner `corner`'s end.
fn at_corner_end(port: &Port, corner: Dir) -> bool {
    let (dx, dy) = corner.delta();
    let toward = if matches!(port.side, Dir::N | Dir::S) {
        dx
    } else {
        dy
    };
    let len = ports::length(SIZE, port.side);
    if toward < 0 {
        port.at < len / 4
    } else {
        port.at + port.kind.width() > len - len / 4
    }
}

/// Rock cells of the Ascmearc's map that touch land at a corner alone, a few of them, far apart.
fn corner_cells() -> Vec<Pos> {
    let map = CONTENT.overworld_of("ascmearc").expect("an overworld");
    let open = |p: Pos| walkable_cell(&CONTENT, "ascmearc", p);
    let mut found: Vec<Pos> = Vec::new();
    for (p, t) in map.terrain.iter() {
        if CONTENT.terrain(*t).id == "mountains"
            && !STRAIGHT.iter().any(|d| open(p.step(*d)))
            && CORNERS.iter().any(|d| open(p.step(*d)))
            && found.last().is_none_or(|last| p.y - last.y > 25)
        {
            found.push(p);
        }
    }
    found
}

/// A land cell reached only diagonally keeps a way at the end of a side towards every walkable
/// corner, and the player arriving from that corner lands on a rim cell joined to the rest.
#[test]
fn cells_reached_only_diagonally_keep_a_way_towards_their_corners() {
    let campaign = "ascmearc";
    let cells = corner_cells();
    assert!(cells.len() >= 4, "{cells:?}");
    let drawn: Vec<(Pos, char)> = cells.iter().map(|p| (*p, 'h')).collect();
    let content = redrawn(&drawn).content();
    for cell in cells {
        let walkable = |d: Dir| walkable_cell(&content, campaign, cell.step(d));
        assert!(
            !STRAIGHT.into_iter().any(walkable),
            "{cell}: a straight way in"
        );
        let corners: Vec<Dir> = CORNERS.into_iter().filter(|d| walkable(*d)).collect();
        assert!(!corners.is_empty(), "{cell}: no way in at all");
        for seed in 0..4 {
            let routed = ports(&content, (campaign, seed), &local_area_id(cell));
            for &corner in &corners {
                let (dx, dy) = corner.delta();
                let beside = [Dir::from_delta(dx, 0), Dir::from_delta(0, dy)];
                assert!(
                    routed.iter().any(|p| p.kind == PortKind::Way
                        && beside.contains(&Some(p.side))
                        && at_corner_end(p, corner)),
                    "{cell} seed {seed}: no way towards {corner}: {routed:?}"
                );
            }
            let level = area(&content, campaign, seed, cell);
            let reach = walked(&level, level.player_start.expect("a start"), |p| {
                open_ground(&level, p)
            });
            for port in &routed {
                for p in port.cells(SIZE) {
                    assert!(reach[p], "{cell} seed {seed}: {port:?} cut off at {p}");
                }
            }
            for &corner in &corners {
                let p = arrival(&level.terrain, &CONTENT, corner).expect("an arrival");
                assert!(reach[p], "{cell} seed {seed}: arrival from {corner} at {p}");
            }
        }
    }
}

/// A square beside the map's rim has no port and no way out on that side; it still has one.
#[test]
fn the_maps_rim_has_no_way_out() {
    let campaign = "showcase";
    let map = CONTENT.overworld_of(campaign).expect("an overworld");
    let (w, h) = (map.terrain.width(), map.terrain.height());
    let on_rim: Vec<Pos> = (0..h)
        .flat_map(|y| (0..w).map(move |x| Pos::new(x, y)))
        .filter(|p| p.x == 0 || p.y == 0 || p.x == w - 1 || p.y == h - 1)
        .filter(|p| CONTENT.local_area(campaign, &local_area_id(*p)).is_some())
        .take(6)
        .collect();
    assert!(!on_rim.is_empty(), "no area on the map's rim");
    for cell in on_rim {
        let off: Vec<Dir> = (STRAIGHT.into_iter())
            .filter(|d| map.terrain.get(cell.step(*d)).is_none())
            .collect();
        for seed in 0..3 {
            let routed = ports(&CONTENT, (campaign, seed), &local_area_id(cell));
            assert!(
                routed.iter().all(|p| !off.contains(&p.side)),
                "{cell}: a port off the map: {routed:?}"
            );
            assert!(routed.iter().any(|p| p.kind == PortKind::Way), "{cell}");
            area(&CONTENT, campaign, seed, cell);
        }
    }
}

/// The corner rule for roads: where a diagonal road crosses a corner, the corner's three rim
/// cells are open in every square meeting there, and a road reaches the rim nowhere else but its
/// ports.
#[test]
fn diagonal_roads_cross_at_the_corner_alike_in_every_square() {
    let campaign = "showcase";
    let content = &**CONTENT;
    let map = content.overworld_of(campaign).expect("an overworld");
    let (w, h) = SIZE;
    let road = [id("dirt_road"), id("bridge")];
    let corner_cells = |corner: Dir| {
        let (dx, dy) = corner.delta();
        let (x, y) = (
            if dx < 0 { 0 } else { w - 1 },
            if dy < 0 { 0 } else { h - 1 },
        );
        [Pos::new(x, y), Pos::new(x - dx, y), Pos::new(x, y - dy)]
    };
    let mut crossed = 0;
    for y in 0..map.terrain.height() {
        for x in 0..map.terrain.width() {
            let cell = Pos::new(x, y);
            let Some(local) = content.local_area(campaign, &local_area_id(cell)) else {
                continue;
            };
            let setting = Setting::read(content, &local, 1, SIZE);
            if setting.crossings.is_empty() {
                continue;
            }
            crossed += 1;
            let level = area(content, campaign, 1, cell);
            let walkable = |p: Pos| content.terrain(level.terrain[p]).walkable;
            for &corner in &setting.crossings {
                for p in corner_cells(corner) {
                    assert!(walkable(p), "{cell}: corner {corner} shut at {p}");
                }
            }
            let routed = ports(content, (campaign, 1), &local_area_id(cell));
            let at_ports: Vec<Pos> = (routed.iter())
                .filter(|p| p.kind == PortKind::Road)
                .flat_map(|p| p.cells(SIZE))
                .collect();
            let at_corners: Vec<Pos> = (setting.crossings.iter())
                .flat_map(|c| corner_cells(*c))
                .collect();
            let rim = |p: &Pos| p.x == 0 || p.y == 0 || p.x == w - 1 || p.y == h - 1;
            for (p, t) in level.terrain.iter() {
                if rim(&p) && road.contains(t) {
                    assert!(
                        at_ports.contains(&p) || at_corners.contains(&p),
                        "{cell}: road on the rim at {p}"
                    );
                }
            }
        }
    }
    assert!(crossed > 0, "no diagonal road on the showcase's map");
}

/// The terrain id of `name`.
fn id(name: &str) -> crate::content::TerrainId {
    CONTENT.terrain_id(name).expect("terrain")
}

/// Mountains raise the rock towards their side: a square beside them has more crags along that
/// side than along its others.
#[test]
fn mountains_lower_the_rock_level_towards_their_side() {
    use crate::content::Landscape;
    let mountains = CONTENT
        .terrain(id("mountains"))
        .levels
        .expect("mountains' levels");
    let kit = super::Kit::resolve(&CONTENT).expect("kit");
    let origin = Pos::new(0, 0);
    let world = super::noise::World { seed: 1, origin };
    let (w, h) = SIZE;
    for land in [Landscape::Forest, Landscape::Plains, Landscape::Hills] {
        let own = CONTENT.lands().get(land).expect("a land").levels;
        // Rock is where the height field stands over the level (`fields.rs`'s `rock`): the
        // mountains' level is the lowest, so more of the field stands over it.
        assert!(mountains.height < own.height, "{land:?}");
        let setting = Setting {
            neighbors: vec![(Dir::E, mountains)],
            ..tests::bare(land, kit.grass, world)
        };
        let at = |x| fields::levels_at(&setting, own, SIZE, Pos::new(x, h / 2)).height;
        // Halfway to the mountains' at their side, the land's own on the far one.
        assert!(
            (at(w - 1) - (own.height + mountains.height) / 2).abs() <= 1,
            "{land:?}"
        );
        assert_eq!(at(0), own.height, "{land:?}");
    }
}
