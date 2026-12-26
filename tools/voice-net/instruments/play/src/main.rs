//! `play FILE.toml:ID solo|section NOTES OUT.wav [CURVES]`: one line on a patch of the game, 48 kHz mono.
//!
//! NOTES: a line a note, `on,off,key,gain` (seconds, MIDI number, dB) and, where a hairpin moves it, its gain at the end. `section` leaves the patch its unison, as the
//! game plays a voice with no `players`; `solo` folds it into one player.
//! CURVES: a line a hundredth of a second, `seconds,key,dB,dB of brightness`. Each note is moved by the curves
//! from 30 ms before its written start, so a slide belongs to the note it goes to, and the note before rings on at its own pitch
//! for the patch's own release; with one note in NOTES the whole line is one. Of its own movement the patch keeps none. Brightness is a shelf from 1500 Hz up, laid on the sound here:
//! the synth has `Param::Bright` for singers only. Nothing of the game is changed.

use ascmearc_synth::player::{Param, Patch, Player, Ramp, Setup, Start, Tables};
use ascmearc_synth::section::{Players, soloist};
use ascmearc_synth::{File, PatchLimits, Sound, validate_patch};

const RATE: u32 = 48_000;
const TAIL: f64 = 0.6;

struct Ramps(Vec<Ramp>);

impl Tables for Ramps {
    fn ramp(&self, index: u32) -> Ramp {
        self.0[index as usize]
    }
    fn curve(&self, index: u32) -> Ramp {
        self.0[index as usize]
    }
}

/// A line's numbers; a missing last one is the one before again.
fn rows(path: &str) -> Vec<[f64; 5]> {
    let text = std::fs::read_to_string(path).expect("a table");
    let row = |line: &str| {
        let mut numbers: Vec<f64> = (line.split(',')).map(|x| x.trim().parse().expect("a number")).collect();
        numbers.extend(numbers.last().copied().filter(|_| numbers.len() == 4));
        <[f64; 5]>::try_from(numbers).expect("four or five numbers a line")
    };
    text.lines().map(row).collect()
}

fn samples(seconds: f64) -> i64 {
    (seconds * f64::from(RATE)).round() as i64
}

/// Takes from the patch what the curves bring.
fn still(patch: &mut Sound) {
    for layer in &mut patch.layers {
        (layer.vibrato, layer.scoop, layer.tremolo, layer.bright) = (None, None, None, None);
        layer.attack = layer.attack.min(0.005);
    }
}

