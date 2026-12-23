//! A struck glyph flinches (design `fx-eye-candy` 4.8): a creature a blow lands on blinks pale
//! for a moment and leans a pixel or two away from where the blow came from, then back.
//!
//! Eye candy only, from the turn's perceived events (`Event::Attacked` whose strike hit and did
//! harm, `Strike::Hit`); a miss, a blow soaked or resisted to nothing, and an intent do nothing.
//! A flinch starts when its blow lands on screen (`ui/moments.rs`: the attacker's lunge reaching
//! the creature, the missile arriving, the spell striking), not when the turn is shown.
//! [`super::motion::Motion`] keeps the running flinches beside its lunges, starts them with the
//! `motion` effect on, and completes them on new input; `ui/glyphs.rs` mixes the pale into the
//! creature's colour before the palette and the light, and moves its glyph by the lean. With
//! frozen visual time (`--freeze-time T`) the last turn's flinches began at visual time 0, so a
//! capture shows the moment `T` seconds in (past [`FLINCH_SECONDS`], nothing).

use super::moments::Moment;
use crate::render::spells::smoothstep;
use ascmearc_simulation::color::Rgb;
use ascmearc_simulation::combat::Strike;
use ascmearc_simulation::world::ActorId;
use ascmearc_simulation::{Event, Pos};
use glam::Vec2;

/// How long the lean takes, out and back, in seconds of visual time.
const LEAN_SECONDS: f32 = 0.12;
/// How long the pale blink takes to fade, in seconds of visual time: held a moment at the
/// blow, then eased out (a smooth step), so it reads as "that one got hit".
const PALE_SECONDS: f32 = 0.22;
/// How long a flinch takes, the blink or the lean, whichever is longer.
pub const FLINCH_SECONDS: f32 = if PALE_SECONDS > LEAN_SECONDS {
    PALE_SECONDS
} else {
    LEAN_SECONDS
};
/// How far toward white a struck creature's colour is mixed at the blow (0 none, 1 white).
const PALE: f32 = 0.8;
/// How far the glyph leans away from the blow, in cell widths (about 1.5 pixels at scale 1).
const LEAN: f32 = 0.14;
/// The share of a flinch spent leaning out; the rest eases back.
const LEAN_OUT: f32 = 0.3;

/// A creature flinching from a blow that landed.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Flinch {
    pub actor: ActorId,
    /// Where it was struck; the flinch shows only while it stands there.
    pub at: Pos,
    /// The way the blow pushed it (from the attacker to it), one long, or zero (a blow from
    /// its own cell).
    away: Vec2,
    start: f32,
}

/// How a flinching creature is drawn at a moment: moved by `lean` (cell widths, both axes, so
/// the same pixels either way) and its colour mixed `pale` of the way toward white.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Look {
    pub lean: Vec2,
    pub pale: f32,
}

impl Flinch {
    /// How it is drawn at `time`: pale at once, held a moment and fading smoothly; leaning
    /// quickly out, then eased back.
    pub fn look(&self, time: f32) -> Look {
        let t = time - self.start;
        if !(0.0..FLINCH_SECONDS).contains(&t) {
            return Look::default();
        }
        let pale = PALE * (1.0 - smoothstep(t / PALE_SECONDS));
        let x = (t / LEAN_SECONDS).min(1.0);
        let out = if x < LEAN_OUT {
            super::motion::ease_out(x / LEAN_OUT)
        } else {
            1.0 - super::motion::ease_out((x - LEAN_OUT) / (1.0 - LEAN_OUT))
        };
        Look {
            lean: self.away * LEAN * out,
            pale,
        }
    }

    pub fn is_done(&self, time: f32) -> bool {
        time - self.start >= FLINCH_SECONDS
    }
}

/// The flinches of a turn shown at `now`, each from when its blow lands
/// (`ui/moments.rs`): one for each creature a blow hit (the last
/// blow per creature).
pub(super) fn flinches(events: &[Event], moments: &[Moment], now: f32) -> Vec<Flinch> {
    let mut flinches: Vec<Flinch> = Vec::new();
    for (event, moment) in events.iter().zip(moments) {
        if let &Event::Attacked {
            target,
            from,
            to,
            strike: Some(Strike::Hit { .. }),
            ..
        } = event
        {
            flinches.retain(|f| f.actor != target);
            let way = Vec2::new((to.x - from.x) as f32, (to.y - from.y) as f32);
            flinches.push(Flinch {
                actor: target,
                at: to,
                away: way.normalize_or_zero(),
                start: now + moment.lands,
            });
        }
    }
    flinches
}

