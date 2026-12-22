//! A death that morphs (design `fx-eye-candy` 4.9): a creature seen dying
//! does not vanish between two frames. From when the killing blow lands its glyph becomes the
//! corpse that appears on its cell: the shape between the two (the free glyphs' morph,
//! `render/free_glyph.rs::Morph`), slumping along a short curve away from the blow and back into
//! the cell, its colour going from the creature's to the corpse's. At the end the map draws the
//! corpse as any object. With no corpse there, the morph goes into whatever the map then draws
//! on top of the pile (a drop, what lay there before); with nothing there (or a trap, a chest,
//! stairs, whose glyph the map keeps), the glyph sinks a couple of pixels and fades instead.
//!
//! Eye candy only, from the perception snapshot and the turn's perceived events: the snapshot no
//! longer has a creature once it is dead, so [`Dying`] remembers each seen creature's glyph and
//! colour as the last turn showed it, and a perceived `Event::Died` of one of them (not the
//! player) starts a [`Fade`] where it died, when the blow that killed it lands on screen
//! (`ui/moments.rs`: the killer's lunge reaching it, the arrow arriving); until then the glyph
//! stays as it was. What the death left (the objects there now that were not there under it the
//! turn before: its corpse, its drops) is not drawn until the blow lands, and a morph's whole
//! pile not until the morph ends ([`Dying::left`]), so the creature never stands on its own
//! corpse and the morph lands on a clear cell. A creature not seen the turn before (a run loaded
//! or replayed onto its death) just vanishes. The next turn lands
//! the deaths still waiting. With the `motion` effect off (reduced effects)
//! there is neither: the corpse shows at once. A level change ends them all. With frozen visual
//! time (`--freeze-time T`) the last turn's began at visual time 0, so a capture shows the moment
//! `T` seconds in (past [`MORPH_SECONDS`], nothing).

use super::moments;
use super::motion::ease_out;
use crate::client::watch::{Seen, Tracked};
use crate::game::Game;
use crate::looks::ShapeLight;
use crate::render::color::LinearRgba;
use crate::render::free_glyph::{FreeGlyph, FreeGlyphs, Morph};
use crate::render::grid::MapGrid;
use crate::render::lighting::ACTOR_FLOOR;
use crate::render::{Effects, VisualTime};
use crate::settings::{Role, Settings};
use ascmearc_core::color::Rgb;
use ascmearc_core::content::{Content, ObjectId};
use ascmearc_core::perception::CellView;
use ascmearc_core::world::ActorId;
use ascmearc_core::{Event, Pos};
use ascmearc_shade::TERRAIN_FLOOR;
use glam::Vec2;

/// How long a dead creature's glyph takes to become its corpse, in seconds of visual time.
pub const MORPH_SECONDS: f32 = 0.2;
/// The curve's bend (a quadratic Bézier from the cell back to it), in cells: sideways away
/// from the blow, and down. The glyph is furthest out halfway, at half of this.
const SLUMP: Vec2 = Vec2::new(0.3, 0.36);
/// How far the glyph leans over halfway (radians), towards where it slumps.
const TILT: f32 = 0.3;
/// How long the fallback takes to sink and fade, in seconds of visual time.
pub const FADE_SECONDS: f32 = 0.25;
/// How far it sinks, in cell heights (about two pixels at scale 1).
const SINK: f32 = 0.09;

/// A seen creature's glyph as the last turn showed it, where, and what lay under it.
#[derive(Clone, Debug, PartialEq)]
struct Last {
    actor: ActorId,
    glyph: char,
    fg: Rgb,
    at: Pos,
    under: Vec<ObjectId>,
}

/// A cell as the turn shows it, for a death there: its pile, and the glyph and colour the map
/// draws for the pile's top (`None` with no pile, or where the map draws something else: a
/// trap, a chest, stairs).
#[derive(Clone, Debug, Default, PartialEq)]
struct Ground {
    pile: Vec<ObjectId>,
    top: Option<(char, Rgb)>,
}

