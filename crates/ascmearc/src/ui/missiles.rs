//! Missiles in flight: every shot and throw the player perceives flies on
//! the free-glyph layer, from the turn's [`Event::Missile`]s, which carry the cells it flew over
//! as far as the player saw them (never more: no ground truth is read here).
//!
//! A missile flies from the edge of its shooter's cell (or from where it came into view) to
//! where it ends, at [`SPEED`] cells a second (at least [`MIN_SECONDS`]), easing out a little; the
//! missiles of one turn fly one after another among its spells (`moments::begins`). Its glyph is its
//! object's `missile` glyph turned along the flight (an arrow `→`), tumbling if it `spins` (a
//! thrown dagger), else its own glyph upright (a sling stone `•`); it fades in and out at the
//! ends and leaves a short, faint trail. It is lit like any free glyph, but a burning one is a
//! light itself: it lights what it passes ([`Transients`]: a moving light of its object's light
//! preset, with its flicker) and sheds embers (its `flight` particles: a trail emitter along
//! the flight, each ember left where it was born). Where it comes down or strikes, a tiny puff
//! of dust (a burst of the kind `missile_puff`). What it lands as (the arrow on the floor, a
//! burning arrow's light) is held back on the map until it arrives ([`Missiles::arriving`]).
//!
//! Everything is a function of [`VisualTime`] and the turn's events, and drawn only over cells
//! the player sees, but for a burning missile, which is light itself: it is drawn over the cells
//! its event says the player saw it fly over (in line of sight, in the dark too). With the `motion` effect off (or reduced effects) nothing flies: what lands
//! is there at once; the embers and the puff run with `particles`. With frozen visual time a
//! missile is shown halfway, and new input completes every flight.

use super::moments;
use crate::client::watch::{Seen, Tracked};
use crate::frontend::particles::EMITTER_MARKED;
use crate::game::Game;
use crate::render::color::LinearRgba;
use crate::render::free_glyph::{FreeGlyph, FreeGlyphs, GlyphLight};
use crate::render::grid::MapGrid;
use crate::render::lighting::{ACTOR_FLOOR, TransientLight, Transients};
use crate::render::particles::{self, Emitters, Placer, Row, key};
use crate::render::{Effects, VisualTime};
use crate::settings::{Role, Settings};
use ascmearc_core::color::Rgb;
use ascmearc_core::content::{Content, ObjectId, ParticleTrigger, Placement};
use ascmearc_core::{Event, MissileEnd, Pos};
use glam::Vec2;

/// How fast a missile flies, in cells per second.
pub const SPEED: f32 = 30.0;
/// The shortest flight, in seconds (a shot at a neighbor).
pub const MIN_SECONDS: f32 = 0.06;
/// The pause between two missiles of one turn, in seconds.
const GAP: f32 = 0.05;
/// How much a flight eases out: 0 is constant speed; it starts this much faster than average and
/// ends this much slower.
const EASE: f32 = 0.25;
/// The share of a flight spent fading out at its end (and a tenth fading in).
const FADE: f32 = 0.15;
/// How fast a tumbling missile turns, in radians per second.
const SPIN: f32 = 14.0;
/// The trail: faint dots behind a missile, in cells behind it and how opaque.
const TRAIL: [(f32, f32); 3] = [(0.35, 0.28), (0.6, 0.16), (0.85, 0.07)];
const TRAIL_GLYPH: char = '·';
/// Seed bit that keeps a flight's particles apart from other sources.
const FLIGHT_KEY: u64 = 1 << 62;

fn cell(p: Pos) -> Vec2 {
    Vec2::new(p.x as f32, p.y as f32)
}

/// The cell a glyph at `at` (its top-left, in level cells) is over.
fn cell_under(at: Vec2) -> Pos {
    Pos::new((at.x + 0.5).floor() as i32, (at.y + 0.5).floor() as i32)
}

