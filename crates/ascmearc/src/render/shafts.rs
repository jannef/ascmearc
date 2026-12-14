//! Light shafts (#3421; `[shaft]` in `data/air_glow.toml`, `content/air_glow.rs`;
//! docs/dev/rendering.md "Light shafts"): the sun or a moon through a window, a doorway, or a gap
//! in a roof into a roofed room, as a beam of light on the cells beside the opening, away from
//! the sky, thinning to none where it ends.
//!
//! The game's light keeps the sun and the moons off every roofed cell
//! (`ascmearc_core::light::sun`); this is the look of the light that comes in all the same. A
//! roofed cell in sight takes a beam when the straight way from it toward the sky's light (the
//! sun by day, the brighter moon by night: [`super::lighting::sky_source`]), along the line its
//! shadow falls ([`ascmearc_core::light::ShadowSteps`] for a cell `[shaft] height` tall), crosses
//! only cells light passes under a roof (floor, a window; a feature under its ground's roof) and
//! at most one unknown cell in a row before it comes out under the open sky on a cell the sky
//! lights ([`beam`]). So a beam is as wide as its opening, falls the way the shadows fall, long at
//! dawn and dusk and short at noon, and a window away from the sun lets none in. Only what the
//! player perceives: the cells in sight, and, for the open cell, the sky's light on it when in
//! sight (none in the shade) or, when only remembered, the sky's light where it falls brightest.
//!
//! A beam brings `light` of that light, packed into the sky's layer
//! ([`super::lighting::VisualLight::pack`]), so the GPU lights it as the sun lights the land (the
//! clouds' shadows dim it, a creature in it casts a shadow, it eases in), and it counts as steady
//! light, so the motes in the light (`data/particles/motes.toml`) drift in a bright one. Its dust
//! leans the cell toward the air's colour by `air` times the share of the cell's light it brings
//! ([`Shafts::air`], `ui/air_glow.rs`). Behind the `glow` switch, and not at the lowest graphics
//! quality.

use super::lighting::sky_source;
use ascmearc_core::Pos;
use ascmearc_core::content::Shaft;
use ascmearc_core::light::Light;
use ascmearc_core::perception::{CellView, PerceptionView};
use glam::{IVec2, UVec2, Vec4};
use std::collections::BTreeMap;

/// What the way toward the sky meets on a cell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Way {
    /// Light does not pass: no beam comes this way.
    Shut,
    /// Not known: a window or a doorway too dark to see, as far as the player can tell.
    Dark,
    /// Under a roof, and light passes (a floor, a window).
    Roof,
    /// Under the open sky, with the sky's light on it (dark in the shade).
    Sky(Vec4),
}

/// The beam on a cell whose way toward the sky is `steps` (offsets from it, nearest first,
/// along the line its shadow falls: so toward the sky is minus each), `way` saying what each
/// cell is: the sky's light on the first open cell, times `1 − k / n` for the `k`th of `n`
/// steps (from 0); none if a cell light does not pass comes first. One cell not known passes
/// (a window or a doorway in the dark, the room and the sky beyond it seen), two in a row not.
pub(crate) fn beam(steps: &[(i32, i32)], at: Pos, way: impl Fn(Pos) -> Way) -> Vec4 {
    let n = steps.len() as f32;
    let mut dark = false;
    for (k, &(dx, dy)) in steps.iter().enumerate() {
        match way(Pos::new(at.x - dx, at.y - dy)) {
            Way::Roof => dark = false,
            Way::Dark if !dark => dark = true,
            Way::Shut | Way::Dark => break,
            Way::Sky(light) => return light * (1.0 - k as f32 / n),
        }
    }
    Vec4::ZERO
}

/// The shafts on the cells of a grid.
#[derive(Debug, Default)]
pub(crate) struct Shafts {
    origin: IVec2,
    size: UVec2,
    /// Each cell's [`beam`]: the sky's light, thinned along the beam (row-major; empty for none).
    beams: Vec<Vec4>,
    def: Shaft,
}

