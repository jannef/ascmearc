//! Map content on the free-glyph layer: creatures at their sliding positions, and
//! visible terrain whose animation outgrows its cell (`pulse`). Made every frame, and pushed
//! only when they differ from the last frame's ([`FreeGlyphs::renew`]): what only animates
//! (a curve, a look) is the shader's, so a still scene's glyphs do not cross again.
//!
//! Each glyph is lit by the map's light at its center ([`FreeGlyph::lit`]: the host samples the
//! same interpolated light the grid shader uses there, in `free_glyph.wgsl`), so a sliding
//! creature's light changes smoothly and flickers with the torches around it, while the glyph
//! pushed stays the same.
//!
//! The unaware mark (Stalker's eye): a creature the snapshot says has not noticed
//! the player (`SeenActor::unaware`) is drawn a shade cooler, its colour mixed toward
//! [`UNAWARE_TINT`] before lighting, the mix breathing slowly with glyph animation on (the
//! glyph's [`Look::breath`], between its two ends) and standing still without it.
//!
//! The ally mark: a creature the snapshot says is the player's ally
//! (`SeenActor::ally`) has a short, faint sage underline beneath its glyph ([`ALLY_MARK`]),
//! sliding and lit with it; still, so the same with effects on or off.
//!
//! The flinch ([`super::flinch`]): a creature a blow just landed on is mixed toward white before
//! the palette and the light, and leans a pixel or two away from the blow, its ally mark with it.

use super::flinch::paled;
use super::motion::Motion;
use super::shine;
use crate::client::watch::Tracked;
use crate::game::Game;
use crate::looks::{GlyphAnim, Looks};
use crate::render::anim::{self, Curve, MAX_CYCLE_FRAMES};
use crate::render::color::LinearRgba;
use crate::render::free_glyph::{Bands, Change, FreeGlyph, FreeGlyphs, Look, Own};
use crate::render::grid::MapGrid;
use crate::render::lighting::ACTOR_FLOOR;
use crate::render::particles::linear;
use crate::render::{Effects, VisualTime};
use crate::settings::{Role, Settings};
use ascmearc_core::Pos;
use ascmearc_core::color::Rgb;
use ascmearc_core::perception::{PerceptionView, SeenActor};
use ascmearc_core::world::ActorId;
use ascmearc_shade::TERRAIN_FLOOR;
use glam::Vec2;

