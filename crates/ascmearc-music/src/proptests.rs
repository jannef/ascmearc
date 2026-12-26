//! Generated pieces and damaged bytes (design §15.4, "The voice check"; §15.5, the build
//! fuzzed in CI).
//!
//! - **The voice check**: generated pieces (pickups, legato lines whose tails ring under the
//!   next note, loops whose tails cross the turn, three patches' tails) at every rate. The
//!   loader's count is at least the build's exact peak; and a pool of exactly that peak plays
//!   the very bits a pool of 128 does; the player of that pool holds, after each note is let
//!   in, every voice the timed score places there, so no voice gives way and none is dropped;
//!   and one of a voice fewer holds fewer wherever the peak is more than a voice's last sample,
//!   so somebody gives way (counted, not listened for).
//! - **Damaged bytes**: arbitrary bytes, and a packed piece and a timed score with bytes
//!   changed, are read, timed, and played without a panic; whatever is accepted plays finite
//!   samples and no subnormal one.

use crate::Quality;
use ascmearc_synth::player::Setup;
use ascmearc_synth::{InTurn, Player, Wave};
use proptest::prelude::*;

use crate::clock::Origins;
use crate::cursor::{Cursor, Mark};
use crate::packed::{PackedPiece, PlaybackLimits, pack};
use crate::playback::Playback;
use crate::render::render;
use crate::stream::MusicStream;
use crate::test_support::{EVERY, clean, patches, score};
use crate::timed::{TimedScore, most, timed_size};

/// The peak as the build found it before it was made in steps: each voice a start and an end,
/// placed on its pass's origin, sorted (an end before a start on the same sample), and summed.
fn sorted(lives: &[(i64, u64, u16)], body: usize, o: Origins, looped: bool) -> u32 {
    let place = |events: &mut Vec<(i64, i32)>, lives: &[(i64, u64, u16)], origin: i64| {
        for &(at, life, players) in lives {
            events.push((origin + at, i32::from(players)));
            events.push((origin + at + life as i64, -i32::from(players)));
        }
    };
    let sweep = |events: &mut Vec<(i64, i32)>| {
        events.sort_unstable();
        let (mut now, mut most) = (0_i32, 0_i32);
        for &(_, step) in events.iter() {
            now += step;
            most = most.max(now);
        }
        events.clear();
        most as u32
    };
    let mut events = Vec::new();
    place(&mut events, lives, o.origin as i64);
    if !looped {
        return sweep(&mut events);
    }
    let rest = &lives[body..];
    let (o1, _) = o.turn(o.origin, o.carry);
    place(&mut events, rest, o1 as i64);
    let mut most = sweep(&mut events);
    for extra in 0..if o.r == 0 { 1 } else { 2 } {
        place(&mut events, rest, 0);
        place(&mut events, rest, (o.q + extra) as i64);
        most = most.max(sweep(&mut events));
    }
    most
}

/// A small generator of numbers, so that one seed makes one piece.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
}

/// `n` sixteenths split into notes and rests: the first and the last a note.
fn split(rng: &mut Rng, n: u64, out: &mut Vec<(bool, u64)>) {
    let mut left = n;
    while left > 0 {
        let part = (1 + rng.below(4)).min(left);
        out.push((rng.below(4) != 0, part));
        left -= part;
    }
}

/// A piece of 2/4 in sixteenths: a pickup of `pickup` sixteenths (0: none), `bars` bars, and
/// one to three voices, each maybe slurred from its first note to its last, on a patch each:
/// the score, its performance, and its playback.
fn generated(seed: u64) -> (String, String, Playback) {
    let mut rng = Rng(seed | 1);
    let bpm = 120 + 10 * rng.below(13);
    let pickup = rng.below(4) * 2;
    let bars = 1 + rng.below(2);
    let voices = 1 + rng.below(3);
    let mut abc = format!("%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/16\nQ:1/4={bpm}\nK:C\n");
    let mut perf = String::new();
    let mut playback = Playback::default();
    for v in 0..voices {
        let mut parts = Vec::new();
        if pickup > 0 {
            split(&mut rng, pickup, &mut parts);
        }
        let first_bar = parts.len();
        let mut bar_starts = vec![first_bar];
        for _ in 0..bars {
            split(&mut rng, 8, &mut parts);
            bar_starts.push(parts.len());
        }
        let first = 0;
        let last = parts.len() - 1;
        parts[first].0 = true;
        parts[last].0 = true;
        let legato = rng.below(2) == 0;
        let mut line = String::new();
        for (k, &(note, length)) in parts.iter().enumerate() {
            if k > 0 && bar_starts.contains(&k) {
                line.push('|');
            }
            if legato && k == first {
                line.push('(');
            }
            let letter = if note {
                ["C", "D", "E", "F", "G", "A", "B", "c"][rng.below(8) as usize]
            } else {
                "z"
            };
            line.push_str(letter);
            if length > 1 {
                line.push_str(&length.to_string());
            }
            if legato && k == last {
                line.push(')');
            }
        }
        abc.push_str(&format!("V:{v}\n{line}|\n"));
        let patch = ["sine", "short", "long"][rng.below(3) as usize];
        perf.push_str(&format!("[[voice]]\nid = \"{v}\"\n"));
        playback = playback.voice(&v.to_string(), patch);
    }
    match rng.below(3) {
        0 => {}
        1 => perf.push_str("[loop]\nfrom = \"1\"\nrest = 0\n"),
        _ => perf.push_str("[loop]\nfrom = \"1\"\nrest = \"1/8\"\n"),
    }
    (abc, perf, playback)
}

