//! `cargo xtask sung [ID...] [--check]`: the sung lines of the pieces, `assets/music/sung/ID.abc`,
//! written as the scores a singer reads, `target/sung/ID/VOICE.txt`, all on the clock of the orchestra
//! that plays `assets/music/ID.abc` by its `.toml`: tempo marks, ramps, fermatas, and repeats are in the
//! times. Laid over one pass of the piece from its first bar, each is in its place. The game never
//! reads these files: `music/`'s walk takes no score below it.
//!
//! A sung file is ABC as the pieces are, a voice a singer, its bars, meters, and `Q:` fields the
//! piece's own (`--check`, and `cargo xtask music --check`, refuse any other). Under each line of music
//! that has a note stand two `w:` lines, first the words as printed, then the same syllables in the
//! phonetic alphabet:
//!
//! ```text
//! [V:Wog] !p!(f2e) c2B | (A>EA) (B2A) |
//! w: Wei- _ a! Wa- ga! | Wo- _ ge, du Wel- le, |
//! w: va _ a va ɡə | vo _ ɡə du vɛ lə |
//! ```
//!
//! `_` holds the syllable for a note more, a tied one too. A breath begins after a rest or at `!breath!`,
//! which stands before the note it is taken for, and its first note has a syllable. A tied note is not sung
//! anew, so it takes neither a syllable of its own nor a breath. The bar line that opens a line of music
//! (`|:`) has no `|` in the `w:` lines: there a `|` would go on to the next bar (ABC 2.1, 5.1).
//!
//! A score written is `tempo 60`, then `NOTE:SECONDS=SYLLABLE` for each note and `z:SECONDS` for a
//! rest, so a length is seconds, and `loud DB` before each breath; the bar, the printed words, and the marks are remarks (`# `) before the note
//! they stand at; those of a tied note, before what comes after it. Slurs are not written: a reader that
//! wants a phrase takes it from the sung file. Every length is the difference of two times rounded to a
//! tenth of a millisecond, so nothing adds up.
//!
//! **Our own reading** of a line, where the print has no mark, stands apart from the print: breaths as
//! `!breath!` in the sung file, said in its header to be ours, and loudness in `sung/ID.toml`, whose
//! `[[score.expression]]` entries are a performance file's own (`ascmearc_score::perform::file`). It holds
//! nothing else, for the clock is the piece's, and each entry stands at a breath's first note, for `loud` is
//! that note's loudness: the dB the piece's dynamics give it, counted from the one zero there is
//! (`ascmearc_music::networks::Written::gain`), and the entry's on top. An accent or an sfz is its note's
//! alone, and not in it. A `ˈ` in the second `w:` line stands before a stressed syllable and a `ˌ` before one
//! half stressed, as the phonetic alphabet has them: a piece carries them to its networks, and nothing here
//! reads them yet.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use ascmearc_score::abc::ast::{BodyLine, Element, FieldValue, LyricToken, Section};
use ascmearc_score::expand::{Item, Limits, Mark, Timeline, TimelineVoice, expand};
use ascmearc_score::fixed::Fixed;
use ascmearc_score::perform::file::{Defaults, Performance};
use ascmearc_score::perform::{Sources, compile_piece};
use ascmearc_score::time::{TempoMap, Time};
use ascmearc_sfx::files::music::PerformanceFile;

use crate::{target_dir, workspace_root};

const USAGE: &str = "usage: cargo xtask sung [ID...] [--check]";

/// A breath's seconds, and a grace note's, from the end of the note before: of which at most this share.
const BREATH: f64 = 0.2;
const GRACE: f64 = 0.09;
const TAKES: f64 = 0.4;

/// What a line of words puts under a note: a syllable, and whether a hyphen ends it; none holds the last.
type Word = Option<(String, bool)>;

pub fn run(args: &[String]) -> Result<(), String> {
    let check = args.iter().any(|a| a == "--check");
    let ids: Vec<&String> = args.iter().filter(|a| *a != "--check").collect();
    if let Some(flag) = ids.iter().find(|a| a.starts_with("--")) {
        return Err(format!("{USAGE}: unknown {flag}"));
    }
    let out = target_dir()?.join("sung");
    let all = all()?;
    if let Some(id) = ids.iter().find(|id| !all.contains_key(**id)) {
        return Err(format!("sung: no {id}.abc in assets/music/sung/"));
    }
    for (id, voices) in all {
        if !ids.is_empty() && !ids.contains(&&id) {
            continue;
        }
        for (voice, text) in voices {
            let path = out.join(&id).join(format!("{voice}.txt"));
            if check {
                println!("{id}: {voice} agrees with the piece");
                continue;
            }
            fs::create_dir_all(out.join(&id)).map_err(|e| format!("{}: {e}", out.display()))?;
            fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
            println!("wrote {}", path.display());
        }
    }
    Ok(())
}

