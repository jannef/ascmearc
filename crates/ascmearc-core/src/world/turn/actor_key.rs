//! An actor's key for keyed draws ([`ActorKey`], `Actor::key`; `rng.rs`, "Actor keys"), kept as
//! its parts (#3271): the level, the cell, the second, and the counter, with no text of its own.
//! It reads, prints, saves, and hashes as the text it stands for (`depths:1/12,5@3600#0`,
//! `player`), so every draw label and every save holds the bytes a `String` key gave.

use crate::geom::Pos;
use crate::ident::Ident;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeMap;
use std::fmt::{self, Write};

/// The player's actor key's text.
pub const PLAYER_KEY: &str = "player";

/// An actor's key (the module docs). Two keys are equal exactly when their texts are: a key is
/// made only by the player's, [`ActorKey::made`], or from its text ([`ActorKey::parse`]), which
/// gives the parts back whenever the text is a made key's.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ActorKey {
    /// The player's: `player`.
    Player,
    /// A creature's: made on `level` at (`x`, `y`) in `second`, the `n`-th made on that cell
    /// then (`<level>/<x>,<y>@<second>#<n>`).
    Made {
        level: Ident,
        x: i32,
        y: i32,
        second: u64,
        n: u32,
    },
    /// Any other text (a test's own key): never made in play.
    Other(Ident),
}

impl ActorKey {
    /// The key of the `n`-th actor made on `level` at `pos` in `second`.
    pub fn made(level: Ident, pos: Pos, second: u64, n: u32) -> Self {
        Self::Made {
            level,
            x: pos.x,
            y: pos.y,
            second,
            n,
        }
    }

    /// The key whose text is `text`: its parts when it is a made key's text, else as it is.
    pub fn parse(text: &str) -> Self {
        if text == PLAYER_KEY {
            return Self::Player;
        }
        let made = || -> Option<Self> {
            let (rest, n) = text.rsplit_once('#')?;
            let (rest, second) = rest.rsplit_once('@')?;
            let (level, cell) = rest.rsplit_once('/')?;
            let (x, y) = cell.split_once(',')?;
            let pos = Pos::new(x.parse().ok()?, y.parse().ok()?);
            let key = Self::made(
                Ident::new(level),
                pos,
                second.parse().ok()?,
                n.parse().ok()?,
            );
            // Only a text the parts print back exactly (no `+1`, no `01`).
            key.is(text).then_some(key)
        };
        made().unwrap_or_else(|| Self::Other(Ident::new(text)))
    }

    /// Whether its text is `text`, with nothing written out.
    pub fn is(&self, text: &str) -> bool {
        /// What is left of the text to match.
        struct Rest<'a>(&'a str);
        impl Write for Rest<'_> {
            fn write_str(&mut self, s: &str) -> fmt::Result {
                self.0 = self.0.strip_prefix(s).ok_or(fmt::Error)?;
                Ok(())
            }
        }
        let mut rest = Rest(text);
        self.write(&mut rest).is_ok() && rest.0.is_empty()
    }

    /// Writes its text to `out`.
    fn write(&self, out: &mut impl Write) -> fmt::Result {
        match self {
            Self::Player => out.write_str(PLAYER_KEY),
            Self::Made {
                level,
                x,
                y,
                second,
                n,
            } => write!(out, "{}/{x},{y}@{second}#{n}", level.as_str()),
            Self::Other(text) => out.write_str(text),
        }
    }
}

impl From<&str> for ActorKey {
    fn from(text: &str) -> Self {
        Self::parse(text)
    }
}

impl From<String> for ActorKey {
    fn from(text: String) -> Self {
        Self::parse(&text)
    }
}

/// Its text, as a `String` key printed: padded when a width is asked for.
impl fmt::Display for ActorKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if f.width().is_some() {
            let mut text = String::new();
            self.write(&mut text)?;
            return f.pad(&text);
        }
        self.write(f)
    }
}

/// As its text's: the `Debug` a `String` key printed.
impl fmt::Debug for ActorKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.to_string(), f)
    }
}

impl PartialEq<str> for ActorKey {
    fn eq(&self, other: &str) -> bool {
        self.is(other)
    }
}

