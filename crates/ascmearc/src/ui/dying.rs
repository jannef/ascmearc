//! A death that fades (design `fx-eye-candy` 4.9): a creature seen dying does not vanish between
//! two frames; its glyph sinks a couple of pixels and fades over a quarter second, and what it
//! left on the cell (a corpse, its drops) shows through from when the killing blow lands.
//!
//! Eye candy only, from the perception snapshot and the turn's perceived events: the snapshot no
//! longer has a creature once it is dead, so [`Dying`] remembers each seen creature's glyph and
//! colour as the last turn showed it, and a perceived `Event::Died` of one of them (not the
//! player) starts a [`Fade`] of that glyph where it died, when the blow that killed it lands on
//! screen (`ui/blows.rs`: the killer's lunge reaching it, the arrow arriving); until then the
//! glyph stays as it was, and what the death left on the cell (the objects there now that were
//! not there under it the turn before: its corpse, its drops) is not drawn yet
//! ([`Dying::left`]), so the creature does not stand on its own corpse; what lay there before
//! always shows. A creature not seen the turn before (a
//! run loaded or replayed onto its death) just vanishes, as before. With the `motion` effect off
//! (reduced effects) there is no fade. A level change ends every fade. With frozen visual time
//! (`--freeze-time T`) the last turn's fades began at visual time 0, so a capture shows the
//! moment `T` seconds in (past [`FADE_SECONDS`], nothing).

use super::motion::ease_out;
use super::{blows, glyphs};
use crate::client::watch::{Seen, Tracked};
use crate::game::Game;
use crate::render::color::LinearRgba;
use crate::render::free_glyph::{FreeGlyph, FreeGlyphs};
use crate::render::grid::MapGrid;
use crate::render::lighting::{ACTOR_FLOOR, VisualLight};
use crate::render::{Effects, VisualTime};
use crate::settings::{Role, Settings};
use ascmearc_core::color::Rgb;
use ascmearc_core::content::ObjectId;
use ascmearc_core::world::ActorId;
use ascmearc_core::{Event, Pos};
use glam::Vec2;

/// How long a dead creature's glyph takes to sink and fade, in seconds of visual time.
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

/// A dead creature's glyph fading where it died, and what its death left there.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Fade {
    glyph: char,
    fg: Rgb,
    at: Pos,
    start: f32,
    left: Vec<ObjectId>,
}

impl Fade {
    /// How it is drawn at `time`: how far it has sunk (cell heights), and how opaque it is:
    /// fading fast at first, so what lies under it reads again soon.
    fn look(&self, time: f32) -> (f32, f32) {
        let x = ((time - self.start) / FADE_SECONDS).clamp(0.0, 1.0);
        (SINK * ease_out(x), (1.0 - x).powi(2))
    }

    fn is_done(&self, time: f32) -> bool {
        time - self.start >= FADE_SECONDS
    }
}

/// The seen creatures as the last turn showed them, and the running fades.
#[derive(Debug, Default)]
pub(super) struct Dying {
    seen: Vec<Last>,
    fades: Vec<Fade>,
    /// The turn whose events were read last.
    turn: Option<u64>,
}

impl Dying {
    /// Starts a fade for each perceived death of a creature in `seen` (the player's excepted),
    /// when the blow that killed it lands in a turn shown at `start` ([`blows::death_lands`]:
    /// until then its glyph stays as it was); a level change ends them all. `pile` is what lies
    /// on a cell now: what is new under a creature that died where it stood is what it left.
    fn start(
        &mut self,
        events: &[Event],
        player: ActorId,
        start: f32,
        pile: impl Fn(Pos) -> Vec<ObjectId>,
    ) {
        for (i, event) in events.iter().enumerate() {
            match *event {
                Event::Died { actor, at, .. } if actor != player => {
                    if let Some(last) = self.seen.iter().find(|l| l.actor == actor) {
                        // Died elsewhere than it stood: what lay there before is not known.
                        let left = if last.at == at {
                            new_in(pile(at), &last.under)
                        } else {
                            Vec::new()
                        };
                        self.fades.push(Fade {
                            glyph: last.glyph,
                            fg: last.fg,
                            at,
                            start: start + blows::death_lands(events, i),
                            left,
                        });
                    }
                }
                Event::LevelChanged { .. } => self.fades.clear(),
                _ => {}
            }
        }
    }

