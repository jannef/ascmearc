//! Rain on the free-glyph layer: faint drops falling on every visible cell
//! under the open sky, small splashes on open ground, and rings on still water, while it rains
//! where the player is.
//!
//! The weather comes from the perception snapshot ([`PerceptionView::weather`], known only under
//! the open sky). A cell rains iff it is visible, its terrain is not roofed, and it is not a
//! building's wall or door (one beside a roofed cell the player knows); a drop is drawn only while
//! its middle is over a cell that rains, and the free-glyph shader cuts it off pixel by pixel where
//! it crosses into one that does not ([`FreeGlyphs::push_under_sky`]), so rain never falls under a
//! roof, over a building's walls, or where the player does not see. The particles are the weather's
//! placements (`data/weather.toml`), each a `field` of a kind (`data/particles/weather.toml`) on
//! the cells that have its `where` masks: continuous emitters per cell,
//! keyed by the cell's level position (so the rain stays put while the camera scrolls), stateless
//! like every particle. Drops are lit like other particles: faint in the dark, catching a
//! lantern's light. Off with the `weather` effect switch; the darker light of a rainy day is
//! gameplay light and stays.

use super::effects::particle_color;
use crate::client::watch::{Seen, Tracked};
use crate::game::Game;
use crate::render::free_glyph::{FreeGlyph, FreeGlyphs};
use crate::render::grid::MapGrid;
use crate::render::lighting::VisualLight;
use crate::render::particles::{self, Particle, Source};
use crate::render::{Effects, VisualTime};
use crate::settings::{Role, Settings};
use ascmearc_core::Pos;
use ascmearc_core::color::Rgb;
use ascmearc_core::content::{
    Content, GlyphAnim, Lean, MaskSet, ParticleKind, TerrainDef, WeatherDef,
};
use ascmearc_core::perception::{CellView, PerceptionView};
use glam::{IVec2, UVec2, Vec2};

/// Most rain particles in a frame, whatever the size of the view.
const MAX_PARTICLES: usize = 3000;

/// Rows below the map grid whose drops can still be seen falling into its bottom rows.
const BELOW: i32 = 4;

/// Seed salts that keep the rain's emitters apart from each other and from a cell's own
/// particles.
const DROPS: u64 = 0x7261_696e_0000_0001;
const SPLASH: u64 = 0x7261_696e_0000_0002;
const RIPPLES: u64 = 0x7261_696e_0000_0003;

/// What rain lands on in a cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ground {
    /// Open ground: drops splash.
    Open,
    /// Still water: rings.
    Water,
    /// Anything else (trees, freestanding walls, running water): drops only.
    Other,
}

impl Ground {
    /// The masks of a cell it rains on: in sight, under the open sky, and what it lands on.
    fn masks(self) -> MaskSet {
        let sky = MaskSet::SEEN.union(MaskSet::SKY);
        match self {
            Ground::Open => sky.union(MaskSet::GROUND),
            Ground::Water => sky.union(MaskSet::STILL_WATER),
            Ground::Other => sky,
        }
    }
}

/// The seed salt of a field that spawns on the cells with the masks `spawn`: the rings', the
/// splashes', or the drops', as before the weather's emitters were placements.
fn salt(spawn: MaskSet) -> u64 {
    if spawn.contains(MaskSet::STILL_WATER) {
        RIPPLES
    } else if spawn.contains(MaskSet::GROUND) {
        SPLASH
    } else {
        DROPS
    }
}

/// The cells it rains on around the map grid, kept until the view changes.
#[derive(Debug, Default)]
pub(super) struct Wet {
    key: Option<(IVec2, UVec2)>,
    origin: IVec2,
    size: UVec2,
    /// Row-major over `origin` and `size`: whether it rains on the cell.
    wet: Vec<bool>,
    cells: Vec<(Pos, Ground)>,
}

impl Wet {
    /// The visible, unroofed cells of `size` cells from `origin`, and [`BELOW`] rows more, but
    /// a building's walls and doors.
    fn update(&mut self, view: &PerceptionView<'_>, origin: IVec2, size: UVec2) {
        let content = view.content();
        let size = UVec2::new(size.x, size.y + BELOW as u32);
        self.origin = origin;
        self.size = size;
        self.wet.clear();
        self.cells.clear();
        for y in origin.y..origin.y + size.y as i32 {
            for x in origin.x..origin.x + size.x as i32 {
                let p = Pos::new(x, y);
                let CellView::Visible(t) = view.cell(p) else {
                    self.wet.push(false);
                    continue;
                };
                let def = content.terrain(t);
                let open = !def.roofed && !(eaves(def) && beside_roof(view, p));
                self.wet.push(open);
                if !open {
                    continue;
                }
                let ground = match def.anim {
                    Some(GlyphAnim::Wave { .. }) => Ground::Water,
                    _ if def.walkable && def.transparent && !def.flows() => Ground::Open,
                    _ => Ground::Other,
                };
                self.cells.push((p, ground));
            }
        }
    }

