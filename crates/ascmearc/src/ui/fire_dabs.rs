//! The map fire's flames as glyph dabs (docs/dev/rendering.md "Fire transitions"): where
//! the burn mask (`fire_burn.rs`) has a place caught, small flame glyphs stand at their own
//! places in the cell, flickering and leaping a little, as the death scene draws its fire's
//! flames (`render/death/dabs.rs`), instead of a flame painted in the shader.
//!
//! Each dab reads the fire's field and clock as the mask's pixel at its place does: its moments
//! between the cells' middles, frayed by a noise fixed to the level, its cell's hold and
//! release. It comes in as its place catches, thins to `body` once its cell has caught all
//! over (the burning look shows), comes back before the release, and dies down over the
//! `settle` before its own burn-out; the embers are the mask's. `dabs` of them to a burning cell
//! (`data/looks/fire_look.toml`). Display only, from the field, which holds only cells in sight;
//! with `motion` off there is no field and so no dabs (the standing flames show instead);
//! `glow` off, they do not bloom; `flicker` off, they keep their glyph and place.

use super::fire_burn::{Fire, Flaming};
use super::flames;
use crate::looks::EffectLook;
use crate::looks::{FireLook, Looks};
use crate::render::free_glyph::{FreeGlyph, FreeGlyphs};
use crate::render::grid::MapGrid;
use crate::render::particles::gradient;
use crate::render::post::emissive;
use crate::render::title::noise::{draw, folds, hash, smooth};
use crate::render::{Effects, VisualTime};
use crate::settings::{Palette, Role};
use ascmearc_simulation::Pos;
use ascmearc_simulation::content::{Content, TerrainId};
use glam::{IVec2, Vec2};

/// Salts that keep the noises apart.
const DAB: u64 = 0x5f1a_3e00_0000_0001;
const CATCH: u64 = 0x5f1a_3e00_0000_0002;
const OUT: u64 = 0x5f1a_3e00_0000_0003;
const BEAT: u64 = 0x5f1a_3e00_0000_0004;

/// How far a flame's dab leaps above its place and sways either way, in its own heights and
/// widths; how far it is turned, radians either way.
const LEAP: f32 = 0.35;
const SWAY: f32 = 0.3;
const TURN: f32 = 0.25;

/// How much the fray's noise is stretched to reach its whole `fray` (as the mask's).
const STRETCH: f32 = 2.5;

/// Below this a dab is not drawn.
const FAINT: f32 = 0.02;

/// Pushes the flames' dabs of the burning cells in the fire's field this frame.
pub(super) fn emit(
    (content, looks): (&Content, &Looks),
    grid: &MapGrid,
    visual: &VisualTime,
    effects: &Effects,
    palette: Palette,
    fire: &Fire,
    free: &mut FreeGlyphs,
) {
    if !effects.motion {
        return;
    }
    let look = &looks.fire;
    // The glyphs, at most 16 (checked at load), without allocating each frame.
    let mut glyphs = ['^'; 16];
    let mut count = 0;
    for (slot, ch) in glyphs.iter_mut().zip(look.dab_glyphs.chars()) {
        *slot = ch;
        count += 1;
    }
    let glyphs = &glyphs[..count];
    // No dab of a cell burns past this (`Dabs::strength`'s burn-out: at most `apart` past the
    // cell's own, frayed by at most `fray`): such a cell, burnt out and cooling, is skipped.
    let past = f64::from(look.apart + look.fray);
    let size = IVec2::new(grid.console.cols() as i32, grid.console.rows() as i32);
    // The flames' effect of each burning terrain, as last looked up.
    let mut flames_of: Vec<(TerrainId, Option<&EffectLook>)> = Vec::new();
    let mut put = |g: FreeGlyph| free.push(g);
    for cell in fire.flaming() {
        let c = grid.to_console(cell.p);
        if c.cmplt(IVec2::ZERO).any() || c.cmpge(size).any() || fire.now() >= cell.out + past {
            continue;
        }
        let def = match flames_of.iter().find(|(t, _)| *t == cell.burning) {
            Some(&(_, def)) => def,
            None => {
                let def = (content.terrain(cell.burning).flames.as_deref())
                    .and_then(|id| looks.effect(id));
                flames_of.push((cell.burning, def));
                def
            }
        };
        let Some(def) = def else { continue };
        let dabs = Dabs {
            look,
            fire,
            def,
            glyphs,
            effects,
            palette,
            time: visual.seconds,
        };
        dabs.cell(&cell, grid, &mut put);
    }
}

/// What a cell's dabs are drawn with.
struct Dabs<'a> {
    look: &'a FireLook,
    fire: &'a Fire,
    def: &'a EffectLook,
    glyphs: &'a [char],
    effects: &'a Effects,
    palette: Palette,
    time: f32,
}

