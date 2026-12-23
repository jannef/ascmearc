//! The death scene (`[death]` in `assets/data/looks/title.toml`, docs/dev/rendering.md "The
//! death scene"): behind the death screen, the world where the run
//! ended drains of colour, turns to an old map on parchment, and burns away from its edges into
//! the title's night.
//!
//! `MapPresentation::present_death` shows the run as it is for `settle` seconds, then has the
//! host keep the picture of that frame (`Frame::keep`) and lets all of the run's drawing go. From
//! then on the title scene is drawn whole on the map's layers, and over it the host burns the
//! picture (`Frame::picture`): this module gives it the paper and the fire
//! (`render::death::Sheet`), and writes the embers' rows and the sheet's free glyphs over it.
//!
//! Everything is a function of the seconds since the death screen opened (from visual time 0
//! under `--freeze-time`), so a capture shows that moment. With `motion` off the picture is
//! taken at once and the scene stands still at `still`; `flicker` stills the flames;
//! `particles` drops the embers.

use crate::client::watch::{Revision, Seen, Tracked};
use crate::frontend::particles::EmitterRow;
use crate::frontend::{BurnField, Picture, PictureParams};
use crate::game::GameContent;
use crate::looks::DeathScene;
use crate::render::death::Sheet;
use crate::render::free_glyph::{FreeGlyph, FreeGlyphs};
use crate::render::grid::MapGrid;
use crate::render::particles::{Layer, Placer, key};
use crate::render::title::noise::{hash, unit};
use crate::render::{ConsoleLayout, Effects, VisualTime};
use crate::settings::Settings;
use glam::IVec2;

/// How often the glyphs and the embers are worked out again while they change, a second of
/// visual time.
const RATE: f32 = 20.0;

/// Salts that keep the embers' and the ash's streams apart from the title's.
const EMBERS: u64 = 0x6d1e_a5e5_0000_0000;
const ASH: u64 = 0x6d1e_a5e5_0001_0000;

/// What the scene remembers from frame to frame, of one death.
#[derive(Default)]
pub(super) struct Memory {
    /// The run that ended.
    run: Seen,
    /// The visual time the death screen opened at (0 under frozen time).
    start: f32,
    /// The sheet, from the frame whose picture is kept.
    pub sheet: Option<Sheet>,
    /// The picture's parameters, and whether its field was sent.
    params: PictureParams,
    sent: bool,
    /// What the glyphs and the embers were last worked out for, and they.
    drawn: Option<(u32, Effects, Revision, u32)>,
    embers: Vec<EmitterRow>,
    glyphs: Vec<FreeGlyph>,
    /// The scene stands still from here on (the burn over, or `motion` off): only the title
    /// scene under it moves.
    pub over: bool,
}

impl Memory {
    /// The seconds since the death screen opened over the run `made`, its clock started, and
    /// the last death forgotten, on the first call for it.
    pub(super) fn since(&mut self, made: Revision, visual: &VisualTime) -> f32 {
        if self.run.changed(made) {
            let run = std::mem::take(&mut self.run);
            let start = if visual.frozen { 0.0 } else { visual.seconds };
            *self = Self {
                run,
                start,
                ..Self::default()
            };
        }
        visual.seconds - self.start
    }

    /// The picture for the frame (`Frame::picture`), its field once, or when the host asks
    /// again (`resend`).
    pub(super) fn pack(&mut self, resend: bool) -> Option<Picture> {
        let sheet = self.sheet.as_ref()?;
        let send = !std::mem::replace(&mut self.sent, true) || resend;
        let size = sheet.size.as_uvec2().to_array();
        Some(Picture {
            params: self.params,
            field: send.then(|| BurnField::paper(size, sheet.field())),
        })
    }
}

/// Draws the scene `since` seconds after the death screen opened over the title scene, on `grid`
/// and in the free glyphs' first part: the picture's parameters every frame, and when their moment
/// passed or what they are drawn for changed, the embers' rows and the sheet's glyphs.
pub(super) fn draw(
    scene: &DeathScene,
    content: &Tracked<GameContent>,
    settings: &Settings,
    (effects, layout): (&Effects, &ConsoleLayout),
    since: f32,
    grid: &MapGrid,
    (free, particles): (&mut FreeGlyphs, &mut Layer),
    m: &mut Memory,
) {
    let Some(sheet) = &m.sheet else {
        return;
    };
    let end = sheet.burnt(scene);
    let at = |since: f32| {
        if effects.motion {
            since.min(end)
        } else {
            scene.still
        }
    };
    // At `RATE` moments a second, and the last one once all is night.
    let t = at((since * RATE).floor() / RATE);
    m.over = !effects.motion || t >= end;
    let texel = layout.window.as_vec2() / sheet.span;
    m.params = sheet.picture(scene, at(since), texel);
    let drawn = (layout.generation, *effects, content.revision(), t.to_bits());
    if m.drawn.replace(drawn) == Some(drawn) {
        // Between two moments the glyphs are the last ones, kept (they do not cross again).
        free.keep(&m.glyphs);
    } else {
        m.embers.clear();
        if effects.particles && effects.motion {
            let looks = &content.3;
            let placer = Placer {
                looks,
                palette: settings.palette,
            };
            // Embers rise while a cell burns, ash lifts off while it lies as ash.
            let (burning, burnt) = (sheet.burning, sheet.burning + sheet.charring);
            let streams = [
                (scene.embers, EMBERS, scene.embers_share, 0.0, burning),
                (scene.ash_flakes, ASH, scene.ash_share, burnt, scene.ash),
            ];
            for (kind, salt, share, after, lasting) in streams {
                let linger = looks.particles.kind(kind).life[1];
                for (i, caught, cell) in sheet.alight(t, after, lasting + linger) {
                    if unit(hash(salt, IVec2::new(i as i32, 0))) >= share {
                        continue;
                    }
                    let at = (cell.as_vec2() * texel - grid.origin) / grid.cell;
                    let mut row = placer.of_kind(kind, true, key(salt, i), at);
                    let from = m.start + caught + after;
                    row.span = [from, from + lasting];
                    m.embers.push(row);
                }
            }
        }
        // Without bloom nothing is brighter than white.
        let most = if effects.glow { f32::MAX } else { 1.0 };
        m.glyphs.clear();
        let sizes = (texel, layout.cell.as_vec2());
        sheet.marks(scene, (t, effects.flicker), most, sizes, &mut m.glyphs);
        m.glyphs.iter().for_each(|&glyph| free.push(glyph));
    }
    m.embers
        .iter()
        .for_each(|&row| particles.emitters.push(row));
}
