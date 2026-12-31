//! The sound files and the music as the client loads them, beside the content:
//! `ascmearc_sfx::files` reads and checks them, and here what the event map names of the
//! simulation gets its numbers, each refusal the map's.

use ascmearc_sfx::files::music::Pieces;
use ascmearc_sfx::files::{Happening, Key, Refused, SoundMap, Sounds, Trigger};
use ascmearc_simulation::content::{Content, ContentError, ContentFiles};
use ascmearc_simulation::noise::{SoundKind, Volume};
use ascmearc_simulation::perception::SeenActor;

/// The sounds and the pieces of `files`, whose content is loaded.
pub fn load(files: &ContentFiles, content: &Content) -> Result<(Sounds, Pieces), ContentError> {
    // The embedded pieces, packed when the game was built (docs/dev/music.md).
    #[cfg(feature = "packed-music")]
    let ahead = ascmearc_assets::packed_music();
    #[cfg(not(feature = "packed-music"))]
    let ahead = Vec::new();
    let load = || {
        let mut sounds = Sounds::load(files.table("sounds"))?;
        sounds.resolve(|key, name| ids(content, key, name))?;
        let mut music = Pieces::load(files.under("music/"), &sounds, &ahead)?;
        music.check_performers(|id| {
            (content.creature_id(id)).is_some_and(|c| content.creature(c).performs.is_some())
        });
        Ok((sounds, music))
    };
    let (sounds, music) =
        load().map_err(|e: Refused| files.blame(ContentError::new(&e.file, e.message)))?;
    let named = content.check_music(|named, ends| {
        if ends && (named.repeats == 0 || named.silence > 0) {
            return Err(
                "`when_defeated` plays to its end: it has `repeats` and no `silence`".into(),
            );
        }
        if named.silence > 0 && named.repeats == 0 {
            return Err("`music` has a `silence` and no `repeats`: it never comes".into());
        }
        if let Some(id) = (named.pieces.iter()).find(|id| music.scene_of_a_troupe(id)) {
            return Err(format!(
                "`music` names the piece `{id}`, which is a troupe's"
            ));
        }
        let missing = named.pieces.iter().find(|id| music.get(id).is_none());
        missing.map_or(Ok(()), |id| {
            Err(format!(
                "`music` names the piece `{id}`, and there is no music/{id}.abc"
            ))
        })
    });
    named.map_err(|e| files.blame(e))?;
    Ok((sounds, music))
}

/// The numbers of what `key` calls `name`, or why it has none ([`SoundMap::resolve`]).
fn ids(content: &Content, key: Key, name: &str) -> Result<Vec<u32>, String> {
    let (what, id) = match key {
        Key::Terrain => (
            "no terrain is",
            content.terrain_id(name).map(|id| u32::from(id.0)),
        ),
        Key::Creature => {
            let kinds: Vec<u32> = (content.kinds_tagged(name))
                .map(|id| u32::from(id.0))
                .collect();
            return match kinds.is_empty() {
                true => Err(format!("no creature has the tag `{name}`")),
                false => Ok(kinds),
            };
        }
        Key::Damage => (
            "no damage type is",
            content.damage_type_id(name).map(|id| u32::from(id.0)),
        ),
        Key::Effect => (
            "no effect of `data/effects.toml` is",
            (content.effects().iter().position(|e| e.id == name)).map(|i| i as u32),
        ),
        Key::Trap => (
            "no trap is",
            content.trap_id(name).map(|id| u32::from(id.0)),
        ),
        Key::Status => (
            "no status is",
            content.status_id(name).map(|id| u32::from(id.0)),
        ),
        Key::Heard => (
            "no sound heard is",
            (SoundKind::ALL.iter().find(|k| k.name() == name)).map(|&k| k as u32),
        ),
        Key::Volume => (
            "no volume is",
            (Volume::ALL.iter().find(|v| v.name() == name)).map(|&v| v as u32),
        ),
        _ => (
            "no message is",
            content.english().templates().get(name).map(|_| 0),
        ),
    };
    id.map(|id| vec![id])
        .ok_or_else(|| format!("{what} `{name}`"))
}

/// A happening's [`Key::Creature`] for `actor`: the map's tags it shows ([`SoundMap::tags`]),
/// asked of [`SeenActor::is`].
pub fn tags(map: &SoundMap, content: &Content, actor: &SeenActor) -> u32 {
    (map.tags().iter().enumerate())
        .filter(|(_, tag)| content.trait_id(tag).is_some_and(|t| actor.is(content, t)))
        .fold(0, |bits, (place, _)| bits | 1 << place)
}

/// What was heard, as the map is asked of it: a sound of `kind` at `volume`.
pub fn heard(kind: SoundKind, volume: Volume) -> Happening {
    Happening::new(Trigger::Heard)
        .id(Key::Heard, Some(kind as u32))
        .id(Key::Volume, Some(volume as u32))
}
