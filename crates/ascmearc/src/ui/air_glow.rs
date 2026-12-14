//! Air that glows (#3420; `data/air_glow.toml`, `content/air_glow.rs`; docs/dev/rendering.md
//! "Air that glows"): a light lights the air around it where the air holds smoke, dust, or
//! falling snow. A lamp in falling snow gets a soft ball of lit air, a fire's smoke glows over
//! it, a torch in smoke lights the cloud.
//!
//! Two pieces, each of its own use:
//! - [`density`], the **air mask**: how thick the air is on each cell in sight, from what the
//!   player perceives (a zone's cells, falling snow under the open sky, the air over some
//!   terrains and a few cells past them, thinning), 0 to 1;
//! - [`Glow`]: that density times what the cell's air takes of the light, [`weight`]: the
//!   share of the cell's light that the point lights give (lamps, torches, fires, a carried
//!   light; never the sun, the moons, or the ambient, so a lit day or a moonlit night lights
//!   no air), eased in from the dark. [`Glow::lit`] leans the cell's colours toward the air's
//!   colour by it, never darker.
//!
//! The map shader then lights the cell as any: the air's colour times the light, so the glow
//! takes the light's hue, its flicker, its shadows in dynamic light, and its falloff, at no cost
//! on the GPU. Cells out of sight hold no air: remembered cells are drawn as they were.
//! Behind the `glow` switch (off with reduced effects), and not at the lowest graphics quality
//! (flat light: the game's light and no more).

use super::particle_mask;
use crate::render::shafts::Shafts;
use ascmearc_core::Pos;
use ascmearc_core::color::Rgb;
use ascmearc_core::content::{AirGlow, MaskSet, TerrainId, ZoneKind};
use ascmearc_core::perception::{CellView, PerceptionView};
use glam::{IVec2, UVec2};

/// What is known of a cell in sight, as the air mask reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Known {
    pub terrain: TerrainId,
    pub zone: Option<ZoneKind>,
    /// Under the open sky (the rain rule, `particle_mask::masks`).
    pub sky: bool,
}

/// The glow of the `size` cells from `origin` as the player sees them: the air mask of what
/// they perceive ([`density`]), lit by the snapshot's steady light (a spell's flash lights no
/// air: it would last a turn).
pub(super) fn of_view(view: &PerceptionView<'_>, origin: IVec2, size: UVec2) -> Glow {
    let content = view.content();
    let def = content.air_glow();
    let snow = match view.weather() {
        Some(weather) if view.snows() => def.snow(weather),
        _ => 0.0,
    };
    let cell = |p: Pos| view.cell(p);
    let known = |p: Pos| match view.cell(p) {
        CellView::Visible(terrain) => Some(Known {
            terrain,
            zone: view.zone_at(p),
            sky: particle_mask::masks(content, &cell, p).contains(MaskSet::SKY),
        }),
        _ => None,
    };
    let density = density(def, origin, size, snow, known);
    // The dust a light shaft shows (`render/shafts.rs`).
    let shafts = Shafts::of_view(view, origin, size);
    if density.iter().all(|&d| d <= 0.0) && shafts.is_empty() {
        return Glow::default();
    }
    // The point lights' light on each cell, by channel.
    let index = |p: Pos| {
        let (x, y) = (p.x - origin.x, p.y - origin.y);
        ((0..size.x as i32).contains(&x) && (0..size.y as i32).contains(&y))
            .then(|| (y as u32 * size.x + x as u32) as usize)
    };
    let mut points = vec![[0u32; 3]; density.len()];
    for source in view.light_sources() {
        if source.pos().is_none() || source.is_flash() {
            continue;
        }
        for &(p, light) in &source.contributions {
            if let Some(i) = index(p) {
                let [r, g, b, _]: [u16; 4] = light.into();
                for (sum, c) in points[i].iter_mut().zip([r, g, b]) {
                    *sum += u32::from(c);
                }
            }
        }
    }
    let brightest = |c: [u32; 3]| c.into_iter().max().unwrap_or(0) as f32 / 255.0;
    let total = |p: Pos| (view.light(p)).map_or(0.0, |l| brightest(l.rgb.map(u32::from)));
    Glow::new(def, origin, size, &density, |p| {
        let point = index(p).map_or(0.0, |i| brightest(points[i]));
        (point, total(p))
    })
    .or_more(|p| shafts.air(p, total(p)))
}

