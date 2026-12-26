//! Seams: a loop is one, a held note is one note, the choice is open until the horizon is at the
//! seam, the blocks and the horizon change no bit, and a singer reads a line unbroken.

use super::*;
use crate::cursor::Kind;
use crate::stream::MusicStream;
use crate::test_support::{THREE, clean, compiled, on, patches};
use crate::{PlaybackLimits, pack, render};
use ascmearc_synth::InTurn;

/// `abc` packed on `sine`, and the ticks of bar `n`'s start (past the last: the end).
fn piece(abc: &str, perf: &str) -> (Vec<u8>, Vec<u64>) {
    let made = compiled(abc, perf);
    let score = &made.score;
    let packed = pack(
        score,
        &on(score, "sine"),
        &patches(),
        &PlaybackLimits::DEFAULT,
    )
    .expect("the piece packs");
    let ticks = |t| score.tempo.ticks(t).expect("on the grid");
    let mut bars: Vec<u64> = made.report.bars.iter().map(|b| ticks(b.start)).collect();
    bars.push(score.tempo.end());
    (packed, bars)
}

fn tune(tempo: u32, voices: &[(&str, &str)]) -> (String, String) {
    let mut abc = format!("%abc-2.1\nX:1\nT:t\nM:4/4\nL:1/4\nQ:1/4={tempo}\nK:C\n");
    let mut perf = String::new();
    for (id, notes) in voices {
        abc.push_str(&format!("V:{id}\n{notes}\n"));
        perf.push_str(&format!("[[voice]]\nid = \"{id}\"\n"));
    }
    (abc, perf)
}

/// Every note at its whole length: a gate is a share of a tied note's whole.
fn ungated((abc, perf): (String, String)) -> (String, String) {
    (abc, perf.replace("[[voice]]", "[[voice]]\ngate = \"1\""))
}

/// `frames` of a stream in blocks of `blocks`, `horizon` read ahead, `told` what follows at a frame.
fn play(
    program: &Program<Vec<u8>>,
    horizon: u64,
    blocks: &[usize],
    told: &[(usize, Option<usize>)],
    frames: usize,
) -> (Vec<f32>, Vec<usize>) {
    let mut stream = MusicStream::of(program.clone(), None, horizon, InTurn(1)).expect("it plays");
    let mut out = vec![0.0; 2 * frames];
    let mut heard = Vec::new();
    let mut done = 0;
    for &block in blocks.iter().cycle() {
        for &(_, piece) in told.iter().filter(|&&(at, _)| at == done) {
            stream.follow(piece);
        }
        let next = told.iter().map(|&(at, _)| at).filter(|&at| at > done).min();
        let end = (done + block).min(next.unwrap_or(frames)).min(frames);
        stream.render(&mut out[2 * done..2 * end]);
        assert!(stream.ahead().count() <= 4096, "the ring is bounded");
        let piece = stream.now().0.piece;
        if heard.last() != Some(&piece) {
            heard.push(piece);
        }
        done = end;
        if done == frames {
            break;
        }
    }
    clean(&out);
    (out, heard)
}

#[test]
fn a_loop_is_a_seam_of_a_piece_with_itself() {
    // 131 a minute: a pass is no whole number of samples, so the carry is at work.
    let (abc, perf) = tune(
        131,
        &[("A", "G,2C D|E2 F G|A B c2|"), ("B", "C,4|G,4|C,4|")],
    );
    let (plain, bars) = piece(&abc, &perf);
    let (looped, _) = piece(&abc, &format!("{perf}[loop]\nfrom = \"1\"\nrest = 0\n"));
    let seam = Seam {
        leave: bars[3],
        always: true,
        ..Seam::default()
    };
    for rate in THREE {
        let program = Program::join(&[&plain], std::slice::from_ref(&seam), rate, Quality::Auto)
            .expect("it joins");
        let frames = 30 * rate as usize;
        let (seamed, _) = play(&program, 5000, &[512], &[], frames);
        let kept = render(&looped, (rate, Quality::Auto), &[512], frames as u64).expect("renders");
        assert!(seamed == kept, "{rate}");
    }
}