/// A missile on its way.
#[derive(Clone, Debug, PartialEq)]
struct Flight {
    object: ObjectId,
    /// Where its glyph flies from and to (its top-left, in level cells).
    from: Vec2,
    to: Vec2,
    /// The way it flies, a unit vector in cells (zero if the player saw too little to tell).
    way: Vec2,
    end: MissileEnd,
    /// The cell it came down on (or struck someone on), where what it lands as lies.
    lands: Option<Pos>,
    /// The cells it was seen flying over, and the one it was loosed from if seen.
    seen: Vec<Pos>,
    start: f32,
    seconds: f32,
    /// Whether it is drawn flying (the `motion` effect): else it arrives at once.
    flies: bool,
    key: u64,
}

impl Flight {
    /// The flight of a perceived missile: `from` the cell it was loosed from if seen, `path` the
    /// cells it was seen flying over, `end` how it ended on the last of them.
    fn new(object: ObjectId, from: Option<Pos>, path: &[Pos], end: MissileEnd) -> Option<Self> {
        let (&first, &last) = (path.first()?, path.last()?);
        let back = from.unwrap_or(first);
        let way = (cell(last) - cell(back)).normalize_or_zero();
        let start_at = match from {
            Some(f) => cell(f) + way * 0.5,
            None => cell(first) - way * 0.5,
        };
        let (to, lands) = match end {
            MissileEnd::Fell => (cell(last), Some(last)),
            MissileEnd::Struck => (cell(last) - way * 0.3, Some(last)),
            MissileEnd::Unseen => (cell(last) + way * 0.5, None),
        };
        Some(Self {
            object,
            from: start_at,
            to,
            way,
            end,
            lands,
            seen: from.into_iter().chain(path.iter().copied()).collect(),
            start: 0.0,
            seconds: ((to - start_at).length() / SPEED).max(MIN_SECONDS),
            flies: true,
            key: 0,
        })
    }

    /// When it arrives where it ends.
    fn arrival(&self) -> f32 {
        if self.flies {
            self.start + self.seconds
        } else {
            self.start
        }
    }

    /// Where its glyph is at `time`, whether it flies then or not (for the embers it shed).
    fn along(&self, time: f32) -> Vec2 {
        let x = ((time - self.start) / self.seconds).clamp(0.0, 1.0);
        self.from.lerp(self.to, x + EASE * x * (1.0 - x))
    }

    /// Where its glyph is at `time` while it flies; `None` before and after.
    fn at(&self, time: f32) -> Option<Vec2> {
        let x = (time - self.start) / self.seconds;
        (self.flies && (0.0..1.0).contains(&x)).then(|| self.along(time))
    }
}

/// The missiles of the last turn: in flight, or just landed (their puff still settling).
#[derive(Debug, Default)]
pub struct Missiles {
    flights: Vec<Flight>,
    /// The turn whose events they come from.
    turn: Option<u64>,
}

impl Missiles {
    /// Where missiles still on their way at `time` will lie, and what lies there: the map shows
    /// neither that object nor its light until they arrive.
    pub fn arriving(&self, time: f32) -> Vec<(Pos, ObjectId)> {
        (self.flights.iter())
            .filter(|f| time < f.arrival())
            .filter_map(|f| f.lands.map(|p| (p, f.object)))
            .collect()
    }

    /// Flights for a turn's perceived `events`, shown from `now` ([`schedule`]); with frozen
    /// visual time all of them halfway; without `motion`, none flying.
    fn start(
        &mut self,
        content: &Content,
        events: &[Event],
        now: f32,
        frozen: bool,
        motion: bool,
        turn: u64,
    ) {
        for (i, mut flight) in schedule(content, events, motion) {
            flight.key =
                FLIGHT_KEY | (turn.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ ((i as u64) << 40));
            flight.start = if frozen {
                now - flight.seconds * 0.5
            } else {
                now + flight.start
            };
            self.flights.push(flight);
        }
    }
}

/// The flight of `event`, if it is a missile's, from visual time 0.
fn flight(event: &Event) -> Option<Flight> {
    let Event::Missile {
        object,
        from,
        path,
        end,
    } = event
    else {
        return None;
    };
    Flight::new(*object, *from, path, *end)
}

/// How long what follows the missile `event` in its turn waits for it (`moments::begins`);
/// `None` if it is no missile.
pub(super) fn takes(event: &Event, motion: bool) -> Option<f32> {
    flight(event).map(|f| if motion { f.seconds + GAP } else { 0.0 })
}

