//! The spell glow's fades: a glyph's glow comes in over [`FADE`] seconds and goes over as long,
//! a buffs' and a hexes' each on its own.
//!
//! One track per actor and kind (buffs, hexes), fed the glows of each turn ([`Tracks::update`])
//! and read each frame ([`Tracks::shown`]). Without animation (`motion` off, reduced effects, or
//! `--freeze-time`) every glow is whole, and one that went is gone at once. An actor the player
//! no longer sees loses its glows at once.

use ascmearc_simulation::world::ActorId;
use std::collections::{BTreeMap, BTreeSet};

/// Seconds a glow takes to come, and to go (`motion` on).
pub(super) const FADE: f32 = 0.5;

/// The kinds of glow, as [`Kinds`] indexes them.
pub(super) const BUFFS: usize = 0;
pub(super) const HEXES: usize = 1;

/// The school (by `School::ALL` position) of an actor's first buff and of its first hex, in
/// status order: what glows, by kind ([`BUFFS`], [`HEXES`]).
pub(super) type Kinds = [Option<u8>; 2];

/// One kind's glow as drawn this frame: its school, and how much of it shows (0 to 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Shown {
    pub school: u8,
    pub fade: f32,
}

/// One kind's glow on one actor.
#[derive(Clone, Copy, Debug)]
struct Track {
    /// The school now (the last one while the glow goes).
    school: u8,
    /// When the fade began (moved back when it turns, so it goes on from where it stood), and
    /// whether the glow is going.
    faded: f32,
    going: bool,
}

impl Track {
    /// How much of it shows, 0 to 1.
    fn fade(&self, now: f32) -> f32 {
        let t = ((now - self.faded) / FADE).clamp(0.0, 1.0);
        if self.going { 1.0 - t } else { t }
    }

    fn go(&mut self, now: f32) {
        if !self.going {
            self.faded = now - (1.0 - self.fade(now)) * FADE;
            self.going = true;
        }
    }

    fn come(&mut self, now: f32) {
        if self.going {
            self.faded = now - self.fade(now) * FADE;
            self.going = false;
        }
    }
}

/// Every glow being drawn, by actor and kind.
#[derive(Debug, Default)]
pub(super) struct Tracks(BTreeMap<(ActorId, usize), Track>);

impl Tracks {
    /// Whether `id` has a glow being drawn (coming, shown, or going).
    pub fn has(&self, id: ActorId) -> bool {
        self.0.range((id, BUFFS)..=(id, HEXES)).next().is_some()
    }

    /// Takes the glows of a new turn at `now`: every seen actor's (none for no glow). An actor
    /// left out is no longer seen and loses its glows.
    pub fn update(&mut self, now: f32, seen: &[(ActorId, Kinds)]) {
        let ids: BTreeSet<ActorId> = seen.iter().map(|&(id, _)| id).collect();
        self.0.retain(|(id, _), _| ids.contains(id));
        for &(id, kinds) in seen {
            for (kind, school) in kinds.into_iter().enumerate() {
                match (self.0.get_mut(&(id, kind)), school) {
                    (None, None) => {}
                    (None, Some(school)) => {
                        let track = Track {
                            school,
                            faded: now,
                            going: false,
                        };
                        self.0.insert((id, kind), track);
                    }
                    (Some(track), None) => track.go(now),
                    (Some(track), Some(school)) => {
                        track.come(now);
                        track.school = school;
                    }
                }
            }
        }
    }

    /// Forgets the glows that have gone. Without animation, a going glow is gone at once.
    pub fn settle(&mut self, now: f32, animate: bool) {
        self.0
            .retain(|_, t| !t.going || animate && t.fade(now) > 0.0);
    }

