//! The air on the map (`data/air_glow.toml`, `content/air_glow.rs`; docs/dev/rendering.md
//! "The effects, one line each"): how thick the air is with smoke, gas, or falling snow on each cell in
//! sight, from what the player perceives, a byte a cell ([`of_view`]); the smoke of a fire out of
//! sight drifts in through the cells not seen (`PerceptionView::hidden_air`), shown only on those
//! seen. The GPU does the rest
//! (`console.wgsl`'s `through_air`, the engine's solid field): soft across cells, stopped by
//! walls, it dims what lies in it and glows with the point lights' light that reaches it.

use super::particle_mask;
use ascmearc_core::Pos;
use ascmearc_core::content::{AirGlow, MaskSet, TerrainId, ZoneKind};
use ascmearc_core::perception::{CellView, PerceptionView};
use glam::{IVec2, UVec2};

/// What is known of a cell, as the air mask reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Known {
    pub terrain: TerrainId,
    pub zone: Option<ZoneKind>,
    /// Under the open sky (the rain rule, `particle_mask::masks`).
    pub sky: bool,
    /// Whether air passes it: not solid (walkable or see-through), so a wall or a shut door
    /// stops a terrain's air.
    pub open: bool,
}

/// The air's density on the `size` cells from `origin` as the player sees them ([`density`]; a
/// burning cell's terrain by the fire's clock, `fire`, as the map draws it), a byte a cell (255
/// the thickest), row-major; empty when the air is clear on all of them.
pub(super) fn of_view(
    view: &PerceptionView<'_>,
    fire: &[(Pos, TerrainId)],
    origin: IVec2,
    size: UVec2,
) -> Vec<u8> {
    let content = view.content();
    let def = content.air_glow();
    let snow = match view.weather() {
        Some(weather) if view.snows() => def.snow(weather),
        _ => 0.0,
    };
    let cell = |p: Pos| match view.cell(p) {
        CellView::Visible(t) => CellView::Visible(super::shown_terrain(fire, p).unwrap_or(t)),
        seen => seen,
    };
    let known = |p: Pos| match cell(p) {
        CellView::Visible(terrain) => Some(Known {
            terrain,
            zone: view.zone_at(p),
            sky: particle_mask::masks(view, &cell, p).contains(MaskSet::SKY),
            open: {
                let def = content.terrain(terrain);
                def.walkable || def.transparent
            },
        }),
        _ => {
            let hidden = view.hidden_air();
            let a = hidden[hidden.binary_search_by_key(&p, |a| a.pos).ok()?];
            Some(Known {
                terrain: a.terrain,
                zone: None,
                sky: false,
                open: a.open,
            })
        }
    };
    let mut density = density(def, origin, size, snow, known);
    for (i, d) in (0..).zip(density.iter_mut()) {
        let p = Pos::new(origin.x + i % size.x as i32, origin.y + i / size.x as i32);
        if !matches!(view.cell(p), CellView::Visible(_)) {
            *d = 0.0;
        }
    }
    if density.iter().all(|&d| d <= 0.0) {
        return Vec::new();
    }
    density.iter().map(|d| (d * 255.0).round() as u8).collect()
}

/// The density of the air on each of the `size` cells from `origin`, row-major, 0 to 1: where
/// `known` says what a cell holds, the densest of its zone's air, the falling snow's (`snow`,
/// on cells under the open sky), and the air of the terrains on it and around it (a terrain's
/// air thins evenly with the distance over its `reach` to none one cell beyond). 0 elsewhere.
pub(super) fn density(
    def: &AirGlow,
    origin: IVec2,
    size: UVec2,
    snow: f32,
    known: impl Fn(Pos) -> Option<Known>,
) -> Vec<f32> {
    let (w, h) = (size.x as i32, size.y as i32);
    let mut out = vec![0.0f32; (w * h) as usize];
    let reach = i32::from(def.reach());
    for y in -reach..h + reach {
        for x in -reach..w + reach {
            let p = Pos::new(origin.x + x, origin.y + y);
            let Some(cell) = known(p) else {
                continue;
            };
            let inside = (0..w).contains(&x) && (0..h).contains(&y);
            if inside {
                let i = (y * w + x) as usize;
                out[i] = out[i].max(cell.zone.map_or(0.0, |k| def.zone(k)));
                if cell.sky {
                    out[i] = out[i].max(snow);
                }
            }
            let Some(air) = def.terrain(cell.terrain) else {
                continue;
            };
            let r = i32::from(air.reach);
            let side = 2 * r + 1;
            // Whether air passes each cell of the square about it, asked once each.
            let open: Vec<bool> = (0..side * side)
                .map(|i| {
                    let (dx, dy) = (i % side - r, i / side - r);
                    known(Pos::new(p.x + dx, p.y + dy)).is_some_and(|k| k.open)
                })
                .collect();
            let far = spread(r, |dx, dy| open[((dy + r) * side + dx + r) as usize]);
            for dy in -r..=r {
                for dx in -r..=r {
                    let (qx, qy) = (x + dx, y + dy);
                    if !((0..w).contains(&qx) && (0..h).contains(&qy)) {
                        continue;
                    }
                    let far = far[((dy + r) * side + dx + r) as usize];
                    let d = air.density * (1.0 - far / (r as f32 + 1.0)).max(0.0);
                    let at = &mut out[(qy * w + qx) as usize];
                    *at = at.max(d);
                }
            }
        }
    }
    out
}

