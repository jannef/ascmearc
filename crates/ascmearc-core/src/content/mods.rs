//! Mods laid over the content (docs/dev/mods.md): whole files, by path, the last mod
//! laid wins; a language file merges by id instead. The core reads no mod folder (the binaries
//! do, `ascmearc-assets`' `mods`): it takes the merged [`ContentFiles`] with the list of mods
//! laid over them, which a [`Content`] keeps for the saves and replays it makes, and folds into
//! its fingerprint. A mod whose files are all presentation (text, looks, sounds, and music)
//! changes how the game reads, looks, or sounds, never what a save means: saves, replays, and the
//! fingerprint leave it out.

use super::walk::MUSIC;
use super::{Content, ContentError, ContentFiles};
use serde::{Deserialize, Serialize};
use std::fmt;

/// A mod as a save or a replay records it: its id (the name of its folder) and its own version.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModStamp {
    pub id: String,
    pub version: String,
}

impl ModStamp {
    /// Its file at `path`, as an error names it.
    fn file(&self, path: &str) -> String {
        format!("mods/{}/{path}", self.id)
    }
}

impl fmt::Display for ModStamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.id, self.version)
    }
}

/// A set of mods in words: `without mods`, `with the mod pride_month 1.0.0`, `with the mods a 1,
/// b 2` (save and replay messages).
pub fn describe(mods: &[ModStamp]) -> String {
    let list = mods.iter().map(ToString::to_string).collect::<Vec<_>>();
    match list.len() {
        0 => "without mods".into(),
        1 => format!("with the mod {}", list[0]),
        _ => format!("with the mods {}", list.join(", ")),
    }
}

/// Where the languages are: a file under it is text, never content.
const LANG: &str = "lang/";

/// Where the looks, the sounds, and the music are, which only the client reads.
const CLIENTS: [&str; 3] = ["data/looks/", "data/sounds/", MUSIC];

/// Whether a mod's file at `path` is text (a language's file, under `lang/`): a mod whose files
/// all are is a text mod.
pub fn is_text_path(path: &str) -> bool {
    path.starts_with(LANG)
}

/// Whether no rule reads a mod's file at `path`: text, a look, a sound, or music. By path, never
/// by a flag the mod sets, so no mod can call itself harmless while it changes a rule.
fn is_presentation(path: &str) -> bool {
    is_text_path(path) || CLIENTS.iter().any(|dir| path.starts_with(dir))
}

/// Whether a language file at `path` merges with the one it is laid over by id, rather than
/// replacing it: every one but a language's `lang.toml`, which is one table, not entries.
pub fn merges_by_id(path: &str) -> bool {
    is_text_path(path) && !path.ends_with("/lang.toml")
}