/// Each sung file's singers and their scores, by the piece's id. Every file is read, and the first
/// refusal is the answer.
pub(crate) fn all() -> Result<BTreeMap<String, Vec<(String, String)>>, String> {
    let music = workspace_root().join("assets/music");
    let dir = music.join("sung");
    let mut out = BTreeMap::new();
    for entry in fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let path = entry.map_err(|e| e.to_string())?.path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if name.ends_with(".toml") && path.with_extension("abc").exists() {
            continue; // Read with its .abc.
        }
        let Some(id) = name.strip_suffix(".abc") else {
            return Err(format!(
                "music/sung/{name}: only .abc files belong here, and a .toml beside its .abc"
            ));
        };
        let read = |path: &Path| {
            fs::read_to_string(path)
                .map_err(|e| format!("music/sung/{name}: {}: {e}", path.display()))
        };
        let cues = path.with_extension("toml");
        let cues = if cues.exists() {
            read(&cues)?
        } else {
            String::new()
        };
        let voices = scores(
            &read(&path)?,
            &cues,
            &read(&music.join(&*name))?,
            &read(&music.join(format!("{id}.toml")))?,
            &read(&music.join("defaults.toml"))?,
        );
        out.insert(
            id.to_string(),
            voices.map_err(|e| format!("music/sung/{name}: {e}"))?,
        );
    }
    Ok(out)
}

/// The scores of the singers of `sung` over the piece `abc` as `performance` has it played.
fn scores(
    sung: &str,
    cues: &str,
    abc: &str,
    performance: &str,
    defaults: &str,
) -> Result<Vec<(String, String)>, String> {
    let (line, words) = timeline(sung)?;
    let (piece, _) = timeline(abc).map_err(|e| format!("the piece: {e}"))?;
    agree(&line, &piece)?;
    let file: PerformanceFile = toml::from_str(performance).map_err(|e| e.to_string())?;
    let numbers: Defaults = toml::from_str(defaults).map_err(|e| e.to_string())?;
    let sources = Sources::new(abc, performance, defaults);
    let compiled = compile_piece(&sources, file.score.get_ref(), &numbers, &Limits::DEFAULT)
        .map_err(|e| format!("the piece: {}", e.first()))?;
    let loud = loudness(sung, cues, &line, performance, defaults, &numbers)?;
    let mut out = Vec::new();
    for (voice, loud) in line.voices.iter().zip(&loud) {
        let text = score(voice, &line, &words, &compiled.score.tempo, loud)
            .map_err(|(at, e)| format!("line {}: {e}", line_of(sung, at)))?;
        out.push((voice.id.clone(), text));
    }
    Ok(out)
}

