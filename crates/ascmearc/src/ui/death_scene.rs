//! The death scene (#2391; `[death]` in `assets/data/title.toml`, docs/dev/rendering.md "The
//! death scene", docs/design/death-scene.md): behind the death screen, the world where the run
//! ended drains of colour, turns to an old map on parchment, and burns away from its edges into
//! the title's night.
//!
//! `MapPresentation::present_death` shows the run as it is for `settle` seconds, then copies
//! what the map showed (`render::death::Sheet`, read from the run's last frame: the perception
//! snapshot's, and nothing more) and from then on draws the title scene on the map's layers,
//! covered: this module works out the cover at each moment (the paper's cells and their light
//! where the sheet still is, how much of the night shows elsewhere), and writes the paper's
//! cells on the grid, the particle mask (the night's particles only over holes, the embers
//! anywhere), the embers' rows, and the sheet's free glyphs.
//!
//! Everything is a function of the seconds since the death screen opened (from visual time 0
//! under `--freeze-time`), so a capture shows that moment. With `motion` off the sheet is
//! taken at once and the scene stands still at `still`; `flicker` stills the flames;
//! `particles` drops the embers.

use super::particle_mask;
use crate::client::watch::{Revision, Tracked};
use crate::frontend::particles::EmitterRow;
use crate::game::GameContent;
use crate::render::console::{Cell, CellFx};
use crate::render::death::{Look, Moment, Sheet};
use crate::render::free_glyph::{FreeGlyph, FreeGlyphs};
use crate::render::grid::MapGrid;
use crate::render::lighting::MARGIN;
use crate::render::particles::{Layer, Placer, key};
use crate::render::title::noise::{hash, unit};
use crate::render::{ConsoleLayout, Effects, VisualTime};
use crate::settings::Settings;
use ascmearc_core::color::Rgb;
use ascmearc_core::content::{DeathScene, MaskSet};
use glam::{IVec2, UVec2, Vec2};

/// How often the scene is worked out again while it changes, a second of visual time.
const RATE: f32 = 20.0;

/// Salts that keep the embers' and the ash's streams apart from the title's.
const EMBERS: u64 = 0x6d1e_a5e5_0000_0000;
const ASH: u64 = 0x6d1e_a5e5_0001_0000;

/// What covers the title scene: for each cell of its light's grid (the grid and its margin,
/// row-major), the light laid there in place of the night's wash, or how much of the night
/// shows there (0: none of it, nor its dabs).
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Cover {
    pub cells: Vec<Look>,
    /// The night's cells beside the paper: they take their own light flat, so the paper's
    /// does not ease into the night there, nor the night's into the paper.
    pub walls: Vec<bool>,
    /// The light's grid: its first cell's corner, a cell, and its size, in pixels and cells.
    pub first: Vec2,
    pub cell: Vec2,
    pub size: IVec2,
    /// What it was worked out for, so the scene knows when to lay its light again.
    pub key: Option<(u32, u32)>,
}

impl Cover {
    /// How much of the night shows at the pixel `at`.
    pub fn night_at(&self, at: Vec2) -> f32 {
        let c = ((at - self.first) / self.cell).floor().as_ivec2();
        if c.cmplt(IVec2::ZERO).any() || c.cmpge(self.size).any() {
            return 0.0;
        }
        self.cells[(c.y * self.size.x + c.x) as usize].night()
    }
}

/// What the scene remembers from frame to frame.
#[derive(Default)]
pub(super) struct Memory {
    /// The visual time the death screen opened at (0 under frozen time).
    start: Option<f32>,
    /// The sheet, once it was taken (`None` within: the map showed nothing to take), and the
    /// layout it was taken for.
    sheet: Option<Option<Sheet>>,
    taken: Option<u32>,
    /// What the layers were last written for.
    drawn: Option<(u32, Effects, Revision, u32)>,
    pub cover: Cover,
    embers: Vec<EmitterRow>,
    glyphs: Vec<FreeGlyph>,
    /// The last cover was worked out at the scene's last moment, or with `motion` off: the
    /// scene stands still from then on, the burn mask with it.
    over: bool,
}

impl Memory {
    /// Whether the scene stands still now (the burn over, or `motion` off): only the title
    /// scene under it moves.
    pub(super) fn over(&self) -> bool {
        self.over
    }

    /// Forgets what was drawn: the layers were another's meanwhile.
    pub(super) fn forget(&mut self) {
        self.drawn = None;
    }

    /// The seconds since the death screen opened, its clock started on the first call.
    pub(super) fn since(&mut self, visual: &VisualTime) -> f32 {
        let now = visual.seconds;
        now - *self
            .start
            .get_or_insert(if visual.frozen { 0.0 } else { now })
    }

    /// Whether the sheet was taken for the layout `generation`: a window resized since needs
    /// it taken again, on the new grid.
    pub(super) fn taken(&self, generation: u32) -> bool {
        self.sheet.is_some() && self.taken == Some(generation)
    }