/// The shelf: what is over 1500 Hz, its gain drawn from point to point.
fn shelve(sound: &mut [f64], curves: &[[f64; 5]]) {
    let g = (std::f64::consts::PI * 1500.0 / f64::from(RATE)).tan();
    let (a1, k) = (1.0 / (1.0 + g * (g + std::f64::consts::SQRT_2)), std::f64::consts::SQRT_2);
    let (mut s1, mut s2) = (0.0, 0.0);
    for (i, x) in sound.iter_mut().enumerate() {
        let at = i as f64 / f64::from(RATE) * 100.0;
        let row = |k: usize| curves[k.min(curves.len() - 1)][3];
        let bright = row(at as usize) + (row(at as usize + 1) - row(at as usize)) * at.fract();
        let gain = 10_f64.powf(bright / 20.0);
        // A state-variable filter; the shelf of gain A² is high·A² + band·k·A + low.
        let v3 = *x - s2;
        let band = a1 * (s1 + g * v3);
        let low = s2 + g * band;
        (s1, s2) = (2.0 * band - s1, 2.0 * low - s2);
        let high = *x - k * band - low;
        *x = gain * high + gain.sqrt() * k * band + low;
    }
}

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let (file, id) = words[0].rsplit_once(':').expect("FILE:ID");
    let text = std::fs::read_to_string(file).expect("the patches");
    // The game's own two fields, which are none of the synth's.
    let text: String = text.lines().filter(|l| !l.starts_with("category") && !l.starts_with("spatial")).flat_map(|l| [l, "\n"]).collect();
    let file: File = toml::from_str(&text).expect("patches");
    let mut patch = file.sounds.into_iter().find(|sound| sound.id == id).expect("the patch");
    if words[1] == "solo" {
        patch = soloist(&patch);
    }
    let notes = rows(&words[2]);
    let curves = words.get(4).map(|path| rows(path)).unwrap_or_default();
    let mut ramps = Ramps(Vec::new());
    let start = |on: f64, off: f64, key: f64, gain: f64, seed: u64, ramps: std::ops::Range<u32>| Start {
        patch: 0,
        seed,
        length: samples(off - on).max(1) as u64,
        pitch: key,
        gain_db: gain,
        age: 0,
        ramps,
        gain: 0..0,
        pan: 0..0,
        origin: 0,
        players: 0,
        section: 0,
    };
    let mut starts = Vec::new();
    if curves.is_empty() {
        for (k, [on, off, key, gain, end]) in notes.iter().enumerate() {
            let k = k as u32;
            ramps.0.push(Ramp { from: 0, to: samples(off - on), start: 0.0, end: end - gain, param: Param::Gain });
            starts.push((samples(*on), start(*on, *off, *key, *gain, 0x5eed + u64::from(k), k..k + 1)));
        }
    } else {
        still(&mut patch);
        const EARLY: f64 = 0.03;
        let last = curves[curves.len() - 1][0];
        for (k, note) in notes.iter().enumerate() {
            let on = if k == 0 { 0.0 } else { note[0] - EARLY };
            // A rest between two notes is in the curves: the note before lasts through it, or it would be cut off there.
            let off = notes.get(k + 1).map_or(last, |next| next[0] - EARLY);
            let first = ramps.0.len() as u32;
            for pair in curves.windows(2).filter(|pair| pair[1][0] > on && pair[0][0] < off) {
                let (a, b) = (pair[0], pair[1]);
                for (k, base, param) in [(1, note[2], Param::Pitch), (2, 0.0, Param::Gain)] {
                    let (from, to) = (samples(a[0] - on), samples(b[0] - on));
                    ramps.0.push(Ramp { from, to, start: a[k] - base, end: b[k] - base, param });
                }
            }
            starts.push((samples(on), start(on, off, note[2], 0.0, 0x5eed + k as u64, first..ramps.0.len() as u32)));
        }
    }
    validate_patch(&patch, &PatchLimits::CEILING).expect("a patch");
    let setup = Setup {
        patches: vec![Patch { sound: patch, level: 0.0 }],
        voices: 32,
        steal_fade: 0.01,
        players: Players::DEFAULT,
    };
    let mut player = Player::new(&setup, RATE).expect("a player");
    let end = notes.iter().map(|note| note[1]).fold(curves.last().map_or(0.0, |row| row[0]), f64::max);
    let mut out = vec![0.0_f32; 2 * samples(end + TAIL) as usize];
    let mut waiting = starts.iter().peekable();
    for (k, block) in out.chunks_mut(512).enumerate() {
        let begin = k as i64 * 256;
        while let Some((at, note)) = waiting.next_if(|(at, _)| *at < begin + 256) {
            player.start(note, (at - begin) as u32);
        }
        player.render(&ramps, block);
    }
    let mut mono: Vec<f64> = out.chunks(2).map(|f| 0.5 * f64::from(f[0] + f[1])).collect();
    if !curves.is_empty() {
        shelve(&mut mono, &curves);
    }
    // 32-bit floats, so nothing clips.
    let data: Vec<u8> = mono.iter().flat_map(|x| (*x as f32).to_le_bytes()).collect();
    let mut wav = Vec::from(*b"RIFF");
    wav.extend((36 + data.len() as u32).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16_u32.to_le_bytes());
    wav.extend([3, 0, 1, 0]);
    wav.extend(RATE.to_le_bytes());
    wav.extend((RATE * 4).to_le_bytes());
    wav.extend([4, 0, 32, 0]);
    wav.extend(b"data");
    wav.extend((data.len() as u32).to_le_bytes());
    wav.extend(data);
    std::fs::write(&words[3], wav).expect("written");
}
