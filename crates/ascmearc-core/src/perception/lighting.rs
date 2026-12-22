//! Light, the second step of [`Perception::compute`](super::Perception::compute) (the module
//! docs): base light (ambient, sky, a room's glow) and every source's light on the open cells in
//! line of sight ([`light`]), and what of each source they see ([`Lighting::sources`]). Walls
//! carry none: drawing lights a wall from the open cells seen beside it. Light does not bounce.

use super::seeing::{Los, Seeing};
use super::{Emitter, SeenLight, Viewing};
use crate::daylight;
use crate::geom::Pos;
use crate::grid::Window;
use crate::light::{Area, Light, LightCache, SUN_KEY, SkyView, Sunlight, lit_in_sight, moon_key};

/// The light the player perceives on the cells in view.
pub(super) struct Lighting {
    /// Perceived ambient light.
    pub(super) ambient: Light,
    /// Ambient plus sky light plus a room's glow; meaningful on visible cells only.
    pub(super) base: Window<Light>,
    /// Perceived light; meaningful on visible cells only.
    pub(super) light: Window<Light>,
    /// Each source's light on the cells in line of sight.
    lit: Vec<Lit>,
}

/// One source's light on the cells in line of sight.
struct Lit {
    key: u64,
    emitter: Emitter,
    cells: Vec<(Pos, Light)>,
}

/// Steady light on a transparent cell beyond the ambient light: the sky's and a special room's
/// glow (a sanctuary's).
struct Indirect {
    /// Whether a special room, or an effect over a whole place, is near enough to glow.
    rooms: bool,
    /// The sky's light, perceived; dark off the open sky.
    glow: Light,
    /// The sky's light under a roof, where it comes in.
    indoors: Option<SkyView>,
}

impl Indirect {
    fn at(&self, v: &Viewing, p: Pos) -> Light {
        let room = match self.rooms {
            true => v.eye.perceive(v.level.room_glow(v.content, p)),
            false => Light::DARK,
        };
        if v.exposed(p) {
            room.saturating_add(self.glow)
        } else if let Some(indoors) = &self.indoors {
            room.saturating_add(v.eye.perceive(indoors.at(p)))
        } else {
            room
        }
    }
}

/// Light on the cells in line of sight (the player's and the bond's): base light plus every
/// source reaching them, the sun and the moons last. Light masks come from (and are added to)
/// `lights`.
pub(super) fn light(v: &Viewing, los: &Los, lights: &mut LightCache) -> Lighting {
    let (state, content, level, eye) = (v.state, v.content, v.level, &v.eye);
    let (width, height) = (level.width(), level.height());
    let is_opaque = |p: Pos| v.is_opaque(p);
    // Sources that can light a cell in view.
    let near = lights.near(state, content, v.viewer, los.light_reach(v.viewer));
    // The sun's and the moons' light is needed on everything in sight.
    let area = Area::around(los.lit_cells().iter().copied(), 0, width, height);

    // Under the open sky: the sun and each moon that shines where no taller terrain shades a
    // cell, the sky everywhere (none of them under a roof).
    let mut bodies: Vec<(u64, Emitter, [i16; 2], Light)> = Vec::new();
    if let Some(sky) = &v.sky {
        if sky.sun.is_up() {
            let sun = sky.sun;
            bodies.push((SUN_KEY, Emitter::Sun(sun), sun.shadow, sun.light));
        }
        for moon in sky.moons.iter().filter(|m| m.shines()) {
            let emitter = Emitter::Moon(*moon);
            bodies.push((moon_key(moon.index), emitter, moon.shadow, moon.light));
        }
    }
    let beams: Vec<(u64, Emitter, Sunlight)> = match area {
        Some(area) if !bodies.is_empty() => {
            // Only the cells in line of sight are read.
            let open: Vec<bool> = (area.cells()).map(|p| los.lit(p) && v.exposed(p)).collect();
            let height = |p: Pos| v.terrain(p).map_or(0, |t| t.height);
            let tallest = content.tallest_terrain();
            (bodies.into_iter())
                .map(|(key, emitter, shadow, light)| {
                    let cells =
                        Sunlight::compute(shadow, light, area, &open, tallest, height, is_opaque);
                    (key, emitter, cells)
                })
                .collect()
        }
        _ => Vec::new(),
    };
    let glow = v
        .sky
        .as_ref()
        .map_or(Light::DARK, |s| eye.perceive(s.glow()));

    // Base light on cells in line of sight: ambient, sky, and a room's glow. The overworld never
    // gets darker than its faint night light (moonlight comes on top).
    let night = match &v.sky {
        Some(sky) if v.overworld => daylight::overworld_night(sky.sun.sky),
        _ => Light::DARK,
    };
    // The ambient light of the place the viewer is in (`docs/design/continuous-world.md` §3.2).
    let ambient = eye.perceive(level.record_at(v.viewer).ambient.saturating_add(night));
    let indoors =
        (v.sky.as_ref()).and_then(|sky| SkyView::of(level, content, sky, los.lit_cells()));
    let indirect = Indirect {
        rooms: !level.rooms().is_empty() || level.any_place(None, |r| r.pervading.is_some()),
        glow,
        indoors,
    };
    let (lo, hi) = los.bounds;
    let mut base = Window::new(width, height, lo, hi, Light::DARK);
    for &p in los.lit_cells().iter().filter(|&&p| !v.is_opaque(p)) {
        base[p] = v.shade(p, ambient.saturating_add(indirect.at(v, p)));
    }

    // Light on cells in line of sight: base light plus every source reaching them, the sun
    // and the moons last.
    let mut light = base.clone();
    let mut lit: Vec<_> = near
        .into_iter()
        .map(|(source, mask)| {
            let emitter = Emitter::Point {
                pos: source.pos,
                preset: source.preset,
            };
            let cells = lit_in_sight(
                &mask.cells,
                |q| los.lit(q),
                |q, l| v.shade(q, eye.perceive(l)),
            );
            Lit {
                key: source.key,
                emitter,
                cells,
            }
        })
        .collect();
    for (key, emitter, beam) in beams {
        let cells = lit_in_sight(
            &beam.cells,
            |q| los.lit(q),
            |q, l| v.shade(q, eye.perceive(l)),
        );
        lit.push(Lit {
            key,
            emitter,
            cells,
        });
    }
    for source in &lit {
        for &(p, c) in &source.cells {
            light[p] = light[p].saturating_add(c);
        }
    }
    Lighting {
        ambient,
        base,
        light,
        lit,
    }
}

impl Lighting {
    /// The sources whose light the player sees on a visible cell, with what they see of it.
    pub(super) fn sources(&mut self, seeing: &Seeing) -> Vec<SeenLight> {
        std::mem::take(&mut self.lit)
            .into_iter()
            .filter_map(|source| {
                let contributions: Vec<_> = (source.cells.into_iter())
                    .filter(|(p, _)| seeing.is_visible(*p))
                    .collect();
                (!contributions.is_empty()).then_some(SeenLight {
                    key: source.key,
                    emitter: source.emitter,
                    contributions,
                })
            })
            .collect()
    }
}
