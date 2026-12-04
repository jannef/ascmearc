//! The flames' dabs (`fire_dabs.rs`) over the courtyard's grass set alight.

use super::*;
use crate::client::watch::Tracked;
use crate::game::Game;
use crate::settings::Settings;
use ascmearc_core::World;
use std::sync::Arc;

fn courtyard() -> Tracked<Game> {
    let content = Arc::new(ascmearc_assets::content().expect("builtin content"));
    let world = World::new(content, "courtyard", None).expect("a run");
    Tracked::new(Game::from_world(world, "fire".into()))
}

fn at(seconds: f32) -> VisualTime {
    VisualTime {
        seconds,
        frozen: false,
    }
}

/// A map grid of 30 by 12 cells of 10 by 20 pixels over the level's corner.
fn grid() -> MapGrid {
    let mut grid = MapGrid {
        cell: Vec2::new(10.0, 20.0),
        ..MapGrid::default()
    };
    grid.console.resize(30, 12);
    grid
}

/// The dabs pushed at visual time `now` (the fire's clock read then).
fn dabs(game: &Tracked<Game>, fire: &mut Fire, now: f32, effects: &Effects) -> Vec<FreeGlyph> {
    fire.update(game, &at(now), effects);
    let mut free = FreeGlyphs::default();
    let palette = Palette::default();
    emit(
        game.world.content(),
        &grid(),
        &at(now),
        effects,
        palette,
        fire,
        &mut free,
    );
    free.glyphs().to_vec()
}

/// The grass at (14, 5) set alight under a clear sky, the field following at visual time 10.
fn alight(effects: &Effects) -> (Tracked<Game>, Fire) {
    let mut game = courtyard();
    let mut fire = Fire::default();
    game.apply(&"weather:clear".parse().expect("an action"));
    fire.update(&game, &at(0.0), effects);
    game.apply(&"zone:fire@14,5,0".parse().expect("an action"));
    fire.update(&game, &at(10.0), effects);
    (game, fire)
}

/// Before the turn has played nothing has caught and no dab shows; played, the caught cell
/// burns in flame glyphs from the data: up to `dabs` of its own in it (with a few of its
/// neighbours' leaping in).
#[test]
fn a_caught_cell_burns_in_flame_dabs() {
    let effects = Settings::default().effective_effects(false);
    let (mut game, mut fire) = alight(&effects);
    assert!(
        dabs(&game, &mut fire, 10.0, &effects).is_empty(),
        "not played yet"
    );
    let look = game.world.content().fire_look().cloned().expect("the look");
    // Turns played to their end: the grass at (14, 5) is aflame all over.
    let mut now = 20.0;
    let mut most = 0;
    for _ in 0..3 {
        game.apply(&"wait".parse().expect("an action"));
        for k in 0..6 {
            let shown = dabs(&game, &mut fire, now + 0.1 * k as f32, &effects);
            for d in &shown {
                assert!(look.dab_glyphs.contains(d.ch), "{d:?}");
                assert!(d.color.alpha > 0.0 && d.color.alpha <= 1.0, "{d:?}");
            }
            let lit = shown
                .iter()
                .filter(|d| {
                    let middle = d.pos + Vec2::new(5.0, 10.0);
                    (140.0..150.0).contains(&middle.x) && (100.0..120.0).contains(&middle.y)
                })
                .count();
            most = most.max(lit);
        }
        now += 10.0;
    }
    let whole = look.dabs.floor() as usize;
    assert!(most >= whole / 2 && most <= 2 * (whole + 1), "{most}");
}

/// The same frame twice gives the same dabs; with `flicker` off they keep their glyphs from
/// frame to frame.
#[test]
fn dabs_are_the_same_each_time_and_still_without_flicker() {
    let mut still = Settings::default().effective_effects(false);
    still.flicker = false;
    let (mut game, mut fire) = alight(&still);
    game.apply(&"wait".parse().expect("an action"));
    dabs(&game, &mut fire, 25.0, &still);
    let a = dabs(&game, &mut fire, 26.0, &still);
    assert!(!a.is_empty());
    assert_eq!(a, dabs(&game, &mut fire, 26.0, &still));
    let b = dabs(&game, &mut fire, 27.0, &still);
    let glyphs = |v: &[FreeGlyph]| v.iter().map(|d| d.ch).collect::<String>();
    assert_eq!(glyphs(&a), glyphs(&b));
}

/// With `motion` off there is no field and so no dabs (the standing flames show).
#[test]
fn no_dabs_without_motion() {
    let still = Settings::default().effective_effects(true);
    let mut game = courtyard();
    let mut fire = Fire::default();
    game.apply(&"zone:fire@14,5,0".parse().expect("an action"));
    for now in [1.0, 5.0, 20.0] {
        assert!(dabs(&game, &mut fire, now, &still).is_empty());
    }
}

/// A dab burns only between its place's moments: none before the earliest it can catch,
/// none once the latest it can burn out has passed (the embers are the mask's).
#[test]
fn a_dab_burns_between_its_moments() {
    let effects = Settings::default().effective_effects(false);
    let (game, mut fire) = alight(&effects);
    let content = game.world.content();
    let look = content.fire_look().expect("the look");
    let cell = (fire.flaming())
        .find(|c| c.p == Pos::new(14, 5))
        .expect("burning");
    let def = (content.terrain(cell.burning).flames.as_deref())
        .and_then(|id| content.effect(id))
        .expect("its flames");
    let glyphs: Vec<char> = look.dab_glyphs.chars().collect();
    let palette = Palette::default();
    let strength = |fire: &Fire, q: Vec2| {
        let dabs = Dabs {
            look,
            fire,
            def,
            glyphs: &glyphs,
            effects: &effects,
            palette,
            time: 0.0,
        };
        dabs.strength(&cell, q, 7)
    };
    let q = Vec2::new(14.5, 5.5);
    let fray = f64::from(look.fray);
    let mut seen = false;
    let mut t = cell.catch - fray - 1.0;
    while t < cell.out + fray + 1.0 {
        fire.set_now(t);
        let s = strength(&fire, q);
        assert!((0.0..=1.0).contains(&s), "{t}: {s}");
        if t < cell.catch - fray || t >= cell.out + fray {
            assert_eq!(s, 0.0, "{t}");
        }
        seen |= s > 0.5;
        t += 0.25;
    }
    assert!(seen, "it burns at the full in between");
}
