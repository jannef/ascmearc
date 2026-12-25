//! Our singer sings a take: the notes of a recording, or a phrase with its written loudness.

use super::dsp::RATE;
use super::ear::Notes;
use ascmearc_synth::numbers::{Number, numbers, set_numbers};
use ascmearc_synth::player::{Param, Patch, Player, Ramp, Setup, Start, Tables};
use ascmearc_synth::section::Players;
use ascmearc_synth::{
    File, Join, Layer, PatchLimits, Say, Sound, Swing, Vowel, VowelRow, validate_patch,
};

/// Who sings, and the table all singers share of what is sung: each vowel's formants, which the
/// singer's own throat (`size`, `width`, `ring`, the tract) moves.
#[derive(Clone)]
pub(super) struct Voice {
    pub(super) patch: Sound,
    rows: Vec<VowelRow>,
}

const LAYER: &str = "layer.1.";

pub(super) const VOWELS: [(&str, Vowel); 5] = [
    ("ah", Vowel::Ah),
    ("eh", Vowel::Eh),
    ("ee", Vowel::Ee),
    ("oh", Vowel::Oh),
    ("ooh", Vowel::Ooh),
];

impl Voice {
    /// The singer of a patch of one singing layer, without what the patch sings.
    pub(super) fn of(mut patch: Sound, rows: Vec<VowelRow>) -> Result<Voice, String> {
        let singer = (patch.layers.first_mut())
            .and_then(|layer| layer.singer.as_mut())
            .ok_or("no singer in the patch's first layer")?;
        singer.vowels.clear();
        singer.formants = None;
        Ok(Voice { patch, rows })
    }

    /// The numbers of who sings, not of what.
    pub(super) fn numbers(&self) -> Vec<Number> {
        let own = numbers(&self.patch).into_iter().filter_map(|mut n| {
            n.name = n.name.strip_prefix(LAYER)?.to_string();
            Some(n)
        });
        own.collect()
    }

    pub(super) fn set(&mut self, list: &[Number]) -> Result<(), String> {
        let own = list.iter().map(|number| Number {
            name: format!("{LAYER}{}", number.name),
            ..number.clone()
        });
        set_numbers(&mut self.patch, &own.collect::<Vec<_>>())
    }

    /// The patch singing `song`'s vowels.
    pub(super) fn on(&self, song: &Song) -> Result<Sound, String> {
        let mut patch = self.patch.clone();
        let singer = patch.layers[0].singer.as_mut().ok_or("no singer")?;
        singer.vowel = song.vowel;
        singer.vowels = (song.says.iter())
            .map(|(at, vowel, over)| Say {
                at: *at,
                vowel: *vowel,
                over: *over,
                formants: None,
            })
            .collect();
        if !song.curves.is_empty() {
            still(&mut patch.layers[0]);
        }
        patch.give_vowels(&self.rows);
        validate_patch(&patch, &PatchLimits::CEILING).map_err(|e| e.to_string())?;
        Ok(patch)
    }

    /// The singer as data.
    pub(super) fn toml(&self, id: &str) -> Result<String, String> {
        let mut patch = self.patch.clone();
        patch.id = id.into();
        let file = File {
            sounds: vec![patch],
            vowels: Vec::new(),
        };
        toml::to_string(&file).map_err(|e| e.to_string())
    }
}

/// Takes from a singer what the curves of a performance bring.
fn still(layer: &mut Layer) {
    (layer.vibrato, layer.scoop, layer.tremolo, layer.bright) = (None, None, None, None);
    layer.attack = layer.attack.min(0.01);
    if let Some(singer) = &mut layer.singer {
        (singer.waver, singer.join, singer.swing) = (0.0, Join::PLAIN, Swing::PLAIN);
        let life = &mut singer.life;
        (life.level, life.tilt, life.press, life.open) = (0.0, 0.0, 0.0, 0.0);
        (life.pitch, life.vibrato, life.mouth, life.heart) = (0.0, 0.0, 0.0, 0.0);
    }
}

/// What is sung in one breath: the notes (seconds, key), where the last one ends, and the vowels;
/// for a phrase also its loudness (seconds, dB), eased from point to point.
#[derive(Clone, Debug)]
pub(super) struct Song {
    pub(super) notes: Notes,
    pub(super) end: f64,
    pub(super) vowel: Vowel,
    pub(super) says: Vec<(f64, Vowel, f64)>,
    pub(super) loud: Vec<(f64, f64)>,
    /// A performance in place of the steps and the loudness: seconds, key, dB, and dB of brightness, from
    /// point to point. The singer then moves by nothing of their own but each cycle's unevenness.
    pub(super) curves: Vec<(f64, f64, f64, f64)>,
}

/// A performance as text: a point a line, its four numbers with commas between.
pub(super) fn curves(text: &str) -> Result<Vec<(f64, f64, f64, f64)>, String> {
    let rows = text.lines().filter(|line| !line.starts_with('#'));
    rows.map(|line| {
        let row = line.split(',').map(|x| x.trim().parse::<f64>().ok());
        match row.collect::<Vec<_>>()[..] {
            [Some(at), Some(key), Some(loud), Some(bright)] => Ok((at, key, loud, bright)),
            _ => Err(format!("a curve's point: `{line}`")),
        }
    })
    .collect()
}

struct Ramps(Vec<Ramp>);

impl Tables for Ramps {
    fn ramp(&self, index: u32) -> Ramp {
        self.0[index as usize]
    }
    fn curve(&self, index: u32) -> Ramp {
        self.0[index as usize]
    }
}

