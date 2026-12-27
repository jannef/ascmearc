//! The levels' music (docs/dev/music.md "The levels' music"): what plays now, decided from the
//! list the player's place names, the lists of the places they left, and the clock. A pure
//! function of what it is given, frame by frame: it reads no clock, no run, and no device, and
//! only says commands (`music.rs` gives it the frame, and the title, the death screen, and the
//! performer their turns before it).
//!
//! - **The list** ([`List`]) goes round as one song: its pieces in order with `pause` between
//!   them, `repeats` times, then `silence`, then again. A list of one piece plays by the piece's
//!   own loop, unbroken. A piece's last time through fades out over `ending`.
//! - **Two decks**, a stream slot each, so that one piece can fade under another and be brought
//!   back: a fade is the slot's gain, and the slot is stopped once it is silent. A third piece
//!   waits for a deck, whose fade is then hurried (`[music].fade_out`): never more than two sound.
//!   Where only one may ([`AT_ONCE`]), the second waits so.
//! - **Another list**: the piece that sounds plays on if the new list has it, and rises again if
//!   it was fading; else it fades out over `fade_out` under silence, or `crossfade` under the
//!   new list's piece, which rises over as long. A boss's that begins at its beginning does not
//!   rise: its first notes stand out over the old one's fade.
//! - **A list left is remembered** with the place it had got to for `remember` seconds, and
//!   taken up there. The place's own is not left while something is heard over it (a boss's list,
//!   `bosses.rs`, or a performer), however long that is.
//! - **A list with no end to its silence** plays once through, and is then [`Levels::over`].

use super::music::{gain, mark, set_mono, stop};
use crate::frontend::{BUS_MUSIC, StreamCommand};
use ascmearc_sfx::files::MusicMix;
use ascmearc_sfx::files::music::Pieces;
use ascmearc_simulation::content::Music;

/// The decks' slots, after a place's (0) and the performer's (1).
pub const SLOTS: [u8; 2] = [2, 3];

/// How many pieces may sound at once. The web renders them on its one audio thread, where two
/// (58 % of a core of a fast machine, measured) leave a machine half as fast with none to spare.
pub const AT_ONCE: usize = if cfg!(target_arch = "wasm32") { 1 } else { 2 };

/// What a place names, its pieces by their index among the content's.
#[derive(Clone, Debug, PartialEq)]
pub struct List {
    pub pieces: Vec<Piece>,
    /// Times through the pieces before the silence; 0: no end.
    pub repeats: u32,
    /// Seconds of silence after them.
    pub silence: f64,
    /// Seconds between two pieces.
    pub pause: f64,
}

/// A piece, with its seconds before its loop and of one time round it (0: it has none).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub number: u32,
    pub lead: f64,
    pub pass: f64,
}

/// Where a list has got to.
#[derive(Clone, Copy, Debug, PartialEq)]
enum At {
    /// Its piece `index` sounds, the `round`th time through the list, until `end` seconds into
    /// the piece.
    Playing { index: usize, round: u32, end: f64 },
    /// It is silent until `until`, and then plays its piece `index` from `from` seconds into it.
    Waiting {
        index: usize,
        round: u32,
        from: f64,
        until: f64,
    },
}

/// A piece in a slot: it was (or would have been) at its first bar at `began`, and is silent and
/// done with at `out`, if it is fading.
#[derive(Clone, Copy, Debug)]
struct Deck {
    piece: u32,
    began: f64,
    out: Option<f64>,
}

/// The levels' music: what its two slots were told, and the lists.
#[derive(Debug, Default)]
pub struct Levels {
    /// The list that plays, and where it has got to.
    now: Option<(List, At)>,
    decks: [Option<Deck>; 2],
    /// The lists left, and when.
    left: Vec<(List, At, f64)>,
    /// The mono the slots were last told.
    mono: bool,
}

