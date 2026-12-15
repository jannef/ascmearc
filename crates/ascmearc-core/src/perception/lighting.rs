//! Light, the second step of [`Perception::compute`](super::Perception::compute) (the module
//! docs): base light (ambient, sky, a room's glow) and every source's light on the cells in line
//! of sight ([`light`]), then on the wall faces the player sees ([`Lighting::light_faces`]), and
//! what of each source they see ([`Lighting::sources`]). Light does not bounce (#3373).
//!
//! A hostile the player has not noticed lights nothing they perceive (spec/04-perception.md;
//! `world::unnoticed_by_player`): its lights go into [`Lighting::unnoticed`] alone, by which their
//! look still finds whom to look at (`seeing.rs`), and never into the light or the sources seen.

use super::seeing::{Los, Seeing};
use super::{Emitter, SeenLight, Sight, Viewing};
use crate::daylight;
use crate::geom::{Dir, Pos};
use crate::grid::Window;
use crate::light::{
    Area, Light, LightCache, SUN_KEY, SkyView, Sunlight, carried_by, falloff, lit_in_sight,
    moon_key, wall_faces,
};
use crate::world;

#[cfg(test)]
#[path = "faces_tests.rs"]
mod faces_tests;

/// The light the player perceives on the cells in view.
pub(super) struct Lighting {
    /// Perceived ambient light.
    pub(super) ambient: Light,
    /// Ambient plus sky light plus a room's glow; meaningful on visible cells only.
    pub(super) base: Window<Light>,
    /// Perceived light; meaningful on visible cells only.
    pub(super) light: Window<Light>,
    /// The light the unnoticed carry on the cells in line of sight, perceived but not perceived
    /// as light (the module docs): what the player's look sees by beside [`Lighting::light`].
    /// `None` when none of theirs reaches a cell in view.
    pub(super) unnoticed: Option<Window<Light>>,
    indirect: Indirect,
    /// The sun's and the moons' light, by source key.
    beams: Vec<(u64, Emitter, Sunlight)>,
    /// Each source's light on the cells in line of sight, and then on wall faces.
    lit: Vec<Lit>,
}

/// One source's light in view: on the cells in line of sight, and on the wall faces seen.
struct Lit {
    key: u64,
    emitter: Emitter,
    cells: Vec<(Pos, Light)>,
    faces: Vec<(Pos, Light)>,
}

/// Steady light on a transparent cell beyond the ambient light: the sky's and a special room's
/// glow (a sanctuary's).
struct Indirect {
    /// The sky's light, perceived; dark off the open sky.
    glow: Light,
    /// The sky's light under a roof, where it comes in.
    indoors: Option<SkyView>,
}

impl Indirect {
    fn at(&self, v: &Viewing, p: Pos) -> Light {
        let room = v.eye.perceive(v.level.room_glow(v.content, p));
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
    // Sources that can light a cell in view (wall faces are within a cell of view).
    let reach = los.light_reach(v.viewer) + 1;
    let mut near = lights.near(state, content, v.viewer, reach);
    // The lights the unnoticed carry, set apart (the module docs).
    let here = state.actors.loaded(level);
    let hiding: Vec<_> = (state.actors.of(&here))
        .filter(|a| world::unnoticed_by_player(state, content, a))
        .map(|a| a.id)
        .collect();
    let carried_unnoticed = |key: u64| hiding.iter().any(|&id| carried_by(key, id));
    let (lo, hi) = los.bounds;
    let mut unnoticed: Option<Window<Light>> = None;
    for (_, mask) in near.extract_if(.., |(s, _)| carried_unnoticed(s.key)) {
        let cells = lit_in_sight(
            &mask.cells,
            |q| los.lit(q),
            |q, l| v.shade(q, eye.perceive(l)),
        );
        let window =
            unnoticed.get_or_insert_with(|| Window::new(width, height, lo, hi, Light::DARK));
        for (q, l) in cells {
            window[q] = window[q].saturating_add(l);
        }
    }
    // The sun's and the moons' light is needed on everything in sight and the wall faces beside it.
    let area = Area::around(los.lit_cells().iter().copied(), 1, width, height);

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
            // Only the cells in line of sight and the wall faces beside them are read.
            let mut read = vec![false; area.len()];
            for &p in los.lit_cells() {
                for q in Dir::ALL.map(|d| p.step(d)).into_iter().chain([p]) {
                    if let Some(i) = area.index(q) {
                        read[i] = true;
                    }
                }
            }
            let open: Vec<bool> = (area.cells().zip(read))
                .map(|(p, read)| read && v.exposed(p))
                .collect();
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
        (v.sky.as_ref().zip(area)).and_then(|(sky, area)| SkyView::of(level, content, sky, area));
    let indirect = Indirect { glow, indoors };
    let mut base = Window::new(width, height, lo, hi, Light::DARK);
    for &p in los.lit_cells() {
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
            Lit::new(source.key, emitter, cells)
        })
        .collect();
    for (key, emitter, beam) in &beams {
        let cells = lit_in_sight(
            &beam.cells,
            |q| los.lit(q),
            |q, l| v.shade(q, eye.perceive(l)),
        );
        lit.push(Lit::new(*key, *emitter, cells));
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
        unnoticed,
        indirect,
        beams,
        lit,
    }
}

