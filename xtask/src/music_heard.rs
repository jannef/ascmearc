//! What `cargo xtask music --wav` plays otherwise than the game does: with other networks (`--networks`), only the
//! voices that sing (`--voices`) or all the others (`--orchestra`), or only some bars (`--bars`). Everything after it is the game's own packer and
//! player ([`crate::music`]).

use std::collections::BTreeSet;

use ascmearc_assets::NETWORKS;
use ascmearc_music::HeldDown;
use ascmearc_score::fixed::Fixed;
use ascmearc_score::report::Compiled;
use ascmearc_score::score::Score;
use ascmearc_score::time::Time;
use ascmearc_sfx::files::Folder;

/// The names of a folder's networks that are not the game's own, byte for byte.
pub(crate) fn others(folder: &Folder) -> Vec<&str> {
    let own = |file: &(&str, &[u8])| NETWORKS.contains(file);
    let others = folder.files().into_iter().filter(|file| !own(file));
    others.map(|(name, _)| name).collect()
}

/// `score` with the notes of the voices that sing words alone, or with those voices silent; its voices, tempo, and
/// length stay. A network performs a voice by its name and its beat alone, so each sings as it does in the whole.
/// A patch's noise goes by its note's number, so the others keep all the notes.
pub(crate) fn part(score: &Score, sung: bool) -> Score {
    let channel = |note: u32| score.notes[note as usize].channel;
    let singers: BTreeSet<u16> = score.words.iter().map(|word| channel(word.note)).collect();
    let mut part = score.clone();
    if !sung {
        for singer in singers {
            part.channels[usize::from(singer)].gain = Fixed::int(-120).expect("it fits");
        }
        return part;
    }
    part.notes.retain(|note| singers.contains(&note.channel));
    // A note's id is its place.
    let mut ids = vec![None; score.notes.len()];
    for (id, note) in (0..).zip(&mut part.notes) {
        ids[note.id as usize] = Some(id);
        note.id = id;
    }
    let stays = |note: &mut u32| match ids[*note as usize] {
        Some(id) => {
            *note = id;
            true
        }
        None => false,
    };
    part.note_ramps.retain_mut(|ramp| stays(&mut ramp.note));
    part.words.retain_mut(|word| stays(&mut word.note));
    part.marks.retain_mut(|mark| stays(&mut mark.note));
    part
}

/// The seconds from the piece's first beat to the beginning of the first and the end of the last of `bars`, `A-B`:
/// each a bar's number, with `@pass` for one pass of a repeat, or for the last `end`.
pub(crate) fn seconds(piece: &Compiled, bars: &str) -> Result<[f64; 2], String> {
    let (first, last) = bars
        .split_once('-')
        .ok_or_else(|| format!("--bars takes A-B, not \"{bars}\""))?;
    let (from, last) = (
        piece.bar_line(first, "--bars")?,
        piece.bar_line(last, "--bars")?,
    );
    let mut starts = piece.report.bars.iter().map(|bar| bar.start);
    let to = starts
        .find(|&start| start > last)
        .unwrap_or(piece.score.length);
    if from >= to {
        return Err(format!("--bars {bars}: its last bar is before its first"));
    }
    let seconds = |at: Time| {
        let at = piece.score.tempo.seconds_at(at);
        let at = at.ok_or_else(|| format!("--bars {bars}: it is not in the piece"))?;
        Ok::<f64, String>(at.num() as f64 / at.den() as f64)
    };
    Ok([seconds(from)?, seconds(to)?])
}

/// Warns of each breath that a limiter held down, with its voice and bar: the game asks too much there.
pub(crate) fn held_down(piece: &Compiled) -> impl Fn(HeldDown) + Send + Sync + 'static {
    let seconds = |at: Time| piece.score.tempo.seconds_at(at);
    let bars = piece.report.bars.iter().map(|bar| {
        let from = seconds(bar.start).map_or(f64::MAX, |s| s.num() as f64 / s.den() as f64);
        let name = piece.position(bar.start);
        (from, name.trim_end_matches(":1").to_string())
    });
    let bars: Vec<_> = bars.collect();
    let voices: Vec<_> = (piece.score.channels.iter())
        .map(|c| c.id.clone())
        .collect();
    move |held| {
        // A breath may begin a little before its beat.
        let bar = bars.iter().rev().find(|(from, _)| *from <= held.at + 0.1);
        let bar = bar.map_or("before the first", |(_, name)| name);
        let voice = &voices[usize::from(held.channel)];
        eprintln!("warning: bar {bar}, voice {voice}: {held}");
    }
}
