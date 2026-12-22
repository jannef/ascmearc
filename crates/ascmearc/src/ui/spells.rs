//! Spell effects on screen: each perceived spell event
//! ([`Event::Spell`]: a trap's fireball or lightning bolt, later spells) plays its effect from
//! `data/effects.toml` over the cells the event says the player saw, never more.
//!
//! - A **burst** (a fireball) flies from its origin to its center when they differ (its
//!   `projectile`, trailing its `flight` particles), then grows from its core to its edge, white-
//!   hot at the core and cooling outward (its colors, hottest first, and its glyphs by heat,
//!   flickering), burns, and cools from the edge in; embers fly at the impact and a faint smoke
//!   rises as it fades (its `impact` and `linger` particles).
//! - A **bolt** (a lightning bolt) draws out along its path and flashes `flashes` times: a jagged
//!   line of line glyphs that changes shape with every flash and flicker, forking now and then,
//!   then a dying afterglow. A **ray** (a bolt with a `head`: Ray of frost) is straight instead: an
//!   icicle whose head flies along the line, the shaft behind it fading over its `tail` seconds
//!   (its `impact` particles, rime, settle as the head passes each cell), striking once at the end.
//!   A jagged bolt with a `tail` (Magic missile) keeps its jagged line but fades the same way:
//!   each stretch over the `tail` seconds after its front passed it, no flash of the whole line.
//! - Both are light themselves (drawn unlit, glowing, on top of everything else on the map), light
//!   the scene ([`SpellLights`], visual only), and while they peak darken everything else
//!   (`darken`, with the `screen_fades` effect). Landing near the player they shake the view
//!   (`shake`, with the `screen_shake` effect and `view_motion`, off with "Reduce motion
//!   sickness"; [`Spells::shake`] moves the map camera by whole pixels).
//!
//! Everything is a function of [`VisualTime`] (`render::spells`). The effects of one turn play
//! one after another among its missiles (`moments::begins`). New input does not cut them short (they hold nothing back); a level change
//! does. With the `motion` effect off (or reduced effects) an effect is a brief still flash of its
//! cells: no travel, light, darkening, or shake. With frozen visual time (`--freeze-time T`)
//! the last turn began at visual time 0: a capture shows it `T` seconds in.

use super::afterimage;
use super::embers;
use super::gathering;
use super::moments;
use crate::client::watch::{Seen, Tracked};
use crate::frontend;
use crate::frontend::particles::{EMITTER_MARKED, EMITTER_UNDIMMED};
use crate::game::Game;
use crate::render::color::LinearRgba;
use crate::render::free_glyph::{FreeGlyph, FreeGlyphs};
use crate::render::grid::MapGrid;
use crate::render::lighting::{SpellLight, SpellLights};
use crate::render::particles::{Emitters, Placer, Row, gradient, key};
use crate::render::post::emissive;
use crate::render::rng::{Rng, cell_key};
use crate::render::spells::{
    self as model, JAG, Phase, Stroke, Timeline, bolt_strokes, bolt_trail, burst_distance,
    burst_heat, heat_glyph, ray_line, ray_share, ray_strokes, ray_tail, shake_amplitude,
    shake_offset, shape_slot, still_heat, strength,
};
use crate::render::{Effects, VisualTime};
use crate::settings::{Role, Settings};
use ascmearc_core::color::Rgb;
use ascmearc_core::content::{Content, EffectDef, FILL_GLYPH, LightId, ParticleTrigger, School};
use ascmearc_core::perception::CellView;
use ascmearc_core::{Event, Pos, SpellShape};
use glam::{Vec2, Vec3};

/// The pause between two effects of one turn, in seconds.
const GAP: f32 = 0.08;
/// Seed bit that keeps spell effects' randomness apart from other sources'.
const SPELL_KEY: u64 = 1 << 60;
/// How bright a bolt's forks are, relative to its line.
const FORK: f32 = 0.55;
/// Below this alpha a cooling cell's glyph is not drawn.
const FAINT: f32 = 0.02;
/// A burst's body is as opaque as its `fill` from this heat up, thinner below.
const FILL_FULL: f32 = 0.5;
/// A burst's body is drawn a little larger than its cell, so neighbors blend without seams.
const FILL_SCALE: f32 = 1.1;
/// How long a ray's thin point is behind its head, in cell widths on screen.
const TIP: f32 = 1.0;
/// How large a ray's head glyph is drawn: a glint at the point, not an arrowhead.
const HEAD_SCALE: f32 = 0.6;
/// How bright a bolt's still flash is (the `motion` effect off), as a strength.
const STILL_BOLT: f32 = 0.8;

fn cell(p: Pos) -> Vec2 {
    Vec2::new(p.x as f32, p.y as f32)
}

/// One perceived effect playing.
#[derive(Clone, Debug, PartialEq)]
struct Cast {
    /// Its effect: an index into [`Content::effects`].
    effect: usize,
    origin: Pos,
    shape: SpellShape,
    /// The cells the player saw it on, sorted.
    cells: Vec<Pos>,
    /// When it began, in visual time.
    start: f32,
    timeline: Timeline,
    /// Until when (after `start`) anything of it shows: its particles may outlive it.
    lasts: f32,
    key: u64,
    /// Whether it plays animated (the `motion` effect): else a still flash of its cells.
    animated: bool,
    /// Its shake where the player is: amplitude in logical pixels and duration.
    shake: Option<(f32, f32)>,
    /// The school a caster the player sees gathers mana in as it begins (`gathering.rs`).
    gather: Option<School>,
}

impl Cast {
    fn def<'a>(&self, content: &'a Content) -> &'a EffectDef {
        &content.effects()[self.effect]
    }

    fn shows(&self, p: Pos) -> bool {
        self.cells.binary_search(&p).is_ok()
    }

    /// Where a burst's projectile flies from and to (cell top-lefts, in level cells).
    fn flight(&self) -> Option<(Vec2, Vec2)> {
        let SpellShape::Burst { center, .. } = self.shape else {
            return None;
        };
        let (from, to) = (cell(self.origin), cell(center));
        let way = (to - from).normalize_or_zero();
        (way != Vec2::ZERO).then(|| (from + way * 0.5, to))
    }

    /// Where its projectile is `x` (0 to 1) through its travel.
    fn projectile_at(&self, x: f32) -> Option<Vec2> {
        self.flight()
            .map(|(from, to)| from.lerp(to, x.clamp(0.0, 1.0)))
    }
}

/// How far an effect travels before its impact, in cells: a burst's projectile from the edge of
/// its origin to its center, a bolt drawing out along its path.
fn travel_distance(origin: Pos, shape: &SpellShape) -> f32 {
    match shape {
        SpellShape::Burst { center, .. } if *center != origin => {
            (cell(*center) - cell(origin)).length() - 0.5
        }
        SpellShape::Burst { .. } => 0.0,
        SpellShape::Bolt { path } => path.len() as f32,
    }
}

/// The longest life of `def`'s particles of trigger `on`.
fn particle_life(content: &Content, def: &EffectDef, on: ParticleTrigger) -> f32 {
    (def.particles.iter())
        .filter(|e| e.on == on)
        .map(|e| content.particles().kind(e.kind).life[1])
        .fold(0.0, f32::max)
}