#[test]
fn a_note_held_over_a_seam_is_the_one_note_of_the_piece_written_whole() {
    let (left, right) = ("C D E2|F2 G2|", "G2 E2|C4|");
    let bass = "C,4|C,4|";
    let whole = ungated(tune(
        120,
        &[
            ("A", &format!("C D E2|F2 G2-|{right}")),
            ("B", &format!("C,4|C,4-|{bass}")),
        ],
    ));
    let (whole, _) = piece(&whole.0, &whole.1);
    let (a, bars) = ungated(tune(120, &[("A", left), ("B", bass)])).pipe();
    let (b, _) = ungated(tune(120, &[("X", right), ("B", bass)])).pipe();
    let seam = Seam {
        leave: bars[2],
        into: 1,
        voices: vec![(0, 0), (1, 1)],
        tied: vec![0, 1],
        always: true,
        ease: 0.1,
        ..Seam::default()
    };
    // Bar 3 begins on sample 192 000, on the player's grid of 32, as the whole piece has it.
    let program = Program::join(&[&a, &b], &[seam], 48_000, Quality::Auto).expect("it joins");
    let frames = 9 * 48_000;
    let one = render(&whole, (48_000, Quality::Auto), &[512], frames).expect("it renders");
    let (two, heard) = play(&program, 9600, &[512], &[], frames as usize);
    assert_eq!(heard, [0, 1]);
    assert!(two[..one.len()] == one[..], "not one note");
}

trait Pipe {
    fn pipe(self) -> (Vec<u8>, Vec<u64>);
}

impl Pipe for (String, String) {
    fn pipe(self) -> (Vec<u8>, Vec<u64>) {
        piece(&self.0, &self.1)
    }
}

/// A piece of two bars (4 s) that loops, and two that may follow at its end; the bass is held.
fn choices() -> Program<Vec<u8>> {
    let (abc, perf) = tune(120, &[("A", "!p!C D E F|G F E D|"), ("B", "C,4-|C,4|")]);
    let (a, bars) = piece(&abc, &format!("{perf}[loop]\nfrom = \"1\"\nrest = 0\n"));
    let (b, _) = tune(90, &[("A", "c4|d4|e4|"), ("B", "!f!C,4|G,4|C,4|")]).pipe();
    let (c, _) = tune(150, &[("A", "A2 A2|A4|"), ("B", "F,4|F,4|")]).pipe();
    let to = |into| Seam {
        leave: bars[2],
        into,
        voices: vec![(0, 0), (1, 1)],
        tied: vec![1],
        ease: 0.2,
        ..Seam::default()
    };
    Program::join(&[&a, &b, &c], &[to(1), to(2)], 48_000, Quality::Auto).expect("it joins")
}

#[test]
fn what_follows_is_open_until_the_horizon_is_at_the_seam() {
    let program = choices();
    let horizon = 24_000;
    // The bass is let go before the bar line; there it must be known to be held.
    let commit = program.commit(0, 1).expect("a seam") as usize;
    assert!(commit < 192_000 && commit > 150_000, "{commit}");
    let last = (commit - horizon) / 64 * 64;
    let heard =
        |told: &[(usize, Option<usize>)]| play(&program, horizon as u64, &[480], told, 500_000).1;
    assert_eq!(heard(&[]), [0], "unasked, it loops");
    assert_eq!(heard(&[(last, Some(1))]), [0, 1], "at the last moment");
    assert_eq!(
        heard(&[(10, Some(1)), (last, Some(2))]),
        [0, 2],
        "another mind"
    );
    assert_eq!(heard(&[(10, Some(1)), (last, None)]), [0], "and none");
    // Too late for this pass: the loop turns, and the next pass's end leads on.
    let late = play(
        &program,
        horizon as u64,
        &[480],
        &[(last + 64, Some(1))],
        300_000,
    );
    let never = play(&program, horizon as u64, &[480], &[], 300_000);
    assert!(late == never, "nothing changes after the horizon");
    assert_eq!(heard(&[(last + 64, Some(1))]), [0, 1]);
}