pub(super) fn emit(
    game: &Tracked<Game>,
    grid: &MapGrid,
    motion: &Motion,
    visual: &VisualTime,
    (effects, light_fx, looks): (&Effects, bool, &Looks),
    settings: &Tracked<Settings>,
    (own, free): (&mut Own, &mut FreeGlyphs),
) {
    let view = game.world.perception();
    let content = view.content();
    let tilt = looks.shape_light.map;
    // How shiny each thing is, for the painted highlights (`shine.rs`), with the light's effects.
    let emitters = if light_fx {
        shine::emitters(&view)
    } else {
        Vec::new()
    };
    let time = visual.seconds;
    let palette = |c: Rgb| settings.palette.apply(c, Role::Fg);
    // `tilt`, shape light: the creatures and the terrain here lit by their shapes as
    // the map grid's glyphs are, so a creature's shading stays as it moves.
    free.clip = grid.clip;
    // Terrain first, so creatures draw on top.
    let shown = |p| grid.gives_way.binary_search(p).is_err();
    for &(p, terrain) in grid.free_terrain.iter().filter(|(p, _)| shown(p)) {
        let def = content.terrain(terrain);
        let phase = anim::cell_phase(p);
        let at = Vec2::new(p.x as f32, p.y as f32);
        let mut g = glyph(grid, at, def.glyph, palette(def.fg));
        // Its pulse is the shader's, its shimmer or cycle too: the glyph is the same every frame.
        let anim = looks.anims.terrain(terrain);
        g.curve = anim.and_then(|a| Curve::of(a, phase));
        let change = anim.and_then(|a| change(a, |c| linear(palette(c))));
        g.look = change.map(|change| Look {
            phase,
            breath: None,
            sway: false,
            change: Some(change),
        });
        let g = g.lit(at, at, TERRAIN_FLOOR);
        // Only a feature is one object in its cell: a surface's glyphs take no tilt.
        let tilt = if def.ground.is_some() { tilt } else { 0.0 };
        let shine = if light_fx && emitters.binary_search(&p).is_err() {
            shine::of_terrain(content, terrain)
        } else {
            shine::MATTE
        };
        own.push(glow(g, def.glow, effects).shaped(tilt).shiny(shine));
    }
    for (actor, stands) in motion.standing(&view, time) {
        let def = content.creature(actor.creature);
        let animate = effects.glyph_animation;
        let anim = looks.anims.creature(actor.creature).filter(|_| animate);
        let phase = creature_phase(actor.id);
        // Its bob or its pulse is the shader's.
        let curve = anim.and_then(|a| Curve::of(a, phase));
        let at = motion.actor_pos(actor.id, stands, time);
        // A flinch from a blow: a lean of a pixel or two, and a pale blink before the light.
        let flinch = motion.flinch(actor.id, stands, time);
        let lean = flinch.lean * grid.cell.x;
        let home = Vec2::new(stands.x as f32, stands.y as f32);
        let colours = bands(&view, actor);
        let fg = colours.first().copied().unwrap_or(actor.fg(content));
        // The unaware mark, before the palette and the light, on the glyph and every band: at
        // `mix`, or breathing from its near end to its far one (the shader's).
        let colour = |c: Rgb, mix: f32| {
            let c = if actor.unaware {
                unaware_tint(c, mix)
            } else {
                c
            };
            linear(palette(paled(c, flinch.pale)))
        };
        let (near, far) = match (actor.unaware, animate) {
            (true, true) => (UNAWARE_MIX - UNAWARE_BREATH, UNAWARE_MIX + UNAWARE_BREATH),
            _ => (UNAWARE_MIX, UNAWARE_MIX),
        };
        // The ally mark, under the glyph and sliding with it, lit as it is.
        if actor.ally {
            let mut mark = ally_mark(grid, at, palette(ALLY_MARK));
            mark.pos += lean;
            own.push(mark.lit(at, home, ACTOR_FLOOR));
        }
        let mut g = glyph(grid, at, actor.glyph(content), fg);
        g.pos += lean;
        g.curve = curve;
        g.color = colour(fg, near);
        let mut breath = [
            colour(fg, far),
            LinearRgba::NONE,
            LinearRgba::NONE,
            LinearRgba::NONE,
        ];
        if colours.len() >= 2 {
            g.bands = Bands {
                count: colours.len() as u8,
                ..Bands::NONE
            };
            for (i, &c) in colours[1..].iter().enumerate().take(3) {
                g.bands.more[i] = colour(c, near);
                breath[i + 1] = colour(c, far);
            }
        }
        let look = Look {
            phase,
            breath: (near != far).then_some(breath),
            // A composite's band borders sway with glyph animation on.
            sway: colours.len() >= 2 && animate,
            change: anim.and_then(|a| change(a, |c| linear(palette(c)))),
        };
        let moves = look.breath.is_some() || look.sway || look.change.is_some();
        g.look = moves.then_some(look);
        // Each band is lit and glows as the glyph does, its look too: they share its light.
        let shine = if light_fx {
            shine::of_actor(&view, actor, &emitters)
        } else {
            shine::MATTE
        };
        own.push(glow(
            g.shaped(tilt).shiny(shine).lit(at, home, ACTOR_FLOOR),
            def.glow,
            effects,
        ));
    }
    free.renew(own);
}

/// The colours `actor`, drawn as what it is made of (`SeenActor::shape`), shows in horizontal
/// bands, top first (spec/03-rendering.md): the distinct colours of the gear it is seen in, in
/// slot order (a helm over a hauberk over boots), as many as [`Bands`] holds; none for fewer
/// than two.
pub(super) fn bands(view: &PerceptionView<'_>, actor: &SeenActor) -> Vec<Rgb> {
    let mut bands = Vec::new();
    let gear = view.gear(actor.id).filter(|_| actor.shape.is_some());
    for fg in gear.map(|g| g.stack.fg(view.content())) {
        if bands.len() <= Bands::NONE.more.len() && !bands.contains(&fg) {
            bands.push(fg);
        }
    }
    if bands.len() < 2 {
        bands.clear();
    }
    bands
}

