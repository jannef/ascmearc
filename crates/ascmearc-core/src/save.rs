//! Save format: a header and the [`WorldState`] in postcard, gzip-compressed (#3326).
//!
//! Postcard is a compact binary serde format: every field in its order, with no names, and every
//! list and map with its count ahead of it, so a list is read into room for its items and no
//! more. It is not self-describing, so what a save type writes is exactly what it reads: no
//! field is ever left out when written (`docs/dev/saves.md` "The format").
//!
//! This module only turns a world into bytes and back; where the bytes live is the app's concern.
//! A save is pinned to the game version that wrote it ([`crate::GAME_VERSION`], the workspace
//! version): a save from another version, a build with different content, or a damaged file is
//! rejected with a clear error and never misread. Nothing carries a save across versions.

use crate::content::{Content, ModStamp, describe_mods};
use crate::world::{World, WorldState};
use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use serde::{Deserialize, Serialize};
use std::io::{BufReader, BufWriter, Read, Take};
use std::sync::Arc;

/// Marker identifying a save of the game, its header's first field. It keeps the game's old
/// name (Warlock, until 0.18; #1680).
const MAGIC: &str = "WARLOCK-SAVE";
/// Upper bound on the decompressed size, so a hostile file cannot exhaust memory: the state
/// takes about five times its bytes in memory (a run of 4,307 squares and 16,267 actors is
/// 10.3 MB, #3326), so this allows runs of about 25,000 squares at a peak near 0.4 GB.
const MAX_BYTES: u64 = 64 << 20;
/// Room for the longest text of a save: each is read through it, never borrowed from the
/// stream. A longer one is damage (a name is at most 20 characters, a line of the log a few
/// hundred bytes).
const SCRATCH: usize = 64 << 10;

/// Why a save could not be read. Messages are meant for the player.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum SaveError {
    #[error("this is not an Ascmearc save file")]
    NotASave,
    /// Made by another version of the game (`found`).
    #[error("this save was made by version {found}, and only that version can continue it")]
    OtherVersion { found: String },
    /// Made with another set of mods (#1731): `found` and `active` in words
    /// ([`describe_mods`]).
    #[error(
        "this save was made {found}, and the game now runs {active}: turn on the same mods, in the same order, to continue it"
    )]
    OtherMods { found: String, active: String },
    #[error("this save was made with different game content and cannot be loaded")]
    ContentMismatch,
    /// Made by another version of the level generators ([`crate::mapgen::MAPGEN_VERSION`]):
    /// what it keeps of its levels may rest on terrain this build would make differently.
    #[error("this save was made with a different world generator and cannot be loaded")]
    GeneratorMismatch,
    #[error("the save file is damaged: {0}")]
    Corrupt(String),
    /// Its bytes run past what the decoder reads ([`MAX_BYTES`]): refused, so a hostile file
    /// cannot exhaust memory (#3268).
    #[error("this save is larger than the game reads (over {} MiB)", MAX_BYTES >> 20)]
    TooLarge,
    /// The state could not be turned into bytes (#1580): nothing is written, so the save
    /// already there is kept.
    #[error("the game could not be written to a save: {0}")]
    Unwritable(String),
}

/// The header as written, ahead of the state: what the checks read before the state is read.
/// Its first two fields, `magic` and `game_version`, stay as they are in every version, so any
/// build can tell another version's save from damage ([`Head`]).
#[derive(Serialize)]
struct HeaderOut<'a> {
    magic: &'a str,
    game_version: &'a str,
    content_fingerprint: u64,
    mapgen_version: u32,
    /// The content mods the run was played with, in order (#1731). Text mods are never listed
    /// (#1892): a save loads with or without them.
    mods: &'a [ModStamp],
    /// The state's campaign and scenario, whose content fingerprint the save carries
    /// ([`campaign_of`]).
    campaign: &'a str,
    scenario: &'a str,
}

