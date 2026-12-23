//! The map's light in the terminal: one flat light a cell, made
//! on the CPU from what the frame carries for the GPU's compose pass. Steady: no flicker,
//! clouds, shadows, ease, or free lights (a missile's, a spell's). The shading itself is
//! `shade.rs`.

use super::shade::{CellLight, DIFFUSE, LUMA, solid_light};
use ascmearc_engine::{Light, LightCells, LightParams, SkyShadow};
use glam::{IVec2, Vec2, Vec3, Vec4};

/// The light flags' bit of a lit cell (`cell_facts.wgsl`'s `LIT`).
const LIT: u8 = 1;
/// The light flags' bit of a cell that stops light.
const BLOCKS: u8 = 8;

/// The most steps walked toward the sun for what shades a cell (the renderer's `bytes.rs`).
pub(super) const TIP_STEPS: i32 = 40;
/// Rounds a step's halves away from zero (`compose_light.wgsl`'s).
pub(super) const HALF_UP: f32 = 0.50004;

/// The map's light as the host keeps it: the flags of the last [`Light`], and its last cells.
#[derive(Debug, Default)]
pub struct MapLight {
    size: [u32; 2],
    /// The cells it has past the map console's on each side.
    margin: i32,
    flags: Vec<u8>,
    cells: LightCells,
}

impl MapLight {
    /// Takes a frame's new light: its cells only when it carries them.
    pub fn take(&mut self, light: Light) {
        (self.size, self.flags) = (light.size, light.flags);
        self.margin = light.margin as i32;
        if let Some(cells) = light.cells {
            self.cells = cells;
        }
    }

    /// The light of the map console's cell `cell` (column, row): `None` where it is not lit (a
    /// remembered cell, or past the light). The base light and the sky's, in or out of the
    /// terrain's shadow, and each table light
    /// the cell's reach names at the cell's centre, by its share; times what the spells'
    /// darkening keeps (but of a bright light) and slow eyes. A solid cell takes an open
    /// neighbour's ([`solid_light`]).
    pub fn at(&self, params: &LightParams, cell: [i32; 2]) -> Option<CellLight> {
        let (i, flags) = self.lit(cell)?;
        if flags[0] & BLOCKS == 0 {
            return Some(self.open(params, cell, i, flags));
        }
        let cell = IVec2::from(cell);
        let toward = IVec2::from(params.viewer) - IVec2::from(params.origin) - self.margin - cell;
        let open = |d: IVec2| {
            let q = (cell + d).to_array();
            let (i, flags) = self.lit(q).filter(|(_, f)| f[0] & BLOCKS == 0)?;
            Some(self.open(params, q, i, flags))
        };
        let blocks = |d: IVec2| {
            let at = self.flags_at((cell + d).to_array());
            at.is_some_and(|(_, f)| f[0] & BLOCKS != 0)
        };
        Some(solid_light(saturation(flags), toward, open, blocks))
    }

    /// The index and the flags of the map console's cell `cell`, if it is lit.
    fn lit(&self, cell: [i32; 2]) -> Option<(usize, [u8; 2])> {
        self.flags_at(cell).filter(|(_, f)| f[0] & LIT != 0)
    }

    /// The index and the flags of the map console's cell `cell`, if the light has it.
    fn flags_at(&self, cell: [i32; 2]) -> Option<(usize, [u8; 2])> {
        let [x, y] = cell.map(|v| v + self.margin);
        let [w, h] = self.size.map(|v| v as i32);
        if !(0..w).contains(&x) || !(0..h).contains(&y) {
            return None;
        }
        let i = (y * w + x) as usize;
        let flags = self.flags.get(i * 4..i * 4 + 2)?;
        Some((i, [flags[0], flags[1]]))
    }

    /// The light of open cell `cell`, lit, at index `i` with `flags`.
    fn open(&self, params: &LightParams, cell: [i32; 2], i: usize, flags: [u8; 2]) -> CellLight {
        let [x, y] = cell.map(|v| v + self.margin);
        let words = |bytes: &[u8]| -> Option<[u32; 4]> {
            let cell = bytes.get(i * 16..i * 16 + 16)?;
            Some(std::array::from_fn(|k| {
                u32::from_ne_bytes(std::array::from_fn(|b| cell[k * 4 + b]))
            }))
        };
        let texel = |bytes: &[u8]| {
            words(bytes).map_or(Vec4::ZERO, |w| Vec4::from_array(w.map(f32::from_bits)))
        };
        let sky = self.cells.sky.as_deref().map_or(Vec4::ZERO, texel);
        // In the terrain's shadow, the grey `compose_light.wgsl::sky_shaded` leaves.
        let sky = if self.shaded(&params.sky, IVec2::new(x, y), sky.w) {
            let beam = params.sky.elevation.clamp(0.0, 90.0).to_radians().sin();
            Vec3::splat(sky.truncate().dot(LUMA) * DIFFUSE / (beam + DIFFUSE))
        } else {
            sky.truncate()
        };
        let mut light = (texel(&self.cells.base).truncate() + sky) * (params.keep * params.eyes);
        if let Some(reach) = self.cells.reach.as_deref().and_then(words) {
            let share =
                Vec3::from_array([0, 8, 16].map(|s| ((reach[3] >> s) & 0xff) as f32 / 128.0));
            let centre = [x as f32 + 0.5, y as f32 + 0.5];
            let reached = (params.lights.iter().enumerate()).take(params.reached as usize);
            for (n, lamp) in reached {
                if reach[n / 32] & (1 << (n % 32)) == 0 {
                    continue;
                }
                let kept = if lamp.bright { 1.0 } else { params.keep };
                let gives = lamp.fade * kept * params.eyes * lamp.falloff(centre);
                light += Vec3::from_array(lamp.rgb) * share * gives;
            }
        }
        CellLight {
            rgb: light,
            saturation: saturation(flags),
        }
    }

