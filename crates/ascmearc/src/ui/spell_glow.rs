//! Spell glow from the perception snapshot (docs/dev/rendering.md "Spell glow"): which seen
//! actors are buffed or hexed (`data/looks/spell_glow.toml`), and where each stands this frame. Their
//! glyphs glow and glint in the colour of their first effect's school: the one sign on the map of
//! a buff or a hex. Drawn by the glow layer (`render/glow.rs`): the glyph's halo and glints.
//!
//! The snapshot only: the player's own statuses (`own_effects`) and a seen creature's that show
//! (`effects_of`, statuses with `seen`; every glowing status has it), in status order. No severity
//! and no time left: a glow says what the status bar and look mode say. An unseen actor does not
//! glow. The list is rebuilt when the game changes (a turn), the fades in and out
//! (`glow_fades.rs`) and the sliding positions every frame.

use super::glow_fades::{BUFFS, HEXES, Kinds, Tracks};
use super::motion::Motion;
use crate::client::watch::{Seen, Tracked};
use crate::game::Game;
use crate::looks::{Looks, school_index};
use crate::render::Rect;
use crate::render::atlas::{self, Font, GlyphAtlas};
use crate::render::color::LinearRgba;
use crate::render::glow::{GlowInstance, Glows};
use crate::render::grid::MapGrid;
use crate::render::post::emissive;
use crate::render::{Effects, VisualTime};
use crate::settings::{Role, Settings};
use ascmearc_core::Pos;
use ascmearc_core::content::School;
use ascmearc_core::world::{ActorId, ActorKind};
use glam::{Vec2, Vec4};

/// How emissive a glow's colour is with the `glow` switch on (`post::emissive`: × 1.1).
const GLOW_EMISSIVE: f32 = 0.1;

/// The school colours, palette-mapped, linear, by `School::ALL` position.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub(super) struct SchoolColors([Vec4; 8]);

/// The glowing actors of the current turn (who and where they stand), their glows' fades, and
/// whether the list is current (it is not after a frame with the spell glow off).
#[derive(Default)]
pub(super) struct Glowing {
    list: Vec<(ActorId, Pos)>,
    tracks: Tracks,
    current: bool,
}

pub(super) fn emit(
    game: &Tracked<Game>,
    looks: &Looks,
    grid: &MapGrid,
    motion: &Motion,
    visual: &VisualTime,
    effects: &Effects,
    settings: &Tracked<Settings>,
    keep: f32,
    (font, atlas): (&Font, &GlyphAtlas),
    out: &mut Glows,
    colors: &mut SchoolColors,
    circled: &mut Glowing,
    effects_changed: bool,
    watch: &mut [Seen; 2],
) {
    let settings_changed = watch[0].changed(settings.revision());
    let run_changed = watch[1].changed(game.revision());
    out.clip = grid.clip;
    out.cell_height = grid.cell.y;
    out.grid_origin = grid.origin;
    out.cell = grid.cell;
    out.glyph_px = atlas.px;
    out.time = visual.seconds;
    // The glints move with motion on (at the frozen moment under `--freeze-time`); the halo stays
    // with reduced effects (information, as the setting is: it only stills, the glints gone).
    out.motion = effects.motion;
    out.bloom = effects.glow;
    let view = game.world.perception();
    let content = view.content();
    if settings_changed || effects_changed || colors.0 == [Vec4::ZERO; 8] {
        let mut table = [Vec4::ONE; 8];
        // With the `glow` switch on the colour is a little emissive.
        let glow = if effects.glow { GLOW_EMISSIVE } else { 0.0 };
        for school in School::ALL {
            let c = settings
                .palette
                .apply(looks.spell_glow.color(school), Role::Fg);
            let linear = emissive(LinearRgba::from_srgb_u8(c.r, c.g, c.b), glow);
            table[school_index(school)] = Vec4::new(linear.red, linear.green, linear.blue, 1.0);
        }
        *colors = SchoolColors(table);
    }
    if !effects.spell_glow {
        circled.current = false;
        circled.tracks = Tracks::default();
        return;
    }
    let time = visual.seconds;
    let animate = effects.motion && !visual.frozen;
    if run_changed || !circled.current {
        circled.current = true;
        let Glowing { list, tracks, .. } = &mut *circled;
        list.clear();
        let mut seen = Vec::new();
        for actor in view.actors() {
            let statuses: Vec<_> = match actor.kind {
                ActorKind::Player => view.own_effects().collect(),
                _ => view.effects_of(actor.id).collect(),
            };
            // The school of its first buff and of its first hex, in status order.
            let mut kinds: Kinds = [None; 2];
            for def in statuses.into_iter().filter_map(|s| looks.spell_glow.of(s)) {
                let kind = if def.hex { HEXES } else { BUFFS };
                kinds[kind].get_or_insert(school_index(def.school) as u8);
            }
            // An actor whose glow has just gone keeps its place in the list while it fades.
            if kinds.iter().any(Option::is_some) || tracks.has(actor.id) {
                list.push((actor.id, actor.pos));
                seen.push((actor.id, kinds));
            }
        }
        tracks.update(time, &seen);
    }
    circled.tracks.settle(time, animate);
    for &(id, pos) in &circled.list {
        // One an effect still on its way moves or brings glows where it is drawn, if it is.
        let Some((_, stands)) = (motion.standing(&view, time)).find(|(a, _)| a.id == id) else {
            continue;
        };
        let shown = circled.tracks.shown(id, time, animate);
        if shown.iter().all(Option::is_none) {
            continue;
        }
        // The buffs' colour while they show, else the hexes'; as much as the more shown.
        let lit = shown.map(|k| k.filter(|k| k.fade > 0.0));
        let fade = lit.iter().flatten().fold(0.0, |f: f32, k| f.max(k.fade));
        let color = (lit[BUFFS].or(lit[HEXES]))
            .map_or(Vec4::ZERO, |k| colors.0[usize::from(k.school)].with_w(fade));
        let at = motion.actor_pos(id, stands, time);
        // Centred on the actor's glyph's ink, not its cell: a glyph sits on the baseline, its
        // ink above the cell's middle or below it (`@` reaches under the baseline).
        // The glyph drawn there glows and glints (the snapshot's glyph: what the player sees).
        let drawn = view.actor_at(pos).map(|a| a.glyph(content));
        let ink = ink(&font.0, atlas.px, drawn.unwrap_or('@'), grid.cell);
        out.push(GlowInstance {
            center: grid.to_screen(at) + ink.center(),
            color,
            own: false,
            keep,
            cell: grid.to_console(stands),
            glyph: drawn,
            seed: id.0,
        });
    }
}

/// Where the ink of `glyph` is in its cell, in pixels from the cell's top-left: its outline's
/// box as the atlas rasterises it at `px` (`atlas::ink_box`), the whole cell for a glyph with
/// no ink.
pub(super) fn ink(font: &fontdue::Font, px: f32, glyph: char, cell: Vec2) -> Rect {
    atlas::ink_box(font, px, glyph).unwrap_or(Rect::from_corners(Vec2::ZERO, cell))
}