/// When the last turn's spell flashes ([`SeenLight::is_flash`] sources) shine at full on screen,
/// in visual time: from `on` (the first of the turn's effects striking) to `full` (the last of
/// them done striking); then each fades out over its light preset's `fade`.
///
/// [`SeenLight::is_flash`]: ascmearc_core::perception::SeenLight::is_flash
#[derive(Clone, Copy, Debug, PartialEq)]
struct FlashTiming {
    on: f32,
    full: f32,
}

/// The effects of the last perceived spell events, playing or just over.
#[derive(Debug, Default)]
pub struct Spells {
    casts: Vec<Cast>,
    /// The game's applied-action count whose outcome was read last.
    read: Option<u64>,
    /// When the snapshot's flashes struck on screen.
    flash: Option<FlashTiming>,
    /// The keys of the snapshot's flash sources when the last outcome was read.
    flash_keys: Vec<u64>,
    /// The snapshot's turn when the last outcome was read.
    flash_turn: u64,
}

impl Spells {
    /// Casts for the perceived spell `events` of one outcome shown from `now` ([`schedule`]);
    /// with frozen visual time, from visual time 0; without `motion`, still flashes. `viewer`
    /// decides how hard each shakes the view.
    fn start(
        &mut self,
        content: &Content,
        events: &[Event],
        now: f32,
        frozen: bool,
        motion: bool,
        viewer: Pos,
        key: u64,
    ) {
        let mut flash: Option<FlashTiming> = None;
        for (i, index, begins, timeline) in schedule(content, events, motion) {
            let Event::Spell {
                origin,
                shape,
                cells,
                ..
            } = &events[i]
            else {
                continue;
            };
            let def = &content.effects()[index];
            let start = if frozen { begins } else { now + begins };
            let mut sorted = cells.clone();
            sorted.sort();
            sorted.dedup();
            let near = (cells.iter())
                .map(|p| (p.dist2(viewer) as f32).sqrt())
                .fold(f32::MAX, f32::min);
            let shake = (def.shake)
                .map(|s| (shake_amplitude(&s, near), s.seconds))
                .filter(|(amplitude, _)| *amplitude > 0.0);
            let gather = gathering::school(&events[i]);
            let lasts = [
                gather.map_or(0.0, |_| gathering::life(content)),
                timeline.end() + (def.afterimage.filter(|_| motion)).map_or(0.0, |a| a.seconds),
                timeline.impact_start()
                    + def.grow
                    + particle_life(content, def, ParticleTrigger::Impact),
                timeline.linger_start() + particle_life(content, def, ParticleTrigger::Linger),
                timeline.impact_start() + def.darken.map_or(0.0, |d| d.seconds),
                timeline.impact_start() + shake.map_or(0.0, |s| s.1),
                timeline.impact_start() + def.ripple.map_or(0.0, |r| r.seconds),
                timeline.linger_start()
                    + (def.afterglow.filter(|_| motion)).map_or(0.0, |a| a.seconds),
            ]
            .into_iter()
            .fold(0.0, f32::max);
            if motion {
                // At its brightest from its start (a bolt) or its impact (a burst), as `darken`.
                let on = start
                    + match shape {
                        SpellShape::Bolt { .. } => 0.0,
                        SpellShape::Burst { .. } => timeline.impact_start(),
                    };
                let full = start + timeline.linger_start();
                flash = Some(flash.map_or(FlashTiming { on, full }, |f| FlashTiming {
                    on: f.on.min(on),
                    full: f.full.max(full),
                }));
            }
            self.casts.push(Cast {
                effect: index,
                origin: *origin,
                shape: shape.clone(),
                cells: sorted,
                start,
                timeline,
                lasts,
                key: SPELL_KEY | key.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ ((i as u64) << 40),
                animated: motion,
                shake,
                gather,
            });
        }
        if flash.is_some() {
            self.flash = flash;
        }
    }

    /// Times the snapshot's flashes (their `keys`, on `turn`) when the outcome just read timed
    /// none (`start` left `flash` at `None`; `before` is the timing it had): a flash with no
    /// effect of its own on screen (its spell unseen) strikes `at` when the flashes or the turn
    /// changed (flash keys are cells, so the same cells can flash on consecutive turns); one an
    /// action that took no time kept goes on fading as it was.
    fn time_unseen(&mut self, before: Option<FlashTiming>, keys: Vec<u64>, turn: u64, at: f32) {
        if self.flash.is_none() {
            self.flash = before;
            if keys != self.flash_keys || turn != self.flash_turn {
                self.flash = Some(FlashTiming { on: at, full: at });
            }
        }
        self.flash_keys = keys;
        self.flash_turn = turn;
    }

    /// The share of each of `presets`' flash light drawn at visual `time`: full while the turn's
    /// effects strike, then fading out over the preset's `fade` (`render::spells::flash_share`).
    /// Empty (every flash at full) before any timing.
    fn flash_shares(
        &self,
        content: &Content,
        time: f32,
        presets: impl IntoIterator<Item = LightId>,
    ) -> Vec<(LightId, f32)> {
        let Some(f) = self.flash else {
            return Vec::new();
        };
        let mut shares: Vec<_> = (presets.into_iter())
            .map(|p| {
                let fade = content.light(p).fade;
                (p, model::flash_share(time - f.on, f.full - f.on, fade))
            })
            .collect();
        shares.sort_by_key(|s| s.0);
        shares.dedup_by_key(|s| s.0);
        shares
    }

    /// The view's shake at visual `time`, in whole physical pixels (`scale` of them to a logical
    /// pixel): every playing effect that landed near the player, added up, at most the largest
    /// of them on each axis. It moves the whole view, so it is one of the effects that can cause
    /// motion sickness: none with `screen_shake` or `view_motion` off.
    pub fn shake(&self, effects: &Effects, time: f32, scale: f32) -> Vec2 {
        if !(effects.screen_shake && effects.view_motion) {
            return Vec2::ZERO;
        }
        let mut sum = Vec2::ZERO;
        let mut most = 0.0f32;
        for c in self.casts.iter().filter(|c| c.animated) {
            if let Some((amplitude, seconds)) = c.shake {
                let since = time - c.start - c.timeline.impact_start();
                sum += shake_offset(since, seconds, amplitude, c.key);
                most = most.max(amplitude);
            }
        }
        (sum.clamp(Vec2::splat(-most), Vec2::splat(most)) * scale).round()
    }

    /// The pressure rings of the blasts playing at visual `time` (their `ripple`), in
    /// framebuffer pixels on `grid` (`scale` physical pixels to a logical one): each from its
    /// burst's center out to `reach` cells past its edge over its `seconds` from the impact,
    /// pushing outward its `pixels` as it sets out and fading to none. Only animated effects
    /// (the `motion` switch) ripple; the caller asks only with `distortion` on.
    pub fn rings(
        &self,
        content: &Content,
        grid: &MapGrid,
        time: f32,
        scale: f32,
    ) -> Vec<frontend::Ring> {
        // A circle on a grid of tall cells: a cell's mean size is its unit.
        let unit = (grid.cell.x + grid.cell.y) * 0.5;
        let mut rings = Vec::new();
        for c in self.casts.iter().filter(|c| c.animated) {
            let (SpellShape::Burst { center, radius }, Some(ripple)) =
                (&c.shape, c.def(content).ripple)
            else {
                continue;
            };
            let x = (time - c.start - c.timeline.impact_start()) / ripple.seconds;
            if !(0.0..1.0).contains(&x) {
                continue;
            }
            // The burst's edge is half a cell past its radius.
            let reach = *radius as f32 + 0.5 + ripple.reach;
            rings.push(frontend::Ring {
                center: grid.to_screen(cell(*center) + 0.5).to_array(),
                radius: x * reach * unit,
                width: ripple.width * unit,
                strength: ripple.pixels * scale * (1.0 - x),
            });
        }
        rings
    }