/// How far a terrain's air goes to each cell within `r` of it, the `2r + 1` square about it,
/// row-major: the shortest way through cells air passes (`open`, by the offset from the
/// terrain; unknown counts as shut), a step 1 straight and √2 diagonal, never between two
/// shut cells that meet at a corner. Infinite where it cannot go within `r` (a fire's
/// smoke stops at a wall instead of landing on the cells behind it).
fn spread(r: i32, open: impl Fn(i32, i32) -> bool) -> Vec<f32> {
    let side = 2 * r + 1;
    let index = |dx: i32, dy: i32| ((dy + r) * side + dx + r) as usize;
    let inside = |dx: i32, dy: i32| dx.abs() <= r && dy.abs() <= r;
    let mut far = vec![f32::INFINITY; (side * side) as usize];
    far[index(0, 0)] = 0.0;
    // Few cells (at most 7 × 7): relax until nothing shortens.
    let mut changed = true;
    while changed {
        changed = false;
        for dy in -r..=r {
            for dx in -r..=r {
                let here = far[index(dx, dy)];
                if !here.is_finite() {
                    continue;
                }
                for (sx, sy) in (-1..=1).flat_map(|sy| (-1..=1).map(move |sx| (sx, sy))) {
                    let (nx, ny) = (dx + sx, dy + sy);
                    if (sx, sy) == (0, 0) || !inside(nx, ny) || !open(nx, ny) {
                        continue;
                    }
                    if sx != 0 && sy != 0 && !open(dx + sx, dy) && !open(dx, dy + sy) {
                        continue;
                    }
                    let step = if sx != 0 && sy != 0 {
                        std::f32::consts::SQRT_2
                    } else {
                        1.0
                    };
                    let next = here + step;
                    if next < far[index(nx, ny)] && next < r as f32 + 1.0 {
                        far[index(nx, ny)] = next;
                        changed = true;
                    }
                }
            }
        }
    }
    far
}

#[cfg(test)]
mod tests {
    use super::*;
    use ascmearc_core::color::Rgb;
    use ascmearc_core::content::TerrainAir;

    const FLOOR: TerrainId = TerrainId(1);
    const FIRE: TerrainId = TerrainId(2);

    fn air() -> AirGlow {
        AirGlow {
            color: Rgb::new(200, 200, 200),
            dim: 0.5,
            glow: 0.5,
            zones: vec![(ZoneKind::Smoke, 0.8)],
            snow: Vec::new(),
            terrain: vec![TerrainAir {
                terrain: vec![FIRE],
                density: 0.6,
                reach: 2,
            }],
        }
    }

    fn floor(p: Pos) -> Known {
        Known {
            terrain: FLOOR,
            zone: None,
            sky: p.x < 2,
            open: true,
        }
    }

    #[test]
    fn a_zone_and_falling_snow_fill_their_own_cells_in_sight() {
        let known = |p: Pos| {
            (p.y == 0).then(|| Known {
                zone: (p.x == 3).then_some(ZoneKind::Smoke),
                ..floor(p)
            })
        };
        let d = density(&air(), IVec2::ZERO, UVec2::new(5, 2), 0.3, known);
        // Snow under the sky (x < 2), smoke on its cell, nothing elsewhere or out of sight.
        assert_eq!(&d[..5], &[0.3, 0.3, 0.0, 0.8, 0.0]);
        assert!(d[5..].iter().all(|&d| d == 0.0), "row 1 is out of sight");
    }