/// Each voice's breaths, when they begin and how loud their first notes are, in dB: the marks of `sung` as the
/// piece's dynamics have them, and the expressions of `cues`.
fn loudness(
    sung: &str,
    cues: &str,
    line: &Timeline,
    performance: &str,
    defaults: &str,
    numbers: &Defaults,
) -> Result<Vec<BTreeMap<Time, f64>>, String> {
    #[derive(serde::Deserialize)]
    struct Cues {
        score: Performance,
    }
    let refused = |e: String| format!("its .toml: {e}");
    let table: toml::Table = toml::from_str(cues).map_err(|e| refused(e.to_string()))?;
    let score = table.get("score").and_then(|score| score.as_table());
    let more = (table.keys().filter(|key| *key != "score"))
        .chain((score.iter().flat_map(|s| s.keys())).filter(|key| *key != "expression"))
        .next();
    if let Some(key) = more {
        return Err(refused(format!(
            "`{key}`: only [[score.expression]] belongs here"
        )));
    }
    // What follows them, so that a refusal's line is the file's: the piece's dynamics, but for what is one note's
    // alone; no time cut before a breath, which is `score`'s; and every voice, as a performance must name them.
    let piece: toml::Table = toml::from_str(performance).map_err(|e| e.to_string())?;
    let mut dynamics = (piece["score"].get("dynamics"))
        .and_then(|marks| marks.as_table().cloned())
        .unwrap_or_default();
    for mark in ["accent", "sfz"] {
        dynamics.insert(mark.into(), 0.0.into());
    }
    let mut cues = format!("{cues}\n[score.dynamics]\n{dynamics}\n[score.gate]\nbreath = 0\n");
    for voice in &line.voices {
        write!(cues, "\n[[score.voice]]\nid = {:?}\n", voice.id).expect("a string takes it");
    }
    let performance: Cues = toml::from_str(&cues).map_err(|e| refused(e.to_string()))?;
    let sources = Sources::new(sung, &cues, defaults);
    let compiled = compile_piece(&sources, &performance.score, numbers, &Limits::DEFAULT)
        .map_err(|e| format!("as performed: {}", e.first()))?;
    let mut out: Vec<BTreeMap<Time, f64>> = Vec::new();
    for voice in &line.voices {
        // A grace may put its note off a little.
        let notes = |at| {
            (compiled.score.notes.iter())
                .filter(|n| compiled.score.channels[usize::from(n.channel)].id == voice.id)
                .find(|n| n.onset >= at)
        };
        let gain = |at| notes(at).map(|n| n.gain.raw() as f64 / Fixed::ONE.raw() as f64);
        let breaths = breaths(voice).into_iter();
        out.push(breaths.filter_map(|at| Some((at, gain(at)?))).collect());
    }
    for cue in &compiled.report.expressions {
        let refused = |why: &str| refused(format!("the expression at \"{}\" {why}", cue.at));
        if cue.gain.is_none() || cue.gate.is_some() {
            return Err(refused("is no loudness: it has a gain, and no gate"));
        }
        for (voice, breaths) in line.voices.iter().zip(&out) {
            let its = cue.voices.contains(&voice.id);
            if its && cue.times.iter().any(|at| !breaths.contains_key(at)) {
                return Err(refused("does not stand at a breath's first note"));
            }
        }
    }
    Ok(out)
}

/// When a singer's breaths begin: at the first note, and at each after a rest or a `!breath!`.
fn breaths(voice: &TimelineVoice) -> Vec<Time> {
    let mut out = Vec::new();
    let mut resting = true;
    for item in &voice.items {
        if !item.notes.is_empty() && (resting || marked(item, "breath")) {
            out.push(item.at);
        }
        resting = item.rest || resting && item.notes.is_empty();
    }
    out
}

fn line_of(text: &str, at: u32) -> usize {
    1 + text[..at as usize].matches('\n').count()
}

/// A score unrolled, and what its `w:` lines put under each note, by where it is written: the
/// printed word and the phonetic one.
#[expect(clippy::type_complexity)]
fn timeline(text: &str) -> Result<(Timeline, BTreeMap<u32, (Word, Word)>), String> {
    let parsed = ascmearc_score::abc::parse(text).map_err(|e| e.first().to_string())?;
    let line =
        expand(text, &parsed.file, None, &Limits::DEFAULT).map_err(|e| e.first().to_string())?;
    let mut words = BTreeMap::new();
    let bodies = parsed.file.sections.iter().filter_map(|s| match s {
        Section::Tune(tune) => Some(&tune.body),
        _ => None,
    });
    for body in bodies {
        let mut rows = body.iter().peekable();
        while let Some(row) = rows.next() {
            let BodyLine::Music(music) = row else {
                continue;
            };
            let mut under = Vec::new();
            while let Some(BodyLine::Field(field)) = rows.peek()
                && let FieldValue::Lyrics(tokens) = &field.value
            {
                under.push(syllables(tokens, &music.elements));
                rows.next();
            }
            if under.is_empty() {
                continue;
            }
            let at = |e: &str| format!("line {}: {e}", line_of(text, music.span.start));
            let [printed, said] = <[_; 2]>::try_from(under).map_err(|_| {
                at("two w: lines stand under a line of music: the words, then the signs")
            })?;
            let (printed, said) = (printed.map_err(|e| at(&e))?, said.map_err(|e| at(&e))?);
            for ((note, a), (_, b)) in printed.into_iter().zip(said) {
                if a.is_some() != b.is_some() {
                    return Err(at("the words and the signs hold different notes"));
                }
                words.insert(note, (a, b));
            }
        }
    }
    Ok((line, words))
}

