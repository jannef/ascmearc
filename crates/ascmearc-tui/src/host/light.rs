//! The map's light in the terminal (docs/design/tui-client.md §4): one flat light a cell, made
//! on the CPU from what the frame carries for the GPU's compose pass. Steady: no flicker,
//! clouds, shadows, ease, or free lights (a missile's, a spell's). The shading itself is the
//! client's (`ascmearc_shade::shade`).

use ascmearc_engine::{Light, LightCells, LightParams};
use ascmearc_shade::CellLight;
use glam::Vec3;

/// The light flags' bit of a lit cell (`light_table.wgsl`'s `LIT`).
const LIT: u8 = 1;

/// The cells the light grid has past the map console's on each side (the frontend's `Light`).
const MARGIN: i32 = 1;

/// The map's light as the host keeps it: the flags of the last [`Light`], and its last cells.
#[derive(Debug, Default)]
pub struct MapLight {
    size: [u32; 2],
    flags: Vec<u8>,
    cells: LightCells,
}

impl MapLight {
    /// Takes a frame's new light: its cells only when it carries them.
    pub fn take(&mut self, light: Light) {
        (self.size, self.flags) = (light.size, light.flags);
        if let Some(cells) = light.cells {
            self.cells = cells;
        }
    }

    /// The light of the map console's cell `cell` (column, row): `None` where it is not lit (a
    /// remembered cell, or past the light). The base light and the sky's, and each table light
    /// the cell's reach names at the cell's centre, by its share; times what the spells'
    /// darkening keeps (but of a bright light) and slow eyes.
    pub fn at(&self, params: &LightParams, cell: [i32; 2]) -> Option<CellLight> {
        let [x, y] = cell.map(|v| v + MARGIN);
        let [w, h] = self.size.map(|v| v as i32);
        if !(0..w).contains(&x) || !(0..h).contains(&y) {
            return None;
        }
        let i = (y * w + x) as usize;
        let flags = self.flags.get(i * 4..i * 4 + 2)?;
        if flags[0] & LIT == 0 {
            return None;
        }
        let words = |bytes: &[u8]| -> Option<[u32; 4]> {
            let cell = bytes.get(i * 16..i * 16 + 16)?;
            Some(std::array::from_fn(|k| {
                u32::from_ne_bytes(std::array::from_fn(|b| cell[k * 4 + b]))
            }))
        };
        let rgb = |bytes: &[u8]| {
            words(bytes).map_or(Vec3::ZERO, |[r, g, b, _]| {
                Vec3::new(f32::from_bits(r), f32::from_bits(g), f32::from_bits(b))
            })
        };
        // Under the title, `sky` is its wash at rest, already in `base`: the terminal shows it
        // still.
        let sky = (self.cells.sky.as_deref())
            .filter(|_| params.title.is_none())
            .map_or(Vec3::ZERO, rgb);
        let mut light = (rgb(&self.cells.base) + sky) * (params.keep * params.eyes);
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
        Some(CellLight {
            rgb: light,
            saturation: f32::from(flags[1]) / 255.0,
            gain: 1.0,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ascmearc_engine::PointLight;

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
            flags,
            cells: Some(LightCells {
                base: floats(&base),
                reach: Some(reach),
                sky: Some(floats(&sky)),
                ease: None,
                warm: None,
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
        assert_eq!((light.saturation, light.gain), (0.2, 1.0));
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
            flags: vec![0; 36],
            cells: None,
        });
        assert_eq!(light.at(&params, [0, 0]), None);
    }
}