impl Shafts {
    /// The shafts on the `size` cells from `origin` as the player sees them (none without
    /// `[shaft]` or a sky's light).
    pub(crate) fn of_view(view: &PerceptionView<'_>, origin: IVec2, size: UVec2) -> Self {
        let content = view.content();
        let (Some(def), Some(sky)) = (content.air_glow().shaft, sky_source(view)) else {
            return Self::default();
        };
        let steps: Vec<_> = (sky.emitter.shadow_steps(def.height).into_iter().flatten()).collect();
        let lit: BTreeMap<Pos, Light> = sky.contributions.iter().copied().collect();
        // Where only remembered, the sky's light where it falls brightest.
        let sum = |l: &&Light| {
            <[u16; 4]>::from(**l)
                .iter()
                .map(|&c| u32::from(c))
                .sum::<u32>()
        };
        let (Some(&brightest), false) = (lit.values().max_by_key(sum), steps.is_empty()) else {
            return Self::default();
        };
        let way = |p: Pos| {
            let (t, seen) = match view.cell(p) {
                CellView::Visible(t) => (t, true),
                CellView::Remembered(t) => (t, false),
                CellView::Unknown => return Way::Dark,
            };
            let terrain = content.terrain(t);
            // A feature (an open door, a column) is under the roof its ground is under.
            let ground = (terrain.ground).map(|g| content.terrain(view.ground(p).unwrap_or(g)));
            if !terrain.transparent {
                Way::Shut
            } else if terrain.roofed || ground.is_some_and(|g| g.roofed) {
                Way::Roof
            } else if seen {
                Way::Sky(lit.get(&p).map_or(Vec4::ZERO, |&l| light_vec(l)))
            } else {
                Way::Sky(light_vec(brightest))
            }
        };
        let beams = (0..size.y as i32)
            .flat_map(|y| (0..size.x as i32).map(move |x| Pos::new(origin.x + x, origin.y + y)))
            .map(|p| match (view.cell(p), way(p)) {
                (CellView::Visible(_), Way::Roof) => beam(&steps, p, way),
                _ => Vec4::ZERO,
            })
            .collect();
        Self {
            origin,
            size,
            beams,
            def,
        }
    }

    /// Whether no beam falls on the grid.
    pub(crate) fn is_empty(&self) -> bool {
        self.beams.iter().all(|b| *b == Vec4::ZERO)
    }

    /// The light a beam brings to `p`, in the packed light's units (1 fully lit; none off the
    /// grid).
    pub(crate) fn light(&self, p: Pos) -> Vec4 {
        self.beam(p) * self.def.light
    }

    /// How far the dust in a beam leans `p` toward the air's colour, where the game's light on
    /// it is `other` (the brightest channel): `air` times the share of the cell's light the beam
    /// brings, so a beam stands out more in a dim room than in a lit one, and a moonbeam beside a
    /// lamp hardly at all.
    pub(crate) fn air(&self, p: Pos, other: f32) -> f32 {
        let beam = self.light(p).truncate().max_element();
        if beam <= 0.0 {
            return 0.0;
        }
        self.def.air * beam / (beam + other.max(0.0))
    }

    fn beam(&self, p: Pos) -> Vec4 {
        let (x, y) = (p.x - self.origin.x, p.y - self.origin.y);
        if x < 0 || y < 0 || x >= self.size.x as i32 || y >= self.size.y as i32 {
            return Vec4::ZERO;
        }
        (self.beams.get((y as u32 * self.size.x + x as u32) as usize)).map_or(Vec4::ZERO, |&b| b)
    }
}

fn light_vec(light: Light) -> Vec4 {
    let [r, g, b, uv]: [u16; 4] = light.into();
    Vec4::new(r.into(), g.into(), b.into(), uv.into()) / 255.0
}

#[cfg(test)]
mod tests {
    use super::*;

    const SUN: Vec4 = Vec4::new(1.0, 0.9, 0.8, 0.0);