/// `fg` mixed `pale` of the way toward white: the flinch's blink.
pub(super) fn paled(fg: Rgb, pale: f32) -> Rgb {
    let mix = pale.clamp(0.0, 1.0);
    let channel = |c: u8| (f32::from(c) + (255.0 - f32::from(c)) * mix).round() as u8;
    Rgb::new(channel(fg.r), channel(fg.g), channel(fg.b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::LOOKS;
    use crate::ui::moments::moments;
    use ascmearc_simulation::AttackKind;

    fn attack(target: u32, from: (i32, i32), to: (i32, i32), strike: Option<Strike>) -> Event {
        Event::Attacked {
            attacker: ActorId(1),
            target: ActorId(target),
            kind: AttackKind::Melee,
            from: Pos::new(from.0, from.1),
            to: Pos::new(to.0, to.1),
            strike,
            with: None,
            damage: None,
            natural: None,
            caught: None,
        }
    }

    #[test]
    fn only_blows_that_hit_flinch() {
        let events = [
            attack(2, (4, 4), (5, 4), Some(Strike::Hit { critical: false })),
            attack(3, (4, 4), (4, 5), Some(Strike::Missed { by: None })),
            attack(4, (4, 4), (3, 4), Some(Strike::Soaked)),
            attack(5, (4, 4), (3, 3), Some(Strike::Resisted)),
            attack(6, (4, 4), (5, 5), None),
        ];
        let hit: Vec<_> = flinches(&events, &moments(&LOOKS, &events, true), 1.0)
            .iter()
            .map(|f| f.actor.0)
            .collect();
        assert_eq!(hit, [2]);
    }

    #[test]
    fn a_flinch_starts_when_the_blow_lands() {
        use ascmearc_simulation::{MissileEnd, content::ObjectId};
        let hit = Some(Strike::Hit { critical: false });
        let melee = vec![attack(2, (4, 5), (5, 5), hit)];
        let mut shot = attack(2, (0, 5), (5, 5), hit);
        if let Event::Attacked { kind, .. } = &mut shot {
            *kind = AttackKind::Ranged;
        }
        let missile = Event::Missile {
            object: ObjectId(0),
            from: Some(Pos::new(0, 5)),
            path: (1..=5).map(|x| Pos::new(x, 5)).collect(),
            end: MissileEnd::Struck,
        };
        let ranged = vec![missile, shot];
        for events in [melee, ranged] {
            let lands = moments(&LOOKS, &events, true)[events.len() - 1].lands;
            assert!(lands > 0.0, "the blow takes a moment to land");
            let flinch = &flinches(&events, &moments(&LOOKS, &events, true), 1.0)[0];
            assert_eq!(flinch.start, 1.0 + lands);
            // Nothing while the lunge or the missile is on its way; pale the moment it lands.
            assert_eq!(flinch.look(1.0), Look::default());
            assert_eq!(flinch.look(1.0 + lands - 0.001), Look::default());
            assert_eq!(flinch.look(1.0 + lands).pale, PALE);
            assert!(!flinch.is_done(1.0) && !flinch.is_done(1.0 + lands));
        }
    }

    #[test]
    fn a_flinch_blinks_pale_and_leans_away_then_is_gone() {
        let events = [attack(
            2,
            (4, 4),
            (5, 4),
            Some(Strike::Hit { critical: true }),
        )];
        let mut flinch = flinches(&events, &moments(&LOOKS, &events, true), 0.0)[0].clone();
        // The curve from the blow, landing at 1 s.
        flinch.start = 1.0;
        let flinch = &flinch;
        assert_eq!(flinch.at, Pos::new(5, 4));
        // At the blow: pale, not yet leaning.
        let first = flinch.look(1.0);
        assert_eq!(first.pale, PALE);
        assert_eq!(first.lean, Vec2::ZERO);
        // Leaning east, away from the attacker in the west, a pixel or two; the blink fading.
        let out = flinch.look(1.0 + LEAN_SECONDS * LEAN_OUT);
        assert!(
            (out.lean.x - LEAN).abs() < 1e-5 && out.lean.y == 0.0,
            "{out:?}"
        );
        assert!(out.pale > 0.0 && out.pale < PALE);
        // The blink holds a moment, then fades smoothly: still more than half pale a quarter of
        // the way in, half at half time, faint near the end.
        assert!(flinch.look(1.0 + PALE_SECONDS * 0.25).pale > PALE * 0.8);
        let half = flinch.look(1.0 + PALE_SECONDS * 0.5).pale;
        assert!((half - PALE * 0.5).abs() < 1e-5, "{half}");
        let faint = flinch.look(1.0 + PALE_SECONDS * 0.9).pale;
        assert!(faint > 0.0 && faint < PALE * 0.05, "{faint}");
        // The lean is back before the blink is over.
        let leaned = flinch.look(1.0 + LEAN_SECONDS);
        assert_eq!(leaned.lean, Vec2::ZERO);
        assert!(leaned.pale > 0.0);
        // Gone after its time, and nothing before it.
        assert!(flinch.is_done(1.0 + FLINCH_SECONDS));
        assert_eq!(flinch.look(1.0 + FLINCH_SECONDS), Look::default());
        assert_eq!(flinch.look(0.9), Look::default());
    }

    /// The free glyphs a client sends in two frames, the first at visual time `times[0]`, the
    /// second `times[1]` later (`None`: unchanged), in a showcase run whose last turn is
    /// `events`, with the command line `flags`.
    fn glyph_frames(
        events: fn(&ascmearc_simulation::World) -> Vec<Event>,
        flags: &[&str],
        times: [f32; 2],
    ) -> [Option<Vec<crate::frontend::GlyphInstance>>; 2] {
        use crate::client::Client;
        use crate::frontend::InputEvent;
        use clap::Parser;
        let content = crate::test_support::CONTENT.clone();
        let world =
            ascmearc_simulation::World::new(content.clone(), "showcase", None).expect("a run");
        let mut game = crate::game::Game::from_world(world, "flinch".into());
        game.last_outcome.events = events(&game.world);
        let args =
            crate::cli::Args::parse_from(["ascmearc", "--capture", "shot.png"].iter().chain(flags));
        let mut client = Client::for_test(&args, content, Some(game));
        let resized = InputEvent::Resized {
            size: [800, 600],
            scale: 1.0,
        };
        let first = client.frame(&[resized], times[0]).glyphs.instances;
        let second = client.frame(&[], times[1]).glyphs.instances;
        [first, second]
    }

    /// The player struck from the west by a shot that hit, from an archer not seen: no lunge,
    /// no burst, only the flinch.
    fn player_shot(world: &ascmearc_simulation::World) -> Vec<Event> {
        let at = world.perception().viewer();
        let hit = Some(Strike::Hit { critical: false });
        let mut shot = attack(0, (at.x - 1, at.y), (at.x, at.y), hit);
        if let Event::Attacked { target, kind, .. } = &mut shot {
            (*target, *kind) = (world.player_id(), AttackKind::Ranged);
        }
        vec![shot]
    }

    fn quiet(_: &ascmearc_simulation::World) -> Vec<Event> {
        Vec::new()
    }

    // The client: a blow that lands changes the struck glyph in the frame the turn is shown,
    // and after the flinch's time the frame is as without the blow; with reduced effects the
    // blow never shows.
    #[test]
    fn the_client_shows_a_flinch_on_the_blow_and_then_not() {
        let later = FLINCH_SECONDS + 0.05;
        let [struck, after] = glyph_frames(player_shot, &[], [0.0, later]);
        let [plain, _] = glyph_frames(quiet, &[], [0.0, 0.0]);
        assert!(struck.is_some() && plain.is_some());
        assert_ne!(struck, plain, "the flinch shows at the blow");
        let [plain_later, _] = glyph_frames(quiet, &[], [later, 0.0]);
        assert!(after.is_some(), "the glyph changed back");
        assert_eq!(after, plain_later, "the flinch is over after its time");

        let reduced = ["--reduced-effects"];
        let [struck, _] = glyph_frames(player_shot, &reduced, [0.0, 0.0]);
        let [plain, _] = glyph_frames(quiet, &reduced, [0.0, 0.0]);
        assert_eq!(struck, plain, "no flinch with reduced effects");
    }

    #[test]
    fn paled_mixes_toward_white() {
        let red = Rgb::new(0xc0, 0x30, 0x30);
        assert_eq!(paled(red, 0.0), red);
        assert_eq!(paled(red, 1.0), Rgb::WHITE);
        assert_eq!(paled(red, 0.4), Rgb::new(0xd9, 0x83, 0x83));
    }
}