    /// This frame's light of the playing effects and how much they darken the rest of the view
    /// (with `darken` on: the `screen_fades` effect), and of their embers (with `embers` on: the
    /// `glow` effect).
    fn lights(&self, content: &Content, time: f32, darken: bool, embers: bool) -> SpellLights {
        let mut out = SpellLights::default();
        for c in self.casts.iter().filter(|c| c.animated) {
            let def = c.def(content);
            let age = time - c.start;
            let phase = c.timeline.phase(age);
            if darken && let Some(d) = def.darken {
                // From the moment it is at its brightest: a bolt as it strikes, a burst as it
                // bursts (its projectile is dim).
                let from = match c.shape {
                    SpellShape::Bolt { .. } => 0.0,
                    SpellShape::Burst { .. } => c.timeline.impact_start(),
                };
                let since = age - from;
                out.dim = out
                    .dim
                    .max(d.amount * model::darken_curve(since, d.seconds));
            }
            if embers
                && let Some(a) = def.afterglow
                && let Some(color) = a.light
            {
                let since = age - c.timeline.linger_start();
                let k = embers::light_share(since, a.seconds);
                if k > 0.0 {
                    ember_lights(
                        c,
                        Vec3::from_array(color.map(f32::from)) / 255.0 * k,
                        &mut out,
                    );
                }
            }
            let Some(light) = def.light else {
                continue;
            };
            let k = strength(def, phase);
            if k <= 0.0 {
                continue;
            }
            let rgb = Vec3::from_array(light.color.map(f32::from)) / 255.0 * k;
            let mut add = |at: Vec2| {
                out.lights.push(SpellLight {
                    at: at + Vec2::splat(0.5),
                    rgb,
                    radius: light.radius,
                })
            };
            match (&c.shape, phase) {
                (SpellShape::Burst { .. }, Phase::Travel(x)) => {
                    if let Some(at) = c.projectile_at(x) {
                        add(at);
                    }
                }
                (SpellShape::Burst { center, .. }, _) => add(cell(*center)),
                (SpellShape::Bolt { path }, phase) if def.head.is_some() || def.tail > 0.0 => {
                    // A ray (or a trailing bolt): from its head (front) as it flies, then from
                    // where it struck.
                    if let Some(line) = ray_line(c.origin, path) {
                        let x = match phase {
                            Phase::Travel(x) => x,
                            _ => 1.0,
                        };
                        add(line.0.lerp(line.1, x) - 0.5);
                    }
                }
                (SpellShape::Bolt { path }, phase) => {
                    let shown = match phase {
                        Phase::Travel(x) => ((x * path.len() as f32).ceil() as usize).max(1),
                        _ => path.len(),
                    };
                    // Every other cell, and the last one drawn.
                    let lit = path[..shown.min(path.len())].iter().enumerate();
                    for (i, &p) in lit {
                        if i % 2 == 1 || i + 1 == shown {
                            add(cell(p));
                        }
                    }
                }
            }
        }
        out
    }
}

/// An outcome's perceived spell `events` as they play when the turn begins at visual time 0:
/// each one's event index, its effect's index in `data/effects.toml`, when it begins, and its
/// timeline (with `motion`; without it, still flashes).
/// The moments a spell's sounds are asked of (`audio/turn.rs`).
pub(super) fn schedule<'a>(
    content: &'a Content,
    events: &'a [Event],
    motion: bool,
) -> impl Iterator<Item = (usize, usize, f32, Timeline)> + 'a {
    (events
        .iter()
        .zip(moments::begins(content, events, motion))
        .enumerate())
    .filter_map(move |(i, (event, begins))| {
        let (index, timeline) = timeline(content, event, motion)?;
        Some((i, index, begins, timeline))
    })
}

/// The effect of `event`, if it is a spell's: its index in `data/effects.toml` and its timeline.
fn timeline(content: &Content, event: &Event, motion: bool) -> Option<(usize, Timeline)> {
    let Event::Spell {
        effect,
        origin,
        shape,
        ..
    } = event
    else {
        return None;
    };
    let index = content.effects().iter().position(|e| e.id == *effect)?;
    let timeline = if motion {
        Timeline::new(&content.effects()[index], travel_distance(*origin, shape))
    } else {
        Timeline::still()
    };
    Some((index, timeline))
}

/// How long what follows the spell `event` in its turn waits for it (`moments::begins`): until
/// it has struck. `None` if it is no spell.
pub(super) fn takes(content: &Content, event: &Event, motion: bool) -> Option<f32> {
    timeline(content, event, motion).map(|(_, t)| t.linger_start() + GAP)
}

/// When the last spell before `events[i]` that reached `at` strikes there (`motion` on), in
/// seconds after the turn began; `None` if none did.
pub(super) fn strikes(content: &Content, events: &[Event], i: usize, at: Pos) -> Option<f32> {
    let reached = |event: &Event| match event {
        // The walls a burst breaks are none of its `cells`.
        Event::Spell {
            shape: SpellShape::Burst { center, radius },
            ..
        } => center.chebyshev(at) <= *radius,
        Event::Spell { cells, .. } => cells.contains(&at),
        _ => false,
    };
    (schedule(content, &events[..i], true))
        .filter(|&(e, ..)| reached(&events[e]))
        .last()
        .map(|(_, _, begins, timeline)| begins + timeline.impact_start())
}

/// Reads the spell events of each new outcome (once, even one that took no turn: the dev
/// action), and drops effects that are over; a level change ends them all.
pub(super) fn track(
    game: &Tracked<Game>,
    visual: &VisualTime,
    effects: &Effects,
    spells: &mut Spells,
    watch: &mut [Seen; 2],
) {
    let new_run = watch[0].changed(game.made());
    let run_changed = watch[1].changed(game.revision());
    let now = visual.seconds;
    let over = |c: &Cast| now - c.start >= c.lasts;
    if spells.casts.iter().any(over) {
        spells.casts.retain(|c| !over(c));
    }
    if new_run {
        // A new run counts its actions from the start.
        *spells = Spells::default();
    }
    if !run_changed || spells.read.replace(game.applied) == Some(game.applied) {
        return;
    }
    let events = &game.last_outcome.events;
    if events
        .iter()
        .any(|e| matches!(e, Event::LevelChanged { .. }))
    {
        spells.casts.clear();
    }
    let content = game.world.content();
    let view = game.world.perception();
    let (frozen, motion) = (visual.frozen, effects.motion);
    // `start` times the flashes when the outcome has a spell on screen (left `None` otherwise).
    let before = spells.flash.take();
    spells.start(
        content,
        events,
        now,
        frozen,
        motion,
        view.viewer(),
        game.applied,
    );
    // An unseen flash strikes now (at visual time 0 when frozen, as effects do).
    let keys: Vec<u64> = (view.light_sources().iter())
        .filter(|s| s.is_flash())
        .map(|s| s.key)
        .collect();
    let at = if frozen { 0.0 } else { now };
    spells.time_unseen(before, keys, view.turn(), at);
}

