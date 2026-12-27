//! One voice as an audio thread's feeder would have it: a song's curves in, blocks of sound out.

use std::sync::Arc;

use crate::net::{self, BLOCK, Hearing, Reader, Weights};
use crate::sound::{Breath, Chance, Desk, Frame, HOP, LATE, OUTPUTS, Sound, Tables, ZERO};

/// Samples a block.
pub const SAMPLES: usize = BLOCK * HOP;
const VOWELS: usize = 5;
const CHANCE: usize = 8;
const STILL: usize = 4;

/// What is sung, 200 frames a second, and by whom.
pub struct Song {
    pub frames: usize,
    pub size: f32,
    pub airy: f32,
    pub start: f32,
    pub place: Vec<f32>,
    pub f0: Vec<f32>,
    pub level: Vec<f32>,
    pub bright: Vec<f32>,
    pub voiced: Vec<f32>,
    pub vowel: Vec<f32>,
    pub chance: Vec<f32>,
    pub noise: Vec<f32>,
}

impl Song {
    pub fn read(bytes: &[u8], inputs: usize) -> Self {
        let mut r = Reader(bytes);
        let n = r.whole();
        let head = r.floats(3);
        Self {
            frames: n,
            size: head[0],
            airy: head[1],
            start: head[2],
            place: r.floats(inputs - 4 - VOWELS - CHANCE),
            f0: r.floats(n),
            level: r.floats(n),
            bright: r.floats(n),
            voiced: r.floats(n),
            vowel: r.floats(n * VOWELS),
            chance: r.floats(n * CHANCE),
            noise: r.floats(n * HOP),
        }
    }

    /// What the network hears at frame `t`.
    fn controls(&self, t: usize, fresh: Option<&mut Chance>, row: &mut [f32]) {
        // The pitch in octaves from 440 Hz: made with the song, not in the block.
        row[0] = libm::log2f(self.f0[t] / 440.0);
        row[1] = (self.level[t] - ZERO) / 20.0;
        row[2] = self.bright[t] / 10.0;
        row[3] = self.voiced[t];
        row[4..4 + VOWELS].copy_from_slice(&self.vowel[t * VOWELS..][..VOWELS]);
        let chance = &mut row[4 + VOWELS..][..CHANCE];
        chance.copy_from_slice(&self.chance[t * CHANCE..][..CHANCE]);
        if let Some(fresh) = fresh {
            chance[STILL..].iter_mut().for_each(|c| *c = fresh.normal());
        }
        row[4 + VOWELS + CHANCE..].copy_from_slice(&self.place);
    }
}

/// A second singer who sings the first one's frames: her own pitch, breath and mouth, no network.
pub struct Copy {
    pub sound: Sound,
    pub detune: f32,
}

pub struct Voice {
    song: Arc<Song>,
    hearing: Hearing,
    pub sound: Sound,
    pub copies: Vec<Copy>,
    fresh: Option<Chance>,
    next: usize,
    controls: Vec<f32>,
    out: Vec<f32>,
}

impl Voice {
    /// `seed`: chance of our own; without it, the song's own, written down.
    pub fn new(w: &Weights, song: Arc<Song>, tables: Arc<Tables>, seed: Option<u64>) -> Self {
        let breath = match seed {
            Some(seed) => Breath::Drawn(Chance::new(seed)),
            None => Breath::Given(song.noise.clone().into_iter()),
        };
        Self {
            hearing: Hearing::new(w),
            sound: Sound::new(tables, song.start, breath, song.airy),
            copies: vec![],
            fresh: seed.map(|s| Chance::new(!s)),
            next: 0,
            controls: vec![0.0; BLOCK * w.inputs],
            out: vec![0.0; BLOCK * w.outputs],
            song,
        }
    }

    pub fn copy(&mut self, tables: Arc<Tables>, seed: u64, detune: f32) {
        let sound = Sound::new(
            tables,
            0.1 * (seed % 10) as f32,
            Breath::Drawn(Chance::new(seed)),
            self.song.airy,
        );
        self.copies.push(Copy { sound, detune });
    }

    pub fn bytes(&self) -> usize {
        self.hearing.bytes()
            + self.sound.bytes()
            + self.copies.iter().map(|c| c.sound.bytes()).sum::<usize>()
            + 4 * (self.controls.len() + self.out.len())
    }

    /// How many samples come before the song's first: the network's reach, the guard's, and half a window.
    pub fn delay(w: &Weights) -> usize {
        (w.ahead() + LATE) * HOP + 512
    }

    pub fn over(&self, w: &Weights) -> bool {
        self.next >= self.song.frames + w.ahead() + LATE + 4
    }