/// The density of the air on each of the `size` cells from `origin`, row-major, 0 to 1: where
/// `known` says a cell is in sight, the densest of its zone's air, the falling snow's (`snow`,
/// on cells under the open sky), and the air of the terrains on it and around it (a terrain's
/// air thins evenly with the distance over its `reach` to none one cell beyond); a zone's
/// cloud also gives a cell beside it `soften` of its air. 0 elsewhere.
pub(super) fn density(
    def: &AirGlow,
    origin: IVec2,
    size: UVec2,
    snow: f32,
    known: impl Fn(Pos) -> Option<Known>,
) -> Vec<f32> {
    let (w, h) = (size.x as i32, size.y as i32);
    let mut out = vec![0.0f32; (w * h) as usize];
    let mut clouds = vec![0.0f32; (w * h) as usize];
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
                clouds[i] = cell.zone.map_or(0.0, |k| def.zone(k));
                if cell.sky {
                    out[i] = out[i].max(snow);
                }
            }
            let Some(air) = def.terrain(cell.terrain) else {
                continue;
            };
            let r = i32::from(air.reach);
            for dy in -r..=r {
                for dx in -r..=r {
                    let (qx, qy) = (x + dx, y + dy);
                    if !((0..w).contains(&qx) && (0..h).contains(&qy)) {
                        continue;
                    }
                    let q = Pos::new(origin.x + qx, origin.y + qy);
                    if (dx, dy) != (0, 0) && known(q).is_none() {
                        continue;
                    }
                    let far = ((dx * dx + dy * dy) as f32).sqrt();
                    let d = air.density * (1.0 - far / (r as f32 + 1.0)).max(0.0);
                    let at = &mut out[(qy * w + qx) as usize];
                    *at = at.max(d);
                }
            }
        }
    }
    let clouds = soften(def.soften, w, h, &clouds, |x, y| {
        known(Pos::new(origin.x + x, origin.y + y)).is_some()
    });
    for (d, cloud) in out.iter_mut().zip(clouds) {
        *d = d.max(cloud);
    }
    out
}

/// `d` (`w` × `h`, row-major) with each cell in sight (`seen`) taking at least `soften` of its
/// densest neighbour's air, so a cloud's edge steps down instead of ending sharp.
fn soften(soften: f32, w: i32, h: i32, d: &[f32], seen: impl Fn(i32, i32) -> bool) -> Vec<f32> {
    let at = |x: i32, y: i32| {
        ((0..w).contains(&x) && (0..h).contains(&y)).then(|| d[(y * w + x) as usize])
    };
    let mut out = d.to_vec();
    if soften <= 0.0 {
        return out;
    }
    for y in 0..h {
        for x in 0..w {
            let densest = (-1..=1)
                .flat_map(|dy| (-1..=1).map(move |dx| (dx, dy)))
                .filter_map(|(dx, dy)| at(x + dx, y + dy))
                .fold(0.0f32, f32::max);
            let cell = &mut out[(y * w + x) as usize];
            if densest > *cell && seen(x, y) {
                *cell = cell.max(soften * densest);
            }
        }
    }
    out
}

/// What of a cell's light its air takes, 0 to 1: the share of the cell's light (`total`, the
/// brightest channel, 1 fully lit) that the point lights give (`point`), times a smooth step
/// from none in the dark to whole at `full` of point light.
pub(super) fn weight(point: f32, total: f32, full: f32) -> f32 {
    if point <= 0.0 || total <= 0.0 {
        return 0.0;
    }
    let share = (point / total).min(1.0);
    let t = (point / full).clamp(0.0, 1.0);
    share * t * t * (3.0 - 2.0 * t)
}