/// This frame's light of the playing effects and their darkening, for the visual lighting.
pub(super) fn lights(
    game: &Tracked<Game>,
    visual: &VisualTime,
    effects: &Effects,
    spells: &Spells,
    out: &mut SpellLights,
) {
    let content = game.world.content();
    let mut now = spells.lights(content, visual.seconds, effects.screen_fades, effects.glow);
    // With the `motion` effect off a flash does not fade: it is the rules' light, on until the
    // player acts.
    if effects.motion {
        let view = game.world.perception();
        let flashes = (view.light_sources().iter())
            .filter(|s| s.is_flash())
            .filter_map(|s| s.preset());
        now.flash = spells.flash_shares(content, visual.seconds, flashes);
    }
    if *out != now {
        *out = now;
    }
}

/// Draws the playing effects on top of everything else on the map: their glyphs, light
/// themselves; and places their particles' emitters (the layer under those glyphs: embers fly
/// out from behind them). `marks` gets the cells the effects were seen over: their particles
/// show there too.
pub(super) fn emit(
    game: &Tracked<Game>,
    grid: &MapGrid,
    visual: &VisualTime,
    effects: &Effects,
    settings: &Tracked<Settings>,
    spells: &Spells,
    free: &mut FreeGlyphs,
    placer: Placer,
    out: &mut Emitters,
    marks: &mut Vec<Pos>,
) {
    if spells.casts.is_empty() {
        return;
    }
    let view = game.world.perception();
    let content = view.content();
    let time = visual.seconds;
    let paint = |c: Rgb| settings.palette.apply(c, Role::Fg);
    let aspect = if grid.cell.x > 0.0 {
        grid.cell.y / grid.cell.x
    } else {
        2.0
    };
    for c in &spells.casts {
        let def = c.def(content);
        let age = time - c.start;
        let glow = |color: LinearRgba, amount: f32| {
            if effects.glow {
                emissive(color, def.glow * amount)
            } else {
                color
            }
        };
        let mut put = |at: Vec2, ch: char, color: LinearRgba, scale: f32, turn: f32| {
            free.push(FreeGlyph {
                scale,
                turn,
                ..FreeGlyph::upright(grid.to_screen(at), ch, color)
            });
        };
        marks.extend(&c.cells);
        if effects.particles {
            emitters(placer, c, def, aspect, out);
            if let Some(school) = c.gather {
                gathering::emit(&view, placer, (school, c.origin), c.start, c.key, out);
            }
        }
        // The embers it leaves, under its cooling flames (`embers.rs`).
        if effects.glow
            && c.animated
            && let Some(a) = &def.afterglow
        {
            let since = age - c.timeline.linger_start();
            embers::draw(&mut put, &view, &c.cells, c.key, since, a, def.glow, paint);
        }
        let phase = c.timeline.phase(age);
        let glyphs_of: Vec<char> = def.glyphs.chars().collect();
        match (&c.shape, c.animated) {
            (SpellShape::Burst { center, radius }, true) => {
                if let Phase::Travel(x) = phase
                    && let (Some(at), Some(ch)) = (c.projectile_at(x), def.projectile)
                {
                    let home = Pos::new((at.x + 0.5).floor() as i32, (at.y + 0.5).floor() as i32);
                    if view.is_visible(home) || c.shows(home) {
                        let color = gradient(&def.colors, 0.15, paint);
                        put(at, ch, glow(color, 1.0), 1.0, 0.0);
                    }
                }
                let slot = shape_slot(age, def.flicker);
                for &p in &c.cells {
                    let d = burst_distance(p.x - center.x, p.y - center.y, aspect);
                    let mut rng = Rng::new(c.key ^ cell_key(p.x, p.y), slot);
                    let Some(heat) = burst_heat(d, *radius, def.grow, phase, rng.signed()) else {
                        continue;
                    };
                    let alpha = (heat / 0.12).min(1.0);
                    if alpha < FAINT {
                        continue;
                    }
                    burst_cell(&mut put, p, heat, alpha, def, &glyphs_of, &glow, paint);
                }
            }
            (SpellShape::Bolt { path }, true) if def.head.is_some() => {
                ray(
                    &mut put, c, def, path, age, aspect, &glyphs_of, &glow, paint,
                );
            }
            (SpellShape::Bolt { path }, true) => {
                // Gone: the trace of its last shape in the eye (`afterimage.rs`).
                if phase == Phase::Done
                    && effects.screen_fades
                    && let Some(a) = &def.afterimage
                {
                    let since = age - c.timeline.end();
                    let strokes = trace(c, def, path, aspect);
                    // Painted as a shade, not a glyph: High contrast lifts a dark foreground
                    // colour, which would light the dark cells the bolt crossed.
                    let shade = |c: Rgb| settings.palette.apply(c, Role::Bg);
                    afterimage::draw(&mut put, &strokes, glyphs_of[0], since, a, aspect, shade);
                }
                let k = strength(def, phase);
                if k <= 0.0 {
                    continue;
                }
                let shown = match phase {
                    Phase::Travel(x) => ((x * path.len() as f32).ceil() as usize).max(1),
                    _ => path.len(),
                };
                let slot = shape_slot(age, def.flicker);
                let open = |q: Pos| {
                    c.shows(q)
                        || matches!(view.cell(q), CellView::Visible(t)
                            if content.terrain(t).transparent)
                };
                let branches = if matches!(phase, Phase::Impact(_)) {
                    def.branches
                } else {
                    0.0
                };
                let strokes =
                    bolt_strokes(c.origin, path, aspect, JAG, branches, c.key, slot, open);
                // With a `tail` its trail fades behind its front, as a ray's does, and does not
                // flash again.
                let fade = linger_fade(phase);
                let travel = c.timeline.travel;
                for s in strokes {
                    if s.index < shown && (s.fork || c.shows(path[s.index])) {
                        let ch = match (s.fork, glyphs_of.last()) {
                            (true, Some(&fork)) => fork,
                            _ => glyphs_of[0],
                        };
                        let k = if def.tail > 0.0 {
                            bolt_trail(age, s.index, path.len(), travel, def.tail) * fade
                        } else {
                            k
                        };
                        if k <= FAINT {
                            continue;
                        }
                        let k = if s.fork { k * FORK } else { k };
                        bolt_stroke(&mut put, s, ch, k, def, &glow, paint, aspect);
                    }
                }
            }
            (shape, false) => {
                // Still: a brief flash of its cells, no motion.
                if !matches!(phase, Phase::Impact(_)) {
                    continue;
                }
                match shape {
                    SpellShape::Burst { center, radius } => {
                        for &p in &c.cells {
                            let d = burst_distance(p.x - center.x, p.y - center.y, aspect);
                            let heat = still_heat(d, *radius);
                            burst_cell(&mut put, p, heat, 1.0, def, &glyphs_of, &glow, paint);
                        }
                    }
                    SpellShape::Bolt { path } => {
                        let never = |_: Pos| false;
                        let strokes = if def.head.is_some() {
                            ray_strokes(c.origin, path, aspect)
                        } else {
                            bolt_strokes(c.origin, path, aspect, 0.0, 0.0, c.key, 0, never)
                        };
                        let (ch, k) = (glyphs_of[0], STILL_BOLT);
                        for s in strokes {
                            if c.shows(path[s.index]) {
                                bolt_stroke(&mut put, s, ch, k, def, &glow, paint, aspect);
                            }
                        }
                        // A ray's head where it struck.
                        if let (Some(head), Some(line)) = (def.head, ray_line(c.origin, path))
                            && path.last().is_some_and(|&p| c.shows(p))
                        {
                            ray_head(&mut put, head, line, 1.0, k, def, &glow, paint, aspect);
                        }
                    }
                }
            }
        }
    }
}