/// Which place's list plays: the player's, but that a border crossed on foot is followed only once
/// they are some actions past it, so that walking along one does not turn the music about.
#[derive(Debug, Default)]
pub struct Border {
    level: String,
    list: Option<List>,
    /// The list across the border, and the actions past it.
    past: Option<(Option<List>, u32)>,
}

impl Border {
    /// The player has done `actions` more, and is in a place of `level` that names `list`; `far`
    /// is how many past a border are enough.
    pub fn cross(&mut self, level: &str, list: Option<List>, actions: u32, far: u32) {
        let past = (self.past.take()).map_or(0, |(_, past)| past) + actions;
        if self.level != level || (list != self.list && past >= far) {
            (self.level, self.list) = (level.to_owned(), list);
        } else if list != self.list {
            self.past = Some((list, past));
        }
    }

    /// The list that is to play.
    pub fn list(&self) -> Option<&List> {
        self.list.as_ref()
    }

    /// The pieces it needs, and those across the border.
    pub fn pieces(&self) -> impl Iterator<Item = u32> + '_ {
        let ahead = self.past.iter().filter_map(|(list, _)| list.as_ref());
        (self.list.iter().chain(ahead)).flat_map(|list| list.pieces.iter().map(|p| p.number))
    }
}

impl List {
    /// What `music` names of `pieces` (each is there: `files.rs`); none for silence.
    pub fn of(music: &Music, pieces: &Pieces) -> Option<List> {
        let piece = |name: &String| {
            let number = pieces.all().iter().position(|p| p.id == *name)?;
            let (lead, pass) = pieces.all()[number].length;
            Some(Piece {
                number: number as u32,
                lead: lead as f64 / 1000.0,
                pass: pass as f64 / 1000.0,
            })
        };
        let named: Vec<Piece> = music.pieces.iter().filter_map(piece).collect();
        (!named.is_empty()).then(|| List {
            pieces: named,
            repeats: music.repeats,
            silence: music.silence.into(),
            pause: music.pause.into(),
        })
    }

    /// Whether its one piece goes round by its own loop.
    fn unbroken(&self) -> bool {
        self.pieces.len() == 1 && self.pieces[0].pass > 0.0
    }

    /// Where its piece `index`, now at `position`, ends: the next end of its times through.
    fn end(&self, index: usize, position: f64) -> f64 {
        let Piece { lead, pass, .. } = self.pieces[index];
        let times = if self.unbroken() { self.repeats } else { 1 };
        if times == 0 {
            return f64::INFINITY;
        }
        let whole = lead + pass * f64::from(times);
        let more = pass * f64::from(times);
        if position < whole || more <= 0.0 {
            return whole;
        }
        whole + more * (((position - whole) / more).floor() + 1.0)
    }

    /// What comes after its piece `index` of `round`, `silent` being when that is over.
    fn after(&self, index: usize, round: u32, silent: f64) -> At {
        let (index, round, gap) = if self.unbroken() {
            (0, 0, self.silence)
        } else if index + 1 < self.pieces.len() {
            (index + 1, round, self.pause)
        } else if self.repeats > 0 && round + 1 >= self.repeats {
            (0, 0, self.silence)
        } else {
            (0, round + 1, self.pause)
        };
        At::Waiting {
            index,
            round,
            from: 0.0,
            until: silent + gap,
        }
    }
}

impl Levels {
    /// `piece` began in `slot` so many seconds after it was told to, and so did the fades that were told
    /// with it: a slot is stopped no sooner than it is silent. If its list was left by then, less of
    /// it was heard.
    pub fn started(&mut self, slot: u8, piece: u32, late: f64) {
        for (deck, own) in self.decks.iter_mut().zip(SLOTS) {
            let Some(deck) = deck else { continue };
            if own == slot && deck.piece == piece {
                deck.began += late;
                let mut left = self.left.iter_mut().rev();
                let left = left.find_map(|(list, at, _)| match at {
                    At::Waiting { index, from, .. } if list.pieces[*index].number == piece => {
                        Some(from)
                    }
                    _ => None,
                });
                if let Some(from) = left.filter(|_| deck.out.is_some()) {
                    *from = (*from - late).max(0.0);
                }
            }
            deck.out = deck.out.map(|out| out + late);
        }
    }

