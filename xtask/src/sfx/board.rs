//! The sound board: one self-contained HTML page with every sound, a play button for each of
//! its slots, its sheet, and its numbers (docs/design/audio.md §8.4, §8.5). Downloaded from a
//! PR and opened, it is the way to listen: nothing is fetched, the WAVs and the sheets are
//! inside the page.

use std::fmt::Write;

use crate::pr_assets::base64;

/// One slot of a sound on the board.
pub(super) struct Slot {
    pub(super) number: u32,
    /// The slot's WAV file.
    pub(super) wav: Vec<u8>,
    /// What its numbers say.
    pub(super) numbers: String,
}

/// One sound on the board.
pub(super) struct Entry {
    pub(super) id: String,
    /// How it behaves in the mix, in a line.
    pub(super) about: String,
    /// Slot 0's sheet, a PNG.
    pub(super) sheet: Vec<u8>,
    pub(super) slots: Vec<Slot>,
}

const STYLE: &str = "\
:root { color-scheme: dark; }
body { background: #0d1016; color: #d6dce4; font: 15px/1.5 ui-monospace, Menlo, Consolas, monospace;
  margin: 0 auto; max-width: 1000px; padding: 16px; }
h1 { font-size: 20px; }
h2 { font-size: 17px; margin: 28px 0 2px; }
p { margin: 2px 0; color: #808a98; }
img { display: block; max-width: 100%; height: auto; margin: 8px 0; }
.slot { display: flex; flex-wrap: wrap; align-items: center; gap: 10px; margin: 6px 0; }
.slot span { color: #808a98; font-size: 13px; }
audio { height: 32px; }
button { background: #1c2430; color: inherit; border: 1px solid #2c3440; border-radius: 4px;
  font: inherit; padding: 4px 12px; cursor: pointer; }
";

/// Plays every sound's slot 0, one after another: an uneven one is heard at once.
const SCRIPT: &str = "\
document.getElementById('row').addEventListener('click', () => {
  const firsts = [...document.querySelectorAll('audio[data-slot=\"0\"]')];
  let next = 0;
  const play = () => {
    if (next >= firsts.length) return;
    const audio = firsts[next++];
    audio.currentTime = 0;
    audio.onended = () => setTimeout(play, 350);
    audio.play();
  };
  play();
});
";

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// The page. `heading` says what was rendered (the folder, the rate).
pub(super) fn page(heading: &str, entries: &[Entry]) -> String {
    let mut out = String::from("<!doctype html>\n<html lang=\"en\">\n<head>\n");
    out.push_str("<meta charset=\"utf-8\">\n");
    out.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n");
    out.push_str("<title>Ascmearc sounds</title>\n");
    let _ = write!(out, "<style>\n{STYLE}</style>\n</head>\n<body>\n");
    let _ = writeln!(out, "<h1>Ascmearc sounds</h1>\n<p>{}</p>", escape(heading));
    out.push_str("<p><button id=\"row\">Play every sound in a row</button></p>\n");
    for entry in entries {
        let id = escape(&entry.id);
        let _ = writeln!(
            out,
            "<h2 id=\"{id}\">{id}</h2>\n<p>{}</p>",
            escape(&entry.about)
        );
        for slot in &entry.slots {
            let _ = writeln!(
                out,
                "<div class=\"slot\"><b>{id}.{number}</b><audio controls preload=\"auto\" \
                 data-slot=\"{number}\" src=\"data:audio/wav;base64,{wav}\"></audio>\
                 <span>{numbers}</span></div>",
                number = slot.number,
                wav = base64(&slot.wav),
                numbers = escape(&slot.numbers),
            );
        }
        let _ = writeln!(
            out,
            "<img alt=\"{id}: waveform, spectrogram, numbers\" \
             src=\"data:image/png;base64,{}\">",
            base64(&entry.sheet)
        );
    }
    let _ = write!(out, "<script>\n{SCRIPT}</script>\n</body>\n</html>\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_holds_every_slot_and_fetches_nothing() {
        let entry = |id: &str, slots: u32| Entry {
            id: id.to_owned(),
            about: "magic, priority 8 <loud>".to_owned(),
            sheet: vec![1, 2, 3],
            slots: (0..slots)
                .map(|number| Slot {
                    number,
                    wav: vec![number as u8; 4],
                    numbers: "peak 0.5".to_owned(),
                })
                .collect(),
        };
        let page = page("from a & b", &[entry("beep", 1), entry("crack", 3)]);
        assert_eq!(page.matches("<audio ").count(), 4);
        assert_eq!(page.matches("data-slot=\"0\" src=").count(), 2);
        assert_eq!(page.matches("<img ").count(), 2);
        assert!(page.contains("<b>crack.2</b>"));
        assert!(page.contains("src=\"data:audio/wav;base64,AgICAg==\""));
        assert!(page.contains("src=\"data:image/png;base64,AQID\""));
        // What is written into the page is escaped.
        assert!(page.contains("from a &amp; b") && page.contains("priority 8 &lt;loud&gt;"));
        // Self-contained: no address of anything outside the page.
        assert!(!page.contains("http") && !page.contains("src=\"/"));
    }
}