/// Adds the light of cast `c`'s embers, `rgb` now: over a burst's radius from its center, along a
/// bolt every other cell it was seen on, one cell each.
fn ember_lights(c: &Cast, rgb: Vec3, out: &mut SpellLights) {
    let mut add = |at: Pos, radius: i32| {
        out.lights.push(SpellLight {
            at: cell(at) + Vec2::splat(0.5),
            rgb,
            radius,
        })
    };
    match &c.shape {
        SpellShape::Burst { center, radius } => add(*center, (*radius).max(1)),
        SpellShape::Bolt { path } => {
            for &p in path.iter().step_by(2).filter(|&&p| c.shows(p)) {
                add(p, 1);
            }
        }
    }
}

/// Draws one cell of a burst at `heat` (1 white-hot, toward 0 as it cools) and opacity `alpha`:
/// its glowing body (`fill`, a shade cooler and thinner toward the edge), then its glyph by heat.
pub(super) fn burst_cell(
    put: &mut impl FnMut(Vec2, char, LinearRgba, f32, f32),
    p: Pos,
    heat: f32,
    alpha: f32,
    def: &EffectDef,
    glyphs: &[char],
    glow: &impl Fn(LinearRgba, f32) -> LinearRgba,
    paint: impl Fn(Rgb) -> Rgb + Copy,
) {
    if def.fill > 0.0 {
        let mut body = glow(gradient(&def.colors, 1.25 - heat, paint), heat * 0.5);
        body.alpha = alpha * def.fill * (heat / FILL_FULL).min(1.0);
        put(cell(p), FILL_GLYPH, body, FILL_SCALE, 0.0);
    }
    let mut color = glow(gradient(&def.colors, 1.0 - heat, paint), heat);
    color.alpha = alpha;
    put(
        cell(p),
        glyphs[heat_glyph(heat, glyphs.len())],
        color,
        1.0,
        0.0,
    );
}

/// Draws one stroke of a bolt at strength `k` with line glyph `ch` (its line's, or its forks'),
/// turned along it and stretched to its length, white at its brightest, through blue to violet
/// as it dims. Cells are `aspect` times taller than wide.
fn bolt_stroke(
    put: &mut impl FnMut(Vec2, char, LinearRgba, f32, f32),
    s: Stroke,
    ch: char,
    k: f32,
    def: &EffectDef,
    glow: &impl Fn(LinearRgba, f32) -> LinearRgba,
    paint: impl Fn(Rgb) -> Rgb,
    aspect: f32,
) {
    let mut color = glow(gradient(&def.colors, 1.0 - k, paint), k);
    color.alpha = (k / 0.1).min(1.0);
    // In cell widths on screen: a glyph is one cell width across at scale 1.
    let run = (s.to - s.from) * Vec2::new(1.0, aspect);
    let mid = (s.from + s.to) * 0.5;
    put(mid - 0.5, ch, color, run.length(), run.y.atan2(run.x));
}

/// Draws ray `c` (a bolt with a `head`, effect `def`) along `path` `age` seconds after it began:
/// its straight shaft from the caster to its head, each stretch fading over the `tail` seconds
/// after the head passed it (in its line glyph, then its tail's as it dims, and thin at its
/// point), and the head (small: a glint),
/// flying along the line, then striking at its end and dying down with the impact's flash.
fn ray(
    put: &mut impl FnMut(Vec2, char, LinearRgba, f32, f32),
    c: &Cast,
    def: &EffectDef,
    path: &[Pos],
    age: f32,
    aspect: f32,
    glyphs: &[char],
    glow: &impl Fn(LinearRgba, f32) -> LinearRgba,
    paint: impl Fn(Rgb) -> Rgb + Copy,
) {
    let (Some(head), Some(line)) = (def.head, ray_line(c.origin, path)) else {
        return;
    };
    let phase = c.timeline.phase(age);
    let x = match phase {
        Phase::Before | Phase::Done => return,
        Phase::Travel(x) => x,
        _ => 1.0,
    };
    let fade = linger_fade(phase);
    let tip = line.0.lerp(line.1, x);
    let span = ((line.1 - line.0) * Vec2::new(1.0, aspect)).length();
    for s in ray_strokes(c.origin, path, aspect) {
        let from = ray_share(line, s.from);
        if from >= x || !c.shows(path[s.index]) {
            continue;
        }
        let to = ray_share(line, s.to);
        // Up to the head, and how long ago the head passed its end.
        let (end, since) = if to <= x {
            (s.to, age - to * c.timeline.travel)
        } else {
            (tip, 0.0)
        };
        let k = ray_tail(since, def.tail) * fade;
        if k <= FAINT {
            continue;
        }
        // Thin at its point and in its dimming tail, solid between.
        let point = (x - to) * span < TIP;
        let ch = if k >= 0.5 && !point {
            glyphs[0]
        } else {
            glyphs[glyphs.len() - 1]
        };
        let s = Stroke { to: end, ..s };
        bolt_stroke(put, s, ch, k, def, glow, paint, aspect);
    }
    let home = Pos::new(tip.x.floor() as i32, tip.y.floor() as i32);
    let k = strength(def, phase);
    if c.shows(home) && k > FAINT {
        ray_head(put, head, line, x, k, def, glow, paint, aspect);
    }
}

/// The strokes of jagged bolt `c` (effect `def`) along `path` in its last shape, as it was drawn
/// last (its linger has no forks), on the cells the player saw it on: what its afterimage traces.
fn trace(c: &Cast, def: &EffectDef, path: &[Pos], aspect: f32) -> Vec<Stroke> {
    let last = shape_slot(c.timeline.end() - 1e-3, def.flicker);
    let never = |_: Pos| false;
    let strokes = bolt_strokes(c.origin, path, aspect, JAG, 0.0, c.key, last, never);
    (strokes.into_iter())
        .filter(|s| c.shows(path[s.index]))
        .collect()
}

/// How much of a fading line (a ray's, a trailing bolt's) is left at `phase`: whatever is left
/// of it is gone by the end of the linger.
fn linger_fade(phase: Phase) -> f32 {
    match phase {
        Phase::Linger(l) => 1.0 - l,
        _ => 1.0,
    }
}

/// Draws a ray's `head` glyph `x` (0 to 1) along its `line` at strength `k`, turned along it.
fn ray_head(
    put: &mut impl FnMut(Vec2, char, LinearRgba, f32, f32),
    head: char,
    line: (Vec2, Vec2),
    x: f32,
    k: f32,
    def: &EffectDef,
    glow: &impl Fn(LinearRgba, f32) -> LinearRgba,
    paint: impl Fn(Rgb) -> Rgb,
    aspect: f32,
) {
    let mut color = glow(gradient(&def.colors, 1.0 - k, paint), k);
    color.alpha = (k / 0.1).min(1.0);
    let run = (line.1 - line.0) * Vec2::new(1.0, aspect);
    let at = line.0.lerp(line.1, x);
    put(at - 0.5, head, color, HEAD_SCALE, run.y.atan2(run.x));
}