    /// Nothing more of it: every slot stopped over `fade`, its list left where it is.
    pub fn stop(&mut self, clock: f64, fade: f64) -> Vec<StreamCommand> {
        self.leave(clock);
        let slots = self.decks.iter_mut().zip(SLOTS);
        slots
            .filter_map(|(deck, slot)| deck.take().map(|_| stop(slot, fade)))
            .collect()
    }

    /// Nothing is remembered of the lists left: another run, or another content's pieces.
    pub fn forget(&mut self) {
        self.left.clear();
    }

    /// The list that plays is left where it is.
    fn leave(&mut self, clock: f64) {
        // One that plays once through is not taken up again.
        let Some((list, at)) = self.now.take().filter(|(list, _)| list.silence.is_finite()) else {
            return;
        };
        let at = match at {
            At::Playing { index, round, .. } => At::Waiting {
                index,
                round,
                from: self.playing().map_or(0.0, |k| self.position(k, clock)),
                until: clock,
            },
            waiting @ At::Waiting { .. } => waiting,
        };
        self.left.retain(|(other, ..)| *other != list);
        self.left.push((list, at, clock));
    }

    /// Whether nothing more comes of the list that plays: it went through, or none plays.
    pub fn over(&self) -> bool {
        match &self.now {
            Some((_, At::Waiting { until, .. })) => until.is_infinite(),
            Some(_) => false,
            None => true,
        }
    }

    /// The deck whose piece plays and is not fading.
    fn playing(&self) -> Option<usize> {
        (0..2).find(|&k| self.decks[k].is_some_and(|deck| deck.out.is_none()))
    }

    /// The seconds the piece of deck `k` has played.
    fn position(&self, k: usize, clock: f64) -> f64 {
        self.decks[k].map_or(0.0, |deck| clock - deck.began)
    }

    /// Deck `k` fades to silence over `over` seconds, or sooner if it is on its way.
    fn fade(&mut self, k: usize, clock: f64, over: f64, out: &mut Vec<StreamCommand>) {
        if let Some(deck) = &mut self.decks[k]
            && deck.out.is_none_or(|end| end > clock + over)
        {
            deck.out = Some(clock + over);
            out.push(gain(SLOTS[k], 0.0, over));
        }
    }