/// One `w:` line laid under the notes of its line of music, each with where it is written.
fn syllables(tokens: &[LyricToken], music: &[Element]) -> Result<Vec<(u32, Word)>, String> {
    let mut out = Vec::new();
    let mut tokens = tokens.iter();
    for element in (music.iter()).skip_while(|e| matches!(e, Element::Bar(_))) {
        match element {
            Element::Note(note) => {
                let word = match tokens.next() {
                    Some(LyricToken::Syllable { text, hyphen }) if !text.is_empty() => {
                        Some((text.replace('~', " "), *hyphen))
                    }
                    Some(LyricToken::Hold) => None,
                    Some(LyricToken::Bar) => {
                        return Err("a w: line's bar has fewer syllables than notes".into());
                    }
                    _ => return Err("a note has neither a syllable nor a _".into()),
                };
                out.push((note.span.start, word));
            }
            Element::Chord(_) => return Err("a singer has no chord".into()),
            Element::Bar(_) => match tokens.next() {
                Some(LyricToken::Bar) => {}
                _ => {
                    return Err(
                        "each bar line has its | in the w: lines, after its last syllable".into(),
                    );
                }
            },
            _ => {}
        }
    }
    match tokens.next() {
        None => Ok(out),
        Some(_) => Err("a w: line goes on past its notes".into()),
    }
}

/// Refuses a sung file whose bars, tempo marks, or holds are not the piece's.
fn agree(sung: &Timeline, piece: &Timeline) -> Result<(), String> {
    for (a, b) in sung.bars.iter().zip(&piece.bars) {
        if a != b {
            return Err(format!(
                "bar {} (pass {}) begins at {} with a meter of {}, the piece's bar {} (pass {}) at {} with {}",
                a.number,
                a.pass,
                a.start,
                meter(a.meter),
                b.number,
                b.pass,
                b.start,
                meter(b.meter)
            ));
        }
    }
    if (sung.bars.len(), sung.length) != (piece.bars.len(), piece.length) {
        return Err(format!(
            "{} bars, {} whole notes long; the piece has {}, {}",
            sung.bars.len(),
            sung.length,
            piece.bars.len(),
            piece.length
        ));
    }
    let marks = |t: &Timeline| -> Vec<_> { t.tempo.iter().map(|m| (m.at, m.period())).collect() };
    let (ours, theirs) = (marks(sung), marks(piece));
    if ours != theirs {
        let at = (0..).find(|&i| ours.get(i) != theirs.get(i)).unwrap_or(0);
        let bar = ours
            .get(at)
            .or(theirs.get(at))
            .map_or(0, |m| bar(sung, m.0));
        return Err(format!("bar {bar}: its Q: fields are not the piece's"));
    }
    let holds = |t: &Timeline| -> Vec<(Time, Time)> {
        let items = t.voices.iter().flat_map(|v| &v.items);
        (items.filter(|i| marked(i, "fermata") || marked(i, "invertedfermata")))
            .map(|i| (i.at, end(i)))
            .collect()
    };
    let theirs = holds(piece);
    for (from, to) in holds(sung) {
        if !theirs.iter().any(|&(a, b)| a < to && from < b) {
            return Err(format!(
                "bar {}: a fermata, and no voice of the piece holds there",
                bar(sung, from)
            ));
        }
    }
    Ok(())
}

fn meter(m: Option<Time>) -> String {
    m.map_or("none".into(), |m| m.to_string())
}

fn marked(item: &Item, name: &str) -> bool {
    (item.marks.iter()).any(|m| matches!(m, Mark::Decoration(d) if d == name))
}

fn bar(line: &Timeline, at: Time) -> u32 {
    (line.bars.iter().rev())
        .find(|b| b.start <= at)
        .map_or(0, |b| b.number)
}

/// Where an item's note stops as sung, its ties joined.
fn end(item: &Item) -> Time {
    let long = item.notes.first().map_or(item.length, |n| n.length);
    item.at.checked_add(long).expect("a note's end fits")
}

/// The piece's second at `at`, which may stand off the grid of the orchestra's notes: between two
/// ticks the tempo is one.
fn seconds(tempo: &TempoMap, at: Time) -> f64 {
    let ticks = at.num() as f64 / at.den() as f64 * tempo.grid() as f64;
    let on = |tick: f64| {
        let second = tempo.seconds((tick as u64).min(tempo.end()));
        second.map_or(0.0, |s| s.num() as f64 / s.den() as f64)
    };
    on(ticks) + (on(ticks.ceil()) - on(ticks)) * ticks.fract()
}