impl PartialEq<&str> for ActorKey {
    fn eq(&self, other: &&str) -> bool {
        self.is(other)
    }
}

/// Saved as its text: the bytes a `String` key writes.
impl Serialize for ActorKey {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for ActorKey {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Text;
        impl serde::de::Visitor<'_> for Text {
            type Value = ActorKey;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an actor key") // lang: error
            }

            fn visit_str<E: serde::de::Error>(self, text: &str) -> Result<ActorKey, E> {
                Ok(ActorKey::parse(text))
            }
        }
        // As an owned text: a save is read from a stream, whose reader lends no text for longer
        // than the call (`save.rs`).
        d.deserialize_string(Text)
    }
}

/// The actors an actor has noticed, by key, each with the turn it last saw it (`Actor::noticed`).
/// Kept in the keys' own order; saved in their texts' order, the bytes a map by `String` keys
/// writes.
pub type Noticed = BTreeMap<ActorKey, u64>;

/// Saves `noticed` in its keys' texts' order (`Actor::noticed`).
pub(crate) fn save_noticed<S: Serializer>(noticed: &Noticed, s: S) -> Result<S::Ok, S::Error> {
    s.collect_map(by_text(noticed))
}

/// The entries of `noticed` in their keys' texts' order: as a map by `String` keys walks.
pub(crate) fn by_text(noticed: &Noticed) -> Vec<(String, u64)> {
    let mut entries: Vec<(String, u64)> = (noticed.iter())
        .map(|(key, &turn)| (key.to_string(), turn))
        .collect();
    entries.sort_unstable();
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every key reads back from its text as itself, so a save of keys loads as it was.
    #[test]
    fn a_key_is_its_text() {
        let made = ActorKey::made("depths:1".into(), Pos::new(12, -5), 3600, 2);
        assert_eq!(made.to_string(), "depths:1/12,-5@3600#2");
        for key in [
            made,
            ActorKey::Player,
            ActorKey::made("a/b@c#d".into(), Pos::new(0, 0), 0, 0),
        ] {
            assert_eq!(ActorKey::parse(&key.to_string()), key);
        }
        for text in ["crowd/3", "k1/true", "depths:1/01,2@3#4", "x/1,2@3#+4", ""] {
            let key = ActorKey::parse(text);
            assert!(matches!(key, ActorKey::Other(_)), "{text}");
            assert_eq!(key.to_string(), text);
        }
        assert_eq!(ActorKey::parse(PLAYER_KEY), ActorKey::Player);
        assert_eq!(format!("{:>8}|", ActorKey::Player), "  player|");
        assert_eq!(format!("{made:?}"), format!("{:?}", made.to_string()));
    }

    /// A noticed set saves in its keys' texts' order, as a map by `String` keys did.
    #[test]
    fn noticed_saves_in_text_order() {
        let keys = [
            "w:0/10,1@5#0",
            "w:0/9,1@5#0",
            PLAYER_KEY,
            "w:0/-1,1@5#0",
            "odd",
        ];
        let strings: BTreeMap<String, u64> = (keys.iter().enumerate())
            .map(|(i, k)| (k.to_string(), i as u64))
            .collect();
        let noticed: Noticed = (keys.iter().enumerate())
            .map(|(i, k)| (ActorKey::parse(k), i as u64))
            .collect();
        let mut json = Vec::new();
        save_noticed(&noticed, &mut serde_json::Serializer::new(&mut json)).expect("saves");
        let json = String::from_utf8(json).expect("text");
        assert_eq!(json, serde_json::to_string(&strings).expect("serializes"));
        let back: Noticed = serde_json::from_str(&json).expect("loads");
        assert_eq!(back, noticed);
    }

    /// An actor keeps its level, key, npc id, and home as ids, with no text of its own
    /// (#3271): 40 bytes smaller than with the four as `String`s (1,016 bytes), and 16 back for
    /// the moment it froze (`frozen_at`, #3303: a rare field, for #3271's cold block).
    #[test]
    fn an_actor_keeps_its_ids_in_pointers() {
        assert!(std::mem::size_of::<ActorKey>() <= 32);
        assert!(std::mem::size_of::<crate::world::Actor>() <= 976 + 16);
    }
}