/// Seconds left after a song for its last note to die in; where only the measures hear it, less.
pub(super) const TAIL: f64 = 0.35;
const SHORT_TAIL: f64 = 0.12;

/// `songs` one after the other from the player's second `from` on (another stretch of the singer's
/// slow curves for each), each as its own samples from its first note's start.
pub(super) fn sing(
    voice: &Voice,
    songs: &[&Song],
    from: f64,
    rate: u32,
    tail: f64,
) -> Result<Vec<Vec<f64>>, String> {
    let samples = |seconds: f64| (seconds * f64::from(rate)).round() as i64;
    let mut patches: Vec<Sound> = Vec::new();
    let mut ramps = Ramps(Vec::new());
    let mut starts: Vec<(u64, Start, usize, u64)> = Vec::new();
    let base = samples(from) as u64;
    let mut now = base;
    for (k, song) in songs.iter().enumerate() {
        let patch = voice.on(song)?;
        let index = patches.iter().position(|p| *p == patch).unwrap_or_else(|| {
            patches.push(patch);
            patches.len() - 1
        });
        let first = ramps.0.len() as u32;
        // A take cut from its onset on begins with a little silence.
        let (lead, key) = song.notes[0];
        let begin = now + samples(lead) as u64;
        let mut step = |from, to, start, end, param| {
            ramps.0.push(Ramp {
                from,
                to,
                start,
                end,
                param,
            });
        };
        for (a, b) in song.curves.iter().zip(song.curves.iter().skip(1)) {
            let (from, to) = (samples(a.0 - lead), samples(b.0 - lead));
            step(from, to, a.1 - key, b.1 - key, Param::Pitch);
            step(from, to, a.2, b.2, Param::Gain);
            step(from, to, a.3, b.3, Param::Bright);
        }
        let plain = if song.curves.is_empty() {
            &song.notes[..]
        } else {
            &[]
        };
        for (i, (at, to)) in plain.iter().enumerate() {
            let before = if i == 0 { *to } else { song.notes[i - 1].1 };
            step(
                samples(*at - lead),
                samples(*at - lead),
                before - key,
                to - key,
                Param::Pitch,
            );
        }
        for ((a, x), (b, y)) in song.loud.iter().zip(song.loud.iter().skip(1)) {
            const PARTS: u32 = 8;
            let ease = |i: u32| {
                let k = f64::from(i) / f64::from(PARTS);
                (a + (b - a) * k, x + (y - x) * k * k * (3.0 - 2.0 * k))
            };
            for i in 0..PARTS {
                let ((t, g), (u, h)) = (ease(i), ease(i + 1));
                step(samples(t), samples(u), g, h, Param::Gain);
            }
        }
        starts.push((
            now,
            Start {
                patch: index as u16,
                seed: 0x5eed + k as u64,
                length: samples(song.end - lead).max(1) as u64,
                pitch: key,
                gain_db: 0.0,
                age: 0,
                ramps: first..ramps.0.len() as u32,
                gain: 0..0,
                pan: 0..0,
                // The slow curves count from the player's first second, not from the note.
                origin: 0,
                players: 1,
                section: 0,
            },
            samples(song.end + tail) as usize,
            begin,
        ));
        now += samples(song.end + tail) as u64;
    }
    let setup = Setup {
        patches: patches
            .into_iter()
            .map(|sound| Patch { sound, level: 0.0 })
            .collect(),
        voices: 2,
        steal_fade: 0.01,
        players: Players::DEFAULT,
    };
    let mut player = Player::new(&setup, rate).map_err(|e| e.to_string())?;
    let mut out = vec![0.0_f32; 2 * (now - base) as usize];
    player.reset_at(base);
    let mut waiting = starts.iter().peekable();
    for (k, block) in out.chunks_mut(512).enumerate() {
        let begin = base + k as u64 * 256;
        while let Some((_, start, _, at)) = waiting.next_if(|(_, _, _, at)| *at < begin + 256) {
            player.start(start, (at - begin) as u32);
        }
        player.render(&ramps, block);
    }
    let cut = |(at, _, long, _): &(u64, Start, usize, u64)| {
        let frames = out[2 * (*at - base) as usize..]
            .as_chunks::<2>()
            .0
            .iter()
            .take(*long);
        frames.map(|f| 0.5 * f64::from(f[0] + f[1])).collect()
    };
    Ok(starts.iter().map(cut).collect())
}

/// `songs` at the rate the measures are taken at.
pub(super) fn takes(voice: &Voice, songs: &[&Song], from: f64) -> Result<Vec<Vec<f64>>, String> {
    sing(voice, songs, from, RATE, SHORT_TAIL)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_second_of_the_player_is_another_stretch_of_the_singers_life() {
        let voice = super::super::find(super::super::SINGERS, "woglinde").expect("a singer");
        let song = Song {
            notes: vec![(0.0, 69.0)],
            end: 0.6,
            vowel: VOWELS[0].1,
            says: Vec::new(),
            loud: Vec::new(),
            curves: Vec::new(),
        };
        let at = |from| takes(&voice, &[&song], from).expect("sung").swap_remove(0);
        let (first, again, later) = (at(0.0), at(0.0), at(11.3));
        assert_eq!(first, again);
        assert_eq!(first.len(), later.len());
        let off: f64 = first.iter().zip(&later).map(|(a, b)| (a - b).abs()).sum();
        let all: f64 = first.iter().map(|a| a.abs()).sum();
        assert!(off > 0.05 * all, "{off} of {all}");
    }
}
