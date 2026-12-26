//! The voice check's refusals placed in a piece's texts (docs/design/music.md §9.4). The
//! count and the check are `ascmearc_music`'s (`fit`, which the pack runs): a piece is refused
//! when more of its notes, tails included, ever sound at once than `limits.toml`'s `voices`
//! (the pool the game gives it), or than a voice's own `[[play.voice]].voices`. Here each
//! refusal is placed as the compile's own errors are: at the note where the peak is first
//! reached, at the `[score.loop]` whose pass is too short, or at the `voices` out of range.

use ascmearc_music::Refusal;
use ascmearc_music::voices::Moment;
use ascmearc_score::Diagnostic;
use ascmearc_score::perform::Sources;
use ascmearc_score::report::Compiled;

use super::file::PerformanceFile;

/// The voice refusal `refusal` of the piece `compiled` from `file`, placed: "bar 97:4: 55
/// notes sound at once, the limit is 52 (Vl1 holds 6)". `None` for a refusal of another kind.
pub(super) fn place(
    refusal: &Refusal,
    compiled: &Compiled,
    file: &PerformanceFile,
    sources: &Sources<'_>,
) -> Option<Diagnostic> {
    let (score, report) = (&compiled.score, &compiled.report);
    let play = &file.play.get_ref().voice;
    let note = |m: Moment| &score.notes[m.note as usize];
    let place = |m: Moment| {
        let at = compiled.position(note(m).onset);
        if m.pass == 0 {
            format!("bar {at}")
        } else {
            format!("bar {at}, pass {}", m.pass + 1)
        }
    };
    let at_note = |m: Moment, message: String| {
        sources.score_error(report.spans[m.note as usize], "4.1", "note", message)
    };
    Some(match refusal {
        Refusal::Voices { voice } => {
            let n = play[*voice].get_ref().voices.as_ref()?;
            let (min, max) = ascmearc_music::playback::VOICES.into_inner();
            sources.performance_error(
                n.span(),
                format!(
                    "[[play.voice]].voices is {}, outside {min} to {max}",
                    n.get_ref()
                ),
            )
        }
        Refusal::Count(e) => {
            let span = (file.score.get_ref().looped.as_ref()).map_or(0..0, |l| l.span());
            sources.performance_error(span, e.to_string())
        }
        Refusal::Pool { voices, limit } => {
            let m = voices.piece.at?;
            let most = voices
                .most
                .map(|(c, n)| format!(" ({} holds {n})", score.channels[usize::from(c)].id))
                .unwrap_or_default();
            at_note(
                m,
                format!(
                    "{}: {} notes sound at once, the limit is {limit}{most}",
                    place(m),
                    voices.piece.voices
                ),
            )
        }
        Refusal::Polyphony {
            voice,
            channel,
            voices,
        } => {
            let peak = voices.channels.get(usize::from(*channel))?;
            let own = play[*voice].get_ref().voices.as_ref()?;
            at_note(
                peak.at?,
                format!(
                    "{}: voice {} sounds {} notes at once, its [[play.voice]].voices is {}",
                    place(peak.at?),
                    score.channels[usize::from(*channel)].id,
                    peak.voices,
                    own.get_ref()
                ),
            )
        }
        Refusal::Word { word, why } => {
            sources.score_error(report.words[*word], "5.1", "w: field", why.clone())
        }
        _ => return None,
    })
}
