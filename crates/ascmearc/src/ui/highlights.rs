//! Painted highlights on shiny glyphs (#3419; docs/dev/rendering.md "Painted highlights"): a
//! few bright spots on the ink of every lit glyph whose thing shines, where its strokes catch
//! the light (`render/highlights.rs` finds them), the way a miniature painter paints
//! non-metallic metal. How shiny: an item's main material's `shine`, a terrain's, a creature
//! type's (or what it is seen wearing, if more); how a shine paints: `data/highlights.toml`.
//!
//! **Where the light comes from** at a cell, from the snapshot alone: each point light that
//! lights it, from where it stands, `light_height` cells over the floor; the sun or the moon
//! from the way its shadows fall; each weighed by what it gives the cell, and the spots face
//! the sum. The rest of a cell's light (a room's or a cave's even light) comes from no way: a
//! spot is only as bright as the lights' and the sky's share of the cell's light, so a field
//! in even light stays matte.
//!
//! **Drawn** as small round glyphs (`●`) on the free-glyph layer over the grid's glyphs and the
//! creatures, lit by their cell's light (so they flicker with it and are gone in the dark),
//! the thing's own colour with the highlight added (white tinted a little by that colour), so
//! never darker than the ink under it, glowing (bloom) when polished. Made every
//! frame and pushed only when they differ ([`FreeGlyphs::renew`]): a still scene's spots do not
//! cross again. A creature whose glyph moves by its animation (a bob) takes none: the spots
//! would not follow it.
//!
//! **Switches**: an effect, on with `glow` (so off with reduced effects); none at the lowest
//! graphics quality, one spot a glyph at medium, all of them at max.

use super::motion::Motion;
use crate::client::watch::{Seen, Tracked};
use crate::game::Game;
use crate::render::Effects;
use crate::render::anim::Curve;
use crate::render::atlas::{self, Font, GlyphAtlas};
use crate::render::color::LinearRgba;
use crate::render::free_glyph::{FreeGlyph, FreeGlyphs, Own};
use crate::render::grid::MapGrid;
use crate::render::highlights::{Painter, Spot};
use crate::render::light_sources::CREATURE_HEIGHT;
use crate::settings::{GraphicsQuality, Role, Settings};
use ascmearc_core::Pos;
use ascmearc_core::color::Rgb;
use ascmearc_core::content::{Content, Highlights};
use ascmearc_core::light::Light;
use ascmearc_core::object::Stack;
use ascmearc_core::perception::PerceptionView;
use glam::{Vec2, Vec3};
use std::collections::BTreeMap;

/// The glyph a spot is drawn with: a disc, shrunk to the spot's size.
const SPOT: char = '●';

/// The slots whose gear shows on a creature's body: what it wears, a shield.
const ARMOUR_SLOTS: [&str; 5] = ["head", "body", "hands", "feet", "off_hand"];

/// What the step keeps between frames.
#[derive(Default)]
pub(super) struct Memory {
    painter: Painter,
    own: Own,
    /// The light's direction from the sources at each cell they light (not normalised: its
    /// length is how much light comes that way), for the run's revision it was found at.
    lights: BTreeMap<Pos, (Vec3, f32)>,
    run: Seen,
}

impl Memory {
    /// Forgets the spots it pushed: the layer was another's meanwhile ([`Own::forget`]).
    pub(super) fn forget(&mut self) {
        self.own.forget();
    }
}

/// How shiny an item is: its main part's material's shine.
pub(super) fn stack_shine(content: &Content, stack: &Stack) -> f32 {
    (stack.parts(content).first()).map_or(0.0, |p| content.material(p.material).shine)
}

