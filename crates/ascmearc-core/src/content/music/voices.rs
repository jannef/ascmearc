//! The loader's voice check (docs/design/music.md §9.4): a piece is refused when more of its
//! notes, tails included, ever sound at once than `limits.toml`'s `voices`, or than a voice's
//! own `[[voice]].voices` in its performance file, at the note where the peak is first reached.
//! The count itself is `ascmearc_music::voices`, which the pack holds the pool to; the limits
//! and the per-voice key are the game's, and the refusal is placed in the piece's texts as the
//! compile's own errors are.

use ascmearc_music::voices::{CountError, Moment, Voices, count};
use ascmearc_score::Diagnostic;
use ascmearc_score::perform::Sources;
use ascmearc_score::perform::file::Performance;
use ascmearc_score::report::Compiled;

/// `[[voice]].voices`: the code's ceiling (design §9.4).
const VOICES: (u32, u32) = (1, 128);

/// Counts the voices and refuses a piece past `limit` (`limits.toml`'s `voices`), or a channel
/// past its `[[voice]].voices`, at the note where its peak is first reached: "bar 97:4: 55
/// notes sound at once, the limit is 52 (Vl1 holds 6)". A looped piece whose pass is too short
/// for its tails is refused at its `[loop]`, and a `[[voice]].voices` outside its range at its
/// value.
///
/// # Panics
///
/// When `tails_us` is not one a channel: the caller's mistake, not the piece's.
pub(super) fn check(
    compiled: &Compiled,
    tails_us: &[u32],
    limit: u32,
    perf: &Performance,
    sources: &Sources<'_>,
) -> Result<Voices, Diagnostic> {
    let (score, report) = (&compiled.score, &compiled.report);
    // Each channel's own limit, from its `[[voice]]` (the compile has matched one to each).
    let mut own = vec![None; score.channels.len()];
    for entry in &perf.voice {
        let entry = entry.get_ref();
        let Some(n) = &entry.voices else {
            continue;
        };
        let x = *n.get_ref();
        let (min, max) = VOICES;
        if !(min..=max).contains(&x) {
            return Err(sources.performance_error(
                n.span(),
                format!("[[voice]].voices is {x}, outside {min} to {max}"),
            ));
        }
        if let Some(c) = (score.channels.iter()).position(|ch| ch.id == *entry.id.get_ref()) {
            own[c] = Some(x);
        }
    }
    let voices = match count(score, tails_us) {
        Ok(v) => v,
        Err(e @ CountError::Tails { .. }) => panic!("{e}"),
        Err(e) => {
            let span = perf.looped.as_ref().map_or(0..0, |l| l.span());
            return Err(sources.performance_error(span, e.to_string()));
        }
    };
    let note = |m: Moment| &score.notes[m.note as usize];
    let place = |m: Moment| {
        let at = compiled.position(note(m).onset);
        if m.pass == 0 {
            format!("bar {at}")
        } else {
            format!("bar {at}, pass {}", m.pass + 1)
        }
    };
    if voices.piece.voices > limit
        && let Some(m) = voices.piece.at
    {
        let most = voices
            .most
            .map(|(c, n)| format!(" ({} holds {n})", score.channels[usize::from(c)].id))
            .unwrap_or_default();
        return Err(sources.score_error(
            report.spans[m.note as usize],
            "4.1",
            "note",
            format!(
                "{}: {} notes sound at once, the limit is {limit}{most}",
                place(m),
                voices.piece.voices
            ),
        ));
    }
    for ((ch, peak), own) in score.channels.iter().zip(&voices.channels).zip(&own) {
        if let (Some(own), Some(m)) = (own, peak.at)
            && peak.voices > *own
        {
            return Err(sources.score_error(
                report.spans[m.note as usize],
                "4.1",
                "note",
                format!(
                    "{}: voice {} sounds {} notes at once, its [[voice]].voices is {own}",
                    place(m),
                    ch.id,
                    peak.voices
                ),
            ));
        }
    }
    Ok(voices)
}
