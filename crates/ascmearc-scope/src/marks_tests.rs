use super::*;
use std::time::Duration;

fn row(name: &str, file: &str) -> TrackRow {
    TrackRow {
        name: name.into(),
        source: Source::File(file.into()),
        rate: 48_000,
        samples_hash: Some("00ff".into()),
        commit: None,
        verdict: String::new(),
    }
}

pub(crate) fn empty(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ascmearc-scope-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

#[test]
fn a_mark_survives_and_so_does_one_taken_away() {
    let dir = empty("survives");
    let tracks = vec![row("A", "/x/new.wav"), row("B", "/x/old.wav")];
    let mark = |from: f64| Mark {
        kind: Kind::VolumeJump,
        from,
        to: from + 0.4,
        from_sample: 1,
        to_sample: 2,
        strength: 3,
        note: "\"rrr\" is\n= harsh".into(),
        made: Made::Held,
        track: "B".into(),
        source: Source::File("/x/old.wav".into()),
        bar: Some("12@2".into()),
        section: Some("2".into()),
        commit: None,
        hidden: true,
        removed: false,
    };
    let mut marks = Marks::open(&dir, tracks.clone(), true).expect("it opens");
    marks.add(mark(11.02));
    marks.add(mark(0.1 + 0.2));
    marks.change(0, |mark| mark.removed = true);
    marks.judge("B", "reduced, not gone".into());
    let section = |from: f64, name: &str| Section {
        from,
        to: from + 0.2,
        name: name.into(),
        own: false,
        first: None,
        removed: false,
    };
    marks.ask(Some("Is the s gone?".into()), vec![section(1.36, "nur")]);
    let own = marks.keep([11.0, 11.5]);
    marks.rename(own, "zwei".into());
    assert_eq!(marks.trouble, None);
    let written = marks.all().to_vec();
    drop(marks);

    let turned = vec![row("A", "/x/old.wav"), row("B", "/x/new.wav")];
    let mut again = Marks::open(&dir, turned.clone(), true).expect("it opens");
    assert_eq!(again.asked(), Some("Is the s gone?"));
    let sections = |marks: &Marks| -> Vec<String> {
        let all = marks.sections().iter();
        all.map(|section| section.name.clone()).collect()
    };
    assert_eq!(sections(&again), ["nur", "zwei"]);
    let marked = again.all()[0].section.as_deref();
    assert_eq!(marked, Some("zwei"), "a mark has its section's new name");
    again.place(0, [1.3, 1.5]);
    again.ask(None, vec![section(2.0, "Zwerg"), section(1.36, "nur")]);
    assert_eq!(sections(&again), ["Zwerg", "nur", "zwei"]);
    let moved = &again.sections()[1];
    assert_eq!((moved.from, moved.first), (1.3, Some([1.36, 1.36 + 0.2])));
    assert_eq!(again.all(), written);
    let names = again
        .tracks()
        .iter()
        .map(|row| (&*row.name, &row.source, &*row.verdict));
    let was = [
        ("A", &tracks[0].source, ""),
        ("B", &tracks[1].source, "reduced, not gone"),
    ];
    assert!(names.eq(was), "each is called what it was called");
    for hidden in [true, false] {
        let trouble = Marks::open(&dir, turned.clone(), hidden).expect_err("the other has it");
        assert!(trouble.contains("open in a window already"), "{trouble}");
    }
    let path = again.path.clone();
    drop(again);
    let known = Marks::open(&dir, turned, false).expect("it opens");
    assert_eq!(known.all(), written, "the names may be told of these");

    let mut other = tracks;
    other[1].samples_hash = Some("ff00".into());
    let mut second = Marks::open(&dir, other.clone(), true).expect("it opens");
    let mut other = Marks::open(&dir, other, true).expect("nothing is marked in the second");
    assert!(
        other.all().is_empty(),
        "another file of the same name is another track"
    );
    // Both were opened before either wrote.
    second.add(mark(1.0));
    other.add(mark(2.0));
    let mut paths = [path, second.path.clone(), other.path.clone()];
    paths.sort();
    assert!(paths.iter().all(|path| path.exists()));
    assert!(paths[0] != paths[1] && paths[1] != paths[2], "{paths:?}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_file_is_named_by_its_moment() {
    let at = |seconds| stamp(UNIX_EPOCH + Duration::from_secs(seconds));
    assert_eq!(at(0), "1970-01-01-0000");
    assert_eq!(at(951_825_599), "2000-02-29-1159");
    assert_eq!(at(1_798_761_599), "2026-12-31-2359");
}