    /// What deaths whose blow has not landed at `time` left, where: the map does not draw it
    /// yet (one stack of the pile each).
    pub(super) fn left(&self, time: f32) -> Vec<(Pos, ObjectId)> {
        (self.fades.iter())
            .filter(|f| time < f.start)
            .flat_map(|f| f.left.iter().map(|&o| (f.at, o)))
            .collect()
    }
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

/// Reads a new turn: its perceived deaths start fades (with `motion` on), and the creatures it
/// shows are remembered for the next.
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
            let view = game.world.perception();
            let pile = |p| view.objects(p).iter().map(|s| s.object).collect();
            dying.start(events, game.world.player_id(), start, pile);
        } else {
            dying.fades.clear();
        }
    }
    let view = game.world.perception();
    let content = view.content();
    dying.seen.clear();
    dying.seen.extend(view.actors().iter().map(|a| {
        Last {
            actor: a.id,
            glyph: a.glyph(content),
            fg: a
                .shape
                .as_ref()
                .and_then(|s| s.bands().first().copied())
                .unwrap_or(a.fg(content)),
            at: a.pos,
            under: view.objects(a.pos).iter().map(|s| s.object).collect(),
        }
    }));
}

/// Puts the fading glyphs on the free-glyph layer, under the living creatures: palette-mapped
/// and lit where they died, as a creature there would be.
pub(super) fn emit(
    grid: &MapGrid,
    visual: &VisualTime,
    settings: &Settings,
    light: &VisualLight,
    dying: &Dying,
    free: &mut FreeGlyphs,
) {
    for fade in &dying.fades {
        let (sink, alpha) = fade.look(visual.seconds);
        if alpha <= 0.0 {
            continue;
        }
        let at = Vec2::new(fade.at.x as f32, fade.at.y as f32);
        let fg = settings.palette.apply(fade.fg, Role::Fg);
        let color = LinearRgba::from_srgb_u8(fg.r, fg.g, fg.b);
        let mut color = glyphs::lit(color, light, at, at, ACTOR_FLOOR);
        color.alpha *= alpha;
        free.push(FreeGlyph {
            pos: grid.to_screen(at) + Vec2::new(0.0, sink * grid.cell.y),
            ch: fade.glyph,
            color,
            scale: 1.0,
            slant: 0.0,
            turn: 0.0,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::Client;
    use crate::frontend::{GlyphVertex, InputEvent};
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
    fn bare(_: Pos) -> Vec<ObjectId> {
        Vec::new()
    }

    #[test]
    fn only_creatures_seen_the_turn_before_fade_and_never_the_player() {
        let mut dying = Dying {
            seen: vec![last(0, '@'), last(3, 'r'), last(4, 'k')],
            ..Dying::default()
        };
        let events = [died(0, (1, 1)), died(3, (5, 6)), died(9, (2, 2))];
        dying.start(&events, ActorId(0), 1.0, bare);
        assert_eq!(dying.fades.len(), 1);
        let fade = &dying.fades[0];
        assert_eq!((fade.glyph, fade.at), ('r', Pos::new(5, 6)));
        // A level change ends them.
        let changed = Event::LevelChanged {
            from: "a".into(),
            to: "b".into(),
        };
        dying.start(&[changed], ActorId(0), 1.1, bare);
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

    #[test]
    fn a_fade_starts_when_the_killing_blow_lands() {
        use ascmearc_core::{AttackKind, MissileEnd, content::ObjectId};
        let shot = Event::Missile {
            object: ObjectId(0),
            from: Some(Pos::new(0, 6)),
            path: (1..=5).map(|x| Pos::new(x, 6)).collect(),
            end: MissileEnd::Struck,
        };
        let melee = vec![killed(AttackKind::Melee, (4, 6)), died(3, (5, 6))];
        let ranged = vec![shot, killed(AttackKind::Ranged, (0, 6)), died(3, (5, 6))];
        for events in [melee, ranged] {
            let lands = blows::death_lands(&events, events.len() - 1);
            assert!(lands > 0.0, "the blow takes a moment to land");
            let mut dying = Dying {
                seen: vec![last(3, 'r')],
                ..Dying::default()
            };
            dying.start(&events, ActorId(0), 1.0, bare);
            let fade = &dying.fades[0];
            assert_eq!(fade.start, 1.0 + lands);
            // Whole and unmoved until the blow lands, then fading from it.
            assert_eq!(fade.look(1.0), (0.0, 1.0));
            assert_eq!(fade.look(1.0 + lands - 0.001), (0.0, 1.0));
            assert_eq!(fade.look(1.0 + lands), (0.0, 1.0));
            assert!(fade.look(1.0 + lands + 0.01).1 < 1.0, "fading after it");
            assert!(!fade.is_done(1.0 + lands + FADE_SECONDS - 0.01));
            assert!(fade.is_done(1.0 + lands + FADE_SECONDS));
        }
    }

    // What a death left (the corpse, a second dagger) is not drawn until its blow lands, then
    // it is; what lay under the creature before (a dagger) always is; a creature that died
    // elsewhere than it stood leaves nothing hidden.
    #[test]
    fn what_a_death_left_shows_when_the_blow_lands() {
        use ascmearc_core::AttackKind;
        let (corpse, dagger, bone) = (ObjectId(7), ObjectId(2), ObjectId(5));
        let events = vec![killed(AttackKind::Melee, (4, 6)), died(3, (5, 6))];
        let lands = blows::death_lands(&events, 1);
        let mut rat = last(3, 'r');
        rat.under = vec![dagger, bone];
        let mut dying = Dying {
            seen: vec![rat.clone()],
            ..Dying::default()
        };
        let pile = |p: Pos| {
            assert_eq!(p, Pos::new(5, 6));
            vec![corpse, dagger, bone, dagger]
        };
        dying.start(&events, ActorId(0), 1.0, pile);
        let at = Pos::new(5, 6);
        assert_eq!(dying.left(1.0), [(at, corpse), (at, dagger)]);
        assert_eq!(dying.left(1.0 + lands - 0.001).len(), 2);
        assert!(dying.left(1.0 + lands).is_empty(), "shown when it lands");

        rat.at = Pos::new(4, 6);
        let mut moved = Dying {
            seen: vec![rat],
            ..Dying::default()
        };
        moved.start(&events, ActorId(0), 1.0, pile);
        assert!(moved.left(1.0).is_empty());
    }

    #[test]
    fn a_fade_sinks_a_little_and_is_gone_after_a_quarter_second() {
        let fade = Fade {
            glyph: 'r',
            fg: Rgb::WHITE,
            at: Pos::new(1, 1),
            start: 2.0,
            left: Vec::new(),
        };
        assert_eq!(fade.look(2.0), (0.0, 1.0));
        let (sink, alpha) = fade.look(2.0 + FADE_SECONDS / 2.0);
        assert!(
            sink > SINK / 2.0 && sink < SINK,
            "eased: most of the way down"
        );
        assert!((alpha - 0.25).abs() < 1e-5);
        assert_eq!(fade.look(2.0 + FADE_SECONDS), (SINK, 0.0));
        assert!(!fade.is_done(2.0 + FADE_SECONDS - 0.01) && fade.is_done(2.0 + FADE_SECONDS));
    }

    /// The free glyphs a client in the arena shows (the quads last sent) after a frame of the
    /// start and a wait, at visual time 0 and `later`; with `death`, the wait's events are
    /// said to be the death of the first creature in sight other than the player.
    fn glyph_frames(death: bool, flags: &[&str], later: f32) -> [Vec<GlyphVertex>; 2] {
        let content = std::sync::Arc::new(ascmearc_assets::content().expect("builtin content"));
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
            .vertices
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
            if let Some(quads) = client.frame(&[], dt).glyphs.vertices {
                sent = quads;
            }
            shown[i] = sent.clone();
        }
        shown
    }

    // The client: a creature seen the turn before and seen dying leaves its glyph fading in
    // the frame the turn is shown, gone after the fade's time; with reduced effects, never.
    #[test]
    fn the_client_fades_a_death_and_then_not() {
        let later = FADE_SECONDS + 0.05;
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