    /// The next block, added to `y`. `trunk`: what the network said, for the comparison.
    pub fn block(
        &mut self,
        w: &Weights,
        desk: &mut Desk,
        y: &mut [f32; SAMPLES],
        trunk: Option<&mut Vec<f32>>,
    ) {
        self.listen(w);
        let ends = [self.song.frames];
        net::step(
            w,
            &mut [&mut self.hearing],
            &ends,
            &self.controls,
            &mut self.out,
            &mut desk.room,
        );
        self.sound(w, desk, y, trunk);
    }

    fn listen(&mut self, w: &Weights) {
        for (row, t) in self.controls.chunks_exact_mut(w.inputs).zip(self.next..) {
            if t < self.song.frames {
                self.song.controls(t, self.fresh.as_mut(), row);
            } else {
                row.fill(0.0);
            }
        }
    }

    fn sound(
        &mut self,
        w: &Weights,
        desk: &mut Desk,
        y: &mut [f32; SAMPLES],
        mut trunk: Option<&mut Vec<f32>>,
    ) {
        let n = self.song.frames;
        for (row, t) in self.out.chunks_exact(w.outputs).zip(self.next..) {
            let mut piece = [0.0f32; HOP];
            let Some(at) = t.checked_sub(w.ahead()) else {
                continue;
            };
            if let Some(trunk) = trunk.as_deref_mut().filter(|_| at < n) {
                trunk.extend_from_slice(row);
            }
            let k = at.min(n - 1);
            let frame = Frame {
                f0: self.song.f0[k],
                level: if at < n { self.song.level[k] } else { -60.0 },
                x: row[..OUTPUTS].try_into().unwrap(),
            };
            let place = &mut y[(t - self.next) * HOP..][..HOP];
            self.sound.push(desk, frame, &mut piece);
            place.iter_mut().zip(&piece).for_each(|(y, p)| *y += p);
            for c in &mut self.copies {
                c.sound.push(
                    desk,
                    Frame {
                        f0: frame.f0 * c.detune,
                        ..frame
                    },
                    &mut piece,
                );
                place.iter_mut().zip(&piece).for_each(|(y, p)| *y += p);
            }
        }
        self.next += BLOCK;
    }
}

/// The next block of several voices, each into its own place; the network works on all of them at once.
pub fn together(w: &Weights, desk: &mut Desk, voices: &mut [(Voice, [f32; SAMPLES])]) {
    let mut controls = std::mem::take(&mut desk.controls);
    let mut out = std::mem::take(&mut desk.out);
    controls.clear();
    for (v, _) in voices.iter_mut() {
        v.listen(w);
        controls.extend_from_slice(&v.controls);
    }
    out.resize(voices.len() * BLOCK * w.outputs, 0.0);
    let ends: Vec<_> = voices.iter().map(|v| v.0.song.frames).collect();
    let mut hearings: Vec<_> = voices.iter_mut().map(|v| &mut v.0.hearing).collect();
    net::step(w, &mut hearings, &ends, &controls, &mut out, &mut desk.room);
    for ((v, y), out) in (voices.iter_mut()).zip(out.chunks_exact(BLOCK * w.outputs)) {
        v.out.copy_from_slice(out);
        y.fill(0.0);
        v.sound(w, desk, y, None);
    }
    (desk.controls, desk.out) = (controls, out);
}

/// The cheapest second singer: the first one's finished sound, late by a time that wanders, so that the pitch does too.
pub struct Shadow {
    line: Vec<f32>,
    at: usize,
    turn: f32,
    speed: f32,
    late: f32,
    depth: f32,
}

impl Shadow {
    /// `late` and `depth` in samples, `speed` in turns a sample.
    pub fn new(late: f32, depth: f32, speed: f32) -> Self {
        Self {
            line: vec![0.0; 8192],
            at: 0,
            turn: late * 0.618,
            speed,
            late,
            depth,
        }
    }

    pub fn add(&mut self, x: &[f32; SAMPLES], y: &mut [f32; SAMPLES]) {
        let mask = self.line.len() - 1;
        for (x, y) in x.iter().zip(y) {
            self.line[self.at & mask] = *x;
            self.turn += self.speed;
            self.turn -= if self.turn >= 1.0 { 1.0 } else { 0.0 };
            let back = self.late + self.depth * sin_cos_one(self.turn) + 2.0;
            let whole = back as usize;
            let f = 1.0 - (back - whole as f32);
            let p = |k: usize| self.line[(self.at.wrapping_sub(whole + 2) + k) & mask];
            let (a, b, c, d) = (p(0), p(1), p(2), p(3));
            // Straight through four points (Catmull and Rom).
            *y += b + 0.5
                * f
                * (c - a + f * (2.0 * a - 5.0 * b + 4.0 * c - d + f * (3.0 * (b - c) + d - a)));
            self.at += 1;
        }
    }
}

fn sin_cos_one(turn: f32) -> f32 {
    crate::math::sin_cos(turn).0
}