/// A dead creature's glyph on its way out where it died, and what the map holds back for it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Fade {
    glyph: char,
    fg: Rgb,
    at: Pos,
    /// When the blow lands, in visual time.
    start: f32,
    /// The glyph and colour it morphs into; `None`: it sinks and fades.
    into: Option<(char, Rgb)>,
    /// The side it slumps to: 1 right, -1 left (away from the killing blow).
    side: f32,
    /// What the map does not draw yet (one stack each): until the blow lands for a fade, until
    /// the morph ends for a morph.
    held: Vec<ObjectId>,
}

/// How a [`Fade`] is drawn at a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Look {
    /// From the cell, in cells (down is positive).
    offset: Vec2,
    /// Radians, the free glyphs' `turn`.
    turn: f32,
    alpha: f32,
    /// How far the morph is (0 with none): its shape, colour, and light.
    t: f32,
}

impl Fade {
    fn seconds(&self) -> f32 {
        if self.into.is_some() {
            MORPH_SECONDS
        } else {
            FADE_SECONDS
        }
    }

    fn look(&self, time: f32) -> Look {
        let x = ((time - self.start) / self.seconds()).clamp(0.0, 1.0);
        if self.into.is_none() {
            return Look {
                offset: Vec2::new(0.0, SINK * ease_out(x)),
                turn: 0.0,
                alpha: (1.0 - x).powi(2),
                t: 0.0,
            };
        }
        // Eased at both ends: it gives under the blow, and settles as the corpse.
        let t = x * x * (3.0 - 2.0 * x);
        // The quadratic Bézier from the cell back to the cell through the bend: 2t(1 - t) of it.
        let out = 2.0 * t * (1.0 - t);
        Look {
            offset: Vec2::new(SLUMP.x * self.side, SLUMP.y) * out,
            turn: TILT * self.side * 2.0 * out,
            alpha: 1.0,
            t,
        }
    }

    fn is_done(&self, time: f32) -> bool {
        time >= self.start + self.seconds()
    }

    /// Whether the map still holds back [`Fade::held`] at `time`.
    fn holds(&self, time: f32) -> bool {
        match self.into {
            Some(_) => !self.is_done(time),
            None => time < self.start,
        }
    }
}

/// The seen creatures as the last turn showed them, and the running morphs and fades.
#[derive(Debug, Default)]
pub(super) struct Dying {
    seen: Vec<Last>,
    fades: Vec<Fade>,
    /// The turn whose events were read last.
    turn: Option<u64>,
}

impl Dying {
    /// Whether `actor` was in sight the turn before.
    pub(super) fn saw(&self, actor: ActorId) -> bool {
        self.seen.iter().any(|l| l.actor == actor)
    }

    /// Starts a morph (or a fade) for each perceived death of a creature in `seen` (the
    /// player's excepted), when the blow that killed it lands in a turn shown at `start`
    /// (`ui/moments.rs`: until then its glyph stays as it was); those of the turn
    /// before still waiting start now, and a level change ends them all. `ground` is a cell as
    /// the turn shows it.
    fn start(
        &mut self,
        content: &Content,
        events: &[Event],
        player: ActorId,
        start: f32,
        ground: impl Fn(Pos) -> Ground,
    ) {
        for fade in &mut self.fades {
            fade.start = fade.start.min(start);
        }
        let moments = moments::moments(content, events, true);
        for (i, event) in events.iter().enumerate() {
            match *event {
                Event::Died { actor, at, .. } if actor != player => {
                    let Some(last) = self.seen.iter().find(|l| l.actor == actor) else {
                        continue;
                    };
                    let Ground { pile, top } = ground(at);
                    let held = match top {
                        Some(_) => pile,
                        // Died elsewhere than it stood: what lay there before is not known.
                        None if last.at == at => new_in(pile, &last.under),
                        None => Vec::new(),
                    };
                    let from = match killing_blow(events, i).map(|b| &events[b]) {
                        Some(Event::Attacked { from, .. }) => Some(*from),
                        _ => None,
                    };
                    let side = match from {
                        Some(from) if from.x > at.x => -1.0,
                        _ => 1.0,
                    };
                    self.fades.push(Fade {
                        glyph: last.glyph,
                        fg: last.fg,
                        at,
                        start: start + moments[i].lands,
                        into: top,
                        side,
                        held,
                    });
                }
                Event::LevelChanged { .. } => self.fades.clear(),
                _ => {}
            }
        }
    }