    /// Whether the terrain shades light grid cell `cell`, whole, from the sky: `game` is the sky
    /// light's alpha there. `compose_light.wgsl::sky_hidden` without its soft tips.
    fn shaded(&self, sky: &SkyShadow, cell: IVec2, game: f32) -> bool {
        if game == 0.0 {
            return false;
        }
        let casters = &self.cells.casters;
        let size = IVec2::from(casters.size.map(|v| v as i32));
        let past = size - IVec2::from(self.size.map(|v| v as i32));
        let step = Vec2::from(sky.step);
        let before = IVec2::select(step.cmpgt(Vec2::ZERO), past, IVec2::ZERO);
        let mut shaped = false;
        for k in 1..=TIP_STEPS {
            let off = step * k as f32;
            let q = cell + before - (off.signum() * (off.abs() + HALF_UP).floor()).as_ivec2();
            if q.cmplt(IVec2::ZERO).any() || q.cmpge(size).any() {
                break;
            }
            let caster = casters.quarters[(q.y * size.x + q.x) as usize];
            if k as f32 <= (caster.abs() as f32 / 4.0 * sky.length + 0.5).floor() {
                if caster > 0 {
                    return true;
                }
                shaped = true;
            }
        }
        game > 0.0 && !shaped
    }
}

/// The colour saturation in a cell's `flags`.
fn saturation(flags: [u8; 2]) -> f32 {
    f32::from(flags[1]) / 255.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use ascmearc_engine::{Casters, PointLight};

    fn floats(cells: &[[f32; 3]]) -> Vec<u8> {
        (cells.iter())
            .flat_map(|&[r, g, b]| [r, g, b, 0.0])
            .flat_map(f32::to_ne_bytes)
            .collect()
    }

    /// A light grid of one map cell (3 by 3 with the margin): the middle one lit, at saturation
    /// 51 of 255, with a base light, a sky, and the reach of lights 0 and 2 at full share.
    fn grid() -> MapLight {
        let mut flags = vec![0; 9 * 4];
        flags[4 * 4..4 * 4 + 2].copy_from_slice(&[LIT, 51]);
        let mut base = vec![[0.0; 3]; 9];
        base[4] = [0.1, 0.1, 0.1];
        let mut sky = vec![[0.0; 3]; 9];
        sky[4] = [0.15, 0.15, 0.15];
        let mut reach = vec![0u8; 9 * 16];
        reach[4 * 16..4 * 16 + 4].copy_from_slice(&0b101u32.to_ne_bytes());
        reach[4 * 16 + 12..4 * 16 + 16].copy_from_slice(&0x0080_8080u32.to_ne_bytes());
        let mut light = MapLight::default();
        light.take(Light {
            size: [3, 3],
            margin: 1,
            flags,
            cells: Some(LightCells {
                base: floats(&base),
                reach: Some(reach),
                sky: Some(floats(&sky)),
                ease: None,
                casters: Casters::default(),
            }),
        });
        light
    }

    fn lamp(rgb: [f32; 3], bright: bool) -> PointLight {
        // At the lit cell's centre's neighbour: a cell away, so its falloff is 3/4.
        PointLight {
            at: [2.5, 1.5],
            reach2: 4.0,
            rgb,
            bright,
            ..PointLight::default()
        }
    }

    /// The flat light: (base + sky) × keep × eyes, plus each reached light's colour × fade ×
    /// keep (but a bright one's) × eyes × falloff at the centre × share; a light the reach does
    /// not name lights nothing.
    #[test]
    fn a_cells_flat_light_is_its_steady_light_and_its_reached_lights() {
        let params = LightParams {
            lights: vec![
                lamp([1.0, 0.5, 0.0], false),
                lamp([4.0, 4.0, 4.0], false),
                PointLight {
                    fade: 0.5,
                    ..lamp([0.0, 0.0, 1.0], true)
                },
            ],
            reached: 3,
            keep: 0.8,
            eyes: 0.5,
            ..LightParams::default()
        };
        let light = grid().at(&params, [0, 0]).expect("lit");
        let steady = 0.25 * 0.8 * 0.5;
        let expected = Vec3::new(steady + 0.3, steady + 0.15, steady + 0.1875);
        assert!((light.rgb - expected).length() < 1e-6, "{light:?}");
        assert_eq!(light.saturation, 0.2);
    }

    /// Ground the game shades from the sky (its alpha 1) keeps the grey a whole shadow leaves of
    /// that light, not the light that would reach it.
    #[test]
    fn shaded_ground_keeps_only_the_grey_of_the_sky() {
        let mut light = grid();
        let sky = light.cells.sky.as_mut().expect("the sky");
        sky[4 * 16..5 * 16]
            .copy_from_slice([0.9f32, 0.6, 0.3, 1.0].map(f32::to_ne_bytes).as_flattened());
        let mut params = LightParams::default();
        params.sky.elevation = 30.0;
        let lit = light.at(&params, [0, 0]).expect("lit");
        // The sun at 30 degrees: the sky's diffuse 0.1 against the beam's 0.5.
        let kept = Vec3::new(0.9, 0.6, 0.3).dot(LUMA) * 0.1 / 0.6;
        assert!(
            (lit.rgb - Vec3::splat(0.1 + kept)).length() < 1e-5,
            "{lit:?}"
        );
    }

    /// By what casts, three cells west toward the sun, past the light grid: a wall shades it whole,
    /// also under a tree the game lights (-1), and a glyph the window draws the shape of leaves it
    /// lit; a cell the game shades (1) that nothing known reaches is shaded whole, and one it
    /// lights (0) never is.
    #[test]
    fn what_casts_toward_the_sun_says_whether_a_cell_is_shaded() {
        let sky = SkyShadow {
            step: [1.0, 0.0],
            length: 1.0,
            ..SkyShadow::default()
        };
        let mut light = grid();
        for (height, game, shaded) in [
            (12, 1.0, true),
            (12, -1.0, true),
            (12, 0.0, false),
            (-12, 1.0, false),
            (0, 1.0, true),
            (9, -1.0, false),
        ] {
            // Two cells more on the west than the light's three; the caster in the first of row 1.
            light.cells.casters = Casters {
                size: [5, 3],
                quarters: (0..15).map(|i| if i == 5 { height } else { 0 }).collect(),
            };
            let got = light.shaded(&sky, IVec2::ONE, game);
            assert_eq!(got, shaded, "{height} high, {game}");
        }
    }

    /// The compose pass's maps (`wall_light.txt`), the light here the same as there; and a dark
    /// wall keeps its own saturation.
    #[test]
    fn a_wall_takes_the_light_the_compose_pass_gives_it() {
        let maps = include_str!("../../../ascmearc-render/src/wall_light.txt");
        for map in maps.split("\n\n").skip(1) {
            let (title, map) = map.split_once('\n').expect("a title and a map");
            let wide = map.lines().map(str::len).max().expect("a line");
            let cells: Vec<u8> = (map.lines())
                .flat_map(|line| format!("{line:wide$}").into_bytes())
                .collect();
            let flags = |&c: &u8| match c {
                b' ' => [0; 4],
                b'#' | b'*' => [LIT | BLOCKS, 51, 0, 0],
                _ => [LIT, 255, 0, 0],
            };
            let base: Vec<_> = (cells.iter())
                .map(|&c| match c {
                    b'o' => [0.5; 3],
                    b'.' | b'@' => [0.0; 3],
                    _ => [0.9; 3],
                })
                .collect();
            let mut light = MapLight::default();
            light.take(Light {
                size: [wide, cells.len() / wide].map(|n| n as u32),
                margin: 1,
                flags: cells.iter().flat_map(flags).collect(),
                cells: Some(LightCells {
                    base: floats(&base),
                    ..LightCells::default()
                }),
            });
            let place = |i: usize| [i % wide, i / wide].map(|v| v as i32);
            let at = cells.iter().position(|&c| c == b'@').expect("a viewer");
            let params = LightParams {
                viewer: place(at),
                ..LightParams::default()
            };
            for (i, &c) in cells.iter().enumerate() {
                let got = light.at(&params, place(i).map(|v| v - 1));
                let wanted = match c {
                    b' ' => None,
                    b'o' | b'*' => Some(0.5),
                    _ => Some(0.0),
                };
                assert_eq!(got.map(|l| l.rgb.x), wanted, "cell {i}: {title}\n{map}");
                assert!(c != b'#' || got.is_some_and(|l| l.saturation == 0.2));
            }
        }
    }

    #[test]
    fn a_cell_not_lit_or_past_the_grid_has_no_light() {
        let mut light = grid();
        let params = LightParams::default();
        assert_eq!(light.at(&params, [1, 0]), None, "the margin is not lit");
        assert_eq!(light.at(&params, [5, 5]), None, "past the grid");
        // New flags without cells keep the cells: the lit cell is remembered now.
        light.take(Light {
            size: [3, 3],
            margin: 1,
            flags: vec![0; 36],
            cells: None,
        });
        assert_eq!(light.at(&params, [0, 0]), None);
    }
}
