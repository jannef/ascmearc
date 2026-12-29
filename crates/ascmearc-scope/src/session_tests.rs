use super::*;
use crate::marks::tests::empty;
use std::fs;

/// WAV files of these names, each of a level of its own.
pub(crate) fn files(dir: &Path, names: &[&str]) -> Vec<PathBuf> {
    fs::create_dir_all(dir).expect("a folder");
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 48_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let write = |(n, name): (usize, &&str)| {
        let path = dir.join(name);
        let mut wav = hound::WavWriter::create(&path, spec).expect("a file");
        for at in 0..48_000 {
            let wave = (f64::from(at) * 0.1).sin() * 4000.0 * (n + 1) as f64;
            wav.write_sample(wave as i16).expect("a sample");
        }
        wav.finalize().expect("a whole file");
        path
    };
    names.iter().enumerate().map(write).collect()
}

#[test]
fn hidden_tracks_are_letters_and_their_marks_know_better() {
    let dir = empty("hidden");
    let paths = files(&dir.join("in"), &["rough.wav", "smooth.wav"]);
    let marks = dir.join("marks");
    let mut open = Session::open(&Request::files(paths, true), &marks).expect("it opens");
    assert_eq!([open.title(0), open.title(1)], ["A", "B"]);
    let number = open.mark(1, Kind::Hiss, [0.5, 0.75], Made::Dragged, None);
    let mark = open.marks.all()[number].clone();
    assert_eq!((mark.from_sample, mark.to_sample), (24_000, 36_000));
    assert_eq!(
        (mark.track.as_str(), &mark.source),
        ("B", &open.entries[1].row.source)
    );
    let text = fs::read_to_string(&open.marks.path).expect("it is written");
    assert!(
        text.contains("rough.wav") && text.contains("smooth.wav"),
        "{text}"
    );
    open.marks.tell();
    let real = open.entries[0].row.source.name();
    assert_eq!(open.title(0), format!("A: {real}"));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_stretch_moved_by_less_than_can_be_told_moves_its_marks_once() {
    let dir = empty("small");
    let paths = files(&dir.join("in"), &["a.wav", "b.wav"]);
    let mut open =
        Session::open(&Request::files(paths, false), &dir.join("marks")).expect("it opens");
    let old = [0.25, 0.5];
    for (track, kind) in [(0, Kind::Hiss), (0, Kind::Other), (1, Kind::Click)] {
        open.mark(track, kind, old, Made::Dragged, None);
    }
    open.mark(0, Kind::Click, [0.25, 0.75], Made::Dragged, None);
    let samples = |open: &Session| -> Vec<_> {
        let marks = open.marks.all().iter();
        marks
            .map(|mark| [mark.from_sample, mark.to_sample])
            .collect()
    };
    open.reshape(old, [0.25, 0.50005]);
    let moved = [12_000, 24_002];
    assert_eq!(samples(&open), [moved, moved, moved, [12_000, 36_000]]);
    // Nor by nothing at all.
    let now = [0.25, open.marks.all()[0].to];
    open.reshape(now, now);
    assert_eq!(samples(&open), [moved, moved, moved, [12_000, 36_000]]);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_pair_that_is_hidden_already_keeps_its_letters() {
    let dir = empty("pair");
    let inside = dir.join("in");
    files(&inside, &["B.wav", "A.wav"]);
    fs::write(inside.join("read me.txt"), "no sound").expect("a file");
    fs::write(inside.join("._A.wav"), "no sound").expect("a file");
    for _ in 0..8 {
        let request = Request::files(vec![inside.clone()], true);
        let open = Session::open(&request, &dir.join("marks")).expect("it opens");
        assert_eq!([open.title(0), open.title(1)], ["A", "B"]);
        assert_eq!(open.entries[0].row.source.name(), "A");
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_track_that_nobody_has_any_more_is_not_made_on() {
    let (track, mut writer) = Track::new(48_000, 1 << 30);
    let (tell, told) = std::sync::mpsc::channel();
    fill(&track, move || {
        while !writer.abandoned() {
            writer.write(&[[0.0; 2]]);
            std::thread::yield_now();
        }
        tell.send(()).map_err(|e| e.to_string())
    });
    let wait = std::time::Duration::from_millis(50);
    assert!(told.recv_timeout(wait).is_err(), "it is being made");
    drop(track);
    let wait = std::time::Duration::from_secs(20);
    assert!(told.recv_timeout(wait).is_ok(), "nobody has it");
}