/// One singer's score. A refusal says where in the text.
fn score(
    voice: &TimelineVoice,
    line: &Timeline,
    words: &BTreeMap<u32, (Word, Word)>,
    tempo: &TempoMap,
    loud: &BTreeMap<Time, f64>,
) -> Result<String, (u32, String)> {
    // What is sung or silent, from its second on: the remark before it, the note, the syllable.
    let mut sung: Vec<(f64, String, String)> = Vec::new();
    let mut resting = true;
    // A tied note's waits for what comes after it.
    let mut remark = String::new();
    let mut barred = u32::MAX;
    for item in &voice.items {
        let refused = |e: &str| (item.span.start, e.to_string());
        if item.layer > 0 {
            return Err(refused("a singer has no overlay"));
        }
        let here = bar(line, item.at);
        if here != barred {
            barred = here;
            write!(remark, " bar {here}").expect("a string takes it");
        }
        for mark in &item.marks {
            if let Mark::Decoration(name) = mark {
                write!(remark, " !{name}!").expect("a string takes it");
            }
        }
        let mut start = seconds(tempo, item.at);
        // How far back into the last note `long` seconds before this one reach.
        let back = |sung: &[(f64, String, String)], long: f64| {
            let before = sung.last().map_or(start, |s| s.0);
            start - long.min(TAKES * (start - before))
        };
        if item.rest {
            if !resting || !remark.is_empty() {
                sung.push((start, std::mem::take(&mut remark), "z".into()));
            }
            resting = true;
            continue;
        }
        let Some(note) = item.notes.first() else {
            // Tied to the note before.
            if marked(item, "breath") {
                return Err(refused("a !breath! on a tied note"));
            }
            if matches!(words.get(&item.span.start), Some((Some(_), _))) {
                return Err(refused("a tied note with a syllable of its own"));
            }
            continue;
        };
        if !resting && marked(item, "breath") {
            sung.push((back(&sung, BREATH), String::new(), "z".into()));
            resting = true;
        }
        let (printed, said) = words
            .get(&note.span.start)
            .ok_or_else(|| refused("a note with no words under its line"))?;
        if let Some((text, hyphen)) = printed {
            write!(remark, " {text}{}", if *hyphen { "-" } else { "" }).expect("a string takes it");
        }
        let mut syllable = match said {
            Some((text, _)) => format!("={text}"),
            None if resting => return Err(refused("a breath begins on a held syllable")),
            None => String::new(),
        };
        // The breath's loudness is a line of its own under its remark.
        if resting && let Some(db) = loud.get(&item.at) {
            write!(remark, "\nloud {:.1}", db).expect("a string takes it");
        }
        resting = false;
        let graces: Vec<_> = item.graces.iter().flat_map(|g| &g.notes).collect();
        let long = GRACE * graces.len() as f64;
        let from = back(&sung, long);
        if sung.is_empty() {
            // Nothing before to take from.
            start += long;
        }
        for (k, grace) in graces.iter().enumerate() {
            let at = from + (start - from) * k as f64 / graces.len() as f64;
            let [pitch] = grace.pitches[..] else {
                return Err(refused("a singer has no chord as a grace note"));
            };
            let word = std::mem::take(&mut syllable);
            sung.push((at, std::mem::take(&mut remark), format!("{pitch}|{word}")));
        }
        let note = format!("{}|{syllable}", note.pitch);
        sung.push((start, std::mem::take(&mut remark), note));
    }
    let mut out = format!(
        "# {}, sung over one pass of the piece from its first bar. A length is seconds.\ntempo 60",
        voice.name
    );
    let ends = (sung.iter().skip(1).map(|s| s.0)).chain([seconds(tempo, line.length)]);
    let tenths = |s: f64| (s * 10_000.0).round() as i64;
    for ((at, remark, note), end) in sung.iter().zip(ends) {
        let long = tenths(end) - tenths(*at);
        let (name, syllable) = note.split_once('|').unwrap_or((note, ""));
        out.push_str(&if remark.is_empty() {
            " ".into()
        } else {
            format!("\n#{remark}\n")
        });
        write!(
            out,
            "{name}:{}.{:04}{syllable}",
            long / 10_000,
            long % 10_000
        )
        .expect("a string takes it");
    }
    out.push('\n');
    if !remark.is_empty() {
        writeln!(out, "#{remark}").expect("a string takes it");
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::scores;

    const HEAD: &str = "%abc-2.1\nX:1\nT:t\nM:3/4\nL:1/4\nQ:1/4=60\nK:F\n";
    const SUNG: &str = "V:Wog\nz !p!c2- | c d !fermata!e | (f/e/d) z |\n\
                        w: Wei- | _ a! Wa- | ga _ _ |\nw: vae̯ | _ a va | ɡə _ _ |\n\
                        [Q:1/4=120] c !breath!{e}d2 |]\nw: du du |\nw: du du |\n";
    const PIECE: &str = "V:Vc\nC,3 | C,2 !fermata!C, | C,3 | [Q:1/4=120] C,3 |]\n";
    const FILE: &str = "[score.dynamics]\np = -9.0\nmf = -5.0\nstart = \"mf\"\naccent = 4.0\n\
                        [[score.voice]]\nid = \"Vc\"\n[[play.voice]]\nid = \"Vc\"\npatch = \"sine\"\n";

    fn sung(text: &str, piece: &str) -> Result<String, String> {
        cued(text, "", piece)
    }

    fn cued(sung: &str, cues: &str, piece: &str) -> Result<String, String> {
        let defaults = crate::workspace_root().join("assets/music/defaults.toml");
        let defaults = std::fs::read_to_string(defaults).unwrap();
        let all = scores(
            &format!("{HEAD}{sung}"),
            cues,
            &format!("{HEAD}{piece}"),
            FILE,
            &defaults,
        )?;
        Ok(all[0].1.clone())
    }

    #[test]
    fn every_sign_of_the_sung_lines_has_a_row() {
        let table = crate::workspace_root().join("assets/data/sounds/ipa.toml");
        let table = std::fs::read_to_string(table).expect("the table");
        let table: ascmearc_music::Alphabet = toml::from_str(&table).expect("it reads");
        for (id, voices) in super::all().expect("they read") {
            for (voice, text) in voices {
                let lines = text.lines().filter(|line| !line.starts_with('#'));
                let said = lines.flat_map(str::split_whitespace);
                for syllable in said.filter_map(|note| Some(note.split_once('=')?.1)) {
                    let read = table.reads(syllable);
                    assert_eq!(read, Ok(()), "{id}, {voice}");
                }
            }
        }
    }

    #[test]
    fn a_singers_score_is_on_the_pieces_clock() {
        let text = sung(SUNG, PIECE).unwrap();
        let notes: Vec<&str> = (text
            .lines()
            .filter(|l| !l.starts_with('#') && !l.starts_with("loud")))
        .flat_map(str::split_whitespace)
        .skip(2)
        .collect();
        // The fermata lasts twice its beat, and the last bar is twice as fast.
        assert_eq!(
            notes.join(" "),
            "z:1.0000 C5:3.0000=vae̯ D5:1.0000=a E5:2.0000=va F5:0.5000=ɡə E5:0.5000 D5:1.0000 z:1.0000 \
             C5:0.3000=du z:0.1200 E5:0.0800=du D5:1.0000"
        );
        assert!(text.contains("\n# bar 1\nz:"), "{text}");
    }

    #[test]
    fn a_breath_is_as_loud_as_the_marks_and_our_own_cues_say() {
        let cue = |at: &str, says: &str| {
            format!(
                "[[score.expression]]\nword = \"ours\"\nat = \"{at}\"\nvoices = [\"Wog\"]\n{says}\n"
            )
        };
        // The dynamics are FILE's. An accent is its note's, not the breath's.
        let accent = SUNG.replacen("!p!c", "!p!!accent!c", 1);
        for (text, cues, first, last) in [
            (SUNG, String::new(), "loud -9.0\nC5", "loud -9.0\nE5"),
            (
                &accent,
                cue("1:2", "gain = 1.5"),
                "loud -7.5\nC5",
                "loud -7.5\nE5",
            ),
            (
                SUNG,
                cue("4:2", "gain = 5.0"),
                "loud -9.0\nC5",
                "loud -4.0\nE5",
            ),
            (
                &SUNG.replacen("!p!", "", 1),
                String::new(),
                "loud -5.0\nC5",
                "loud -5.0\nE5",
            ),
        ] {
            let text = cued(text, &cues, PIECE).unwrap();
            assert!(text.contains(first) && text.contains(last), "{text}");
        }

        let gain = "gain = 1.0";
        for (cues, message) in [
            (cue("9", gain), "3:6"),
            (
                cue("2:2", gain),
                "\"2:2\" does not stand at a breath's first note",
            ),
            (
                cue("1", gain),
                "\"1\" does not stand at a breath's first note",
            ),
            (cue("1:2", "gate = \"1/2\""), "\"1:2\" is no loudness"),
            (
                cue("1:2", gain) + "[score.piece]\ngain = 1.0\n",
                "`piece`: only [[score.expression]]",
            ),
            ("[play]\n".into(), "`play`: only [[score.expression]]"),
        ] {
            let refused = cued(SUNG, &cues, PIECE).unwrap_err();
            assert!(refused.contains(message), "{refused}");
        }
    }

    #[test]
    fn what_stands_on_a_tied_note_comes_before_the_next_thing_written() {
        let text = "V:Wog\n|: {f}c3- | c !mf!c- !<(!c!<)! :|\nw: la | _ di _ |\nw: la | _ di _ |\n";
        let text = sung(text, "V:Vc\n|: C,3 | C,3 :|\n").unwrap();
        // The grace note has nothing before it to take from, so the note after it gives the time.
        let start =
            "# bar 1 la\nloud -5.0\nF5:0.0900=la C5:3.9100\n# bar 2 !mf! di\nC5:1.9100=di\n";
        assert!(text.contains(start), "{text}");
        assert!(
            text.contains("\n# !crescendo(! !crescendo)! bar 1 la\n"),
            "{text}"
        );
        assert!(
            text.ends_with("C5:2.0000=di\n# !crescendo(! !crescendo)!\n"),
            "{text}"
        );

        for (from, to, message) in [
            ("w: Wei- | _ a!", "w: Wei- | Oh a!", "line 9: the words"),
            (
                "| c d",
                "| !breath!c d",
                "line 9: a !breath! on a tied note",
            ),
            (
                "{e}",
                "{[ce]}",
                "line 12: a singer has no chord as a grace note",
            ),
        ] {
            let refused = sung(&SUNG.replacen(from, to, 1), PIECE).unwrap_err();
            assert!(refused.contains(message), "{refused}");
        }
        let own = SUNG.replacen("| _ a", "| la a", 2);
        let refused = sung(&own, PIECE).unwrap_err();
        assert!(
            refused.contains("line 9: a tied note with a syllable"),
            "{refused}"
        );
    }

    #[test]
    fn a_sung_file_that_is_not_the_pieces_is_refused() {
        for (from, to, message) in [
            (
                "[Q:1/4=120] c",
                "[Q:1/4=120] z3 | c",
                "line 12: each bar line has its | in the w: lines",
            ),
            (
                "V:Wog\n",
                "V:Wog\nz3 |\n",
                "5 bars, 15/4 whole notes long; the piece has 4, 3",
            ),
            (
                "V:Wog\nz !p!c2- |",
                "V:Wog\n[M:4/4] z2 !p!c2- | [M:3/4]",
                "bar 1 (pass 1) begins at 0 with a meter of 1, the piece's bar 1 (pass 1) at 0 with 3/4",
            ),
            (
                "[Q:1/4=120]",
                "[Q:1/4=100]",
                "bar 4: its Q: fields are not the piece's",
            ),
            (
                "d !fermata!e",
                "!fermata!d e",
                "bar 2: a fermata, and no voice of the piece holds there",
            ),
            (
                "du du |\n",
                "du _ |\n",
                "line 12: the words and the signs hold different notes",
            ),
            (
                "du du |\n",
                "du |\n",
                "line 12: a w: line's bar has fewer syllables than notes",
            ),
            (
                "| ɡə _ _",
                "| ɡə _ _ _",
                "line 9: each bar line has its | in the w: lines, after its last syllable",
            ),
            (
                "w: vae̯ | _ a va | ɡə _ _ |\n",
                "",
                "line 9: two w: lines stand under a line of music: the words, then the signs",
            ),
        ] {
            let changed = SUNG.replacen(from, to, 1);
            assert_ne!(changed, SUNG);
            let refused = sung(&changed, PIECE).unwrap_err();
            assert!(refused.contains(message), "{refused}");
        }
    }
}