    /// What the map does not draw yet at `time`, where (one stack of the pile each): what a
    /// death left before its blow lands, a morph's pile until the morph ends.
    pub(super) fn left(&self, time: f32) -> Vec<(Pos, ObjectId)> {
        (self.fades.iter())
            .filter(|f| f.holds(time))
            .flat_map(|f| f.held.iter().map(|&o| (f.at, o)))
            .collect()
    }

    /// Where a dying glyph is still drawn at `time` (its morph or fade not done).
    pub(super) fn cells(&self, time: f32) -> Vec<Pos> {
        (self.fades.iter())
            .filter(|f| !f.is_done(time))
            .map(|f| f.at)
            .collect()
    }
}

/// The blow that killed: the last blow that landed on the creature of the death `events[i]`
/// (an `Event::Died`) before it, if one did (not for a trap's spell or bleeding).
fn killing_blow(events: &[Event], i: usize) -> Option<usize> {
    let Event::Died { actor, .. } = events[i] else {
        return None;
    };
    events[..i].iter().rposition(|e| {
        matches!(*e, Event::Attacked { target, strike: Some(s), .. } if target == actor && s.is_hit())
    })
}

/// The stacks of `now` beyond those of `before` (as many of each object as `now` has more).
fn new_in(now: Vec<ObjectId>, before: &[ObjectId]) -> Vec<ObjectId> {
    let mut before = before.to_vec();
    (now.into_iter())
        .filter(|o| match before.iter().position(|b| b == o) {
            Some(i) => {
                before.swap_remove(i);
                false
            }
            None => true,
        })
        .collect()
}

/// Reads a new turn: its perceived deaths start morphs or fades (with `motion` on), and the
/// creatures it shows are remembered for the next.
pub(super) fn track(
    game: &Tracked<Game>,
    visual: &VisualTime,
    effects: &Effects,
    dying: &mut Dying,
    watch: &mut Seen,
) {
    let now = visual.seconds;
    if dying.fades.iter().any(|f| f.is_done(now)) {
        dying.fades.retain(|f| !f.is_done(now));
    }
    if !watch.changed(game.revision()) {
        return;
    }
    let turn = game.world.turn();
    let view = game.world.perception();
    let content = view.content();
    if dying.turn.replace(turn) != Some(turn) {
        if effects.motion {
            // Frozen, the fades began at visual time 0: the freeze names their moment. A fade
            // never ends in frozen time, so the last turn's replace the ones before.
            let start = if visual.frozen {
                dying.fades.clear();
                0.0
            } else {
                now
            };
            let events = &game.last_outcome.events;
            // The pile's top as `draw_map` draws it, where it draws the pile's top.
            let ground = |p: Pos| {
                let stacks = view.objects(p);
                let plain = match view.cell(p) {
                    CellView::Visible(t) => {
                        content.terrain(t).stairs.is_none()
                            && view.trap(p).is_none()
                            && view.chest_at(p).is_none()
                            && view.below(p).is_none()
                    }
                    _ => false,
                };
                Ground {
                    pile: stacks.iter().map(|s| s.object).collect(),
                    top: (stacks.first())
                        .filter(|_| plain)
                        .map(|s| (content.object(s.object).glyph, view.lore().fg(s))),
                }
            };
            dying.start(content, events, game.world.player_id(), start, ground);
        } else {
            dying.fades.clear();
        }
    }
    dying.seen.clear();
    dying.seen.extend(view.actors().iter().map(|a| Last {
        actor: a.id,
        glyph: a.glyph(content),
        fg: (super::glyphs::bands(&view, a).first().copied()).unwrap_or(a.fg(content)),
        at: a.pos,
        under: view.objects(a.pos).iter().map(|s| s.object).collect(),
    }));
}