/// A turn's perceived missiles with the index of each one's event, as they fly when the turn
/// begins at visual time 0 (with `motion`; without it none flies, and all arrive at 0).
fn schedule(
    content: &Content,
    events: &[Event],
    motion: bool,
) -> impl Iterator<Item = (usize, Flight)> {
    (events
        .iter()
        .zip(moments::begins(content, events, motion))
        .enumerate())
    .filter_map(move |(i, (event, begins))| {
        let mut flight = flight(event)?;
        flight.flies = motion;
        flight.start = if motion { begins } else { 0.0 };
        Some((i, flight))
    })
}

/// When each of a turn's perceived missiles is loosed (`motion` on), in seconds after the turn
/// began, with its event's index: the moment of its launch's sound (`ui/moments.rs`).
pub(super) fn launches(content: &Content, events: &[Event]) -> impl Iterator<Item = (usize, f32)> {
    schedule(content, events, true).map(|(i, flight)| (i, flight.start))
}

/// When the last missile loosed before `events[i]` reaches `cell` as it flies (`motion` on),
/// in seconds after the turn began: the moment a shot or a throw strikes whoever stands there
/// (`ui/blows.rs`). Past the end of its flight, its arrival; `None` if no missile came before.
pub(super) fn reaches(content: &Content, events: &[Event], i: usize, cell_at: Pos) -> Option<f32> {
    let (_, flight) = schedule(content, &events[..i], true).last()?;
    let span = flight.to - flight.from;
    let length = span.length_squared();
    if length == 0.0 {
        return Some(flight.arrival());
    }
    // How far along its line the missile strikes the cell (as `Flight::new` ends a strike), and
    // the moment `Flight::along` gets there: x + EASE x (1 - x) = share, solved for x.
    let strikes = cell(cell_at) - flight.way * 0.3;
    let share = ((strikes - flight.from).dot(span) / length).clamp(0.0, 1.0);
    let b = 1.0 + EASE;
    let x = (b - (b * b - 4.0 * EASE * share).max(0.0).sqrt()) / (2.0 * EASE);
    Some(flight.start + flight.seconds * x.clamp(0.0, 1.0))
}

/// Reads a new turn's missiles; new input completes the ones still flying.
pub(super) fn track(
    game: &Tracked<Game>,
    visual: &VisualTime,
    effects: &Effects,
    missiles: &mut Missiles,
    watch: &mut Seen,
) {
    let run_changed = watch.changed(game.revision());
    let now = visual.seconds;
    // A flight is kept until its puff of dust has settled.
    let content = game.world.content();
    let puff = (content.ids().missile_puff).map_or(0.0, |id| content.particles().kind(id).life[1]);
    let settled = |f: &Flight| now >= f.arrival() + puff;
    if missiles.flights.iter().any(settled) {
        missiles.flights.retain(|f| !settled(f));
    }
    if !run_changed {
        return;
    }
    missiles.flights.clear();
    let turn = game.world.turn();
    if missiles.turn.replace(turn) == Some(turn) {
        return;
    }
    let events = &game.last_outcome.events;
    missiles.start(content, events, now, visual.frozen, effects.motion, turn);
}

/// This frame's moving lights (burning missiles in flight) and the lights held back until a
/// burning missile arrives, for the visual lighting.
pub(super) fn lights(
    game: &Tracked<Game>,
    visual: &VisualTime,
    missiles: &Missiles,
    transients: &mut Transients,
) {
    let content = game.world.content();
    let time = visual.seconds;
    let mut now = Transients::default();
    for f in &missiles.flights {
        let Some(burning) = content.object(f.object).burning else {
            continue;
        };
        if let Some(at) = f.at(time) {
            now.lights.push(TransientLight {
                at: at + Vec2::splat(0.5),
                preset: burning.light,
                key: f.key,
            });
        }
        if time < f.arrival()
            && let Some(p) = f.lands
        {
            now.held.push((p, burning.light));
        }
    }
    if *transients != now {
        *transients = now;
    }
}

/// The turn on screen of a glyph drawn pointing right that flies `way` (in cells), on cells of
/// `size` pixels: clockwise, y down.
fn screen_turn(way: Vec2, size: Vec2) -> f32 {
    let px = way * size;
    px.y.atan2(px.x)
}