    fn is_wet(&self, p: Pos) -> bool {
        let (x, y) = (p.x - self.origin.x, p.y - self.origin.y);
        if x < 0 || y < 0 || x >= self.size.x as i32 || y >= self.size.y as i32 {
            return false;
        }
        self.wet[(y * self.size.x as i32 + x) as usize]
    }
}

/// Whether `def` belongs to a building when it stands beside a roof: a wall (solid and opaque) or
/// a door. A roof covers its walls; the rain stays off them.
fn eaves(def: &TerrainDef) -> bool {
    (!def.walkable && !def.transparent) || def.is_door()
}

/// Whether a cell around `p` is roofed, as far as the player knows (seen or remembered).
fn beside_roof(view: &PerceptionView<'_>, p: Pos) -> bool {
    let content = view.content();
    (-1..=1).any(|dy| {
        (-1..=1).any(|dx| match view.cell(Pos::new(p.x + dx, p.y + dy)) {
            CellView::Visible(t) | CellView::Remembered(t) => content.terrain(t).roofed,
            CellView::Unknown => false,
        })
    })
}

/// The rain's particles at `time` over the cells in `wet`, at most [`MAX_PARTICLES`], and for
/// each how it leans: cells across per cell down, along its kind's velocity when the kind leans
/// by `shear` (drops lean the way they fall; splashes and rings stand upright). Each of the
/// weather's placements is a field on the wet cells that have its `where` masks; a field that
/// asks for a cell that is not under the open sky spawns nothing yet (#2268).
fn rain(
    content: &Content,
    def: &WeatherDef,
    wet: &Wet,
    time: f32,
    paint: impl Fn(Rgb) -> Rgb + Copy,
    out: &mut Vec<Particle>,
    leans: &mut Vec<f32>,
) {
    let lean = |e: &ParticleKind| match e.velocity {
        [x, y] if e.lean == Lean::Shear && y != 0.0 => x / y,
        _ => 0.0,
    };
    let kinds = content.particles();
    for &(p, ground) in &wet.cells {
        if out.len() >= MAX_PARTICLES {
            break;
        }
        let source = Source {
            origin: Vec2::new(p.x as f32, p.y as f32),
            down: Source::UPRIGHT,
            paint,
            tint: None,
        };
        let key = particles::cell_key(p.x, p.y);
        let here = ground.masks();
        for (i, field) in def.particles.iter().enumerate() {
            if !here.contains(field.spawn) {
                continue;
            }
            // Two fields on the same cells are kept apart too.
            let same = def.particles[..i].iter().filter(|f| f.spawn == field.spawn);
            let salt = salt(field.spawn) ^ ((same.count() as u64) << 8);
            let kind = kinds.kind(field.kind);
            particles::ambient(kind, key ^ salt, source.tinted(field.tint), time, out);
            leans.resize(out.len(), lean(kind));
        }
    }
    out.truncate(MAX_PARTICLES);
    leans.truncate(MAX_PARTICLES);
}