    /// `id`'s glows as drawn at `now`, by kind; whole without animation.
    pub fn shown(&self, id: ActorId, now: f32, animate: bool) -> [Option<Shown>; 2] {
        [BUFFS, HEXES].map(|kind| {
            let track = self.0.get(&(id, kind))?;
            let fade = if animate { track.fade(now) } else { 1.0 };
            Some(Shown {
                school: track.school,
                fade,
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: ActorId = ActorId(7);

    /// Feeds one turn's glow for `A` at `now` and settles.
    fn turn(tracks: &mut Tracks, now: f32, kinds: Kinds) {
        tracks.update(now, &[(A, kinds)]);
        tracks.settle(now, true);
    }

    fn at(tracks: &mut Tracks, now: f32) -> [Option<Shown>; 2] {
        tracks.settle(now, true);
        tracks.shown(A, now, true)
    }

    const BUFF: Kinds = [Some(2), None];

    #[test]
    fn a_glow_fades_in_and_out_over_half_a_second() {
        let mut tracks = Tracks::default();
        turn(&mut tracks, 10.0, BUFF);
        let fade = |s: [Option<Shown>; 2]| s[BUFFS].map(|s| s.fade);
        assert_eq!(fade(at(&mut tracks, 10.0)), Some(0.0));
        assert_eq!(fade(at(&mut tracks, 10.25)), Some(0.5));
        assert_eq!(fade(at(&mut tracks, 10.5)), Some(1.0));
        assert_eq!(fade(at(&mut tracks, 60.0)), Some(1.0));
        turn(&mut tracks, 61.0, [None; 2]);
        assert!(tracks.has(A), "going, still drawn");
        assert_eq!(fade(at(&mut tracks, 61.25)), Some(0.5));
        assert_eq!(fade(at(&mut tracks, 61.5)), None, "gone");
        assert!(!tracks.has(A));
    }

    // An effect back while its glow goes: the fade turns where it stood, no jump.
    #[test]
    fn a_fade_turns_where_it_stands() {
        let mut tracks = Tracks::default();
        turn(&mut tracks, 0.0, BUFF);
        turn(&mut tracks, 0.2, [None; 2]);
        let fade = |s: [Option<Shown>; 2]| s[BUFFS].map(|s| s.fade).unwrap();
        assert!((fade(at(&mut tracks, 0.2)) - 0.4).abs() < 1e-5);
        assert!((fade(at(&mut tracks, 0.3)) - 0.2).abs() < 1e-5);
        turn(&mut tracks, 0.3, BUFF);
        assert!((fade(at(&mut tracks, 0.3)) - 0.2).abs() < 1e-5);
        assert!((fade(at(&mut tracks, 0.4)) - 0.4).abs() < 1e-5);
    }

    // A going glow keeps its school; a new first effect brings its own.
    #[test]
    fn a_glow_takes_its_first_effects_school() {
        let mut tracks = Tracks::default();
        turn(&mut tracks, 0.0, [Some(2), Some(5)]);
        let s = at(&mut tracks, 1.0);
        assert_eq!(s.map(|k| k.map(|k| k.school)), [Some(2), Some(5)]);
        turn(&mut tracks, 2.0, [Some(4), None]);
        let s = at(&mut tracks, 2.1);
        assert_eq!(s.map(|k| k.map(|k| k.school)), [Some(4), Some(5)]);
    }

    // Without animation every glow is whole, and one that goes is gone at once.
    #[test]
    fn without_animation_glows_are_whole_and_cut() {
        let mut tracks = Tracks::default();
        tracks.update(3.0, &[(A, [Some(2), Some(5)])]);
        tracks.settle(3.0, false);
        let [b, h] = tracks.shown(A, 3.0, false);
        assert_eq!((b.unwrap().fade, h.unwrap().fade), (1.0, 1.0));
        tracks.update(3.1, &[(A, BUFF)]);
        tracks.settle(3.1, false);
        let [b, h] = tracks.shown(A, 3.1, false);
        assert!(b.is_some() && h.is_none(), "cut");
    }

    // An actor no longer seen loses its glows at once.
    #[test]
    fn an_unseen_actor_loses_its_glows() {
        let mut tracks = Tracks::default();
        turn(&mut tracks, 0.0, BUFF);
        tracks.update(1.0, &[]);
        assert!(!tracks.has(A));
    }
}