/// Every note of `timed` that begins before `frames`, as the cursor places it: its sample and
/// its life a sample shorter (the samples after which the player still holds it); and whether
/// those frames hold a turn of every length the piece has (`q`, and `q + 1` when the pass is
/// not whole), so that every pair of passes the build counts is among them.
fn placed<B: AsRef<[u8]>>(timed: &TimedScore<B>, frames: u64) -> (Vec<(u64, u64)>, bool) {
    let o = timed.origins();
    let mut out = Vec::new();
    let mut lengths = [false; 2];
    let mut put = |origin: u64, notes: core::ops::Range<u32>| {
        for k in notes {
            let t = origin as i64 + timed.at(k);
            if t >= 0 && (t as u64) < frames {
                out.push((t as u64, timed.life(k) - 1));
            }
        }
    };
    put(o.origin, 0..timed.notes());
    if timed.looped() {
        let (mut before, mut carry) = (o.origin, o.carry);
        let (mut origin, mut next) = o.turn(before, carry);
        while origin < frames {
            put(origin, timed.body()..timed.notes());
            lengths[(origin - before - o.q) as usize] = true;
            (before, carry) = (origin, next);
            (origin, next) = o.turn(before, carry);
        }
    }
    out.sort_unstable();
    let every = !timed.looped() || lengths[0] && (o.r == 0 || lengths[1]);
    (out, every)
}

/// How many of `marks` the player holds just after sample `t`.
fn covering(marks: &[(u64, u64)], t: u64) -> u32 {
    marks.iter().filter(|&&(a, l)| a <= t && t < a + l).count() as u32
}