/// Puts this frame's rain on the free-glyph layer, below creatures.
pub(super) fn emit(
    game: &Tracked<Game>,
    grid: &MapGrid,
    visual: &VisualTime,
    effects: &Effects,
    settings: &Tracked<Settings>,
    light: &VisualLight,
    free: &mut FreeGlyphs,
    wet: &mut Wet,
    scratch: &mut (Vec<Particle>, Vec<f32>),
    watch: &mut Seen,
) {
    let run_changed = watch.changed(game.revision());
    if !effects.weather {
        return;
    }
    let view = game.world.perception();
    let Some(weather) = view.weather() else {
        return;
    };
    let def = view.content().climate().def(weather);
    if def.particles.is_empty() {
        return;
    }
    let size = UVec2::new(grid.console.cols(), grid.console.rows());
    let key = (grid.level_origin, size);
    if run_changed || wet.key != Some(key) {
        wet.key = Some(key);
        wet.update(&view, grid.level_origin, size);
        free.sky.size = wet.size;
        free.sky.open.clone_from(&wet.wet);
    }
    // The camera's slide moves the cells by fractions of a pixel from frame to frame.
    free.sky.origin = grid.to_screen(wet.origin.as_vec2());
    free.sky.cell = grid.cell;
    let (out, leans) = &mut *scratch;
    out.clear();
    leans.clear();
    let paint = |c: Rgb| settings.palette.apply(c, Role::Fg);
    rain(view.content(), def, wet, visual.seconds, paint, out, leans);
    // A lean in cells becomes a slant in pixels.
    let aspect = grid.cell.x / grid.cell.y.max(1.0);
    for (p, lean) in out.iter().zip(leans.iter()) {
        let at = Pos::new(
            (p.pos.x + 0.5).floor() as i32,
            (p.pos.y + 0.5).floor() as i32,
        );
        if !wet.is_wet(at) {
            continue;
        }
        free.push_under_sky(FreeGlyph {
            pos: grid.to_screen(p.pos),
            ch: p.ch,
            color: particle_color(p, at, light),
            scale: p.scale,
            slant: lean * aspect,
            turn: 0.0,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ascmearc_core::content::Content;
    use ascmearc_core::weather::Weather;
    use ascmearc_core::{Action, World};
    use std::sync::Arc;

    /// A walled garden under the sky: grass, a pond, a roofed porch (the player on it, by a lamp), a wall, and
    /// a tree; in high summer, so the pond is open water.
    fn garden() -> World {
        let mut files = ascmearc_assets::files();
        files.insert(
            "levels/garden.toml",
            "name = \"Garden\"\nkind = \"outdoor\"\nmap = '''\n\
             ##########\n#..~~..T.#\n#..~~....#\n#.....=@=#\n##########\n'''\n\
             [legend]\n\"@\" = { terrain = \"gazebo_floor\", light = \"lamp\", spawn = \"player\" }\n\
             \".\" = \"grass\"\n\"~\" = \"water\"\n\"T\" = \"tree\"\n\"=\" = \"gazebo_floor\"\n",
        );
        files.insert(
            "scenarios/garden.toml",
            "name = \"G\"\nstart_level = \"garden\"\nstart_time = \"12:00\"\n\
             start_date = [1444, 6, 11]\n",
        );
        let content = Content::load(&files).expect("test content loads");
        World::new(Arc::new(content), "garden", None).expect("scenario starts")
    }

    fn wet_cells(world: &World) -> Wet {
        let mut wet = Wet::default();
        wet.update(&world.perception(), IVec2::ZERO, UVec2::new(10, 5));
        wet
    }

    #[test]
    fn it_rains_on_visible_cells_under_the_sky_not_under_a_roof() {
        let world = garden();
        let wet = wet_cells(&world);
        let ground = |x, y| {
            wet.cells
                .iter()
                .find(|(p, _)| *p == Pos::new(x, y))
                .map(|(_, g)| *g)
        };
        assert_eq!(ground(1, 1), Some(Ground::Open), "grass");
        assert_eq!(ground(3, 1), Some(Ground::Water), "the pond");
        assert_eq!(ground(7, 1), Some(Ground::Other), "the tree");
        assert_eq!(ground(0, 0), Some(Ground::Other), "the wall");
        assert_eq!(ground(6, 3), None, "the porch is roofed");
        assert!(!wet.is_wet(Pos::new(6, 3)) && wet.is_wet(Pos::new(5, 3)));
        // The walls round the porch are under its roof, the ones further off are not.
        for p in [(5, 4), (7, 4), (9, 4), (9, 2)] {
            assert_eq!(
                ground(p.0, p.1),
                None,
                "the wall at {p:?} is under the porch"
            );
        }
        assert!(wet.is_wet(Pos::new(4, 4)) && wet.is_wet(Pos::new(9, 1)));
        assert!(!wet.is_wet(Pos::new(-1, 0)) && !wet.is_wet(Pos::new(3, 9)));
    }

    #[test]
    fn rain_falls_only_while_it_rains_and_heavier_rain_is_denser() {
        let mut world = garden();
        let content = world.content().clone();
        let count = |w: Weather, wet: &Wet| {
            let (mut out, mut leans) = (Vec::new(), Vec::new());
            for i in 0..50 {
                let def = content.climate().def(w);
                rain(
                    &content,
                    def,
                    wet,
                    i as f32 * 0.37,
                    |c| c,
                    &mut out,
                    &mut leans,
                );
                assert_eq!(out.len(), leans.len());
            }
            // Drops lean the way they fall (down and to the left); the rest stand upright.
            assert!(leans.iter().all(|l| *l <= 0.0));
            out
        };
        world.apply(&Action::SetWeather(Weather::Clear));
        let wet = wet_cells(&world);
        assert!(count(Weather::Clear, &wet).is_empty());
        assert!(count(Weather::Overcast, &wet).is_empty());
        let light = count(Weather::Rain, &wet);
        let heavy = count(Weather::HeavyRain, &wet);
        assert!(!light.is_empty() && heavy.len() > light.len() * 2);
        // Faint, and never glowing.
        assert!(heavy.iter().all(|p| p.color.alpha < 0.6 && !p.emissive));
        // Drops fall: their glyph is the drop's, and they move down and a little to the left.
        let drops = &content.climate().def(Weather::Rain).particles[0];
        let drops = content.particles().kind(drops.kind);
        assert_eq!(drops.id, "rain_drop");
        let mut a = Vec::new();
        let mut b = Vec::new();
        let source = Source {
            origin: Vec2::new(3.0, 3.0),
            down: Source::UPRIGHT,
            paint: |c| c,
            tint: None,
        };
        // Find a moment a drop is in flight, then look a little later.
        let t = (0..2000)
            .map(|i| i as f32 * 0.01)
            .find(|t| {
                a.clear();
                particles::ambient(drops, 9, source, *t, &mut a);
                !a.is_empty()
            })
            .expect("a drop falls");
        particles::ambient(drops, 9, source, t + 0.03, &mut b);
        if let (Some(p), Some(q)) = (a.first(), b.first())
            && p.ch == q.ch
        {
            assert!(q.pos.y > p.pos.y && q.pos.x < p.pos.x, "{p:?} then {q:?}");
        }
    }
}