/// How far each cell of the map grid leans toward the air's colour.
#[derive(Debug, Default)]
pub(super) struct Glow {
    origin: IVec2,
    size: UVec2,
    amount: Vec<f32>,
    color: Rgb,
}

impl Glow {
    /// The glow of the `size` cells from `origin`: `def.most` times each cell's `density`
    /// times its [`weight`] by `light` (the point lights' and the whole light at a cell, the
    /// brightest channel of each).
    pub(super) fn new(
        def: &AirGlow,
        origin: IVec2,
        size: UVec2,
        density: &[f32],
        light: impl Fn(Pos) -> (f32, f32),
    ) -> Self {
        let w = size.x.max(1);
        let amount = (density.iter().enumerate())
            .map(|(i, &d)| {
                if d <= 0.0 {
                    return 0.0;
                }
                let i = i as u32;
                let p = Pos::new(origin.x + (i % w) as i32, origin.y + (i / w) as i32);
                let (point, total) = light(p);
                def.most * d * weight(point, total, def.full)
            })
            .collect();
        Self {
            origin,
            size,
            amount,
            color: def.color,
        }
    }

    /// The glow, with each cell leaning at least `more` of its way toward the air's colour
    /// (a light shaft's dust).
    pub(super) fn or_more(mut self, more: impl Fn(Pos) -> f32) -> Self {
        let w = self.size.x.max(1);
        for (i, a) in self.amount.iter_mut().enumerate() {
            let i = i as u32;
            *a = a.max(more(Pos::new(
                self.origin.x + (i % w) as i32,
                self.origin.y + (i / w) as i32,
            )));
        }
        self
    }

    /// How far the cell at `p` leans toward the air's colour (0 off the grid).
    pub(super) fn at(&self, p: Pos) -> f32 {
        let (x, y) = (p.x - self.origin.x, p.y - self.origin.y);
        if x < 0 || y < 0 || x >= self.size.x as i32 || y >= self.size.y as i32 {
            return 0.0;
        }
        self.amount[(y as u32 * self.size.x + x as u32) as usize]
    }

    /// A cell's glyph and background colours under the glowing air at `p`.
    pub(super) fn lit(&self, (fg, bg): (Rgb, Rgb), p: Pos) -> (Rgb, Rgb) {
        let a = self.at(p);
        if a <= 0.0 {
            return (fg, bg);
        }
        (lean(fg, self.color, a), lean(bg, self.color, a))
    }
}

/// `c` with `a` of `air` laid over it as light is added, in linear light: a screen, which
/// lifts a dark colour most and never darkens one.
fn lean(c: Rgb, air: Rgb, a: f32) -> Rgb {
    let one = |c: u8, air: u8| {
        let (c, air) = (linear(c), linear(air) * a);
        srgb(1.0 - (1.0 - c) * (1.0 - air))
    };
    Rgb::new(one(c.r, air.r), one(c.g, air.g), one(c.b, air.b))
}