impl ContentFiles {
    /// Lays the mod `stamp`'s files over these: a file at a path already here replaces
    /// it whole, a file at a new path is added. A language file (under `lang/`, but its
    /// `lang.toml`) merges by id instead: the loaders read every layer in turn, so the
    /// mod's entries replace the same ids and the rest stay. Mods laid later win.
    pub fn overlay<'a>(
        &mut self,
        stamp: ModStamp,
        files: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) {
        let index = self.mods.len();
        let mut presentation = true;
        for (path, new) in files {
            presentation &= is_presentation(path);
            let under = (self.files.get(path)).filter(|_| merges_by_id(path));
            let layers = under.map(|under| {
                let mut layers = self.layers.get(path).cloned().unwrap_or_else(|| {
                    let name = (self.mod_of(path)).map_or(path.to_string(), |m| m.file(path));
                    vec![(name, under.to_string())]
                });
                layers.push((stamp.file(path), new.to_string()));
                layers
            });
            self.insert(path, new);
            if let Some(layers) = layers {
                // Its layers say whose each text is.
                self.origin.remove(path);
                self.layers.insert(path.to_string(), layers);
            } else {
                self.origin.insert(path.to_string(), index);
            }
        }
        self.mods.push(stamp);
        self.presentation.push(presentation);
    }

    /// The mods laid over these files, in the order they were laid.
    pub fn mods(&self) -> &[ModStamp] {
        &self.mods
    }

    /// Those of the mods that are content mods, with a file a rule reads: what saves and replays
    /// record.
    fn content_mods(&self) -> Vec<ModStamp> {
        (self.mods.iter().zip(&self.presentation))
            .filter(|(_, presentation)| !**presentation)
            .map(|(stamp, _)| stamp.clone())
            .collect()
    }

    /// The mod that supplied the file at `path`, if any (the last one laid that has it); none for
    /// a language file in layers.
    pub fn mod_of(&self, path: &str) -> Option<&ModStamp> {
        self.origin.get(path).map(|&i| &self.mods[i])
    }

    /// A hash (64-bit FNV-1a) of every content file a mod supplied, path and text as merged:
    /// the part of the content the mods made, for the fingerprint. Presentation is left
    /// out, a content mod's too: it changes how the game reads, looks, or sounds, never what a
    /// save means.
    fn mod_digest(&self) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let mut feed = |bytes: &[u8]| {
            for &b in bytes {
                hash = (hash ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
            }
        };
        for path in self.origin.keys().filter(|p| !is_presentation(p)) {
            feed(path.as_bytes());
            feed(&[0]);
            feed(self.files[path].as_bytes());
            feed(&[0]);
        }
        hash
    }

    /// `err` with the mod named: a file a mod supplied is named under the mod's folder
    /// (`mods/pride_month/campaigns/...`); any other file's error, with mods on, lists them.
    pub fn blame(&self, mut err: ContentError) -> ContentError {
        if let Some(stamp) = self.mod_of(&err.file) {
            err.file = stamp.file(&err.file);
        } else if !self.mods.is_empty() && !err.file.starts_with("mods/") {
            err.message = format!("{} (loaded {})", err.message, describe(&self.mods));
        }
        err
    }
}

impl Content {
    /// The mods this content was loaded with, in the order they were laid, content mods or not
    /// (the Mods screen's).
    pub fn mods(&self) -> &[ModStamp] {
        &self.mods
    }

    /// The content mods it was loaded with, in order: every mod with a file a rule reads. What
    /// a save and a replay record and require, and what the fingerprint adds.
    pub fn content_mods(&self) -> &[ModStamp] {
        &self.content_mods
    }

    /// Keeps the mods of `files` (after a load).
    pub(super) fn take_mods(&mut self, files: &ContentFiles) {
        self.mods = files.mods.clone();
        self.content_mods = files.content_mods();
        self.mod_digest = files.mod_digest();
    }

    /// Feeds the content mods into a fingerprint: nothing without any (a save made without
    /// them, or with none that changes a rule, keeps its fingerprint), else each mod's id and
    /// version and the digest of what they supplied.
    pub(super) fn feed_mods(&self, feed: &mut impl FnMut(&[u8])) {
        if self.content_mods.is_empty() {
            return;
        }
        for stamp in &self.content_mods {
            feed(stamp.id.as_bytes());
            feed(&[0]);
            feed(stamp.version.as_bytes());
            feed(&[0]);
        }
        feed(&self.mod_digest.to_le_bytes());
        feed(&[2]);
    }
}

/// The repository's example mod, `mods/pride_month/`, as the binaries read it.
#[cfg(test)]
pub(crate) fn pride_month() -> Vec<(String, String)> {
    repo_mod("pride_month")
}

/// The repository's mod `mods/<id>/` as the binaries read it: every TOML file under it but
/// `mod.toml`, at its path.
#[cfg(test)]
fn repo_mod(id: &str) -> Vec<(String, String)> {
    read_mod_dir(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../mods")
            .join(id),
    )
}

/// The test mod `tests/mods/<id>/` (a mod that does not ship, e.g. the example text mod
/// `creaky_doors`), read as `repo_mod` reads one.
#[cfg(test)]
pub(crate) fn test_mod(id: &str) -> Vec<(String, String)> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/mods");
    read_mod_dir(&root.join(id))
}