/// The particle emitters of cast `c` (effect `def`): its projectile's `flight` trail, an
/// `impact` burst from each cell at the moment the effect reaches it, a `linger` burst from
/// each cell as it starts to fade. Cells are `aspect` times taller than wide. A spell's
/// particles are not darkened by its own darkening, and show over the cells it was seen over.
fn emitters(placer: Placer, c: &Cast, def: &EffectDef, aspect: f32, out: &mut Emitters) {
    let own = EMITTER_MARKED | EMITTER_UNDIMMED;
    let edge = match c.shape {
        SpellShape::Burst { radius, .. } => radius.max(0) as f32 + 0.5,
        SpellShape::Bolt { .. } => 1.0,
    };
    let center = match c.shape {
        SpellShape::Burst { center, .. } => Some(center),
        SpellShape::Bolt { .. } => None,
    };
    // A ray's head reaches each cell in turn.
    let ray = match &c.shape {
        SpellShape::Bolt { path } if def.head.is_some() => ray_line(c.origin, path),
        _ => None,
    };
    for (n, e) in def.particles.iter().enumerate() {
        let seed = c.key ^ ((n as u64) << 32);
        match e.on {
            ParticleTrigger::Flight if c.animated => {
                // The projectile flies evenly from the edge of its origin to its centre.
                if let Some((from, to)) = c.flight().filter(|_| c.timeline.travel > 0.0) {
                    let span = (c.start, c.start + c.timeline.travel);
                    let row = placer.row(e, key(seed, 0), from);
                    out.push(row.trail(to, span, 0.0).with(own));
                }
            }
            ParticleTrigger::Impact | ParticleTrigger::Linger => {
                for &p in &c.cells {
                    // A burst reaches its cells as it grows; a ray's head as it passes them; a
                    // bolt strikes them all at once.
                    let passes = |line| ray_share(line, cell(p) + 0.5) * c.timeline.travel;
                    let reach = center.map_or(0.0, |o| {
                        let d = burst_distance(p.x - o.x, p.y - o.y, aspect);
                        def.grow * (d / edge).min(1.0)
                    });
                    let at = match e.on {
                        ParticleTrigger::Impact if c.animated => {
                            ray.map_or(c.timeline.impact_start() + reach, passes)
                        }
                        ParticleTrigger::Impact => 0.0,
                        _ => c.timeline.linger_start(),
                    };
                    let row = placer.row(e, key(seed ^ cell_key(p.x, p.y), 0), cell(p));
                    out.push(row.burst(c.start + at).with(own));
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ascmearc_core::World;

    fn arena() -> World {
        let content = crate::test_support::CONTENT.clone();
        World::new(content, "arena", None).expect("arena")
    }

    fn cast_of(world: &mut World, action: &str, now: f32, frozen: bool, motion: bool) -> Spells {
        let out = world.apply(&action.parse().expect("parses"));
        let mut spells = Spells::default();
        let viewer = world.perception().viewer();
        spells.start(world.content(), &out.events, now, frozen, motion, viewer, 1);
        spells
    }

    /// A fireball's pressure ring sets out from its center at the impact, at its `pixels`, and
    /// passes outward to its reach past the burst's edge, fading, then is gone; a still flash
    /// (`motion` off) and a burst without a `ripple` make none.
    #[test]
    fn a_blast_sends_a_fading_ring_outward() {
        let mut world = arena();
        let player = world.player_pos();
        let content = world.content().clone();
        let ripple = (content.effect("fireball").and_then(|f| f.ripple)).expect("it ripples");
        let at = format!("effect:fireball@{},{}", player.x + 3, player.y);
        let spells = cast_of(&mut world, &at, 0.0, true, true);
        let grid = MapGrid {
            cell: Vec2::new(10.0, 20.0),
            ..Default::default()
        };
        let impact = spells.casts[0].start + spells.casts[0].timeline.impact_start();
        let center = grid.to_screen(cell(Pos::new(player.x + 3, player.y)) + 0.5);
        let first = spells.rings(&content, &grid, impact, 2.0);
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].center, center.to_array());
        assert_eq!(
            (first[0].radius, first[0].strength),
            (0.0, ripple.pixels * 2.0)
        );
        assert_eq!(first[0].width, ripple.width * 15.0);
        let mid = spells.rings(&content, &grid, impact + ripple.seconds * 0.5, 1.0)[0];
        // Halfway out: half its reach (2 cells, the edge half a cell on, then `reach`), at half
        // its push.
        let reach = (2.5 + ripple.reach) * 15.0;
        assert!((mid.radius - reach * 0.5).abs() < 1e-3, "{}", mid.radius);
        assert!((mid.strength - ripple.pixels * 0.5).abs() < 1e-5);
        assert!(spells.rings(&content, &grid, impact - 0.01, 1.0).is_empty());
        assert!((spells.rings(&content, &grid, impact + ripple.seconds, 1.0)).is_empty());
        let still = cast_of(&mut world, &at, 0.0, true, false);
        assert!(still.rings(&content, &grid, 0.05, 1.0).is_empty());
        let blight = format!("effect:blight@{},{}", player.x + 3, player.y);
        let quiet = cast_of(&mut world, &blight, 0.0, true, true);
        let impact = quiet.casts[0].timeline.impact_start();
        assert!(quiet.rings(&content, &grid, impact + 0.05, 1.0).is_empty());
    }

    #[test]
    fn a_fireball_at_the_feet_shakes_and_darkens_a_far_one_only_darkens() {
        let mut world = arena();
        let player = world.player_pos();
        let content = world.content().clone();
        let fireball = content.effect("fireball").expect("fireball").clone();
        let near = format!("effect:fireball@{},{}", player.x, player.y);
        let spells = cast_of(&mut world, &near, 10.0, false, true);
        let c = &spells.casts[0];
        assert_eq!(
            (c.start, c.timeline.travel),
            (10.0, 0.0),
            "struck where it began"
        );
        let (amplitude, _) = c.shake.expect("it shakes the view");
        assert_eq!(amplitude, fireball.shake.expect("shake").pixels);
        let shaken = |effects: &Effects| {
            (0..30).any(|i| spells.shake(effects, 10.0 + i as f32 * 0.01, 1.0) != Vec2::ZERO)
        };
        assert!(shaken(&Effects::ALL_ON));
        // It moves the whole view: off with its own switch and with Reduce motion sickness.
        for off in [
            Effects {
                screen_shake: false,
                ..Effects::ALL_ON
            },
            Effects {
                view_motion: false,
                ..Effects::ALL_ON
            },
        ] {
            assert!(!shaken(&off));
        }
        let all_on = Effects::ALL_ON;
        assert_eq!(spells.shake(&all_on, 20.0, 1.0), Vec2::ZERO, "and stops");
        let peak = spells.lights(&content, 10.1, true, true);
        assert!(peak.dim > 0.5 && !peak.lights.is_empty());
        assert_eq!(
            spells.lights(&content, 10.1, false, true).dim,
            0.0,
            "screen fades off"
        );
        let after = spells.lights(&content, 10.0 + c.lasts, true, true);
        assert_eq!((after.dim, after.lights.len()), (0.0, 0));

        // Across the pit: lit and darkening, no shake.
        let far = cast_of(&mut world, "effect:fireball@40,10", 0.0, false, true);
        assert_eq!(far.casts[0].shake, None);
    }

    #[test]
    fn a_lightning_bolt_leaves_a_trace_of_its_last_shape() {
        let mut world = arena();
        let spells = cast_of(
            &mut world,
            "effect:lightning_bolt@21,17>40,17",
            0.0,
            false,
            true,
        );
        let content = world.content().clone();
        let c = &spells.casts[0];
        let def = c.def(&content);
        let a = def.afterimage.expect("lightning leaves an afterimage");
        assert!(
            c.lasts >= c.timeline.end() + a.seconds,
            "kept until it fades"
        );
        let SpellShape::Bolt { path } = &c.shape else {
            panic!("a bolt");
        };
        // The last shape the bolt was drawn in, along the cells seen.
        let strokes = trace(c, def, path, 2.0);
        assert!(!strokes.is_empty() && strokes.iter().all(|s| !s.fork));
        let last = shape_slot(c.timeline.end() - 1e-3, def.flicker);
        let drawn = bolt_strokes(c.origin, path, 2.0, JAG, 0.0, c.key, last, |_| false);
        assert!(strokes.iter().all(|s| drawn.contains(s)));
        // Without motion an effect is a still flash and leaves none to keep.
        let still = cast_of(
            &mut world,
            "effect:lightning_bolt@21,17>40,17",
            0.0,
            false,
            false,
        );
        assert!(still.casts[0].lasts < c.timeline.end() + a.seconds);
    }

    #[test]
    fn a_fireball_leaves_embers_that_light_the_floor_and_cool() {
        let mut world = arena();
        let spells = cast_of(&mut world, "effect:fireball@40,10", 0.0, false, true);
        let content = world.content().clone();
        let c = &spells.casts[0];
        let afterglow = c.def(&content).afterglow.expect("Fireball leaves embers");
        let cooled = c.timeline.linger_start() + afterglow.seconds;
        assert!(c.lasts >= cooled, "kept until its embers cool");
        // Past its own end, the embers' light alone, faint, at its center.
        let after = c.timeline.end() + 0.05;
        let lit = spells.lights(&content, after, true, true);
        assert_eq!(lit.lights.len(), 1);
        assert_eq!(lit.lights[0].at, Vec2::new(40.5, 10.5));
        let light = afterglow.light.expect("a light");
        assert!(lit.lights[0].rgb.x < f32::from(light[0]) / 255.0);
        // Cooled, or with `glow` off: none.
        assert!(
            spells
                .lights(&content, cooled, true, true)
                .lights
                .is_empty()
        );
        assert!(
            spells
                .lights(&content, after, true, false)
                .lights
                .is_empty()
        );
        // Without motion an effect is a still flash and leaves none.
        let still = cast_of(&mut world, "effect:fireball@40,10", 0.0, false, false);
        assert!(still.lights(&content, 0.5, true, true).lights.is_empty());
    }

    #[test]
    fn without_motion_an_effect_is_a_still_flash() {
        let mut world = arena();
        let player = world.player_pos();
        let action = format!("effect:fireball@{},{}", player.x, player.y);
        let spells = cast_of(&mut world, &action, 0.0, false, false);
        let content = world.content().clone();
        assert_eq!(spells.casts[0].timeline, Timeline::still());
        assert!(!spells.casts[0].animated);
        let lights = spells.lights(&content, 0.1, true, true);
        assert_eq!(
            (lights.dim, lights.lights.len()),
            (0.0, 0),
            "no light, no darkening"
        );
        assert_eq!(spells.shake(&Effects::ALL_ON, 0.1, 1.0), Vec2::ZERO);
    }

    #[test]
    fn effects_of_a_turn_play_one_after_another() {
        let mut world = arena();
        let mut events = world
            .apply(&"effect:fireball@40,10".parse().expect("parses"))
            .events;
        events.extend(
            world
                .apply(&"effect:lightning_bolt@30,12>50,12".parse().expect("parses"))
                .events,
        );
        assert_eq!(events.len(), 2);
        let content = world.content().clone();
        let viewer = world.perception().viewer();
        let mut spells = Spells::default();
        spells.start(&content, &events, 5.0, false, true, viewer, 1);
        let (a, b) = (&spells.casts[0], &spells.casts[1]);
        assert!((b.start - (a.start + a.timeline.linger_start() + GAP)).abs() < 1e-6);
        assert_ne!(a.key, b.key);
        let mut frozen = Spells::default();
        frozen.start(&content, &events, 0.12, true, true, viewer, 1);
        // Frozen, the turn began at visual time 0.
        for (c, live) in frozen.casts.iter().zip(&spells.casts) {
            assert!((c.start - (live.start - 5.0)).abs() < 1e-6);
        }
        // The bolt draws out along its path, then lights it every other cell.
        let bolt = &frozen.casts[1];
        let SpellShape::Bolt { path } = &bolt.shape else {
            panic!("a bolt");
        };
        assert!(
            (bolt.timeline.travel - path.len() as f32 / content.effects()[bolt.effect].speed).abs()
                < 1e-6
        );
        let mut alone = Spells::default();
        alone.casts.push(bolt.clone());
        let lit = alone.lights(
            &content,
            bolt.start + bolt.timeline.impact_start() + 0.01,
            true,
            true,
        );
        assert_eq!(lit.lights.len(), path.len() / 2 + path.len() % 2);
    }

    #[test]
    fn a_ray_lights_its_head_as_it_flies_and_lays_rime_as_it_passes() {
        let mut world = arena();
        let spells = cast_of(&mut world, "effect:frost_ray@21,17>36,17", 0.0, false, true);
        let content = world.content().clone();
        let c = &spells.casts[0];
        let def = c.def(&content);
        assert!(
            def.head.is_some() && def.tail > 0.0,
            "Ray of frost's is a ray"
        );
        assert!(
            c.timeline.travel > 0.2,
            "its head flies at a speed the eye can follow"
        );
        // One light, at its head: near the caster early, near the end late.
        let early = spells.lights(&content, c.timeline.travel * 0.1, true, true);
        let late = spells.lights(&content, c.timeline.travel * 0.9, true, true);
        assert_eq!((early.lights.len(), late.lights.len()), (1, 1));
        assert!(early.lights[0].at.x < 24.0 && late.lights[0].at.x > 33.0);
        // Rime only where the head has been: each cell's burst goes off as the head passes it.
        let placer = Placer {
            kinds: content.particles(),
            palette: crate::settings::Palette::Default,
        };
        let mut out = Emitters::default();
        emitters(placer, c, def, 2.0, &mut out);
        let rows = out.rows();
        assert_eq!(rows.len(), c.cells.len() * def.particles.len());
        let halfway = c.start + c.timeline.travel * 0.5;
        let gone_off = |row: &&crate::frontend::EmitterRow| row.span[0] <= halfway;
        assert!(rows.iter().any(|row| gone_off(&row)));
        let passed = rows.iter().filter(gone_off);
        assert!(passed.clone().all(|row| row.origin[0] < 30.0), "none ahead");
        assert!(
            rows.iter()
                .any(|row| row.origin[0] > 30.0 && !gone_off(&row))
        );
        // A spell's particles are its own: undimmed, and shown over the cells it was seen over.
        let own = EMITTER_MARKED | EMITTER_UNDIMMED;
        assert!(rows.iter().all(|row| row.flags & own == own));
    }

    #[test]
    fn a_magic_missile_keeps_its_zigzag_and_lights_only_its_front() {
        let mut world = arena();
        let spells = cast_of(
            &mut world,
            "effect:magic_missile@21,17>36,17",
            0.0,
            false,
            true,
        );
        let content = world.content().clone();
        let c = &spells.casts[0];
        let def = c.def(&content);
        assert!(
            def.head.is_none() && def.tail > 0.0,
            "a jagged bolt with a fading trail"
        );
        assert!(
            c.timeline.travel > 0.2,
            "its front draws out at a speed the eye can follow"
        );
        // One light, at its front, not along the faded trail.
        let early = spells.lights(&content, c.timeline.travel * 0.1, true, true);
        let late = spells.lights(&content, c.timeline.travel * 0.9, true, true);
        assert_eq!((early.lights.len(), late.lights.len()), (1, 1));
        assert!(early.lights[0].at.x < 24.0 && late.lights[0].at.x > 33.0);
    }

    #[test]
    fn a_burst_that_flies_lights_its_way_from_its_origin() {
        let mut world = arena();
        let spells = cast_of(&mut world, "effect:fireball@20,10>40,10", 0.0, false, true);
        let content = world.content().clone();
        let c = &spells.casts[0];
        assert!(c.timeline.travel > 0.5, "twenty cells at its speed");
        let early = spells.lights(&content, 0.01, true, true);
        assert_eq!(early.dim, 0.0, "no darkening before the impact");
        assert!(early.lights[0].at.x < 22.0, "near the origin");
        let late = spells.lights(&content, c.timeline.travel * 0.9, true, true);
        assert!(late.lights[0].at.x > 37.0, "near the center");
    }

    /// A druid in the arena's dark corner, the game as the client tracks it.
    fn druid() -> Tracked<Game> {
        let content = crate::test_support::CONTENT.clone();
        let spec = "human,druid".parse().expect("a druid");
        let world =
            World::start_run(content, "arena", Some(1), Some(&spec), None, true).expect("a run");
        Tracked::new(Game::from_world(world, "druid".into()))
    }

    /// The flash shares the client draws at visual times `times` after the druid casts Spark
    /// into the dark at visual time 1, with `effects`; and the cast's timeline.
    fn spark_shares(effects: &Effects, times: &[f32]) -> (Vec<Vec<f32>>, Timeline) {
        let mut game = druid();
        let (mut spells, mut watch) = (Spells::default(), [Seen::default(); 2]);
        let at = |seconds: f32| VisualTime {
            seconds,
            frozen: false,
        };
        track(&game, &at(0.0), effects, &mut spells, &mut watch);
        game.apply(&"use:spark:25,18".parse().expect("parses"));
        track(&game, &at(1.0), effects, &mut spells, &mut watch);
        let mut out = SpellLights::default();
        let shares = (times.iter())
            .map(|&t| {
                lights(&game, &at(1.0 + t), effects, &spells, &mut out);
                out.flash.iter().map(|f| f.1).collect()
            })
            .collect();
        (shares, spells.casts[0].timeline)
    }

    #[test]
    fn a_flash_shines_while_its_spell_strikes_then_fades_out() {
        let content = crate::test_support::CONTENT.clone();
        let fade = (content.light_presets().iter())
            .find(|l| l.id == "lightning_flash")
            .expect("a flash light")
            .fade;
        let (_, timeline) = spark_shares(&Effects::ALL_ON, &[]);
        let struck = timeline.linger_start();
        let times = [
            struck * 0.5,
            struck,
            struck + fade * 0.5,
            struck + fade,
            30.0,
        ];
        let (shares, _) = spark_shares(&Effects::ALL_ON, &times);
        assert!(!shares[0].is_empty(), "the spark flashed");
        let at = |i: usize| shares[i][0];
        assert_eq!((at(0), at(1)), (1.0, 1.0), "at full while it strikes");
        assert!(
            at(2) > 0.0 && at(2) < 0.5,
            "fading, quickly at first: {}",
            at(2)
        );
        assert_eq!(
            (at(3), at(4)),
            (0.0, 0.0),
            "faded out, until the player acts"
        );

        // Reduced effects: the `motion` effect off, the flash is the rules' light, steady.
        let still = Effects {
            motion: false,
            ..Effects::ALL_ON
        };
        let (shares, _) = spark_shares(&still, &times);
        assert!(shares.iter().all(Vec::is_empty), "{shares:?}");
        // `glow` (bloom) does not govern it.
        let unglowing = Effects {
            glow: false,
            ..Effects::ALL_ON
        };
        assert_eq!(spark_shares(&unglowing, &times).0[3], vec![0.0]);
    }

    /// A flask's splash follows the flask that flew: a turn's spells wait for the missiles told
    /// before them, and its missiles for the spells.
    #[test]
    fn spells_and_missiles_take_turns_in_the_order_they_are_told() {
        let mut world = arena();
        let splash = (world
            .apply(&"effect:fireball@30,12".parse().expect("parses"))
            .events)
            .remove(0);
        let flask = Event::Missile {
            object: ascmearc_core::content::ObjectId(0),
            from: Some(Pos::new(22, 12)),
            path: (23..=30).map(|x| Pos::new(x, 12)).collect(),
            end: ascmearc_core::MissileEnd::Fell,
        };
        let events = [flask.clone(), splash, flask];
        let content = world.content().clone();
        let loosed = moments::launches(&content, &events);
        let (_, _, bursts, timeline) = moments::spells(&content, &events)[0];
        assert_eq!(loosed[0], (0, 0.0));
        let flight = 7.5 / crate::ui::missiles::SPEED;
        assert!(bursts >= flight, "{bursts} after the flask's {flight}");
        assert!(
            loosed[1].1 >= bursts + timeline.linger_start(),
            "{loosed:?}"
        );
    }

    /// Frozen time (captures): a second cast right after the first is timed by its own effect,
    /// though its timing equals the first's, not taken for an unseen flash that strikes at once.
    #[test]
    fn a_frozen_second_cast_keeps_its_own_flash_timing() {
        let mut game = druid();
        let effects = Effects::ALL_ON;
        let (mut spells, mut watch) = (Spells::default(), [Seen::default(); 2]);
        let at = VisualTime {
            seconds: 0.1,
            frozen: true,
        };
        track(&game, &at, &effects, &mut spells, &mut watch);
        game.apply(&"use:spark:25,18".parse().expect("parses"));
        track(&game, &at, &effects, &mut spells, &mut watch);
        let first = spells.flash.expect("timed by the spark");
        assert!(first.full > first.on, "{first:?}");
        // The same spell, as far, another way: the same timing, other flash keys.
        game.apply(&"use:spark:20,13".parse().expect("parses"));
        track(&game, &at, &effects, &mut spells, &mut watch);
        assert_eq!(spells.flash, Some(first));
    }

    /// An unseen flash on the same cells on consecutive turns strikes anew each turn; an action
    /// that took no time keeps it fading as it was.
    #[test]
    fn an_unseen_flash_on_the_same_cells_strikes_each_turn() {
        let mut spells = Spells::default();
        let keys = vec![7, 9];
        let unseen = |spells: &mut Spells, turn: u64, at: f32| {
            let before = spells.flash.take();
            spells.time_unseen(before, keys.clone(), turn, at);
            spells.flash.expect("timed")
        };
        let struck = |at: f32| FlashTiming { on: at, full: at };
        assert_eq!(unseen(&mut spells, 1, 1.0), struck(1.0));
        assert_eq!(unseen(&mut spells, 2, 5.0), struck(5.0), "the next turn");
        assert_eq!(unseen(&mut spells, 2, 5.5), struck(5.0), "no time taken");
        assert_eq!(unseen(&mut spells, 3, 9.0), struck(9.0), "the turn after");
    }
}