#[test]
fn blocks_and_the_horizon_change_nothing() {
    let program = choices();
    let told = [(70_001, Some(1))];
    let (one, _) = play(&program, 4800, &[512], &told, 400_000);
    for blocks in [&[1, 63, 64, 65, 7][..], &[4096], &[1000, 3]] {
        assert!(play(&program, 4800, blocks, &told, 400_000).0 == one);
    }
    for horizon in [0, 100_000] {
        assert!(
            play(&program, horizon, &[512], &told, 400_000).0 == one,
            "{horizon}"
        );
    }
    // A horizon of hours: the ring fills, and only the choice is made sooner.
    let first = [(0, Some(1))];
    let far = play(&program, 1 << 40, &[512], &first, 400_000).0;
    assert!(far == one);
}

#[test]
fn a_singer_reads_the_line_unbroken_over_the_seam() {
    // Froh, the bridge's bar 61 and Valhalla's bar 1 (his last note's pitch is made up here); and a
    // syllable held over, as the end of the second piece's loop into its beginning.
    let (left, bars) = tune(60, &[("Hr", "B,4|"), ("Fro", "z B, G,3/2B,/|")]).pipe();
    let (right, ends) = tune(60, &[("Fro", "D2 D2|D4|"), ("Hr", "D4|D4|")]).pipe();
    let words: [&[&str]; 2] = [&["schreck", "lo", "sen"], &["Pfad!", "ah", "ah"]];
    let seams = [
        Seam {
            leave: bars[1],
            into: 1,
            voices: vec![(0, 1), (1, 0)],
            always: true,
            ..Seam::default()
        },
        Seam {
            from: 1,
            leave: ends[2],
            into: 1,
            enter: 0,
            voices: vec![(0, 0)],
            tied: vec![0],
            always: true,
            ..Seam::default()
        },
    ];
    let program = Program::join(&[&left, &right], &seams, 48_000, Quality::Auto).expect("it joins");
    let mut stream = MusicStream::of(program.clone(), None, 13 * 48_000, InTurn(1)).expect("plays");
    let froh = program.note(0, 1).2;
    stream.render(&mut [0.0; 128]);
    // One sight ahead, before a note of it has ended: seconds, a syllable, how long.
    let mut line: Vec<(f64, &str, f64)> = Vec::new();
    let mut sung = [0, 0];
    for event in stream.ahead() {
        let seconds = |at: i64| (at as f64 / 4800.0).round() / 10.0;
        match event.kind {
            Kind::Note {
                piece,
                note,
                origin,
            } => {
                let (at, length, section, _) = program.note(piece, note);
                if section == froh {
                    let word = words[piece][sung[piece] % words[piece].len()];
                    sung[piece] += 1;
                    line.push((seconds(origin + at), word, seconds(length as i64)));
                }
            }
            Kind::Tie {
                first,
                piece,
                note,
                origin,
                ..
            } => {
                let (at, length, section, _) = program.note(piece, note);
                assert_eq!(section, froh);
                let last = line.last_mut().expect("a note held");
                assert_eq!(last.0, seconds(first.0));
                last.2 = seconds(origin + at + length as i64 - first.0);
            }
            _ => {}
        }
    }
    assert_eq!(
        line[..6],
        [
            (1.0, "schreck", 0.9),
            (2.0, "lo", 1.4),
            (3.5, "sen", 0.5),
            (4.0, "Pfad!", 1.8),
            (6.0, "ah", 1.8),
            (8.0, "ah", 5.8),
        ]
    );
}