#[cfg(test)]
fn read_mod_dir(root: &std::path::Path) -> Vec<(String, String)> {
    let root = root.to_path_buf();
    let mut files = Vec::new();
    let mut dirs = vec![root.clone()];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir).expect("read the mod") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                dirs.push(path);
            } else {
                let rel = path.strip_prefix(&root).expect("under the mod");
                let rel = rel.to_string_lossy().replace('\\', "/");
                if rel != "mod.toml" && super::is_content_file(&rel) {
                    files.push((rel, std::fs::read_to_string(&path).expect("read")));
                }
            }
        }
    }
    files.sort();
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(id: &str) -> ModStamp {
        ModStamp {
            id: id.into(),
            version: "1.0.0".into(),
        }
    }

    fn stamp() -> ModStamp {
        named("pride_month")
    }

    fn with_pride() -> ContentFiles {
        let mut files = ContentFiles::builtin();
        let mod_files = pride_month();
        files.overlay(
            stamp(),
            mod_files.iter().map(|(p, t)| (p.as_str(), t.as_str())),
        );
        files
    }

    /// The mod replaces each of Cēaptūn's five townsfolk's types whole: each its own colour,
    /// every other creature as built in.
    #[test]
    fn the_pride_month_mod_colours_the_townsfolk() {
        let base = crate::test_support::builtin();
        let modded = Content::load(&with_pride()).expect("the mod loads");
        assert_eq!(modded.mods(), [stamp()]);
        let types = ["sister", "innkeeper", "reeve", "mine_factor", "guildmaster"];
        let mut colours = Vec::new();
        for id in types {
            let (a, b) = (base.creature_id(id), modded.creature_id(id));
            let (a, b) = (base.creature(a.expect(id)), modded.creature(b.expect(id)));
            assert_ne!(a.fg, b.fg, "{id}");
            colours.push(b.fg);
        }
        colours.sort_by_key(|c| (c.r, c.g, c.b));
        colours.dedup();
        assert_eq!(colours.len(), types.len(), "five colours");
        let others = (base.creature_defs().iter()).filter(|c| !types.contains(&c.id.as_str()));
        for c in others {
            let m = modded.creature(modded.creature_id(&c.id).expect("kept"));
            assert_eq!(c.fg, m.fg, "{}", c.id);
        }
    }

    /// The fingerprint covers the mods: the same ids, but another fingerprint; without mods it
    /// is what it was.
    #[test]
    fn mods_change_the_fingerprint() {
        let base = crate::test_support::builtin();
        let modded = Content::load(&with_pride()).expect("the mod loads");
        assert_ne!(
            base.fingerprint_for("ascmearc"),
            modded.fingerprint_for("ascmearc")
        );
        let mut empty = ContentFiles::builtin();
        empty.overlay(stamp(), []);
        let other = Content::load(&empty).expect("loads");
        assert_ne!(
            other.fingerprint_for("ascmearc"),
            modded.fingerprint_for("ascmearc"),
            "what the mod holds counts, not only its name"
        );
    }

    /// A broken file of a mod fails the load, naming the mod's folder; an unread one too.
    #[test]
    fn a_broken_mod_names_itself() {
        let mut files = with_pride();
        let path = "campaigns/ascmearc/data/creatures/reeve.toml";
        files.overlay(
            ModStamp {
                id: "broken".into(),
                version: "0.1".into(),
            },
            [(path, "[[creature]]\nid = 3\n")],
        );
        let err = Content::load(&files).expect_err("broken");
        assert_eq!(err.file, format!("mods/broken/{path}"));
        let mut files = with_pride();
        files.overlay(stamp(), [("data/creaturez/rat.toml", "")]);
        let err = Content::load(&files).expect_err("unread");
        assert_eq!(err.file, "mods/pride_month/data/creaturez/rat.toml");
        assert!(err.message.contains("no loader reads"), "{err}");
    }

    /// A mod's file that is wrong only beside other tables is named too, whichever check finds it:
    /// each row edits one file of its table, the first that holds the text left of the arrow, and
    /// renames it, as a mod's file need not be named after its entry.
    #[test]
    fn a_check_across_tables_names_the_mod_at_fault() {
        let rows = r#"
            dungeons: below = "fyrdelf:12" -> below = "utgang:1"
            dungeons: bottom = "gimmwic" -> bottom = "lictun"
            dungeons: above = "lytelscraef:2" -> above = "lytelscraef:1"
            dungeons: "rust_monster", "earth -> "bard", "rust_monster", "earth
            status: eases = 60\nform = "bear" -> follows = "exhausted"
            status: form = "bear" -> form = "bear"\nblocks = ["stairs"]
            classes: { wield = "short_bow" } -> { wield = "no_bow" }
            creatures: "arrow*12" -> "no_arrow*12"
            creatures: least = 8 } -> least = 0 }
            creatures: effect = "petrifying_breath" -> effect = "pale_ray"
            creatures: gives = "hate_wyrms_heart" -> gives = "wyrm_blooded"
            profane: weight = 10\ndescription = "A wyrm's -> weight = 0\nonly = "rat"\ndescription = "A wyrm's
            factions: gear = { bone = 25 -> gear = { bone = 95
            faiths: talent = "lay_on_hands" -> talent = "sworn_foe"
            spells: creatures = ["wolf"] -> creatures = ["player"]
            spells: effect = "pale_ray" -> effect = "blaze"
            terrain: flames = "blaze" -> flames = "pale_ray"
            talents: talent = "sworn_foe" -> talent = "nobody"
            talents: like = "floor" -> like = "flor"
            talents: object = "angelica_root" -> object = "nothing"
            talents: fallback = "long_sword" -> fallback = "torch"
            talents: "scroll_of_identify" -> "scroll_of_nothing"
            objects: outcomes = "trolls_blood" -> outcomes = "nothing"
            objects: armour_skill = "light_armour" ->
            room_effects: drink = "spring" -> drink = "nothing"
            miscasts: from = 17 -> from = 18
            encounters: id = "ascdun_goblins" -> id = "ascdun_kobolds"
            dialogue: quest = "gnome_letter" -> quest = "nothing"
            quests: joins = "You're real? -> joins = "{stranger}, you're real?"#;
        for row in rows
            .trim()
            .lines()
            .map(|row| row.trim().replace("\\n", "\n"))
        {
            let (table, edit) = row.split_once(": ").expect("a table");
            let (from, to) = edit.split_once(" ->").expect("an edit");
            let mut files = ContentFiles::builtin();
            let (old, text) = (files.table(table))
                .filter(|(path, _)| !path.ends_with("README.toml") && path.matches('/').count() > 1)
                .find(|(_, text)| text.contains(from))
                .map(|(path, text)| (path.to_string(), text.replacen(from, to.trim(), 1)))
                .unwrap_or_else(|| panic!("no file of `{table}` holds {from}"));
            let path = old.replace(".toml", "_b.toml");
            files.remove(&old);
            files.overlay(named("innocent"), []);
            files.overlay(named("guilty"), [(path.as_str(), text.as_str())]);
            let err = Content::load(&files).expect_err(&row);
            assert_eq!(err.file, format!("mods/guilty/{path}"), "{row}: {err}");
        }
    }

    /// Two mods' layers of one language file: the error names the one whose text is wrong, or
    /// neither when it is the game's own.
    #[test]
    fn a_broken_layer_of_a_language_file_names_its_own_mod() {
        let path = "lang/fi/ui/menu.toml";
        let (good, bad) = ("", "[title\n");
        for (base, first, last, file) in [
            (good, bad, good, "mods/first/lang/fi/ui/menu.toml"),
            (good, good, bad, "mods/last/lang/fi/ui/menu.toml"),
            (bad, good, good, "lang/fi/ui/menu.toml"),
        ] {
            let mut files = ContentFiles::shipped();
            files.insert(path, base);
            files.overlay(named("first"), [(path, first)]);
            files.overlay(named("last"), [(path, last)]);
            assert_eq!(Content::load(&files).expect_err("broken").file, file);
        }
    }

    #[test]
    fn mod_sets_in_words() {
        assert_eq!(describe(&[]), "without mods");
        assert_eq!(describe(&[stamp()]), "with the mod pride_month 1.0.0");
        let two = [
            stamp(),
            ModStamp {
                id: "b".into(),
                version: "2".into(),
            },
        ];
        assert_eq!(describe(&two), "with the mods pride_month 1.0.0, b 2");
    }
}