/// What `anim` changes of a glyph's colours or its glyph, if anything (a `shimmer`, a `cycle`):
/// the shader's, from the glyph's look. A shimmer's colour is made by `colour`, as the glyph's
/// (unlit: the host lights it with the glyph).
fn change(anim: &GlyphAnim, colour: impl Fn(Rgb) -> LinearRgba) -> Option<Change> {
    match anim {
        GlyphAnim::Shimmer { color, speed } => Some(Change::Shimmer {
            speed: *speed,
            tint: colour(*color),
        }),
        // Its first frames, as many as the shader takes (as the map's cycles).
        GlyphAnim::Cycle { frames, fps } => {
            let mut chars = [' '; MAX_CYCLE_FRAMES];
            let mut count = 0;
            for (slot, c) in chars.iter_mut().zip(frames.chars()) {
                *slot = c;
                count += 1;
            }
            (count > 0).then_some(Change::Cycle {
                fps: *fps,
                frames: chars,
                count,
            })
        }
        GlyphAnim::Wave { .. } | GlyphAnim::Pulse { .. } | GlyphAnim::Flow { .. } => None,
    }
}

/// The cool slate an unaware creature's colour is mixed toward (the unaware mark): a near-grey,
/// so the creature keeps its hue, just quieter. It goes through the palette with the glyph.
pub(super) const UNAWARE_TINT: Rgb = Rgb::new(0x8a, 0x96, 0xa8);

/// How much of [`UNAWARE_TINT`] an unaware creature's colour takes, still (reduced effects).
const UNAWARE_MIX: f32 = 0.25;

/// How far the mix breathes either side of [`UNAWARE_MIX`] with glyph animation on: from 0.15
/// to 0.35 and back on the creature's own phase, a breath of `free_glyph::BREATH_PERIOD`
/// seconds (the shader's).
const UNAWARE_BREATH: f32 = 0.1;

/// `fg` mixed toward [`UNAWARE_TINT`] by `mix` (0 none, 1 all): the unaware mark's colour.
pub(super) fn unaware_tint(fg: Rgb, mix: f32) -> Rgb {
    let channel = |from: u8, to: u8| {
        let (from, to) = (f32::from(from), f32::from(to));
        (from + (to - from) * mix.clamp(0.0, 1.0)).round() as u8
    };
    let t = UNAWARE_TINT;
    Rgb::new(channel(fg.r, t.r), channel(fg.g, t.g), channel(fg.b, t.b))
}

/// The ally mark's colour: a muted sage, friendly without shouting, through the palette.
pub(super) const ALLY_MARK: Rgb = Rgb::new(0x8f, 0xc0, 0x96);

/// How opaque the ally mark is: a faint line, never as strong as a glyph.
const ALLY_MARK_ALPHA: f32 = 0.85;

/// The ally mark's glyph, how much of the cell's width it takes, and how far below the cell's
/// center (in cell heights) its middle sits once shrunk: a short line under the creature.
const ALLY_MARK_GLYPH: char = '_';
const ALLY_MARK_SCALE: f32 = 0.8;
const ALLY_MARK_DROP: f32 = 0.1;

/// The ally mark: a short, faint underline beneath a creature the snapshot
/// says is the player's ally (`SeenActor::ally`), at level position `at`, coloured `fg`. Still:
/// it neither breathes nor flickers, so it is the same with effects on or off.
fn ally_mark(grid: &MapGrid, at: Vec2, fg: Rgb) -> FreeGlyph {
    let mut mark = glyph(grid, at, ALLY_MARK_GLYPH, fg);
    mark.scale = ALLY_MARK_SCALE;
    mark.pos.y += ALLY_MARK_DROP * grid.cell.y;
    mark.color.alpha = ALLY_MARK_ALPHA;
    mark
}

/// With effects on, keeps a lit glyph within display range (bright light alone never blooms) and
/// makes it glow (bloom) by `amount`, as the grid shader does ([`FreeGlyph::glow`]).
fn glow(g: FreeGlyph, amount: f32, effects: &Effects) -> FreeGlyph {
    FreeGlyph {
        glow: effects.glow.then_some(amount),
        ..g
    }
}