/// Draws the missiles in flight and their trails on top of the creatures, and places their
/// embers' and puffs' emitters (the layer over the creatures). `marks` gets the cells burning
/// missiles were seen over: their embers show there too, in the dark.
pub(super) fn emit(
    game: &Tracked<Game>,
    grid: &MapGrid,
    visual: &VisualTime,
    effects: &Effects,
    settings: &Tracked<Settings>,
    missiles: &Missiles,
    free: &mut FreeGlyphs,
    placer: Placer,
    out: &mut Emitters,
    marks: &mut Vec<Pos>,
) {
    if missiles.flights.is_empty() {
        return;
    }
    let view = game.world.perception();
    let content = view.content();
    let time = visual.seconds;
    let paint = |c: Rgb| settings.palette.apply(c, Role::Fg);
    // The puff of dust where a missile comes down or strikes: a kind the game names
    // (`missile_puff`, `content/required.rs`).
    let puff = content.ids().missile_puff;
    for f in &missiles.flights {
        let def = content.object(f.object);
        // A burning missile's particles show over the dark cells it was seen over too.
        let marked = if def.burning.is_some() {
            marks.extend(&f.seen);
            EMITTER_MARKED
        } else {
            0
        };
        // Where it shows: over the cells the player sees, and a burning one over every cell it
        // was seen flying over.
        let shows = |p: Pos| view.is_visible(p) || (def.burning.is_some() && f.seen.contains(&p));
        if effects.particles {
            if f.flies {
                let flight = |e: &&Placement| e.on == ParticleTrigger::Flight;
                for (i, e) in def.particles.iter().filter(flight).enumerate() {
                    let span = (f.start, f.start + f.seconds);
                    let row = placer.row(e, key(f.key, i + 1), f.from);
                    out.push(row.trail(f.to, span, EASE).with(marked));
                }
            }
            if let Some(puff) = puff
                && f.end != MissileEnd::Unseen
            {
                let row = placer.of_kind(puff, true, key(f.key, 0), f.to);
                out.push(row.burst(f.arrival()).with(marked));
            }
        }
        let Some(at) = f.at(time) else {
            continue;
        };
        let x = (time - f.start) / f.seconds;
        let alpha = particles::fade(x, FADE);
        let base = particles::linear(paint(def.fg));
        // A burning missile is light; anything else is lit where it flies. Either is kept in
        // display range, and a burning one glows.
        let shade = |g: FreeGlyph, at: Vec2| {
            let g = match def.burning {
                Some(_) => FreeGlyph {
                    light: GlyphLight::Light,
                    ..g
                },
                None => g.lit(at, at, ACTOR_FLOOR),
            };
            let glows = def.burning.is_some() && effects.glow;
            FreeGlyph {
                glow: Some(if glows { def.glow } else { 0.0 }),
                ..g
            }
        };
        let faded = |opacity: f32| LinearRgba {
            alpha: alpha * opacity,
            ..base
        };
        for &(back, opacity) in &TRAIL {
            let behind = at - f.way * back;
            if f.way != Vec2::ZERO && shows(cell_under(behind)) {
                let g = FreeGlyph {
                    scale: 0.8,
                    ..FreeGlyph::upright(grid.to_screen(behind), TRAIL_GLYPH, faded(opacity))
                };
                free.push(shade(g, behind));
            }
        }
        if !shows(cell_under(at)) {
            continue;
        }
        let turn = if def.spins {
            let sense = if f.way.x < 0.0 { -1.0 } else { 1.0 };
            sense * SPIN * (time - f.start)
        } else if def.missile.is_some() {
            screen_turn(f.way, grid.cell)
        } else {
            0.0
        };
        let ch = def.missile.unwrap_or(def.glyph);
        let g = FreeGlyph {
            turn,
            ..FreeGlyph::upright(grid.to_screen(at), ch, faded(1.0))
        };
        free.push(shade(g, at));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::CONTENT;
    use ascmearc_core::content::ObjectId;

    fn flight(from: Option<(i32, i32)>, path: &[(i32, i32)], end: MissileEnd) -> Flight {
        let path: Vec<Pos> = path.iter().map(|&(x, y)| Pos::new(x, y)).collect();
        let from = from.map(|(x, y)| Pos::new(x, y));
        Flight::new(ObjectId(0), from, &path, end).expect("a flight")
    }

    #[test]
    fn missiles_fly_from_the_shooters_edge_to_where_they_end() {
        let f = flight(
            Some((2, 5)),
            &[(3, 5), (4, 5), (5, 5), (6, 5), (7, 5)],
            MissileEnd::Fell,
        );
        assert_eq!(
            f.from,
            Vec2::new(2.5, 5.0),
            "the edge of the shooter's cell"
        );
        assert_eq!(f.to, Vec2::new(7.0, 5.0), "comes to rest on the last cell");
        assert_eq!(f.way, Vec2::X);
        assert!((f.seconds - 4.5 / SPEED).abs() < 1e-6);
        assert_eq!(f.lands, Some(Pos::new(7, 5)));
        assert_eq!(f.at(-0.01), None, "not yet");
        assert_eq!(f.at(0.0), Some(f.from));
        let mid = f.at(f.seconds * 0.5).expect("in flight");
        assert!(
            mid.x > 4.75 && mid.x < 6.0,
            "eased out: past halfway at half time"
        );
        assert_eq!(f.at(f.seconds), None, "arrived");
        // Striking someone, it stops short of their center; flying out of sight, it leaves the
        // last cell seen. Seen only from the second cell on, it comes into view there.
        let struck = flight(Some((2, 5)), &[(3, 5), (4, 5)], MissileEnd::Struck);
        assert_eq!(struck.to, Vec2::new(3.7, 5.0));
        let gone = flight(None, &[(3, 5), (4, 6)], MissileEnd::Unseen);
        assert_eq!(gone.lands, None);
        let way = Vec2::new(1.0, 1.0).normalize();
        assert!((gone.from - (Vec2::new(3.0, 5.0) - way * 0.5)).length() < 1e-5);
        assert!((gone.to - (Vec2::new(4.0, 6.0) + way * 0.5)).length() < 1e-5);
        let short = flight(Some((1, 1)), &[(2, 1)], MissileEnd::Fell);
        assert_eq!(short.seconds, MIN_SECONDS);
    }

    #[test]
    fn a_turns_missiles_fly_one_after_another_and_hold_back_what_they_land_as() {
        let missile = |x: i32| Event::Missile {
            object: ObjectId(3),
            from: Some(Pos::new(0, 0)),
            path: (1..=x).map(|i| Pos::new(i, 0)).collect(),
            end: MissileEnd::Fell,
        };
        let mut m = Missiles::default();
        m.start(&CONTENT, &[missile(6), missile(3)], 10.0, false, true, 1);
        let (a, b) = (&m.flights[0], &m.flights[1]);
        assert_eq!(a.start, 10.0);
        assert!((b.start - (a.arrival() + GAP)).abs() < 1e-6);
        assert_ne!(a.key, b.key);
        assert_eq!(m.arriving(10.0).len(), 2);
        assert_eq!(m.arriving(a.arrival()), [(Pos::new(3, 0), ObjectId(3))]);
        assert!(m.arriving(b.arrival()).is_empty());
        // Frozen: all halfway at once. Without motion: nothing flies, everything is there.
        let mut m = Missiles::default();
        m.start(&CONTENT, &[missile(6), missile(3)], 10.0, true, true, 1);
        for f in &m.flights {
            assert!((f.start - (10.0 - f.seconds * 0.5)).abs() < 1e-6);
        }
        let mut m = Missiles::default();
        m.start(&CONTENT, &[missile(6)], 10.0, false, false, 1);
        assert_eq!(m.flights[0].at(10.0), None);
        assert!(m.arriving(10.0).is_empty());
    }

    #[test]
    fn glyphs_turn_along_the_flight_on_screen() {
        let size = Vec2::new(10.0, 20.0);
        assert_eq!(screen_turn(Vec2::X, size), 0.0);
        assert!((screen_turn(Vec2::Y, size) - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        // A diagonal step is steeper on screen than 45°: cells are taller than wide.
        let diagonal = screen_turn(Vec2::new(1.0, -1.0).normalize(), size);
        assert!((diagonal - (-2.0f32).atan()).abs() < 1e-6);
    }
}