impl Dabs<'_> {
    /// The dabs of burning cell `cell` at the shown time.
    fn cell(&self, cell: &Flaming, grid: &MapGrid, put: &mut impl FnMut(FreeGlyph)) {
        let look = self.look;
        let at = IVec2::new(cell.p.x, cell.p.y);
        let whole = look.dabs.floor();
        let n = whole as u32 + u32::from(draw(hash(DAB, at), 0) < look.dabs - whole);
        for k in 0..n {
            let h = hash(
                DAB ^ u64::from(k + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15),
                at,
            );
            let q = at.as_vec2() + Vec2::new(draw(h, 1), draw(h, 2));
            let strength = self.strength(cell, q, h) * look.flame;
            if strength > FAINT {
                put(self.dab(grid, q, h, strength));
            }
        }
    }

    /// How strongly the dab with hash `h` at the place `q` (in cells) burns at the shown time,
    /// 0 to 1: as the mask's flame at a pixel there would (`burn_map`'s cover and its dying
    /// down), its moments read between the cells' middles and frayed.
    fn strength(&self, cell: &Flaming, q: Vec2, h: u32) -> f32 {
        let look = self.look;
        let fire = self.fire;
        let now = fire.now();
        let piece = q / look.grain;
        let fray = |salt: u64| {
            let n = folds(salt, piece, 3, None);
            f64::from(look.fray * ((2.0 * n - 1.0) * STRETCH).clamp(-1.0, 1.0))
        };
        // Its burn-out: a neighbour that is not fire burns out with the cell, and none is read
        // more than `apart` later than the cell's own (as the mask's `burn_out_at`).
        let latest = cell.out + f64::from(look.apart);
        let (catch, out) = between(q, |p| {
            let (catch, out, burns) = fire.texel(p);
            (catch, if burns { out.min(latest) } else { cell.out })
        });
        let catch = catch + fray(CATCH);
        let out = out + fray(OUT);
        if now < catch || now >= out {
            return 0.0;
        }
        let settle = f64::from(look.settle);
        let n = f64::from(draw(h, 3));
        let fade = |start: f64| {
            let half = (0.5 * settle).max(1e-3);
            smooth(((now - start - half * n) / half) as f32)
        };
        let cover = if now >= cell.release {
            1.0
        } else {
            let thinned = 1.0 + (look.body - 1.0) * fade(cell.hold);
            thinned.max(fade(cell.release - settle))
        };
        let dying = (1.0 - (out - now) / settle.max(1e-3)).clamp(0.0, 1.0) as f32;
        cover * (1.0 - dying)
    }

    /// The flame's glyph of the dab with hash `h` at the place `q`, burning at `strength`.
    fn dab(&self, grid: &MapGrid, q: Vec2, h: u32, strength: f32) -> FreeGlyph {
        let look = self.look;
        let beat = if self.effects.flicker {
            (self.time * look.dab_flicker + draw(h, 4) * 4.0) as i32
        } else {
            0
        };
        let b = hash(BEAT ^ u64::from(h), IVec2::new(beat, 0));
        let ch = self.glyphs[(b as usize) % self.glyphs.len()];
        let heat = (flames::HEAT + flames::FLICKER * (2.0 * draw(b, 1) - 1.0)).clamp(0.05, 1.0);
        let paint = |c| self.palette.apply(c, Role::Fg);
        let mut color = gradient(&self.def.colors, 1.0 - heat, paint);
        if self.effects.glow {
            color = emissive(color, self.def.glow * heat);
        }
        color.alpha = strength.min(1.0);
        let scale = look.dab_size * (0.8 + 0.4 * draw(b, 2)) * (0.6 + 0.4 * strength);
        let leap = LEAP * scale * draw(b, 3);
        let sway = SWAY * scale * (draw(b, 5) - 0.5);
        let middle = grid.to_screen(q + Vec2::new(sway, -leap));
        FreeGlyph {
            scale,
            turn: TURN * (2.0 * draw(b, 6) - 1.0),
            ..FreeGlyph::upright(middle - grid.cell / 2.0, ch, color)
        }
    }
}

/// The moments at the place `q` (in cells), read between the four nearest cells' middles as
/// the mask reads its texels, each cell's from `at`.
fn between(q: Vec2, at: impl Fn(Pos) -> (f64, f64)) -> (f64, f64) {
    let c = q - 0.5;
    let base = c.floor().as_ivec2();
    let f = c - c.floor();
    let v = |dx: i32, dy: i32| at(Pos::new(base.x + dx, base.y + dy));
    let lerp = |a: (f64, f64), b: (f64, f64), t: f32| {
        let t = f64::from(t);
        (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
    };
    let top = lerp(v(0, 0), v(1, 0), f.x);
    let bottom = lerp(v(0, 1), v(1, 1), f.x);
    lerp(top, bottom, f.y)
}

#[cfg(test)]
#[path = "fire_dabs_tests.rs"]
mod tests;