/// The header's first fields, read first.
#[derive(Deserialize)]
struct Head {
    magic: String,
    game_version: String,
}

/// The rest of the header, read once [`Head`] names this build.
#[derive(Deserialize)]
struct Rest {
    content_fingerprint: u64,
    mapgen_version: u32,
    mods: Vec<ModStamp>,
    campaign: String,
    scenario: String,
}

/// Serializes the world's state into save bytes.
pub fn try_encode(world: &World) -> Result<Vec<u8>, SaveError> {
    try_encode_state(
        world.state(),
        world.fingerprint(),
        world.content().content_mods(),
    )
}

/// Serializes a state (for example a clone taken earlier) with the content fingerprint and the
/// mods of the content it was played with. An error (a list that does not know its length, say:
/// postcard writes the count ahead) is returned, never an empty save that would be written over a
/// good one (#1580).
pub fn try_encode_state(
    state: &WorldState,
    content_fingerprint: u64,
    mods: &[ModStamp],
) -> Result<Vec<u8>, SaveError> {
    let header = HeaderOut {
        magic: MAGIC,
        game_version: crate::GAME_VERSION,
        content_fingerprint,
        mapgen_version: crate::mapgen::MAPGEN_VERSION,
        mods,
        campaign: &state.campaign,
        scenario: &state.scenario,
    };
    compress(&(header, state))
}

/// [`try_encode`] for tests, which may panic.
#[cfg(test)]
pub fn encode(world: &World) -> Vec<u8> {
    try_encode(world).expect("the state serializes")
}

/// [`try_encode_state`] for tests, which may panic.
#[cfg(test)]
pub fn encode_state(state: &WorldState, content_fingerprint: u64) -> Vec<u8> {
    try_encode_state(state, content_fingerprint, &[]).expect("the state serializes")
}

/// `value` in postcard, gzip-compressed at the fastest level, streamed into the compressor
/// (never held whole). The fastest level writes a save in a fifth of the default's time, for a
/// quarter more bytes (#3326's measurements).
fn compress(value: &impl Serialize) -> Result<Vec<u8>, SaveError> {
    let unwritable = |e: &dyn std::fmt::Display| SaveError::Unwritable(e.to_string());
    let gz = BufWriter::new(GzEncoder::new(Vec::new(), Compression::fast()));
    let gz = postcard::to_io(value, gz).map_err(|e| unwritable(&e))?;
    let gz = gz.into_inner().map_err(|e| unwritable(e.error()))?;
    gz.finish().map_err(|e| unwritable(&e))
}

/// A save's bytes read in order, decompressed as they are read: its header, then its state.
struct Reader<'a> {
    input: BufReader<Take<GzDecoder<&'a [u8]>>>,
    scratch: Vec<u8>,
}

/// Why [`Reader`] read nothing.
enum Unread {
    /// The decompressed bytes ran past [`MAX_BYTES`].
    TooLarge,
    /// They do not read as what was asked for: damaged, or not a save.
    Damaged(String),
}

impl From<Unread> for SaveError {
    fn from(unread: Unread) -> Self {
        match unread {
            Unread::TooLarge => SaveError::TooLarge,
            Unread::Damaged(why) => SaveError::Corrupt(why),
        }
    }
}

impl<'a> Reader<'a> {
    /// The reader of save bytes `bytes`; `None` where they are not gzip.
    fn new(bytes: &'a [u8]) -> Option<Self> {
        bytes.starts_with(&[0x1f, 0x8b]).then(|| Self {
            input: BufReader::new(GzDecoder::new(bytes).take(MAX_BYTES + 1)),
            scratch: vec![0; SCRATCH],
        })
    }

    /// The next value, of type `T`.
    fn read<T: serde::de::DeserializeOwned>(&mut self) -> Result<T, Unread> {
        let read = postcard::from_io((&mut self.input, &mut self.scratch[..]))
            .map(|(value, _)| value)
            .map_err(|e| e.to_string());
        match read {
            Err(_) if self.input.get_ref().limit() == 0 => Err(Unread::TooLarge),
            read => read.map_err(Unread::Damaged),
        }
    }