    /// A room under a roof (`:`) with its walls (`#`), a window (`=`), the open sky (`.`, in
    /// the sun; `,` in the shade), a cell not known (`?`), row-major from (0, 0); off the map
    /// light does not pass.
    fn map(rows: &'static [&'static str]) -> impl Fn(Pos) -> Way {
        move |p: Pos| {
            let c = (usize::try_from(p.y).ok())
                .and_then(|y| rows.get(y))
                .and_then(|row| row.as_bytes().get(usize::try_from(p.x).ok()?))
                .copied();
            match c {
                Some(b':' | b'=') => Way::Roof,
                Some(b'.') => Way::Sky(SUN),
                Some(b',') => Way::Sky(Vec4::ZERO),
                Some(b'?') => Way::Dark,
                _ => Way::Shut,
            }
        }
    }

    fn assert_close(got: Vec4, want: Vec4) {
        assert!(got.abs_diff_eq(want, 1e-6), "{got} != {want}");
    }

    /// The sun in the south-east: shadows fall north-west, three steps.
    const STEPS: [(i32, i32); 3] = [(-1, -1), (-2, -2), (-3, -3)];

    #[test]
    fn a_window_toward_the_sun_lets_in_a_beam_that_thins_along_the_shadows_way() {
        let way = map(&[
            "######", //
            "#::::#", //
            "#::::#", //
            "#::::#", //
            "####=#", //
            ".......",
        ]);
        // The window: whole; in the room away from the sun, thinner a step; none past the end.
        assert_eq!(beam(&STEPS, Pos::new(4, 4), &way), SUN);
        assert_close(beam(&STEPS, Pos::new(3, 3), &way), SUN * (2.0 / 3.0));
        assert_close(beam(&STEPS, Pos::new(2, 2), &way), SUN * (1.0 / 3.0));
        assert_eq!(beam(&STEPS, Pos::new(1, 1), &way), Vec4::ZERO);
        // Not on the beam's line, or its way runs into the wall first.
        assert_eq!(beam(&STEPS, Pos::new(1, 3), &way), Vec4::ZERO);
        assert_eq!(beam(&STEPS, Pos::new(4, 3), &way), Vec4::ZERO);
    }

    #[test]
    fn no_beam_from_the_shade_or_beyond_the_shadows_length() {
        let shaded = map(&["######", "#::::#", "#::::#", "####=#", ",,,,,,"]);
        assert_eq!(beam(&STEPS, Pos::new(3, 2), &shaded), Vec4::ZERO);
        // The open sky five steps off is past a shadow three steps long.
        let deep = map(&[
            "######",  //
            "#::::#",  //
            "#::::#",  //
            "#::::#",  //
            "#::::#",  //
            "#####=#", //
            ".......",
        ]);
        assert_eq!(beam(&STEPS, Pos::new(1, 1), &deep), Vec4::ZERO);
        assert_close(beam(&STEPS, Pos::new(4, 4), &deep), SUN * (2.0 / 3.0));
    }

    #[test]
    fn a_gap_in_the_roof_lets_the_sky_in_beside_it() {
        let way = map(&["#####", "#:::#", "#:.:#", "#:::#", "#####"]);
        assert_eq!(beam(&STEPS, Pos::new(1, 1), &way), SUN);
        assert_eq!(
            beam(&STEPS, Pos::new(3, 3), &way),
            Vec4::ZERO,
            "toward the sun: a wall"
        );
    }

    #[test]
    fn a_beams_dust_leans_by_the_share_of_the_light_the_beam_brings() {
        let shafts = Shafts {
            origin: IVec2::ZERO,
            size: UVec2::new(2, 1),
            beams: vec![SUN, Vec4::ZERO],
            def: Shaft {
                light: 0.5,
                height: 2,
                air: 0.2,
            },
        };
        // The beam brings 0.5 (the sun's brightest channel, halved): alone, all of `air`.
        assert_close(
            Vec4::splat(shafts.air(Pos::new(0, 0), 0.0)),
            Vec4::splat(0.2),
        );
        // Beside a lamp as bright, half; no beam, none.
        assert_close(
            Vec4::splat(shafts.air(Pos::new(0, 0), 0.5)),
            Vec4::splat(0.1),
        );
        assert_eq!(shafts.air(Pos::new(1, 0), 0.0), 0.0);
        assert_eq!(shafts.air(Pos::new(5, 0), 0.0), 0.0, "off the grid");
    }

    #[test]
    fn one_cell_too_dark_to_see_between_the_room_and_the_sky_lets_the_beam_through() {
        // A dark window: the room and the sunlit grass beyond it are seen, the window is not.
        let way = map(&["######", "#::::#", "#::::#", "####?#", "......"]);
        assert_close(beam(&STEPS, Pos::new(3, 2), &way), SUN * (2.0 / 3.0));
        // Two unknown cells in a row are no window the player can tell of.
        let deep = map(&["######", "#::::#", "#::::#", "###?##", "####?#", "......"]);
        assert_eq!(beam(&STEPS, Pos::new(2, 2), &deep), Vec4::ZERO);
    }
}