/// Puts the dying glyphs on the free-glyph layer, under the living creatures: palette-mapped
/// and lit where they died, as a creature there would be; a morph's colour and light go to its
/// corpse's (lit as the map lights an object) as its shape does.
pub(super) fn emit(
    grid: &MapGrid,
    visual: &VisualTime,
    settings: &Settings,
    shape: &ShapeLight,
    dying: &Dying,
    free: &mut FreeGlyphs,
) {
    let linear = |c: Rgb| {
        let c = settings.palette.apply(c, Role::Fg);
        LinearRgba::from_srgb_u8(c.r, c.g, c.b)
    };
    for fade in &dying.fades {
        if fade.is_done(visual.seconds) {
            continue;
        }
        let look = fade.look(visual.seconds);
        let at = Vec2::new(fade.at.x as f32, fade.at.y as f32);
        let mut color = linear(fade.fg);
        if let Some((_, into)) = fade.into {
            let [a, b] = [color.to_f32_array(), linear(into).to_f32_array()];
            let mix = |i: usize| a[i] + (b[i] - a[i]) * look.t;
            color = LinearRgba::rgb(mix(0), mix(1), mix(2));
        }
        let floor = ACTOR_FLOOR + (TERRAIN_FLOOR - ACTOR_FLOOR) * look.t;
        color.alpha *= look.alpha;
        let glyph = FreeGlyph {
            turn: look.turn,
            morph: fade.into.map(|(into, _)| Morph { into, t: look.t }),
            ..FreeGlyph::upright(grid.to_screen(at + look.offset), fade.glyph, color)
        };
        free.push(glyph.shaped(shape.map).lit(at + look.offset, at, floor));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::Client;
    use crate::frontend::{GlyphInstance, InputEvent};
    use crate::test_support::CONTENT;
    use ascmearc_core::Action;
    use clap::Parser;

    fn died(actor: u32, at: (i32, i32)) -> Event {
        Event::Died {
            actor: ActorId(actor),
            at: Pos::new(at.0, at.1),
            of: None,
        }
    }

    fn last(actor: u32, glyph: char) -> Last {
        Last {
            actor: ActorId(actor),
            glyph,
            fg: Rgb::new(0x80, 0x60, 0x40),
            at: Pos::new(5, 6),
            under: Vec::new(),
        }
    }

    /// Nothing lies anywhere.
    fn bare(_: Pos) -> Ground {
        Ground::default()
    }

    const CORPSE: (char, Rgb) = ('%', Rgb::new(0xa0, 0x30, 0x30));

    /// A corpse (object 7) lies on (5, 6), the map drawing it as `CORPSE`.
    fn corpse(p: Pos) -> Ground {
        assert_eq!(p, Pos::new(5, 6));
        Ground {
            pile: vec![ObjectId(7)],
            top: Some(CORPSE),
        }
    }

    #[test]
    fn only_creatures_seen_the_turn_before_fade_and_never_the_player() {
        let mut dying = Dying {
            seen: vec![last(0, '@'), last(3, 'r'), last(4, 'k')],
            ..Dying::default()
        };
        let events = [died(0, (1, 1)), died(3, (5, 6)), died(9, (2, 2))];
        dying.start(&CONTENT, &events, ActorId(0), 1.0, bare);
        assert_eq!(dying.fades.len(), 1);
        let fade = &dying.fades[0];
        assert_eq!((fade.glyph, fade.at), ('r', Pos::new(5, 6)));
        // A level change ends them.
        let changed = Event::LevelChanged {
            from: "a".into(),
            to: "b".into(),
        };
        dying.start(&CONTENT, &[changed], ActorId(0), 1.1, bare);
        assert!(dying.fades.is_empty());
    }

    fn killed(kind: ascmearc_core::AttackKind, from: (i32, i32)) -> Event {
        Event::Attacked {
            attacker: ActorId(4),
            target: ActorId(3),
            kind,
            from: Pos::new(from.0, from.1),
            to: Pos::new(5, 6),
            strike: Some(ascmearc_core::combat::Strike::Hit { critical: false }),
            with: None,
            damage: None,
            natural: None,
            caught: None,
        }
    }

    // The morph begins when the killing blow lands (the glyph whole and still until then),
    // and ends exactly on the corpse: its glyph, back in the cell, upright; then it is over and
    // the map draws the corpse.
    #[test]
    fn a_morph_starts_when_the_killing_blow_lands_and_ends_on_the_corpse() {
        use ascmearc_core::{AttackKind, MissileEnd};
        let shot = Event::Missile {
            object: ObjectId(0),
            from: Some(Pos::new(0, 6)),
            path: (1..=5).map(|x| Pos::new(x, 6)).collect(),
            end: MissileEnd::Struck,
        };
        let melee = vec![killed(AttackKind::Melee, (4, 6)), died(3, (5, 6))];
        let ranged = vec![shot, killed(AttackKind::Ranged, (0, 6)), died(3, (5, 6))];
        let still = Look {
            offset: Vec2::ZERO,
            turn: 0.0,
            alpha: 1.0,
            t: 0.0,
        };
        for events in [melee, ranged] {
            let lands = moments::moments(&CONTENT, &events, true)[events.len() - 1].lands;
            assert!(lands > 0.0, "the blow takes a moment to land");
            let mut dying = Dying {
                seen: vec![last(3, 'r')],
                ..Dying::default()
            };
            dying.start(&CONTENT, &events, ActorId(0), 1.0, corpse);
            let fade = &dying.fades[0];
            assert_eq!((fade.start, fade.into), (1.0 + lands, Some(CORPSE)));
            assert_eq!(fade.look(1.0), still);
            assert_eq!(fade.look(1.0 + lands - 0.001), still);
            assert_eq!(fade.look(1.0 + lands), still);
            let mid = fade.look(1.0 + lands + MORPH_SECONDS / 2.0);
            assert!((mid.t - 0.5).abs() < 1e-4, "halfway: {}", mid.t);
            // Struck from the left: it slumps right and down, leaning over.
            assert!(mid.offset.x > 0.0 && mid.offset.y > 0.0 && mid.turn > 0.0);
            let end = fade.look(1.0 + lands + MORPH_SECONDS);
            assert_eq!(
                (end.offset, end.turn, end.alpha, end.t),
                (Vec2::ZERO, 0.0, 1.0, 1.0)
            );
            assert!(!fade.is_done(1.0 + lands + MORPH_SECONDS - 0.01));
            assert!(fade.is_done(1.0 + lands + MORPH_SECONDS));
            // The corpse is held back until the morph has become it.
            let at = Pos::new(5, 6);
            assert_eq!(dying.left(1.0), [(at, ObjectId(7))]);
            assert_eq!(dying.left(1.0 + lands + MORPH_SECONDS - 0.01).len(), 1);
            assert!(dying.left(1.0 + lands + MORPH_SECONDS).is_empty());
            // Its cell is the dying glyph's until the morph is done.
            assert_eq!(dying.cells(1.0), [at]);
            assert_eq!(dying.cells(1.0 + lands + MORPH_SECONDS - 0.01), [at]);
            assert!(dying.cells(1.0 + lands + MORPH_SECONDS).is_empty());
        }
        // Struck from the right, it slumps left.
        let events = [killed(AttackKind::Melee, (6, 6)), died(3, (5, 6))];
        let mut dying = Dying {
            seen: vec![last(3, 'r')],
            ..Dying::default()
        };
        dying.start(&CONTENT, &events, ActorId(0), 0.0, corpse);
        let lands = moments::moments(&CONTENT, &events, true)[1].lands;
        let mid = dying.fades[0].look(lands + MORPH_SECONDS / 2.0);
        assert!(mid.offset.x < 0.0 && mid.turn < 0.0);
    }

    // With nothing on the cell, or nothing the map draws as the pile's top (stairs, a trap),
    // there is nothing to become: the glyph sinks and fades.
    #[test]
    fn with_nothing_to_become_it_fades() {
        let events = [died(3, (5, 6))];
        let under_a_trap = |_: Pos| Ground {
            pile: vec![ObjectId(7)],
            top: None,
        };
        for ground in [bare as fn(Pos) -> Ground, under_a_trap] {
            let mut dying = Dying {
                seen: vec![last(3, 'r')],
                ..Dying::default()
            };
            dying.start(&CONTENT, &events, ActorId(0), 1.0, ground);
            let fade = &dying.fades[0];
            assert_eq!(fade.into, None);
            assert!(fade.look(1.1).alpha < 1.0, "fading");
            assert!(fade.is_done(1.0 + FADE_SECONDS));
            assert_eq!(dying.cells(1.1), [Pos::new(5, 6)]);
            assert!(dying.cells(1.0 + FADE_SECONDS).is_empty());
        }
    }

    // What a fading death left (the corpse, a second dagger) is not drawn until its blow
    // lands, then it is; what lay under the creature before (a dagger) always is; a creature
    // that died elsewhere than it stood leaves nothing hidden. A morph holds its whole pile.
    #[test]
    fn what_a_death_left_shows_when_the_blow_lands() {
        use ascmearc_core::AttackKind;
        let (corpse, dagger, bone) = (ObjectId(7), ObjectId(2), ObjectId(5));
        let events = vec![killed(AttackKind::Melee, (4, 6)), died(3, (5, 6))];
        let lands = moments::moments(&CONTENT, &events, true)[1].lands;
        let mut rat = last(3, 'r');
        rat.under = vec![dagger, bone];
        let pile = |top| {
            move |p: Pos| {
                assert_eq!(p, Pos::new(5, 6));
                Ground {
                    pile: vec![corpse, dagger, bone, dagger],
                    top,
                }
            }
        };
        let mut dying = Dying {
            seen: vec![rat.clone()],
            ..Dying::default()
        };
        dying.start(&CONTENT, &events, ActorId(0), 1.0, pile(None));
        let at = Pos::new(5, 6);
        assert_eq!(dying.left(1.0), [(at, corpse), (at, dagger)]);
        assert_eq!(dying.left(1.0 + lands - 0.001).len(), 2);
        assert!(dying.left(1.0 + lands).is_empty(), "shown when it lands");

        let mut morph = Dying {
            seen: vec![rat.clone()],
            ..Dying::default()
        };
        morph.start(&CONTENT, &events, ActorId(0), 1.0, pile(Some(CORPSE)));
        assert_eq!(morph.left(1.0 + lands).len(), 4, "the whole pile");

        rat.at = Pos::new(4, 6);
        let mut moved = Dying {
            seen: vec![rat],
            ..Dying::default()
        };
        moved.start(&CONTENT, &events, ActorId(0), 1.0, pile(None));
        assert!(moved.left(1.0).is_empty());
    }

    #[test]
    fn a_fade_sinks_a_little_and_is_gone_after_a_quarter_second() {
        let fade = Fade {
            glyph: 'r',
            fg: Rgb::WHITE,
            at: Pos::new(1, 1),
            start: 2.0,
            into: None,
            side: 1.0,
            held: Vec::new(),
        };
        let look = |t| {
            let l = fade.look(t);
            (l.offset.y, l.alpha)
        };
        assert_eq!(look(2.0), (0.0, 1.0));
        let (sink, alpha) = look(2.0 + FADE_SECONDS / 2.0);
        assert!(
            sink > SINK / 2.0 && sink < SINK,
            "eased: most of the way down"
        );
        assert!((alpha - 0.25).abs() < 1e-5);
        assert_eq!(look(2.0 + FADE_SECONDS), (SINK, 0.0));
        assert!(!fade.is_done(2.0 + FADE_SECONDS - 0.01) && fade.is_done(2.0 + FADE_SECONDS));
    }

    /// The free glyphs a client in the arena shows (the glyphs last sent) after a frame of the
    /// start and a wait, at visual time 0 and `later`; with `death`, the wait's events are
    /// said to be the death of the first creature in sight other than the player.
    fn glyph_frames(death: bool, flags: &[&str], later: f32) -> [Vec<GlyphInstance>; 2] {
        let content = crate::test_support::CONTENT.clone();
        let world = ascmearc_core::World::new(content.clone(), "arena", None).expect("a run");
        let game = crate::game::Game::from_world(world, "dying".into());
        let args =
            crate::cli::Args::parse_from(["ascmearc", "--capture", "shot.png"].iter().chain(flags));
        let mut client = Client::for_test(&args, content, Some(game));
        let resized = InputEvent::Resized {
            size: [960, 540],
            scale: 1.0,
        };
        let mut sent = client
            .frame(&[resized], 0.0)
            .glyphs
            .instances
            .expect("quads");
        let run = client.run_mut().expect("a run");
        run.apply(&Action::Wait);
        if death {
            let view = run.world.perception();
            let player = run.world.player_id();
            let other = view.actors().iter().find(|a| a.id != player);
            let other = other.expect("a creature in sight in the arena");
            let (actor, at) = (other.id, other.pos);
            run.last_outcome.events = vec![Event::Died {
                actor,
                at,
                of: None,
            }];
        }
        let mut shown = [Vec::new(), Vec::new()];
        for (i, dt) in [0.0, later].into_iter().enumerate() {
            if let Some(quads) = client.frame(&[], dt).glyphs.instances {
                sent = quads;
            }
            shown[i] = sent.clone();
        }
        shown
    }

    /// The next turn completes the last: a death still waiting for its blow falls at once, so
    /// that nothing dead stands on as the player plays on.
    #[test]
    fn a_new_turn_lands_the_deaths_still_waiting() {
        use ascmearc_core::AttackKind;
        let events = [killed(AttackKind::Melee, (4, 6)), died(3, (5, 6))];
        let mut dying = Dying {
            seen: vec![last(3, 'r')],
            ..Dying::default()
        };
        dying.start(&CONTENT, &events, ActorId(0), 1.0, corpse);
        assert!(dying.fades[0].start > 1.01, "waiting");
        dying.start(&CONTENT, &[], ActorId(0), 1.01, bare);
        assert_eq!(dying.fades[0].start, 1.01);
        dying.start(&CONTENT, &[], ActorId(0), 1.1, bare);
        assert_eq!(dying.fades[0].start, 1.01, "one under way goes on");
    }

    // The client: a creature seen the turn before and seen dying leaves its glyph fading in
    // the frame the turn is shown, gone after the fade's time; with reduced effects, never.
    #[test]
    fn the_client_fades_a_death_and_then_not() {
        let later = MORPH_SECONDS + 0.05;
        let [dying, after] = glyph_frames(true, &[], later);
        let [plain, plain_after] = glyph_frames(false, &[], later);
        assert!(dying.len() > plain.len(), "one glyph more: the fading one");
        assert_eq!(after, plain_after, "the fade is over after its time");

        let reduced = ["--reduced-effects"];
        let [dying, _] = glyph_frames(true, &reduced, later);
        let [plain, _] = glyph_frames(false, &reduced, later);
        assert_eq!(dying, plain, "no fade with reduced effects");
    }
}