/// A creature's animation phase, keyed by identity rather than position so it does not jump
/// as the creature moves.
fn creature_phase(id: ActorId) -> f32 {
    anim::cell_phase(Pos::new(id.0 as i32, i32::MIN))
}

/// The glyph `ch` (colored `fg`) of level position `at`.
fn glyph(grid: &MapGrid, at: Vec2, ch: char, fg: Rgb) -> FreeGlyph {
    FreeGlyph::upright(grid.to_screen(at), ch, linear(fg))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::free_glyph::GlyphLight;
    use crate::test_support::LOOKS;
    use glam::IVec2;

    /// The forest's ranger at level 2 (Stalker's eye), and beside her two creatures that have not
    /// noticed her: a kobold, and an animated panoply in three colour bands.
    const UNAWARE: &str = "xp:2000 levelup:auto summon:kobold@62,60 summon:animated_panoply@62,62";

    #[test]
    fn still_glyphs_sit_on_the_grid() {
        let grid = MapGrid {
            level_origin: IVec2::new(2, 3),
            origin: Vec2::new(10.0, 20.0),
            cell: Vec2::new(11.0, 22.0),
            ..Default::default()
        };
        let g = glyph(&grid, Vec2::new(4.0, 3.0), '@', Rgb::WHITE);
        assert_eq!(g.pos, Vec2::new(32.0, 20.0));
        assert!(g.is_crisp());
        // On a curve it stays at its rest: the shader moves it.
        let swaying = FreeGlyph {
            curve: Some(Curve::Wave {
                speed: 0.6,
                amount: 0.2,
                phase: 0.3,
            }),
            ..g
        };
        assert!(swaying.is_crisp());
    }

    /// A run of `scenario` after `actions`.
    fn run(scenario: &str, actions: &str) -> (Tracked<Game>, MapGrid) {
        let content = crate::test_support::CONTENT.clone();
        let mut world = ascmearc_core::World::new(content, scenario, None).expect("world");
        for action in ascmearc_core::action::parse_actions(actions).expect("actions") {
            world.apply(&action);
        }
        let grid = MapGrid {
            cell: Vec2::new(11.0, 22.0),
            ..Default::default()
        };
        (Tracked::new(Game::from_world(world, "test-1".into())), grid)
    }

    /// The glyphs `emit` makes of `game` at visual time `seconds`, with `effects`.
    fn made(
        (game, grid): &(Tracked<Game>, MapGrid),
        effects: &Effects,
        seconds: f32,
    ) -> Vec<FreeGlyph> {
        let mut free = FreeGlyphs::default();
        let visual = VisualTime {
            seconds,
            frozen: false,
        };
        let settings = Tracked::new(Settings::default());
        let motion = Motion::default();
        let mut own = Own::default();
        emit(
            game,
            grid,
            &motion,
            &visual,
            (effects, false, &LOOKS),
            &settings,
            (&mut own, &mut free),
        );
        free.glyphs().to_vec()
    }

    // An altar's pulse is the shader's: the glyph pushed for it is the same at every
    // moment, so its instance is too (and crosses once), while the pulse still beats.
    #[test]
    fn a_pulsing_altar_is_the_same_glyph_at_every_moment() {
        let (game, mut grid) = run("showcase", "");
        let altar = game.world.content().terrain_id("altar").expect("altar");
        grid.free_terrain = vec![(Pos::new(7, 14), altar)];
        let effects = Effects::default();
        assert!(effects.glyph_animation);
        let mut scene = (game, grid);
        let at = |seconds: f32| made(&scene, &effects, seconds)[0];
        let first = at(0.0);
        assert!(matches!(first.curve, Some(Curve::Pulse { .. })));
        let scales: Vec<f32> = (1..60)
            .map(|i| {
                let t = i as f32 * 0.05;
                assert_eq!(at(t), first, "{t}");
                first.held(t, scene.1.cell).scale
            })
            .collect();
        assert!(scales.iter().any(|&s| s > 1.1) && scales.contains(&1.0));
        // Where it gives way, it is not made.
        let all = made(&scene, &effects, 0.0);
        scene.1.gives_way = vec![Pos::new(7, 14)];
        assert_eq!(made(&scene, &effects, 0.0), all[1..]);
    }

    #[test]
    fn a_composite_shows_the_distinct_colours_of_its_gear_in_bands() {
        let scene = run("forest", UNAWARE);
        let view = scene.0.world.perception();
        let panoply = (view.actors().iter())
            .find(|a| a.shape.is_some())
            .expect("the panoply");
        let mut want: Vec<Rgb> = (view.gear(panoply.id))
            .map(|g| g.stack.fg(view.content()))
            .collect();
        want.dedup();
        assert!(want.len() >= 2, "{want:?}");
        assert_eq!(bands(&view, panoply), want, "head to feet");
        // A creature drawn as its kind shows none.
        for a in view.actors().iter().filter(|a| a.shape.is_none()) {
            assert!(bands(&view, a).is_empty(), "{a:?}");
        }
    }

    // What only animates of a creature is the shader's (its look): the glyphs made of a
    // still scene are the same at every moment, so they are kept and do not cross again.
    #[test]
    fn a_still_scene_is_the_same_glyphs_at_every_moment() {
        let scene = run("forest", UNAWARE);
        let effects = Effects::default();
        let first = made(&scene, &effects, 0.0);
        assert!(
            first
                .iter()
                .any(|g| g.look.is_some_and(|l| l.breath.is_some())),
            "an unaware creature breathes: {first:?}"
        );
        assert!(
            first.iter().any(|g| g.look.is_some_and(|l| l.sway)),
            "a composite's bands sway: {first:?}"
        );
        for i in 1..40 {
            let t = i as f32 * 0.37;
            assert_eq!(made(&scene, &effects, t), first, "{t}");
        }
    }

    // The unaware mark breathes between a mix of 0.15 and 0.35 (the glyph's colour and its
    // look's far one, both unlit: the host lights what the look makes); without glyph
    // animation it is still at 0.25 and has no look.
    #[test]
    fn the_unaware_mark_breathes_between_its_ends_and_is_still_without_animation() {
        let scene = run("forest", UNAWARE);
        let view = scene.0.world.perception();
        let actor = (view.actors().iter())
            .find(|a| a.unaware && a.shape.is_none())
            .expect("an unaware creature in one colour");
        let def = view.content().creature(actor.creature);
        let (fg, pos) = (actor.fg(view.content()), actor.pos);
        let at = scene.1.to_screen(Vec2::new(pos.x as f32, pos.y as f32));
        let unaware = |effects: &Effects| {
            let glyphs = made(&scene, effects, 0.0);
            *glyphs.iter().find(|g| g.pos == at).expect("its glyph")
        };
        let g = unaware(&Effects::default());
        let palette = Settings::default().palette;
        let colour = |mix: f32| linear(palette.apply(unaware_tint(fg, mix), Role::Fg));
        let home = Vec2::new(pos.x as f32, pos.y as f32);
        let far = g.look.and_then(|l| l.breath).expect("it breathes");
        assert_eq!(g.color, colour(0.15));
        assert_eq!(far[0], colour(0.35));
        // The glyph and its look take one light, and glow as the glyph does.
        assert_eq!(
            g.light,
            GlyphLight::Lit {
                at: home,
                home,
                floor: ACTOR_FLOOR
            }
        );
        assert_eq!(g.glow, Effects::default().glow.then_some(def.glow));
        let still = Effects {
            glyph_animation: false,
            ..Effects::default()
        };
        let g = unaware(&still);
        assert_eq!(g.look, None);
        assert_eq!(g.color, colour(0.25));
    }

    #[test]
    fn a_shimmer_and_a_cycle_are_the_shaders_and_motion_is_a_curve() {
        let shimmer = GlyphAnim::Shimmer {
            color: Rgb::new(0x80, 0x40, 0x20),
            speed: 0.5,
        };
        // The shimmer's colour made as the glyph's (here: through a palette of its own).
        let made = change(&shimmer, |c| LinearRgba::rgb(f32::from(c.r), 0.0, 0.0));
        assert_eq!(
            made,
            Some(Change::Shimmer {
                speed: 0.5,
                tint: LinearRgba::rgb(128.0, 0.0, 0.0)
            })
        );
        // A cycle's first eight frames, as the map's cycles.
        let cycle = GlyphAnim::Cycle {
            frames: "abcdefghij".into(),
            fps: 2.0,
        };
        let Some(Change::Cycle { fps, frames, count }) = change(&cycle, linear) else {
            panic!("a cycle");
        };
        assert_eq!((fps, count), (2.0, 8));
        assert_eq!(frames, ['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h']);
        let empty = GlyphAnim::Cycle {
            frames: String::new(),
            fps: 2.0,
        };
        assert_eq!(change(&empty, linear), None);
        let wave = GlyphAnim::Wave {
            speed: 1.0,
            amount: 0.2,
            glint: 0.0,
        };
        assert_eq!(change(&wave, linear), None);
    }

    #[test]
    fn creature_phases_differ() {
        assert_ne!(creature_phase(ActorId(1)), creature_phase(ActorId(2)));
        assert!((0.0..1.0).contains(&creature_phase(ActorId(7))));
    }

    #[test]
    fn the_unaware_mark_mixes_a_quarter_toward_slate() {
        let red = Rgb::new(0xc0, 0x30, 0x30);
        assert_eq!(unaware_tint(red, 0.0), red);
        assert_eq!(unaware_tint(red, 1.0), UNAWARE_TINT);
        // A quarter of the way: still red, a shade cooler.
        let marked = unaware_tint(red, 0.25);
        assert_eq!(marked, Rgb::new(0xb3, 0x4a, 0x4e));
        assert!(marked.r > marked.g && marked.r > marked.b);
    }

    #[test]
    fn the_ally_mark_is_a_short_faint_line_under_the_creature() {
        let grid = MapGrid {
            cell: Vec2::new(10.0, 20.0),
            ..Default::default()
        };
        let at = Vec2::new(3.0, 4.0);
        let mark = ally_mark(&grid, at, ALLY_MARK);
        let creature = glyph(&grid, at, 'w', Rgb::WHITE);
        assert_eq!(mark.ch, '_');
        // Narrower than a cell, a little below the glyph's own cell, fainter than a glyph.
        assert!(mark.scale < 1.0);
        assert_eq!(mark.pos.x, creature.pos.x);
        assert!(mark.pos.y > creature.pos.y && mark.pos.y < creature.pos.y + 0.25 * 20.0);
        assert!(mark.color.alpha < 1.0 && mark.color.alpha > 0.3);
    }

    // A creature's glyph is pushed in its unlit colour with the point whose light it
    // takes, its cell, and its glow, so the host lights it and its instance stays the same
    // while the light flickers.
    #[test]
    fn a_creature_is_pushed_unlit_with_its_light_point_and_glow() {
        let content = crate::test_support::CONTENT.clone();
        let world = ascmearc_core::World::new(content, "showcase", None).expect("world");
        let game = Tracked::new(Game::from_world(world, "test-1".into()));
        let view = game.world.perception();
        let player = view.viewer();
        let actor = view.actor_at(player).expect("the player");
        let def = view.content().creature(actor.creature);
        let grid = MapGrid {
            cell: Vec2::new(11.0, 22.0),
            ..Default::default()
        };
        let settings = Tracked::new(Settings::default());
        let effects = Effects::default();
        let mut free = FreeGlyphs::default();
        let visual = VisualTime {
            seconds: 0.0,
            frozen: true,
        };
        emit(
            &game,
            &grid,
            &Motion::default(),
            &visual,
            (&effects, false, &LOOKS),
            &settings,
            (&mut Own::default(), &mut free),
        );
        let at = Vec2::new(player.x as f32, player.y as f32);
        let g = (free.glyphs().iter())
            .find(|g| g.pos == grid.to_screen(at))
            .expect("the player's glyph");
        let fg = settings.palette.apply(actor.fg(view.content()), Role::Fg);
        assert_eq!(g.color, linear(fg), "unlit");
        assert_eq!(
            g.light,
            GlyphLight::Lit {
                at,
                home: at,
                floor: ACTOR_FLOOR
            }
        );
        assert_eq!(g.glow, effects.glow.then_some(def.glow));
    }
}