    /// This frame's commands, with `place` the list of the place (none: silence), and `over` what
    /// is heard over it, if anything: a boss's list, or none for what is not played here and
    /// silences it, as quickly as another list would. `at_once` is [`AT_ONCE`].
    pub fn frame(
        &mut self,
        clock: f64,
        place: Option<&List>,
        over: Option<Option<&List>>,
        mono: bool,
        at_once: usize,
        mix: &MusicMix,
    ) -> Vec<StreamCommand> {
        let mut out = Vec::new();
        if std::mem::replace(&mut self.mono, mono) != mono {
            let slots = SLOTS
                .iter()
                .zip(&self.decks)
                .filter(|(_, deck)| deck.is_some());
            out.extend(slots.map(|(&slot, _)| set_mono(slot, mono)));
        }
        for k in 0..2 {
            if self.decks[k].is_some_and(|d| d.out.is_some_and(|at| at <= clock)) {
                self.decks[k] = None;
                out.push(stop(SLOTS[k], mix.mute_fade));
            }
        }
        (self.left).retain(|&(.., since)| clock - since <= mix.levels.remember);
        for (list, _, since) in &mut self.left {
            if Some(&*list) == place {
                *since = clock;
            }
        }
        let wanted = over.unwrap_or(place);
        if wanted != self.now.as_ref().map(|(list, _)| list) {
            self.change(clock, wanted, over.is_some(), mix, &mut out);
        }
        let Some((list, at)) = self.now.take() else {
            return out;
        };
        let at = match at {
            At::Playing { index, round, end } => match self.playing() {
                Some(k) => {
                    let left = end - self.position(k, clock);
                    // A piece with no loop ends by itself: its last notes ring under the fade.
                    let (ending, over) = match list.pieces[index].pass {
                        0.0 => (0.0, mix.fade_out),
                        _ => (mix.levels.ending, left.max(0.0)),
                    };
                    if left > ending {
                        at
                    } else {
                        self.fade(k, clock, over, &mut out);
                        list.after(index, round, clock + over)
                    }
                }
                None => at,
            },
            At::Waiting {
                index,
                round,
                from,
                until,
            } if until <= clock => match (0..2).find(|&k| self.decks[k].is_none()) {
                Some(k) if self.decks.iter().flatten().count() < at_once => {
                    let piece = list.pieces[index];
                    // From the middle it fades in, and a place's over another piece; else its own
                    // beginning is heard.
                    let crosses = over.is_none() && self.decks.iter().any(Option::is_some);
                    let fade = match crosses || from > 0.0 {
                        true => mix.levels.crossfade,
                        false => mix.fade_in,
                    };
                    self.decks[k] = Some(Deck {
                        piece: piece.number,
                        began: clock - from,
                        out: None,
                    });
                    out.push(StreamCommand::Play {
                        slot: SLOTS[k],
                        piece: piece.number,
                        bus: BUS_MUSIC,
                        gain: 1.0,
                        fade: fade as f32,
                        at: (from > 0.0).then(|| mark(from)),
                    });
                    out.push(set_mono(SLOTS[k], mono));
                    let end = list.end(index, from);
                    At::Playing { index, round, end }
                }
                _ => {
                    // The one nearest its end makes room.
                    let out_at = |k: usize| self.decks[k].map(|d| d.out.unwrap_or(clock));
                    let first = match (out_at(0), out_at(1)) {
                        (Some(a), Some(b)) => usize::from(b < a),
                        (a, _) => usize::from(a.is_none()),
                    };
                    self.fade(first, clock, mix.fade_out, &mut out);
                    at
                }
            },
            waiting @ At::Waiting { .. } => waiting,
        };
        self.now = Some((list, at));
        out
    }

    /// Another list: the module docs.
    fn change(
        &mut self,
        clock: f64,
        wanted: Option<&List>,
        quick: bool,
        mix: &MusicMix,
        out: &mut Vec<StreamCommand>,
    ) {
        self.leave(clock);
        let mut kept = None;
        if let Some(list) = wanted {
            let left =
                (self.left.iter().position(|(l, ..)| l == list)).map(|k| self.left.remove(k).1);
            // The deck that sounds one of its pieces, the one not fading first.
            let on = |k: usize| {
                let piece = self.decks[k]?.piece;
                list.pieces.iter().position(|p| p.number == piece)
            };
            let decks = self.playing().into_iter().chain(0..2);
            let sounds = decks.filter_map(|k| Some((k, on(k)?))).next();
            let at = match (left, sounds) {
                (left, Some((k, index))) => {
                    kept = Some(k);
                    if let Some(deck) = &mut self.decks[k]
                        && deck.out.take().is_some()
                    {
                        out.push(gain(SLOTS[k], 1.0, mix.levels.crossfade));
                    }
                    let round = match left {
                        Some(At::Waiting {
                            index: i, round, ..
                        }) if i == index => round,
                        _ => 0,
                    };
                    let end = list.end(index, self.position(k, clock));
                    At::Playing { index, round, end }
                }
                // Taken up, or its silence goes on.
                (Some(at), None) => at,
                (None, None) => At::Waiting {
                    index: 0,
                    round: 0,
                    from: 0.0,
                    until: clock,
                },
            };
            self.now = Some((list.clone(), at));
        }
        let over = match wanted.is_some() || quick {
            true => mix.levels.crossfade,
            false => mix.levels.fade_out,
        };
        for k in (0..2).filter(|&k| Some(k) != kept) {
            self.fade(k, clock, over, out);
        }
    }
}