    pub(super) fn keep(&mut self, sheet: Option<Sheet>, generation: u32) {
        self.sheet = Some(sheet);
        self.taken = Some(generation);
        self.forget();
        self.cover.key = None;
    }

    /// The sheet, once taken, if the map showed something to take.
    pub(super) fn sheet(&self) -> Option<&Sheet> {
        self.sheet.as_ref().and_then(Option::as_ref)
    }
}

/// The moment of the scene shown `since` seconds after the death screen opened: the still
/// one with `motion` off; else at `RATE` moments a second, and the last one once all is
/// night.
fn moment(scene: &DeathScene, sheet: Option<&Sheet>, since: f32, effects: &Effects) -> f32 {
    if !effects.motion {
        return scene.still;
    }
    ((since * RATE).floor() / RATE).min(end(scene, sheet))
}

/// The scene's last moment, once all is night: the night is all down and the sheet burnt.
fn end(scene: &DeathScene, sheet: Option<&Sheet>) -> f32 {
    sheet.map_or(scene.night[1], |s| s.burnt(scene).max(scene.night[1]))
}

/// Works out the cover for the moment `since` seconds after the death screen opened, if the
/// moment or the layout changed: each cell of the title's light grid, on the layout's grid
/// (the UI's cells and one more on every side, as `title_scene.rs` lays it).
pub(super) fn cover(
    scene: &DeathScene,
    layout: &ConsoleLayout,
    console: UVec2,
    since: f32,
    effects: &Effects,
    m: &mut Memory,
) -> Moment {
    let sheet = m.sheet.as_ref().and_then(Option::as_ref);
    let t = moment(scene, sheet, since, effects);
    // Once the last moment is drawn: `since` passes an end between two moments before it is.
    m.over = !effects.motion || t >= end(scene, sheet);
    let moment = Moment::at(scene, t, effects.flicker);
    let key = Some((layout.generation, t.to_bits()));
    if m.cover.key == key {
        return moment;
    }
    let cell = layout.cell.as_vec2();
    let size = (console + 2).as_ivec2() + 2 * MARGIN;
    let cover = &mut m.cover;
    cover.cells.clear();
    for y in 0..size.y {
        for x in 0..size.x {
            // The light's cell (x, y) is the grid's (x, y) less the margin.
            let g = IVec2::new(x, y) - MARGIN;
            cover.cells.push(match sheet {
                Some(sheet) => sheet.look(scene, g, moment),
                None => Look::Night(moment.night),
            });
        }
    }
    let paper = |c: IVec2| {
        c.cmpge(IVec2::ZERO).all()
            && c.cmplt(size).all()
            && matches!(cover.cells[(c.y * size.x + c.x) as usize], Look::Paper(..))
    };
    cover.walls = (0..size.y)
        .flat_map(|y| (0..size.x).map(move |x| IVec2::new(x, y)))
        .map(|c| {
            !paper(c)
                && (-1..=1)
                    .flat_map(|dy| (-1..=1).map(move |dx| IVec2::new(dx, dy)))
                    .any(|d| paper(c + d))
        })
        .collect();
    cover.first = layout.origin - cell * (1 + MARGIN) as f32;
    cover.cell = cell;
    cover.size = size;
    cover.key = key;
    moment
}

/// Writes the scene's own part of the layers over the title scene's, when the cover or what
/// the layers are drawn for changed: the paper's cells on `grid`, the particle mask, the
/// embers' rows, and the sheet's glyphs; and pushes the rows and the glyphs, as every frame.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    scene: &DeathScene,
    content: &Tracked<GameContent>,
    settings: &Settings,
    (effects, layout): (&Effects, &ConsoleLayout),
    moment: Moment,
    grid: &mut MapGrid,
    (free, particles): (&mut FreeGlyphs, &mut Layer),
    m: &mut Memory,
) {
    let drawn = (
        layout.generation,
        *effects,
        content.revision(),
        moment.t.to_bits(),
    );
    let fresh = m.drawn.replace(drawn) != Some(drawn);
    if fresh {
        let Memory {
            start,
            sheet,
            cover,
            embers,
            glyphs,
            ..
        } = m;
        let sheet = sheet.as_ref().and_then(Option::as_ref);
        cells(cover, grid);
        let kinds = content.0.particles();
        mask(cover, moment, kinds.limits().margin as i32, particles);
        embers.clear();
        glyphs.clear();
        if let Some(sheet) = sheet {
            if effects.particles && effects.motion {
                let placer = Placer {
                    kinds,
                    palette: settings.palette,
                };
                let start = start.unwrap_or(0.0);
                // Embers rise while a cell burns, ash lifts off while it lies as ash.
                let (burning, burnt) = (sheet.burning, sheet.burning + sheet.charring);
                let streams = [
                    (scene.embers, EMBERS, scene.embers_share, 0.0, burning),
                    (scene.ash_flakes, ASH, scene.ash_share, burnt, scene.ash),
                ];
                for (kind, salt, share, after, lasting) in streams {
                    let linger = kinds.kind(kind).life[1];
                    for (i, caught, at) in sheet.alight(moment.t, after, lasting + linger) {
                        if unit(hash(salt, IVec2::new(i as i32, 0))) >= share {
                            continue;
                        }
                        let mut row = placer.of_kind(kind, true, key(salt, i), at.as_vec2());
                        let from = start + caught + after;
                        row.span = [from, from + lasting];
                        embers.push(row);
                    }
                }
            }
            // Without bloom nothing is brighter than white.
            let most = if effects.glow { f32::MAX } else { 1.0 };
            sheet.marks(scene, moment, most, glyphs);
            // Shape light (#2293): the fire's and the paper's dabs lit by their shapes.
            let tilt = content.0.shape_light().death;
            for glyph in glyphs.iter_mut() {
                *glyph = glyph.shaped(tilt);
            }
        }
    }
    // Between two moments the glyphs are the last ones, kept (they do not cross again).
    if fresh {
        m.glyphs.iter().for_each(|&glyph| free.push(glyph));
    } else {
        free.keep(&m.glyphs);
    }
    for &row in &m.embers {
        particles.emitters.push(row);
    }
}