/// Pushes this frame's spots (over the grid's glyphs and the creatures; after `glyphs::emit`).
#[allow(clippy::too_many_arguments)]
pub(super) fn emit(
    game: &Tracked<Game>,
    grid: &MapGrid,
    motion: &Motion,
    seconds: f32,
    effects: &Effects,
    settings: &Tracked<Settings>,
    (font, atlas): (&Font, &GlyphAtlas),
    (memory, free): (&mut Memory, &mut FreeGlyphs),
) {
    let view = game.world.perception();
    let content = view.content();
    let h = content.highlights();
    let most = match settings.graphics_quality {
        GraphicsQuality::Low => 0,
        GraphicsQuality::Medium => 1,
        GraphicsQuality::Max => usize::MAX,
    };
    if !effects.glow || most == 0 || h.paint(1.0).is_none() || atlas.px <= 0.0 {
        free.renew(&mut memory.own);
        return;
    }
    if memory.run.changed(game.revision()) {
        memory.lights = directions(&view, h);
    }
    let palette = |c: Rgb| settings.palette.apply(c, Role::Fg);
    // What may take spots: the grid's shiny glyphs, then the creatures, each with where its
    // glyph is (level cells), its home cell, its glyph, colour, and shine.
    let mut things: Vec<(Vec2, Pos, char, Rgb, f32)> = (grid.shiny.iter())
        .map(|s| (cell_at(s.pos), s.pos, s.ch, s.fg, s.shine))
        .collect();
    for actor in view.actors() {
        let def = content.creature(actor.creature);
        let bobs = (def.anim.as_ref())
            .filter(|_| effects.glyph_animation)
            .and_then(|a| Curve::of(a, 0.0))
            .is_some();
        if bobs {
            continue;
        }
        let shape = (actor.shape).map_or(0.0, |s| content.material(s.material).shine);
        let worn = (view.gear(actor.id))
            .filter(|g| ARMOUR_SLOTS.contains(&content.slot(g.slot).id.as_str()))
            .map(|g| stack_shine(content, &g.stack))
            .fold(0.0, f32::max);
        // The player's own armour, which the player knows.
        let own = if actor.pos == view.viewer() {
            player_shine(&view)
        } else {
            0.0
        };
        let shine = def.shine.max(shape).max(worn).max(own);
        if shine > 0.0 {
            let at = motion.actor_pos(actor.id, actor.pos, seconds);
            things.push((
                at,
                actor.pos,
                actor.glyph(content),
                actor.fg(content),
                shine,
            ));
        }
    }
    // Nearest the player first, within the budget.
    let viewer = cell_at(view.viewer());
    things.sort_by(|a, b| {
        (a.0.distance_squared(viewer))
            .total_cmp(&b.0.distance_squared(viewer))
            .then(a.1.cmp(&b.1))
    });
    let scale = grid.cell / atlas.cell.as_vec2().max(Vec2::ONE);
    let disc = atlas::ink_box(&font.0, atlas.px, SPOT);
    let mut budget = h.budget as usize;
    for (at, home, ch, fg, shine) in things {
        if budget == 0 {
            break;
        }
        let Some(paint) = h.paint(shine) else {
            continue;
        };
        let lit = view.light(home).filter(|l| !l.darkvision);
        let bright = lit.map_or(0.0, |l| {
            f32::from(*l.rgb.iter().max().unwrap_or(&0)) / 255.0
        });
        // Even light (a room's, a cave's) comes from no way: only the share of the cell's
        // light that the lights and the sky give it paints.
        let Some(&(light, given)) = memory.lights.get(&home) else {
            continue;
        };
        let base = view.base_light(home).map_or(0.0, luma);
        let share = given / (given + base).max(1e-6);
        if bright < h.least_light || light.length_squared() < 1e-6 {
            continue;
        }
        let spots = memory.painter.spots(&font.0, atlas.px, h, ch, light, shine);
        let Some(disc) = disc else {
            break;
        };
        let size_px = paint.size.max(h.smallest) * grid.cell.y;
        let disc_px = (disc.max - disc.min).max_element().max(1.0);
        let spot_scale = size_px / disc_px;
        // The disc's ink centre from its cell's centre, in screen pixels at scale 1.
        let off = (disc.center() - atlas.cell.as_vec2() / 2.0) * scale;
        let own = linear(palette(fg));
        let white = 1.0 - h.tint;
        // The highlight adds to the ink's own colour (light reflected on top of what the
        // surface gives back), so a spot is never darker than the stroke it sits on.
        let colour = |strength: f32| {
            let k = paint.bright * strength * share;
            LinearRgba::new(
                own.red + (white + h.tint * own.red) * k,
                own.green + (white + h.tint * own.green) * k,
                own.blue + (white + h.tint * own.blue) * k,
                1.0,
            )
        };
        let polished = shine >= h.bloom_from;
        let glow = if polished { h.bloom } else { 0.0 };
        let corner = grid.to_screen(at);
        for &Spot { at: spot, strength } in spots.iter().take(most.min(budget)) {
            let centre = corner + spot * scale;
            let disc = |size: f32, colour: LinearRgba, glow: f32| {
                let pos = centre - grid.cell / 2.0 - off * size;
                let g = FreeGlyph {
                    scale: size,
                    glow: Some(glow),
                    ..FreeGlyph::upright(pos, SPOT, colour)
                };
                g.lit(at, cell_at(home), 0.0)
            };
            // A polished thing's glint: a faint halo round the spot, under it.
            if polished && h.halo > 0.0 {
                let mut faint = colour(strength);
                faint.alpha = h.halo_alpha;
                memory.own.push(disc(spot_scale * h.halo, faint, 0.0));
            }
            memory.own.push(disc(spot_scale, colour(strength), glow));
            budget -= 1;
        }
    }
    free.renew(&mut memory.own);
}