    /// That nothing follows what was read.
    fn end(mut self) -> Result<(), Unread> {
        let left = std::io::copy(&mut self.input, &mut std::io::sink());
        match left {
            _ if self.input.get_ref().limit() == 0 => Err(Unread::TooLarge),
            Ok(0) => Ok(()),
            Ok(n) => Err(Unread::Damaged(format!("{n} bytes after the state"))), // lang: error
            Err(e) => Err(Unread::Damaged(e.to_string())),
        }
    }

    /// The header's first fields, and refusal unless they name a save of this version: read
    /// alone, so another version's save is refused for its version whatever follows.
    fn head(&mut self) -> Result<(), SaveError> {
        let head: Head = self.read().map_err(|_| SaveError::NotASave)?;
        if head.magic != MAGIC {
            return Err(SaveError::NotASave);
        }
        if head.game_version != crate::GAME_VERSION {
            return Err(SaveError::OtherVersion {
                found: head.game_version,
            });
        }
        Ok(())
    }
}

/// The campaign of a saved state with `campaign` and `scenario`: its own, or for a state without
/// one its scenario's.
fn campaign_of(campaign: &str, scenario: &str, content: &Content) -> String {
    match campaign {
        "" => (content.scenario(scenario))
            .and_then(|s| s.campaign.clone())
            .unwrap_or_default(),
        campaign => campaign.to_string(),
    }
}

/// The header's checks after its version, in order.
fn check(rest: &Rest, content: &Content) -> Result<(), SaveError> {
    if rest.mods != content.content_mods() {
        return Err(SaveError::OtherMods {
            found: describe_mods(&rest.mods),
            active: describe_mods(content.content_mods()),
        });
    }
    let campaign = campaign_of(&rest.campaign, &rest.scenario, content);
    if rest.content_fingerprint != content.fingerprint_for(&campaign) {
        return Err(SaveError::ContentMismatch);
    }
    if rest.mapgen_version != crate::mapgen::MAPGEN_VERSION {
        return Err(SaveError::GeneratorMismatch);
    }
    Ok(())
}

/// Restores a world from save bytes, validating it against `content`.
///
/// The header is read and checked first, so a save of another version, other mods, other
/// content, or other generators is refused before its state is read; then the state is read
/// straight into its type, streamed from the decompressor.
pub fn decode(bytes: &[u8], content: Arc<Content>) -> Result<World, SaveError> {
    let mut reader = Reader::new(bytes).ok_or(SaveError::NotASave)?;
    reader.head()?;
    let rest: Rest = reader.read()?;
    check(&rest, &content)?;
    let state: WorldState = reader.read()?;
    reader.end()?;
    World::from_state(content, state).map_err(|e| SaveError::Corrupt(e.to_string()))
}

