//! Pieces packed ahead of the load ([`Prepacked`]; docs/dev/music.md "Packed at build time"):
//! taken as they are while the texts they were packed from are the ones loaded, compiled again
//! when one differs (a mod's file), and the build's refusal the load's. That the embedded
//! pieces are what the load makes is ascmearc-assets' test, with its `packed-music` feature.

use super::tests::{PERFORMANCE, SCORE, files, loaded};
use super::*;
use crate::files::tests::{Files, insert, load, under};

const MARK: &[u8] = b"packed ahead";

/// The test piece's files, with the piece packed ahead and its bytes replaced by [`MARK`], so a
/// load that takes it is told from one that compiles it.
fn marked() -> (Files, Vec<Prepacked>) {
    let files = files(SCORE, PERFORMANCE);
    let mut ahead = packs(&files).expect("packs");
    assert_eq!(ahead.len(), 1);
    ahead[0].piece.packed = Arc::from(MARK);
    (files, ahead)
}

fn packs(files: &Files) -> Result<Vec<Prepacked>, crate::files::Refused> {
    prepack(under(files, "music/"), &load(files)?)
}

fn packed((files, ahead): &(Files, Vec<Prepacked>)) -> Arc<[u8]> {
    let sounds = load(files).expect("loads");
    let pieces = Pieces::load(under(files, "music/"), &sounds, ahead).expect("loads");
    pieces.get("t").expect("the piece").packed.clone()
}

#[test]
fn a_piece_packed_ahead_is_taken_as_it_is() {
    assert_eq!(&*packed(&marked()), MARK);
}

#[test]
fn a_piece_whose_score_changed_is_compiled_at_load() {
    let mut files = marked();
    // A mod's score: a comment more, the same notes.
    insert(&mut files.0, "music/t.abc", &format!("{SCORE}% a mod's\n"));
    assert_ne!(&*packed(&files), MARK);
}

#[test]
fn a_piece_is_compiled_at_load_when_a_sound_file_changed() {
    let mut files = marked();
    let path = "data/sounds/music.toml";
    let patches = &files.0[&(false, path.to_string())];
    let patches = format!("{patches}\n# a mod's\n");
    insert(&mut files.0, path, &patches);
    assert_ne!(&*packed(&files), MARK);
}

#[test]
fn a_refusal_at_build_time_is_the_loads() {
    let files = files(&SCORE.replace("C D E F", "C D E F G"), PERFORMANCE);
    let built = packs(&files).expect_err("refused");
    assert_eq!(built, loaded(&files).expect_err("refused"));
    assert_eq!(built.file, "music/t.abc");
    assert!(built.message.starts_with("9:"), "{}", built.message);
}