/// The top-left of cell `p`, in level cells.
fn cell_at(p: Pos) -> Vec2 {
    Vec2::new(p.x as f32, p.y as f32)
}

fn linear(c: Rgb) -> LinearRgba {
    LinearRgba::from_srgb_u8(c.r, c.g, c.b)
}

/// The shine of the armour the player wears.
fn player_shine(view: &PerceptionView<'_>) -> f32 {
    let content = view.content();
    let worn = view.equipment();
    (content.slot_ids())
        .filter(|(_, def)| ARMOUR_SLOTS.contains(&def.id.as_str()))
        .filter_map(|(slot, _)| view.inventory().get(worn.get(slot)?))
        .map(|stack| stack_shine(content, stack))
        .fold(0.0, f32::max)
}

/// How bright `light` is: its luma, ultraviolet added.
fn luma(light: Light) -> f32 {
    let [r, g, b, uv]: [u16; 4] = light.into();
    (f32::from(r) * 54.0 + f32::from(g) * 183.0 + f32::from(b) * 19.0) / 256.0 / 255.0
        + f32::from(uv) / 255.0
}

/// The light's direction from the sources at each cell they light (x right, y down, z up from
/// the floor), each source's unit direction weighed by what it gives the cell: a point light
/// from where it stands `light_height` over the floor, the sun or a moon along its shadows;
/// and how much light they give it together.
fn directions(view: &PerceptionView<'_>, h: &Highlights) -> BTreeMap<Pos, (Vec3, f32)> {
    let mut lights: BTreeMap<Pos, (Vec3, f32)> = BTreeMap::new();
    for source in view.light_sources() {
        let sky = || {
            let steps = source.emitter.shadow_steps(CREATURE_HEIGHT)?;
            let count = steps.len();
            let (dx, dy) = steps.last()?;
            // A shadow `count` cells long for a body `CREATURE_HEIGHT` tall: the light falls
            // the other way, as steeply.
            (count > 0).then(|| Vec3::new(-dx as f32, -dy as f32, f32::from(CREATURE_HEIGHT)))
        };
        let from = |p: Pos| match source.pos() {
            Some(at) => {
                let d = Vec2::new((at.x - p.x) as f32, (at.y - p.y) as f32);
                d.extend(h.light_height).normalize()
            }
            None => sky().map_or(Vec3::Z, Vec3::normalize),
        };
        for &(p, light) in &source.contributions {
            let (way, given) = lights.entry(p).or_default();
            *way += from(p) * luma(light);
            *given += luma(light);
        }
    }
    lights
}