fn linear(byte: u8) -> f32 {
    let v = f32::from(byte) / 255.0;
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn srgb(v: f32) -> u8 {
    let v = v.clamp(0.0, 1.0);
    let s = if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use ascmearc_core::content::TerrainAir;

    const FLOOR: TerrainId = TerrainId(1);
    const FIRE: TerrainId = TerrainId(2);

    fn air() -> AirGlow {
        AirGlow {
            color: Rgb::new(200, 200, 200),
            most: 0.5,
            full: 0.5,
            soften: 0.0,
            zones: vec![(ZoneKind::Smoke, 0.8)],
            snow: Vec::new(),
            terrain: vec![TerrainAir {
                terrain: vec![FIRE],
                density: 0.6,
                reach: 2,
            }],
            shaft: None,
        }
    }

    fn floor(p: Pos) -> Known {
        Known {
            terrain: FLOOR,
            zone: None,
            sky: p.x < 2,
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
    fn a_clouds_edge_steps_down_into_the_cells_in_sight_beside_it_and_snow_does_not() {
        let def = AirGlow {
            soften: 0.5,
            ..air()
        };
        let known = |p: Pos| {
            (p != Pos::new(0, 1)).then(|| Known {
                zone: (p == Pos::new(1, 0)).then_some(ZoneKind::Smoke),
                ..floor(p)
            })
        };
        let d = density(&def, IVec2::ZERO, UVec2::new(4, 2), 0.0, known);
        // Smoke at (1, 0): half of it beside it, nothing farther or out of sight.
        assert_eq!(&d[..4], &[0.4, 0.8, 0.4, 0.0]);
        assert_eq!(&d[4..], &[0.0, 0.4, 0.4, 0.0]);
        // Snow keeps to the open sky (x < 2): never under a roof beside it.
        let clear = |p: Pos| Some(floor(p));
        let d = density(&def, IVec2::ZERO, UVec2::new(4, 1), 0.5, clear);
        assert_eq!(d, [0.5, 0.5, 0.0, 0.0]);
    }

    #[test]
    fn only_the_point_lights_light_the_air_and_none_in_the_dark() {
        assert_eq!(weight(0.0, 1.0, 0.5), 0.0, "sunlight alone");
        assert_eq!(weight(0.0, 0.0, 0.5), 0.0, "the dark");
        assert_eq!(weight(1.0, 1.0, 0.5), 1.0, "a lamp alone, past `full`");
        // A lamp by day: the sun's share takes from it.
        assert!((weight(0.5, 2.0, 0.5) - 0.25).abs() < 1e-6);
        // Below `full` a smooth step: half way is half.
        assert!((weight(0.25, 0.25, 0.5) - 0.5).abs() < 1e-6);
        assert!(weight(0.05, 0.05, 0.5) < weight(0.1, 0.1, 0.5));
    }

    #[test]
    fn the_glow_leans_toward_the_air_never_darker_and_leaves_clear_air_alone() {
        let def = air();
        let density = [0.0, 1.0, 1.0];
        let glow = Glow::new(&def, IVec2::ZERO, UVec2::new(3, 1), &density, |p| {
            if p.x == 2 { (0.0, 1.0) } else { (1.0, 1.0) }
        });
        let dark = (Rgb::new(200, 40, 10), Rgb::new(10, 12, 14));
        assert_eq!(glow.lit(dark, Pos::new(0, 0)), dark, "no air");
        assert_eq!(
            glow.lit(dark, Pos::new(2, 0)),
            dark,
            "unlit by a point light"
        );
        assert_eq!(glow.lit(dark, Pos::new(9, 0)), dark, "off the grid");
        let (fg, bg) = glow.lit(dark, Pos::new(1, 0));
        assert!(bg.r > 10 && bg.g > 12 && bg.b > 14, "{bg:?}");
        assert!(fg.r >= 200 && fg.g > 40 && fg.b > 10, "{fg:?}");
        // Most to the darkest: the screen lifts a dark channel more than a bright one.
        assert!(bg.g - 12 > fg.r - 200);
        let white = (Rgb::new(255, 255, 255), Rgb::new(255, 255, 255));
        assert_eq!(glow.lit(white, Pos::new(1, 0)), white);
    }

    #[test]
    fn a_shafts_dust_leans_a_cell_as_far_as_the_thicker_of_the_two() {
        let def = air();
        let glow = Glow::new(
            &def,
            IVec2::ZERO,
            UVec2::new(3, 1),
            &[1.0, 1.0, 0.0],
            |_| (1.0, 1.0),
        )
        .or_more(|p| if p.x == 0 { 0.1 } else { 0.9 });
        // The lamp's air (`most` 0.5) leans the first cell more than the beam's dust; the beam's
        // the second and the third, which hold no air of their own.
        assert_eq!([0, 1, 2].map(|x| glow.at(Pos::new(x, 0))), [0.5, 0.9, 0.9]);
    }
}