impl Lit {
    fn new(key: u64, emitter: Emitter, cells: Vec<(Pos, Light)>) -> Self {
        Lit {
            key,
            emitter,
            cells,
            faces: Vec::new(),
        }
    }
}

impl Lighting {
    /// Wall faces: opaque cells in line of sight or completed take the brightest sky and room
    /// light of their visible transparent neighbors, then each source's light at their own
    /// distance (the sun's or a moon's where it reaches them) if they face a visible cell it
    /// lights.
    ///
    /// The faces are found once, in position order; each source then looks only at those beside
    /// the cells it lights that the player sees (#3396: stepping round every such cell of every
    /// source took over a quarter of a turn in the hub).
    pub(super) fn light_faces(&mut self, v: &Viewing, los: &Los, seeing: &Seeing) {
        let sight = &seeing.sight;
        let is_seen = |q: Pos| sight.get(q) == Some(&Sight::Seen);
        let is_face = |w: Pos| v.is_opaque(w) && (los.lit(w) || sight.get(w) == Some(&Sight::Edge));
        // Every face is in line of sight or a completed wall (`Seeing::see`).
        let mut faces: Vec<Pos> = (los.lit_cells().iter().chain(&seeing.visible_cells))
            .copied()
            .filter(|&w| is_face(w))
            .collect();
        faces.sort();
        faces.dedup();
        for &w in &faces {
            let from_neighbors = Dir::ALL
                .map(|d| w.step(d))
                .into_iter()
                .filter(|q| is_seen(*q) && !v.is_opaque(*q))
                .fold(Light::DARK, |acc, q| acc.max(self.indirect.at(v, q)));
            self.base[w] = v.shade(w, self.ambient.saturating_add(from_neighbors));
            self.light[w] = self.base[w];
        }
        let beams = &self.beams;
        let light_at = |key: u64, emitter: Emitter, w: Pos| {
            let light = match emitter {
                Emitter::Point { pos, preset } => {
                    let preset = v.content.light(preset);
                    falloff(preset.color, preset.radius.max(0), w.dist2(pos))
                }
                Emitter::Sun(_) | Emitter::Moon(_) => {
                    // The sky's light is marched only in line of sight and the ring beside it.
                    debug_assert!(
                        los.lit(w) || Dir::ALL.iter().any(|&d| los.lit(w.step(d))),
                        "a sun or moon read at {w:?}, outside line of sight and its ring"
                    );
                    (beams.iter())
                        .find(|(k, _, _)| *k == key)
                        .map_or(Light::DARK, |(_, _, beam)| beam.at(w))
                }
            };
            v.shade(w, v.eye.perceive(light))
        };
        // Each source's cells the player sees, marked with the source's place in the list, and
        // their box a cell wider: where its faces are.
        let (width, height) = (v.level.width(), v.level.height());
        let (lo, hi) = los.bounds;
        let mut marks = Window::new(width, height, lo, hi, u32::MAX);
        for (i, source) in self.lit.iter_mut().enumerate() {
            let mark = u32::try_from(i).expect("fewer sources than u32::MAX");
            let seen = (source.cells.iter())
                .map(|&(q, _)| q)
                .filter(|&q| is_seen(q));
            for q in seen.clone() {
                if let Some(m) = marks.get_mut(q) {
                    *m = mark;
                }
            }
            let Some(near) = Area::around(seen, 1, width, height) else {
                continue;
            };
            let (key, emitter) = (source.key, source.emitter);
            source.faces = wall_faces(
                faces.iter().copied().filter(|&w| near.contains(w)),
                |q| marks.get(q) == Some(&mark),
                |w| light_at(key, emitter, w),
            );
        }
        for source in &self.lit {
            for &(p, c) in &source.faces {
                self.light[p] = self.light[p].saturating_add(c);
            }
        }
    }

    /// The sources whose light the player sees on a visible cell, with what they see of it.
    pub(super) fn sources(&mut self, seeing: &Seeing) -> Vec<SeenLight> {
        std::mem::take(&mut self.lit)
            .into_iter()
            .filter_map(|source| {
                let contributions: Vec<_> = (source.cells.into_iter())
                    .chain(source.faces)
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