/// A save of this version as pretty JSON, its header's fields and its `state`, for reading by
/// eye (`ascmearc-cli save`; dev only). The content is not checked: the state reads without it.
pub fn to_json(bytes: &[u8]) -> Result<String, SaveError> {
    let mut reader = Reader::new(bytes).ok_or(SaveError::NotASave)?;
    reader.head()?;
    let rest: Rest = reader.read()?;
    let state: WorldState = reader.read()?;
    reader.end()?;
    /// The save as printed.
    #[derive(Serialize)]
    struct Printed<'a> {
        magic: &'a str,
        game_version: &'a str,
        content_fingerprint: u64,
        mapgen_version: u32,
        mods: &'a [ModStamp],
        campaign: &'a str,
        scenario: &'a str,
        state: &'a WorldState,
    }
    let printed = Printed {
        magic: MAGIC,
        game_version: crate::GAME_VERSION,
        content_fingerprint: rest.content_fingerprint,
        mapgen_version: rest.mapgen_version,
        mods: &rest.mods,
        campaign: &rest.campaign,
        scenario: &rest.scenario,
        state: &state,
    };
    serde_json::to_string_pretty(&printed).map_err(|e| SaveError::Unwritable(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::ActorId;
    use crate::{Action, Dir, GAME_VERSION};
    use std::io::Write;

    fn content() -> Arc<Content> {
        crate::test_support::builtin()
    }

    fn world() -> World {
        let mut w = World::new(content(), "showcase", None).expect("world");
        for _ in 0..5 {
            w.apply(&Action::Move(Dir::E));
        }
        w
    }

    /// `bytes` gunzipped: the save's postcard.
    fn plain(bytes: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        GzDecoder::new(bytes).read_to_end(&mut out).expect("gunzip");
        out
    }

    /// `plain` gzipped as a save is.
    fn gz(plain: &[u8]) -> Vec<u8> {
        let mut e = GzEncoder::new(Vec::new(), Compression::fast());
        e.write_all(plain).expect("write");
        e.finish().expect("finish")
    }

    /// `w`'s header.
    fn header(w: &World) -> HeaderOut<'_> {
        HeaderOut {
            magic: MAGIC,
            game_version: GAME_VERSION,
            content_fingerprint: w.fingerprint(),
            mapgen_version: crate::mapgen::MAPGEN_VERSION,
            mods: &[],
            campaign: &w.state().campaign,
            scenario: &w.state().scenario,
        }
    }

    /// A save of `header` followed by the bytes `state`.
    fn save_of(header: &HeaderOut, state: &[u8]) -> Vec<u8> {
        let mut bytes = postcard::to_allocvec(header).expect("header");
        bytes.extend_from_slice(state);
        gz(&bytes)
    }

    /// `bytes` with its one run of `old` replaced by `new`.
    fn splice(bytes: &[u8], old: &[u8], new: &[u8]) -> Vec<u8> {
        let at: Vec<usize> = (0..=bytes.len() - old.len())
            .filter(|&i| bytes[i..].starts_with(old))
            .collect();
        assert_eq!(at.len(), 1, "the bytes to replace are there once");
        [&bytes[..at[0]], new, &bytes[at[0] + old.len()..]].concat()
    }

    /// A value whose list does not say its length (a filtered iterator) cannot be written:
    /// postcard writes every count ahead. An error, never an empty save written over a good one
    /// (#1580).
    #[test]
    fn a_state_that_cannot_be_serialized_is_an_error() {
        struct Unsized;
        impl Serialize for Unsized {
            fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.collect_seq((0..3).filter(|_| true))
            }
        }
        let err = compress(&Unsized).expect_err("a list of no known length");
        assert!(matches!(err, SaveError::Unwritable(_)), "{err:?}");
    }

    /// A save's bytes are its header and then its state in postcard, gzipped whole at the
    /// fastest level (#3326).
    #[test]
    fn a_save_is_its_header_and_state_in_postcard_gzipped() {
        let w = world();
        let state = postcard::to_allocvec(w.state()).expect("state");
        assert_eq!(plain(&encode(&w)), plain(&save_of(&header(&w), &state)));
    }

    /// The same state gives the same bytes, also once read back: the format is canonical (every
    /// map is ordered, a number has one encoding), which the state hash rests on
    /// (`world/turn/hash.rs`).
    #[test]
    fn the_same_state_gives_the_same_bytes() {
        let w = world();
        let bytes = encode(&w);
        assert_eq!(encode(&w), bytes);
        let restored = decode(&bytes, content()).expect("decode");
        assert_eq!(encode(&restored), bytes);
    }

    /// A loaded actor's inventory holds room for its stacks and no more (#3292): each list's
    /// count comes ahead of it.
    #[test]
    fn a_loaded_inventory_has_room_for_its_stacks_only() {
        let restored = decode(&encode(&world()), content()).expect("decode");
        let carrying: Vec<_> = (restored.ground_truth().1)
            .filter(|a| !a.inventory.is_empty())
            .collect();
        assert!(!carrying.is_empty(), "an actor carries something");
        for actor in carrying {
            let inventory = &actor.inventory;
            assert_eq!(inventory.capacity(), inventory.len(), "actor {}", actor.id);
        }
    }

    /// A loaded pile holds room for its stacks and no more (#3292), as an inventory does.
    #[test]
    fn a_loaded_pile_has_room_for_its_stacks_only() {
        let restored = decode(&encode(&world()), content()).expect("decode");
        let piles: Vec<_> = (restored.state().levels.values())
            .flat_map(|l| l.objects.values().chain(l.object_memory.values()))
            .collect();
        assert!(!piles.is_empty(), "a pile lies somewhere");
        for pile in piles {
            assert_eq!(pile.capacity(), pile.len());
        }
    }

    /// A list whose count is far beyond the bytes there are (a damaged or crafted save) is
    /// refused as damaged, never given room for that count: the reader takes room for at most
    /// a MiB of items ahead (serde's cautious size hint) and stops at the end of the bytes.
    #[test]
    fn a_corrupt_count_is_refused_as_damaged() {
        let w = world();
        let (id, carrier) = (w.state().actors.iter())
            .find(|(_, a)| !a.inventory.is_empty())
            .expect("an actor carries something");
        let entry = postcard::to_allocvec(&(id, carrier)).expect("entry");
        let inventory = postcard::to_allocvec(carrier.inventory.stacks()).expect("inventory");
        let count = postcard::to_allocvec(&carrier.inventory.len()).expect("count");
        let huge = postcard::to_allocvec(&(usize::MAX >> 1)).expect("count");
        let counted = [&huge[..], &inventory[count.len()..]].concat();
        let damaged = splice(
            &plain(&encode(&w)),
            &entry,
            &splice(&entry, &inventory, &counted),
        );
        assert!(matches!(
            decode(&gz(&damaged), content()),
            Err(SaveError::Corrupt(_))
        ));
    }

    /// A save whose bytes run past [`MAX_BYTES`] is refused as too large, even when what lies
    /// past the limit is only zeros (#3268).
    #[test]
    fn an_oversize_save_is_refused() {
        let mut bytes = plain(&encode(&world()));
        bytes.resize(MAX_BYTES as usize + 1, 0);
        assert_eq!(
            decode(&gz(&bytes), content()).err(),
            Some(SaveError::TooLarge)
        );
    }

    /// A save with bytes after its state is damaged.
    #[test]
    fn bytes_after_the_state_are_damage() {
        let mut bytes = plain(&encode(&world()));
        bytes.push(0);
        assert!(matches!(
            decode(&gz(&bytes), content()),
            Err(SaveError::Corrupt(_))
        ));
    }

    #[test]
    fn round_trip_preserves_state() {
        let w = world();
        let restored = decode(&encode(&w), content()).expect("decode");
        assert_eq!(restored.state(), w.state());
    }

    #[test]
    fn encode_state_matches_encode() {
        let w = world();
        let parked = (w.state().clone(), w.fingerprint());
        assert_eq!(encode_state(&parked.0, parked.1), encode(&w));
    }

    #[test]
    fn restored_world_continues_identically() {
        let mut a = world();
        let mut b = decode(&encode(&a), content()).expect("decode");
        for _ in 0..20 {
            a.apply(&Action::Wait);
            b.apply(&Action::Wait);
        }
        assert_eq!(a.state(), b.state());
    }

    #[test]
    fn a_save_records_the_version_that_wrote_it() {
        let bytes = plain(&encode(&world()));
        let (head, _): (Head, _) = postcard::take_from_bytes(&bytes).expect("head");
        assert_eq!(head.magic, MAGIC);
        assert_eq!(head.game_version, GAME_VERSION);
    }

    /// A save of another version is refused for its version, before anything after the version
    /// is read: what follows may be laid out as that version lays it.
    #[test]
    fn rejects_another_version() {
        let head = postcard::to_allocvec(&(MAGIC, "0.1.0")).expect("head");
        let bytes = gz(&[&head[..], b"whatever that version wrote"].concat());
        assert_eq!(
            decode(&bytes, content()).err(),
            Some(SaveError::OtherVersion {
                found: "0.1.0".into()
            })
        );
    }

    /// A save made by another version of the generators is refused before its state is read
    /// (docs/design/continuous-world.md §3.3, §13 G2).
    #[test]
    fn rejects_another_generator() {
        let w = world();
        let other = HeaderOut {
            mapgen_version: crate::mapgen::MAPGEN_VERSION + 1,
            ..header(&w)
        };
        assert_eq!(
            decode(&save_of(&other, &[]), content()).err(),
            Some(SaveError::GeneratorMismatch)
        );
    }

    #[test]
    fn rejects_content_mismatch() {
        let w = world();
        let other = HeaderOut {
            content_fingerprint: 1,
            ..header(&w)
        };
        assert_eq!(
            decode(&save_of(&other, &[]), content()).err(),
            Some(SaveError::ContentMismatch)
        );
    }

    /// The content with the repository's mods `ids` (`mods/<id>/`) laid over, in order; a mod
    /// given as `(id, files)` lays those files.
    fn with_mods(mods: &[(&str, Vec<(String, String)>)]) -> Arc<Content> {
        let mut files = crate::content::ContentFiles::builtin();
        for (id, mod_files) in mods {
            let stamp = ModStamp {
                id: (*id).into(),
                version: "1.0.0".into(),
            };
            files.overlay(
                stamp,
                mod_files.iter().map(|(p, t)| (p.as_str(), t.as_str())),
            );
        }
        Arc::new(Content::load(&files).expect("the mods load"))
    }

    /// The content with the repository's example mod, `mods/pride_month/`, laid over.
    fn with_pride_month() -> Arc<Content> {
        with_mods(&[("pride_month", crate::content::pride_month())])
    }

    fn creaky_doors() -> (&'static str, Vec<(String, String)>) {
        ("creaky_doors", crate::content::test_mod("creaky_doors"))
    }

    /// A text mod (#1892) is never recorded: a save made without the example text mod loads
    /// with it, one made with it loads without it, and its log reads in either.
    #[test]
    fn a_text_mod_never_refuses_a_save() {
        let plain = encode(&world());
        assert!(decode(&plain, with_mods(&[creaky_doors()])).is_ok());
        let text = with_mods(&[creaky_doors()]);
        let mut w = World::new(text.clone(), "showcase", None).expect("world");
        w.apply(&Action::Wait);
        let bytes = encode(&w);
        let restored = decode(&bytes, content()).expect("loads without the text mod");
        assert_eq!(restored.state(), w.state());
        assert_eq!(restored.log(), w.log());
        // With a content mod beside it, only the content mod counts.
        let both = with_mods(&[
            ("pride_month", crate::content::pride_month()),
            creaky_doors(),
        ]);
        let mut w = World::new(both, "showcase", None).expect("world");
        w.apply(&Action::Wait);
        let bytes = encode(&w);
        assert!(decode(&bytes, with_pride_month()).is_ok());
        assert!(matches!(
            decode(&bytes, text),
            Err(SaveError::OtherMods { .. })
        ));
    }

    /// A mod with content and text pins the save by its content: refused without it, whatever
    /// text mods are on.
    #[test]
    fn a_mod_with_content_and_text_pins_the_save() {
        let mut files = crate::content::pride_month();
        files.push((
            "lang/en/messages/doors.toml".into(),
            "open = \"You open the door, proudly.\"\n".into(),
        ));
        let both = with_mods(&[("pride_month", files)]);
        assert_eq!(both.content_mods().len(), 1);
        let mut w = World::new(both.clone(), "showcase", None).expect("world");
        w.apply(&Action::Wait);
        let bytes = encode(&w);
        assert!(matches!(
            decode(&bytes, content()),
            Err(SaveError::OtherMods { .. })
        ));
        assert!(matches!(
            decode(&bytes, with_mods(&[creaky_doors()])),
            Err(SaveError::OtherMods { .. })
        ));
        assert!(matches!(
            decode(&encode(&world()), both.clone()),
            Err(SaveError::OtherMods { .. })
        ));
        assert!(decode(&bytes, both).is_ok());
    }

    /// A save records its mods (#1731): one made without the mod is refused with it, one made
    /// with it is refused without it, each saying why; with the same mods it loads.
    #[test]
    fn rejects_another_set_of_mods() {
        let plain = encode(&world());
        let err = decode(&plain, with_pride_month()).expect_err("refused");
        assert_eq!(
            err.to_string(),
            "this save was made without mods, and the game now runs with the mod pride_month \
             1.0.0: turn on the same mods, in the same order, to continue it"
        );
        let mut modded = World::new(with_pride_month(), "showcase", None).expect("world");
        modded.apply(&Action::Wait);
        let bytes = encode(&modded);
        assert!(matches!(
            decode(&bytes, content()),
            Err(SaveError::OtherMods { .. })
        ));
        let restored = decode(&bytes, with_pride_month()).expect("the same mods");
        assert_eq!(restored.state(), modded.state());
    }

    /// Bytes that are not gzip, gzip of another header, and a save in the JSON of the versions
    /// before #3326 are no save.
    #[test]
    fn rejects_foreign_data() {
        assert_eq!(decode(b"hello", content()).err(), Some(SaveError::NotASave));
        let other = postcard::to_allocvec(&("OTHER", GAME_VERSION)).expect("head");
        assert_eq!(
            decode(&gz(&other), content()).err(),
            Some(SaveError::NotASave)
        );
        let json = format!(r#"{{"magic":"{MAGIC}","game_version":"{GAME_VERSION}"}}"#);
        assert_eq!(
            decode(&gz(json.as_bytes()), content()).err(),
            Some(SaveError::NotASave)
        );
    }

    #[test]
    fn rejects_corrupt_and_truncated_data() {
        let w = world();
        let bytes = encode(&w);
        let truncated = &bytes[..bytes.len() / 2];
        assert!(matches!(
            decode(truncated, content()),
            Err(SaveError::Corrupt(_))
        ));
        assert!(matches!(
            decode(&save_of(&header(&w), b"not a state"), content()),
            Err(SaveError::Corrupt(_))
        ));
    }

    /// A save whose actor is filed under an id beyond any run's (a damaged or crafted id
    /// near `u32::MAX`) is refused as damaged as it is read (`Actors`' reader), before the
    /// store's index is sized for that id (#3283).
    #[test]
    fn rejects_an_actor_id_beyond_any_runs() {
        let w = world();
        let (&id, actor) = (w.state().actors.iter())
            .find(|&(&id, _)| id != w.state().player)
            .expect("an actor besides the player");
        let far = ActorId(u32::MAX - 1);
        let mut moved = actor.clone();
        moved.id = far;
        let entry = postcard::to_allocvec(&(id, actor)).expect("entry");
        let crafted = postcard::to_allocvec(&(far, &moved)).expect("entry");
        let bytes = gz(&splice(&plain(&encode(&w)), &entry, &crafted));
        assert!(matches!(
            decode(&bytes, content()),
            Err(SaveError::Corrupt(_))
        ));
    }

    /// A grid whose cells do not fill it, or a memory not the terrain's size, is a damaged
    /// save, never a panic on Continue (#1585).
    #[test]
    fn rejects_grids_of_the_wrong_size() {
        let w = world();
        let level = &w.state().levels[&w.state().current_level];
        let grid = level.terrain.dense().expect("a dense level");
        let cells = grid.cells();
        let none = None::<Vec<(crate::chunk::Chunk, Vec<u8>)>>;
        let written = |cells: &[crate::content::TerrainId]| {
            postcard::to_allocvec(&(grid.width(), grid.height(), Some(cells), &none)).expect("grid")
        };
        let bytes = plain(&encode(&w));
        let short = splice(&bytes, &written(cells), &written(&cells[1..]));
        assert!(matches!(
            decode(&gz(&short), content()),
            Err(SaveError::Corrupt(_))
        ));
        // The terrain is its grid, its memory, and what changed since it was seen: nothing yet.
        let terrain = postcard::to_allocvec(&level.terrain).expect("terrain");
        assert_eq!(terrain.last(), Some(&0), "nothing changed since seen");
        let seen = &terrain[written(cells).len()..];
        let small =
            postcard::to_allocvec(&(1i32, 1i32, Some(Vec::<u32>::new()), &none)).expect("seen");
        let small_memory = splice(
            &bytes,
            &terrain,
            &[&written(cells)[..], &small[..], &seen[seen.len() - 1..]].concat(),
        );
        assert!(matches!(
            decode(&gz(&small_memory), content()),
            Err(SaveError::Corrupt(_))
        ));
    }

    /// No save type leaves a field out as it is written (`skip_serializing_if`): postcard reads
    /// every field in order, so a field left out would be misread. Only decoration the state
    /// hash leaves out may be (`crate::unhashed`), and the few types no save holds (perception,
    /// replays, dumps), counted by file, so a field added to one of their files is looked at.
    #[test]
    fn no_save_type_leaves_a_field_out() {
        let others = [
            ("ascmearc-core/src/action/mod.rs", 5),
            ("ascmearc-core/src/burden.rs", 1),
            ("ascmearc-core/src/combat.rs", 1),
            ("ascmearc-core/src/content/light.rs", 4),
            ("ascmearc-core/src/messages.rs", 1),
            ("ascmearc-core/src/replay.rs", 4),
            ("ascmearc-core/src/world/people/talk.rs", 4),
        ];
        // Spelled in two, so this test's own line is not counted.
        let attribute = ["skip_", "serializing"].concat();
        let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut found = std::collections::BTreeMap::new();
        let mut dirs = vec![
            crates.join("ascmearc-core/src"),
            crates.join("ascmearc-lang/src"),
        ];
        while let Some(dir) = dirs.pop() {
            for entry in std::fs::read_dir(&dir).expect("a source folder") {
                let path = entry.expect("an entry").path();
                if path.is_dir() {
                    dirs.push(path);
                    continue;
                }
                let text = std::fs::read_to_string(&path).expect("a source file");
                let skips = (text.lines())
                    .filter(|line| !line.trim_start().starts_with("//"))
                    .filter(|line| line.contains(&attribute))
                    .filter(|line| !line.contains("\"crate::unhashed::unhashed\""))
                    .count();
                if skips > 0 {
                    let name = path.strip_prefix(&crates).expect("under the crates");
                    found.insert(name.to_string_lossy().replace('\\', "/"), skips);
                }
            }
        }
        let others: std::collections::BTreeMap<String, usize> =
            (others.iter()).map(|&(f, n)| (f.to_owned(), n)).collect();
        assert_eq!(found, others);
    }

    /// A save prints as JSON with its header's fields and its state (`ascmearc-cli save`).
    #[test]
    fn a_save_prints_as_json() {
        let w = world();
        let json = to_json(&encode(&w)).expect("prints");
        let printed: serde_json::Value = serde_json::from_str(&json).expect("JSON");
        assert_eq!(printed["game_version"], GAME_VERSION);
        assert_eq!(printed["state"]["turn"], w.turn());
    }
}