/// The voices a player of `voices` sounding `timed` holds just after each of `marks` begins:
/// the cursor and the player at the timed rate, cut there (blocks change nothing).
fn sounding<B: AsRef<[u8]>>(timed: &TimedScore<B>, voices: u32, marks: &[(u64, u64)]) -> Vec<u32> {
    let mut setup = timed.setup().expect("a setup");
    setup.voices = voices as usize;
    let mut player = Player::new(&setup, timed.rate()).expect("a player");
    let mut cursor = Cursor::new(timed);
    let mut out = vec![0.0; 2 * 4096];
    let mut to = |cursor: &mut Cursor, player: &mut Player, end: u64| {
        while cursor.position() < end {
            let n = (end - cursor.position()).min(4096) as usize;
            cursor.block(timed, player, &mut out[..2 * n]);
        }
    };
    marks
        .iter()
        .map(|&(t, _)| {
            to(&mut cursor, &mut player, t + 1);
            player.sounding() as u32
        })
        .collect()
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 48, ..ProptestConfig::default() })]

    #[test]
    fn the_loaders_count_holds_the_exact_peak_and_nothing_gives_way(
        seed in any::<u64>(),
        rate in prop::sample::select(EVERY.to_vec()),
    ) {
        let (abc, perf, playback) = generated(seed);
        let packed = pack(&score(&abc, &perf), &playback, &patches(), &PlaybackLimits::DEFAULT)
            .expect("the piece packs");
        let piece = PackedPiece::read(&packed).expect("it reads");
        let timed = TimedScore::build(&packed, rate, Quality::Auto).expect("it times");
        // The build reads back only its layout: the full check passes what it made.
        prop_assert!(TimedScore::new(timed.bytes()).is_ok());
        prop_assert!(timed.peak() <= piece.peak, "{} > {}", timed.peak(), piece.peak);
        // Three passes (or the whole piece): a pool of the exact peak, and one of 128.
        let frames = 3 * timed.origins().q.max(timed.end());
        let with = |voices: u32| {
            let mut p = piece.clone();
            // A smaller pool: the peak it holds, and the cost scaled with it (still between the
            // peak at the lightest weight and at the heaviest, as `PackedPiece::read` holds it).
            let peak = p.peak.min(voices);
            for cost in &mut p.costs {
                *cost = *cost * u64::from(peak) / u64::from(p.peak.max(1));
            }
            p.peak = peak;
            p.limits.voices = voices;
            render(&p.write(), (rate, Quality::Auto), &[1024], frames).expect("it renders")
        };
        let exact = with(timed.peak().max(1));
        clean(&exact);
        let all = with(128);
        prop_assert!(exact == all);
        // And the peak is exact, as the pool counts it: no ear can be the judge, since a voice
        // that gives way may have nothing left to hear (its tail's last sample, exactly zero; or
        // a tail whose envelope has ended and whose residue, a few 10⁻⁸ under the steal's fall,
        // changes no bit of the sum). The player is asked instead, just
        // after each note is let in: a pool of the exact peak holds every voice the timed score
        // places there (nobody gives way, nobody is dropped), and a pool of one voice fewer
        // holds fewer wherever the count reaches the peak (somebody gave way). A voice is let go
        // once its last sample is made, so the count there is of lives a sample shorter.
        // Their most is the build's count of those lives, exactly, when the three passes hold
        // a turn of each length (a pass that is not whole turns at q or q + 1, the q one
        // maybe only many passes in); never more.
        let shorter: Vec<_> = (0..timed.notes())
            .map(|k| (timed.at(k), timed.life(k) - 1, [1, 0]))
            .collect();
        let [counted, _] = most(&shorter, timed.body() as usize, timed.origins(), timed.looped());
        prop_assert!(counted <= timed.peak());
        let (marks, every) = placed(&timed, frames);
        let expected: Vec<u32> = marks.iter().map(|&(t, _)| covering(&marks, t)).collect();
        let most_placed = expected.iter().copied().max().unwrap_or(0);
        prop_assert!(most_placed <= counted);
        if every {
            prop_assert_eq!(most_placed, counted);
        }
        let held = sounding(&timed, timed.voices(), &marks);
        prop_assert_eq!(&held, &expected);
        if timed.peak() > 1 && most_placed == timed.peak() {
            let fewer = sounding(&timed, timed.peak() - 1, &marks);
            prop_assert!(fewer.iter().all(|&n| n < timed.peak()));
            prop_assert!(fewer.iter().zip(&expected).any(|(n, e)| n < e));
        }
    }

    /// A line for as many plucked voices as sound at once is enough: the piece is, to the bit,
    /// what it is with a line for every place, from its start and from a mark inside it, in a
    /// pool of its peak and in smaller ones, whose voices give way; sections of players too.
    #[test]
    fn no_plucked_note_lacks_a_line(
        seed in any::<u64>(),
        rate in prop::sample::select(vec![8000, 44_100]),
        fewer in 0_usize..3,
        groups in 1_usize..4,
        players in [1_u32..4, 1_u32..4],
    ) {
        let (abc, mut perf, playback) = generated(seed);
        for (voice, players) in players.iter().enumerate() {
            let id = format!("id = \"{voice}\"\n");
            perf = perf.replace(&id, &format!("{id}players = {players}\n"));
        }
        let mut patches = patches();
        for patch in patches.iter_mut().filter(|patch| patch.id != "short") {
            patch.layers[0].wave = Wave::Pluck;
        }
        let packed = pack(&score(&abc, &perf), &playback, &patches, &PlaybackLimits::DEFAULT)
            .expect("the piece packs");
        let timed = TimedScore::build(&packed, rate, Quality::Auto).expect("it times");
        let mut setup = timed.setup().expect("a setup");
        setup.voices = setup.voices.saturating_sub(fewer).max(1);
        let frames = 3 * timed.origins().q.max(timed.end()) as usize;
        let played = |plucked: usize, mark: Option<Mark>| {
            let setup = Setup { plucked, ..setup.clone() };
            let mut player = Player::new_in(&setup, timed.rate(), groups).expect("a player");
            let mut cursor = match mark {
                None => Cursor::new(&timed),
                Some(mark) => Cursor::at(&timed, mark, &mut player).expect("a cursor"),
            };
            let mut out = vec![0.0_f32; 2 * frames];
            let (first, rest) = out.split_at_mut(2 * (frames / 5));
            cursor.block_with(&timed, &mut player, &mut InTurn(groups), first);
            let inside = cursor.mark(timed.rate());
            cursor.block_with(&timed, &mut player, &mut InTurn(groups), rest);
            (out, inside)
        };
        let (counted, inside) = played(setup.plucked, None);
        prop_assert!(counted == played(usize::MAX, None).0);
        prop_assert!(played(setup.plucked, Some(inside)).0 == played(usize::MAX, Some(inside)).0);
    }

    #[test]
    fn arbitrary_bytes_are_refused_without_a_panic(
        bytes in prop::collection::vec(any::<u8>(), 0..600),
    ) {
        let _ = PackedPiece::read(&bytes);
        let _ = timed_size(&bytes);
        let _ = TimedScore::build(&bytes, 48_000, Quality::Auto);
        if let Ok(timed) = TimedScore::new(&bytes[..]) {
            let _ = MusicStream::new(timed);
        }
    }

    #[test]
    fn a_damaged_piece_is_refused_or_plays_clean(
        seed in any::<u64>(),
        changes in prop::collection::vec((any::<prop::sample::Index>(), any::<u8>()), 1..6),
        rate in prop::sample::select(EVERY.to_vec()),
    ) {
        let (abc, perf, playback) = generated(seed);
        let mut packed = pack(&score(&abc, &perf), &playback, &patches(), &PlaybackLimits::DEFAULT)
            .expect("the piece packs");
        for (at, value) in &changes {
            let at = at.index(packed.len());
            packed[at] = *value;
        }
        if let Ok(timed) = TimedScore::build(&packed, rate, Quality::Auto) {
            prop_assert_eq!(timed.bytes().len(), timed_size(&packed).expect("a size"));
            let mut stream = MusicStream::new(timed).expect("it plays");
            let mut out = vec![0.0; 2 * 4096];
            stream.render(&mut out);
            clean(&out);
        }
    }

    /// The build's peak, a sweep of starts in order with a heap of ends taken a step at a
    /// time, is the plain one: every start and end as an event, sorted and summed, each note
    /// as many voices as its players; and so is that of the plucked notes among them.
    #[test]
    fn the_stepwise_peak_is_the_sorted_sweeps(
        gaps in prop::collection::vec((0_i64..40, 1_u64..120, 1_u16..5, any::<bool>()), 0..9000),
        lead in 0_usize..50,
        a in 0_u128..5000,
        p in 1_u128..400_000,
        den in 1_u128..1000,
        looped in any::<bool>(),
    ) {
        let mut at = -30;
        let lives: Vec<_> = gaps.iter().map(|&(gap, life, players, plucked)| {
            at += gap;
            (at, life, [players, if plucked { players } else { 0 }])
        }).collect();
        let body = lead.min(lives.len());
        let o = match Origins::of(a, p.max(den), den) {
            Ok(o) if looped => o,
            _ => Origins::ONCE,
        };
        let looped = looped && o != Origins::ONCE;
        let of = |k: usize| {
            let lives: Vec<_> = lives.iter().map(|&(at, life, voices)| (at, life, voices[k])).collect();
            sorted(&lives, body, o, looped)
        };
        prop_assert_eq!(most(&lives, body, o, looped), [of(0), of(1)]);
    }

    #[test]
    fn a_damaged_timed_score_is_refused_or_plays_clean(
        seed in any::<u64>(),
        changes in prop::collection::vec((any::<prop::sample::Index>(), any::<u8>()), 1..6),
    ) {
        let (abc, perf, playback) = generated(seed);
        let packed = pack(&score(&abc, &perf), &playback, &patches(), &PlaybackLimits::DEFAULT)
            .expect("the piece packs");
        let mut bytes = TimedScore::build(&packed, 44_100, Quality::Auto).expect("it times").bytes().to_vec();
        for (at, value) in &changes {
            let at = at.index(bytes.len());
            bytes[at] = *value;
        }
        if let Ok(timed) = TimedScore::new(&bytes[..])
            && let Ok(mut stream) = MusicStream::new(timed)
        {
            let mut out = vec![0.0; 2 * 4096];
            for _ in 0..8 {
                stream.render(&mut out);
                clean(&out);
            }
        }
    }
}
