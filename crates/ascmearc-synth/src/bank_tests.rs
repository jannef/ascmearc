//! A list of sounds as bytes: the full sound round-trips, the list carries its own version,
//! and the sound set's bytes hold the list as it is (the proptests draw the rest).

use crate::bank::{KIND, read, write};
use crate::loudness::Loudness;
use crate::set::{self, Set};
use crate::set_tests::everything;
use crate::test_support::patches;

fn sounds() -> Vec<crate::Sound> {
    let mut sounds: Vec<_> = patches().into_iter().map(|(_, sound)| sound).collect();
    sounds.push(everything());
    sounds
}

#[test]
fn every_field_round_trips() {
    let sounds = sounds();
    assert_eq!(read(&write(&sounds)), Ok(sounds));
    assert_eq!(KIND, 1);
}

#[test]
fn an_empty_list_is_its_kind_and_a_count() {
    let bytes = write(&[]);
    assert_eq!(bytes, [KIND.to_le_bytes().as_slice(), &[0; 4]].concat());
    assert_eq!(read(&bytes), Ok(Vec::new()));
}

#[test]
fn a_list_of_another_kind_is_refused() {
    let mut bytes = write(&sounds());
    bytes[..2].copy_from_slice(&(KIND + 1).to_le_bytes());
    let why = read(&bytes).unwrap_err();
    assert!(
        why.contains(&format!("of kind {}, not {KIND}", KIND + 1)),
        "{why}"
    );
    // The sound set reads its sounds through the list, so it refuses them too.
    let mut set = set::pack(&sounds(), &Loudness::DEFAULT, &[]);
    set[..2].copy_from_slice(&(KIND + 1).to_le_bytes());
    assert!(Set::read(&set).unwrap_err().contains("of kind"));
}

#[test]
fn damaged_bytes_are_refused_not_read() {
    let bytes = write(&sounds());
    for cut in [0, 1, 2, 5, 6, bytes.len() / 2, bytes.len() - 1] {
        assert!(read(&bytes[..cut]).is_err(), "cut at {cut}");
    }
    let mut longer = bytes.clone();
    longer.push(0);
    assert!(read(&longer).unwrap_err().contains("runs on"));
    let mut huge = bytes;
    huge[2..6].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(read(&huge).unwrap_err().contains("past the bytes' end"));
}

#[test]
fn the_sound_set_holds_the_list_as_it_is() {
    let sounds = sounds();
    let list = write(&sounds);
    let set = set::pack(&sounds, &Loudness::DEFAULT, &[]);
    assert_eq!(&set[..list.len()], &list[..]);
}
