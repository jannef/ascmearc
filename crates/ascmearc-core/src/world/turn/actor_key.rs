//! An actor's key for keyed draws ([`ActorKey`], `Actor::key`; `rng.rs`, "Actor keys"), kept as
//! its parts (#3271): the level, the cell, the second, and the counter, with no text of its own.
//! It reads, prints, saves, and hashes as the text it stands for (`depths:1/12,5@3600#0`,
//! `player`), so every draw label and every save holds the bytes a `String` key gave.

use crate::geom::Pos;
use crate::ident::Ident;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fmt::{self, Write};

/// The player's actor key's text.
pub const PLAYER_KEY: &str = "player";

/// An actor's key (the module docs). Two keys are equal exactly when their texts are: a key is
/// made only by the player's, [`ActorKey::made`], or from its text ([`ActorKey::parse`]), which
/// gives the parts back whenever the text is a made key's.
///
/// 24 bytes (#3354): the level (`None` for the player's), the cell, and one word holding the
/// second and the counter of a made key (`MADE` set) or nothing (the player's, any other text).
/// A made key whose second or counter does not fit (some 4 million years on, or 65 536 actors
/// made on one cell in one second) is kept as its text: still equal to itself, read back as it was.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct ActorKey {
    level: Option<Ident>,
    x: i32,
    y: i32,
    word: u64,
}

/// The word's bit that says a key is a made one.
const MADE: u64 = 1 << 63;
/// Bits of the counter, below the second's.
const N_BITS: u32 = 16;
/// Bits of the second, between the counter's and [`MADE`].
const SECOND_BITS: u32 = 63 - N_BITS;

/// The kinds of key, in the order keys sort: the player's, made ones, any other text.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Player,
    Made,
    Other,
}

impl ActorKey {
    /// The player's: `player`.
    pub const PLAYER: ActorKey = ActorKey {
        level: None,
        x: 0,
        y: 0,
        word: 0,
    };

    /// The key of the `n`-th actor made on `level` at `pos` in `second`.
    pub fn made(level: Ident, pos: Pos, second: u64, n: u32) -> Self {
        match (second < 1 << SECOND_BITS, u16::try_from(n)) {
            (true, Ok(n)) => Self {
                level: Some(level),
                x: pos.x,
                y: pos.y,
                word: MADE | second << N_BITS | u64::from(n),
            },
            _ => Self::other(&format!(
                "{}/{},{}@{second}#{n}",
                level.as_str(),
                pos.x,
                pos.y
            )),
        }
    }

    /// The key of any other text: never made in play.
    fn other(text: &str) -> Self {
        Self {
            level: Some(Ident::new(text)),
            x: 0,
            y: 0,
            word: 0,
        }
    }

    fn kind(&self) -> Kind {
        match self.level {
            None => Kind::Player,
            Some(_) if self.word & MADE != 0 => Kind::Made,
            Some(_) => Kind::Other,
        }
    }

    /// A made key's second and counter.
    fn second_n(&self) -> (u64, u64) {
        let bits = self.word & !MADE;
        (bits >> N_BITS, bits & ((1 << N_BITS) - 1))
    }

    /// Whether it is the player's.
    pub fn is_player(&self) -> bool {
        self.kind() == Kind::Player
    }

    /// The key whose text is `text`: its parts when it is a made key's text, else as it is.
    pub fn parse(text: &str) -> Self {
        if text == PLAYER_KEY {
            return Self::PLAYER;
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
        made().unwrap_or_else(|| Self::other(text))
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
        match (self.kind(), self.level) {
            (Kind::Made, Some(level)) => {
                let (second, n) = self.second_n();
                write!(out, "{}/{},{}@{second}#{n}", level.as_str(), self.x, self.y)
            }
            (_, Some(text)) => out.write_str(&text),
            (_, None) => out.write_str(PLAYER_KEY),
        }
    }
}

/// The player's first, then made keys by level, cell, second, and counter, then any other text by
/// its text: the order an enum of the three kinds with those fields sorted in.
impl Ord for ActorKey {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.kind().cmp(&other.kind()))
            .then_with(|| self.level.cmp(&other.level))
            .then_with(|| (self.x, self.y, self.word).cmp(&(other.x, other.y, other.word)))
    }
}

impl PartialOrd for ActorKey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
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
            ActorKey::PLAYER,
            ActorKey::made("a/b@c#d".into(), Pos::new(0, 0), 0, 0),
        ] {
            assert_eq!(ActorKey::parse(&key.to_string()), key);
        }
        for text in ["crowd/3", "k1/true", "depths:1/01,2@3#4", "x/1,2@3#+4", ""] {
            let key = ActorKey::parse(text);
            assert_eq!(key, ActorKey::other(text), "{text}");
            assert_eq!(key.to_string(), text);
        }
        assert_eq!(ActorKey::parse(PLAYER_KEY), ActorKey::PLAYER);
        assert_eq!(format!("{:>8}|", ActorKey::PLAYER), "  player|");
        assert_eq!(format!("{made:?}"), format!("{:?}", made.to_string()));
    }

    /// Keys sort as an enum of the player's, made keys by their parts, and other texts did; a
    /// made key whose second or counter does not fit is kept as its text and is still itself.
    #[test]
    fn keys_sort_by_kind_then_parts() {
        let made =
            |level: &str, x, second, n| ActorKey::made(level.into(), Pos::new(x, 0), second, n);
        let sorted = [
            ActorKey::PLAYER,
            made("a", -3, 9, 0),
            made("a", 2, 1, 7),
            made("a", 2, 2, 0),
            made("b", 0, 0, 0),
            ActorKey::parse("aaa"),
            ActorKey::parse("zz/1"),
        ];
        assert!(sorted.windows(2).all(|w| w[0] < w[1]), "{sorted:?}");
        for (second, n) in [(1 << 47, 0), (5, 1 << 16)] {
            let key = made("w:0", 1, second, n);
            let text = format!("w:0/1,0@{second}#{n}");
            assert_eq!(key.to_string(), text);
            assert_eq!((ActorKey::parse(&text), key), (key, ActorKey::other(&text)));
        }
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
    /// (#3271): 40 bytes smaller than with the four as `String`s (1,016 bytes); with the rare
    /// fields in their block (`actor_rare.rs`), 416 bytes; with its key's second and counter in
    /// one word (24 bytes, not 32), its patrol, equipment, and the moment it froze packed
    /// (#3354), 376; with the sum of what it wears kept behind one pointer, `None` while that is
    /// nothing (#3369), 384; with its speed, effective stats, and maximum hit points and mana
    /// stored, and what it carries weighed (#3400), 424; with its effective traits (#3651), 448.
    #[test]
    fn an_actor_keeps_its_ids_in_pointers() {
        assert!(std::mem::size_of::<ActorKey>() <= 24);
        let size = std::mem::size_of::<crate::world::Actor>();
        assert!(size <= 448, "{size}");
    }
}