/// The grid's cells under the cover: the paper's own, or the title's white cell under the
/// night's light.
fn cells(cover: &Cover, grid: &mut MapGrid) {
    let night = Cell {
        ch: ' ',
        fg: Rgb::BLACK,
        bg: Rgb::WHITE,
    };
    let (cols, rows) = (grid.console.cols() as i32, grid.console.rows() as i32);
    for y in 0..rows {
        for x in 0..cols {
            let c = IVec2::new(x, y) + MARGIN;
            if c.cmpge(cover.size).any() {
                continue;
            }
            match cover.cells[(c.y * cover.size.x + c.x) as usize] {
                Look::Paper(cell, glow, _) => {
                    grid.console.put(x, y, cell);
                    if glow > 0 {
                        grid.console.set_fx(x, y, CellFx { glow, haze: 0 });
                    }
                }
                Look::Burnt(..) | Look::Night(_) => grid.console.put(x, y, night),
            }
        }
    }
}

/// The particle mask over the grid and `margin` cells round it: the night's particles show
/// over the holes (`seen`), the embers (a kind `over` the `sky`) anywhere.
fn mask(cover: &Cover, moment: Moment, margin: i32, particles: &mut Layer) {
    let size = cover.size - 2 * MARGIN;
    let (at, cells) = (-IVec2::splat(margin), size + 2 * margin);
    let open = (
        MaskSet::SEEN.bits() | MaskSet::SKY.bits(),
        MaskSet::SKY.bits(),
    );
    let bits: Vec<u16> = (0..cells.y)
        .flat_map(|y| (0..cells.x).map(move |x| IVec2::new(x, y) + at))
        .map(|g| {
            let c = g + MARGIN;
            let night = if c.cmplt(IVec2::ZERO).any() || c.cmpge(cover.size).any() {
                moment.night
            } else {
                cover.cells[(c.y * cover.size.x + c.x) as usize].night()
            };
            if night >= 0.5 { open.0 } else { open.1 }
        })
        .collect();
    particle_mask::write(&bits, &[], at, cells.as_uvec2(), particles);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;

    fn scene() -> DeathScene {
        let content = ascmearc_assets::content().expect("the content");
        let title = content.title().expect("the title scene");
        title.death.clone().expect("the death scene")
    }

    #[test]
    fn the_moment_steps_ends_and_stands_still_without_motion() {
        let scene = scene();
        let on = Settings::default().effective_effects(false);
        let reduced = Settings::default().effective_effects(true);
        assert!(on.motion && !reduced.motion);
        assert_eq!(moment(&scene, None, 1.234, &on), 1.2);
        assert_eq!(moment(&scene, None, 500.0, &on), scene.night[1]);
        assert_eq!(moment(&scene, None, 1.234, &reduced), scene.still);
    }

    #[test]
    fn without_a_sheet_the_cover_is_the_night_coming_up() {
        let scene = scene();
        let on = Settings::default().effective_effects(false);
        let layout = ConsoleLayout {
            cell: UVec2::new(10, 20),
            ..ConsoleLayout::default()
        };
        let mut m = Memory::default();
        m.keep(None, layout.generation);
        let t = (scene.night[0] + scene.night[1]) / 2.0;
        cover(&scene, &layout, UVec2::new(8, 5), t, &on, &mut m);
        let c = &m.cover;
        assert_eq!(c.size, IVec2::new(12, 9));
        assert_eq!(c.cells.len(), 12 * 9);
        let night = Moment::at(&scene, moment(&scene, None, t, &on), false).night;
        assert!(night > 0.0 && night < 1.0);
        assert!(c.cells.iter().all(|&l| l == Look::Night(night)));
        assert!(!c.walls.iter().any(|&w| w), "no paper to wall off");
        assert_eq!(c.night_at(Vec2::new(5.0, 5.0)), night);
    }
}