    #[test]
    fn a_terrains_air_thins_with_the_distance_into_cells_in_sight_and_from_beyond_the_grid() {
        // A fire one cell left of the grid: its air reaches in, thinner each cell.
        let known = |p: Pos| {
            (p != Pos::new(2, 1)).then(|| Known {
                terrain: if p == Pos::new(-1, 0) { FIRE } else { FLOOR },
                ..floor(p)
            })
        };
        let d = density(&air(), IVec2::ZERO, UVec2::new(4, 2), 0.0, known);
        let third = 0.6 / 3.0;
        assert!((d[0] - 2.0 * third).abs() < 1e-6, "{}", d[0]);
        assert!((d[1] - third).abs() < 1e-6, "{}", d[1]);
        assert_eq!(d[2], 0.0, "past the reach");
        let diagonal = 0.6 * (1.0 - 2f32.sqrt() / 3.0);
        assert!((d[4] - diagonal).abs() < 1e-6, "by the distance: {}", d[4]);
        // Out of sight takes none, even within the reach.
        let known = |p: Pos| known(p).filter(|_| p != Pos::new(0, 0));
        let d = density(&air(), IVec2::ZERO, UVec2::new(4, 2), 0.0, known);
        assert_eq!(d[0], 0.0);
    }

    #[test]
    fn a_terrains_air_goes_only_where_air_can_and_not_round_a_wall_past_its_reach() {
        // A fire at (0, 0), a wall at (1, 0) and (1, 1) with a gap below it at (1, 2).
        let wall = |p: Pos| p.x == 1 && p.y < 2;
        let known = |p: Pos| {
            Some(Known {
                terrain: if p == Pos::new(0, 0) { FIRE } else { FLOOR },
                open: !wall(p),
                ..floor(p)
            })
        };
        let d = density(&air(), IVec2::ZERO, UVec2::new(4, 3), 0.0, known);
        let at = |x: usize, y: usize| d[y * 4 + x];
        assert_eq!(at(1, 0), 0.0, "the wall itself holds none");
        assert_eq!(at(1, 1), 0.0, "the wall itself holds none");
        assert_eq!(at(2, 0), 0.0, "behind the wall, round it past the reach");
        assert_eq!(at(2, 1), 0.0, "behind the wall, round it past the reach");
        // Round the wall's end: by the way the air goes (1, then a diagonal), not straight.
        let round = 0.6 * (1.0 - (1.0 + 2f32.sqrt()) / 3.0);
        assert!((at(1, 2) - round).abs() < 1e-6, "{}", at(1, 2));
        // Never squeezed between two walls that meet at a corner.
        let shut = |p: Pos| p == Pos::new(1, 0) || p == Pos::new(0, 1);
        let known = |p: Pos| {
            Some(Known {
                terrain: if p == Pos::new(0, 0) { FIRE } else { FLOOR },
                open: !shut(p),
                ..floor(p)
            })
        };
        let d = density(&air(), IVec2::ZERO, UVec2::new(3, 3), 0.0, known);
        assert_eq!(d[3 + 1], 0.0, "the cell between them: {d:?}");
    }

    #[test]
    fn the_smoke_of_a_fire_out_of_sight_drifts_round_the_bend_into_sight() {
        let mut files = ascmearc_assets::files();
        files.insert(
            "levels/bend.toml",
            "name = \"Bend\"\nambient = [255, 255, 255, 0]\nmap = '''\n\
             ######\n#@..##\n###.##\n##F.##\n######\n'''\n[legend]\n\".\" = \"floor\"\n\
             \"#\" = \"wall\"\n\"F\" = \"burning_wood\"\n\
             \"@\" = { terrain = \"floor\", spawn = \"player\" }\n",
        );
        files.insert(
            "scenarios/bend.toml",
            "name = \"B\"\nstart_level = \"bend\"\n",
        );
        let content =
            std::sync::Arc::new(ascmearc_core::content::Content::load(&files).expect("content"));
        let world = ascmearc_core::World::new(content, "bend", None).expect("world");
        let view = world.perception();
        let d = of_view(&view, &[], IVec2::ZERO, UVec2::new(6, 5));
        let (fire, seen) = (Pos::new(2, 3), Pos::new(3, 2));
        assert!(!view.is_visible(fire) && view.is_visible(seen));
        assert!(d.get(2 * 6 + 3).is_some_and(|&d| d > 0), "{d:?}");
        assert_eq!(d[3 * 6 + 2], 0, "nothing on the fire's own cell");
    }
}
