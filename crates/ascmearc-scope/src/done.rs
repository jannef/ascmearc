//! What who listened gives back to who asked, by the clipboard: what was gone through, and where the marks are. It tells
//! of whatever was left without a word too, so that nobody takes silence for a verdict; and with the names hidden it
//! has only the letters, for it is pasted where who listens reads it.

use crate::marks::Mark;
use crate::session::Session;

/// Writes the marks, and says what was done.
pub fn report(open: &mut Session) -> String {
    let saved = match open.marks.save() {
        Ok(file) => {
            let path = open.marks.path.display();
            format!(
                "Marks file: {path}\nAs it was then: cksum {} {}",
                cksum(&file),
                file.len()
            )
        }
        Err(trouble) => format!("THE MARKS COULD NOT BE WRITTEN: {trouble}"),
    };
    let key = match open.marks.key() {
        Some(key) => format!("key {key}"),
        None => "no key".into(),
    };
    let mut lines = vec![format!("Done listening, {key}."), saved];
    lines.extend(open.marks.asked().map(|ask| format!("Question: {ask}")));

    let hidden = open.marks.hidden();
    let tracks = (0..open.entries.len()).map(|n| {
        let commit = open.entries[n].row.commit.as_ref().filter(|_| !hidden);
        let commit = commit.map_or(String::new(), |commit| format!(" at commit {commit}"));
        open.title(n) + &commit
    });
    let tracks = tracks.collect::<Vec<_>>().join(", ");
    let secret = if hidden { " (names hidden)" } else { "" };
    lines.push(format!("Tracks{secret}: {tracks}"));

    let marks: Vec<&Mark> = open.marks.standing().map(|(_, mark)| mark).collect();
    // By what was said of each track: a word, a mark without one, or nothing.
    let said = |wrote: &dyn Fn(&str) -> Option<bool>| {
        let mut all = [Vec::new(), Vec::new(), Vec::new()];
        for entry in &open.entries {
            let name = &*entry.row.name;
            let kind = wrote(name).map_or(2, |word| usize::from(!word));
            all[kind].push(name);
        }
        let kinds = ["a note on", "a mark without a note on", "NOTHING on"].iter();
        let kinds = kinds.zip(&all).filter(|(_, names)| !names.is_empty());
        let kinds = kinds.map(|(kind, names)| format!("{kind} {}", names.join(", ")));
        kinds.collect::<Vec<_>>().join("; ")
    };
    let within = |section: Option<usize>, name: &str| {
        let own = |mark: &&&Mark| mark.section_number == section && mark.track == name;
        let notes = marks.iter().filter(own).map(|mark| !mark.note.is_empty());
        notes.reduce(|a, b| a || b)
    };
    for (number, section) in (1..).zip(open.marks.sections()) {
        if !section.removed {
            let said = said(&|name| within(Some(number), name));
            lines.push(format!("Section {number} {}: {said}", section.name));
        }
    }
    let whole = |name: &str| {
        let mut rows = open.marks.tracks().iter();
        rows.any(|row| row.name == name && !row.verdict.is_empty())
            .then_some(true)
    };
    lines.push(format!("Whole file: {}", said(&whole)));
    let outside = marks
        .iter()
        .filter(|mark| mark.section_number.is_none())
        .count();
    lines.push(format!(
        "Marks: {}, {outside} of them in no section",
        marks.len()
    ));
    let muted = marks.iter().filter(|mark| !mark.muted.is_empty()).count();
    if muted > 0 {
        lines.push(format!(
            "Made while voices were MUTED or stages left out: {muted} of the marks"
        ));
    }
    lines.join("\n")
}

/// What `cksum` says of these bytes.
fn cksum(bytes: &[u8]) -> u32 {
    let long = std::iter::successors(Some(bytes.len()), |n| Some(n >> 8));
    let long = long.take_while(|n| *n > 0).map(|n| n as u8);
    let all = bytes.iter().copied().chain(long);
    !all.fold(0, |crc: u32, byte| {
        (0..8).fold(crc ^ u32::from(byte) << 24, |crc, _| {
            crc << 1 ^ if crc >> 31 == 1 { 0x04c1_1db7 } else { 0 }
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::marks::{Kind, Made, tests::empty};
    use crate::session::{Request, tests::files};

    #[test]
    fn a_checksum_is_the_one_of_the_shell() {
        assert_eq!(cksum(b"123456789"), 930_766_865);
    }

    #[test]
    fn it_tells_what_was_said_and_what_was_not_and_no_hidden_name() {
        let dir = empty("done");
        let paths = files(&dir, &["old_way.wav", "new_way.wav"]);
        let mut request = Request::files(paths, true);
        request.key = Some("besorgt-3".into());
        request.ask = Some("Which has the t?".into());
        let section = |text: &str| text.parse().expect("a section");
        request.sections = vec![section("0.1-0.2:besorgt"), section("0.3-0.4:end")];
        let mut open = Session::open(&request, &dir.join("marks")).expect("it opens");
        let mark = open.mark(1, Kind::Good, [0.1, 0.2], Made::Dragged, Some(0));
        let quiet = report(&mut open);
        assert!(quiet.contains("Section 1 besorgt: a mark without a note on B; NOTHING on A"));
        open.marks.change(mark, |mark| mark.note = "clear".into());
        open.marks.judge("A", "dull".into());

        let text = report(&mut open);
        let file = std::fs::read(&open.marks.path).expect("it is written");
        let path = open.marks.path.display();
        let same = format!(
            "Done listening, key besorgt-3.\n\
             Marks file: {path}\n\
             As it was then: cksum {} {}\n\
             Question: Which has the t?\n\
             Tracks (names hidden): A, B\n\
             Section 1 besorgt: a note on B; NOTHING on A\n\
             Section 2 end: NOTHING on A, B\n\
             Whole file: a note on A; NOTHING on B\n\
             Marks: 1, 0 of them in no section",
            cksum(&file),
            file.len()
        );
        assert_eq!(text, same);
        assert!(!text.contains("_way") && !text.contains("clear"));
        open.marks.tell();
        assert!(report(&mut open).contains("new_way"));
        let _ = std::fs::remove_dir_all(dir);
    }
}
