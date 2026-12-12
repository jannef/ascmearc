//! Interned ids (#3271): a level's id, an npc id, a level a follower came from, kept on every
//! actor as one pointer to its one copy instead of a `String` of its own; an item's ids
//! (#3354): its affixes', its unique's, its parts' and materials', a gem's size and cut, a rare
//! item's name; and a chunk record's name, a [`Name`]: the same for an [`Arg`] (#3299).
//!
//! An [`Ident`] is made from its text once ([`Ident::new`]) and is then that text everywhere: it
//! reads as a `&str` (`Deref`), compares and orders by its text (so a map keyed by idents walks
//! in the order a map keyed by the same strings would), hashes as its text, and saves as its
//! text (the bytes a `String` writes). Two idents of one text are the same pointer, so equality
//! is a pointer test. The text of each distinct id is kept for the rest of the process: the ids
//! interned are a world's level ids, npc ids, and content's ids, and the rare names its name
//! lists can make, a few thousand at most, never text a player types.
//! Which number or address an ident has is never observable, so the interning order (threads,
//! tests running side by side) decides nothing.

use crate::lang::Arg;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::borrow::Borrow;
use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::ops::Deref;
use std::sync::{Mutex, PoisonError};

/// An interned id (the module docs): one pointer, the text read through it. A thin pointer to
/// the leaked `Box<str>`, 8 bytes, where a `&'static str` would take 16.
#[allow(clippy::borrowed_box)]
#[derive(Clone, Copy)]
pub struct Ident(&'static Box<str>);

/// One interned text, found by its text.
#[allow(clippy::borrowed_box)]
struct Entry(&'static Box<str>);

impl Borrow<str> for Entry {
    fn borrow(&self) -> &str {
        self.0
    }
}

impl PartialEq for Entry {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl Eq for Entry {}

impl PartialOrd for Entry {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Entry {
    fn cmp(&self, other: &Self) -> Ordering {
        str::cmp(self.0, other.0)
    }
}

/// Every text interned in this process.
static TABLE: Mutex<BTreeSet<Entry>> = Mutex::new(BTreeSet::new());

impl Ident {
    /// The ident of `text`: the one already made of it, else a new one.
    pub fn new(text: &str) -> Self {
        let mut table = TABLE.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(entry) = table.get(text) {
            return Self(entry.0);
        }
        #[allow(clippy::borrowed_box)]
        let interned: &'static Box<str> = Box::leak(Box::new(Box::from(text)));
        table.insert(Entry(interned));
        Self(interned)
    }

    /// Its text.
    #[inline]
    pub fn as_str(&self) -> &'static str {
        self.0
    }
}

impl Deref for Ident {
    type Target = str;

    #[inline]
    fn deref(&self) -> &str {
        self.0
    }
}

impl AsRef<str> for Ident {
    fn as_ref(&self) -> &str {
        self.0
    }
}

impl Borrow<str> for Ident {
    fn borrow(&self) -> &str {
        self.0
    }
}

impl PartialEq for Ident {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.0, other.0)
    }
}

impl Eq for Ident {}

impl PartialOrd for Ident {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Ident {
    fn cmp(&self, other: &Self) -> Ordering {
        if self == other {
            return Ordering::Equal;
        }
        self.as_str().cmp(other.as_str())
    }
}

impl Hash for Ident {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.as_str().hash(state);
    }
}

impl PartialEq<str> for Ident {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

impl PartialEq<&str> for Ident {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

impl PartialEq<String> for Ident {
    fn eq(&self, other: &String) -> bool {
        self.as_str() == other
    }
}

impl PartialEq<Ident> for str {
    fn eq(&self, other: &Ident) -> bool {
        self == other.as_str()
    }
}

impl PartialEq<Ident> for &str {
    fn eq(&self, other: &Ident) -> bool {
        *self == other.as_str()
    }
}

impl PartialEq<Ident> for String {
    fn eq(&self, other: &Ident) -> bool {
        self == other.as_str()
    }
}

impl From<&str> for Ident {
    fn from(text: &str) -> Self {
        Self::new(text)
    }
}

impl From<&String> for Ident {
    fn from(text: &String) -> Self {
        Self::new(text)
    }
}

impl From<String> for Ident {
    fn from(text: String) -> Self {
        Self::new(&text)
    }
}

impl From<Ident> for String {
    fn from(id: Ident) -> Self {
        id.as_str().to_string()
    }
}

impl fmt::Display for Ident {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(self.as_str())
    }
}

/// As its text's: the `Debug` a `String` of it prints.
impl fmt::Debug for Ident {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), f)
    }
}

/// Saved as its text: the bytes a `String` writes.
impl Serialize for Ident {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for Ident {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Text;
        impl serde::de::Visitor<'_> for Text {
            type Value = Ident;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an id") // lang: error
            }

            fn visit_str<E: serde::de::Error>(self, text: &str) -> Result<Ident, E> {
                Ok(Ident::new(text))
            }
        }
        // As an owned text: a save is read from a stream, whose reader lends no text for longer
        // than the call (`save.rs`).
        d.deserialize_string(Text)
    }
}

/// An interned name (the module docs, for an [`Arg`]): a chunk record's name, one pointer to
/// the one copy of it. It reads as its `Arg` (`Deref`), compares as it (a pointer test), and
/// prints and saves as it. The names interned are a world's level and square names, a few
/// hundred at most.
#[derive(Clone, Copy)]
pub struct Name(&'static Arg);

/// Every name interned in this process: looked up, never walked.
static NAMES: Mutex<BTreeSet<&'static Arg>> = Mutex::new(BTreeSet::new());

impl Name {
    /// The name of `arg`: the one already made of it, else a new one.
    pub fn new(arg: Arg) -> Self {
        let mut names = NAMES.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(&interned) = names.get(&arg) {
            return Self(interned);
        }
        let interned: &'static Arg = Box::leak(Box::new(arg));
        names.insert(interned);
        Self(interned)
    }
}

impl Deref for Name {
    type Target = Arg;

    #[inline]
    fn deref(&self) -> &Arg {
        self.0
    }
}

impl AsRef<Arg> for Name {
    fn as_ref(&self) -> &Arg {
        self.0
    }
}

impl PartialEq for Name {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.0, other.0)
    }
}

impl Eq for Name {}

impl PartialEq<Arg> for Name {
    fn eq(&self, other: &Arg) -> bool {
        self.0 == other
    }
}

impl PartialEq<Name> for Arg {
    fn eq(&self, other: &Name) -> bool {
        self == other.0
    }
}

impl From<Arg> for Name {
    fn from(arg: Arg) -> Self {
        Self::new(arg)
    }
}

impl From<Name> for Arg {
    fn from(name: Name) -> Self {
        name.0.clone()
    }
}

/// As its `Arg`'s.
impl fmt::Debug for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.0, f)
    }
}

/// Saved as its `Arg`: the bytes the `Arg` writes.
impl Serialize for Name {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(s)
    }
}

impl<'de> Deserialize<'de> for Name {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Arg::deserialize(d).map(Self::new)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn one_text_is_one_pointer() {
        let (a, b) = (
            Ident::new("depths:1"),
            Ident::new(&String::from("depths:1")),
        );
        assert!(std::ptr::eq(a.as_str(), b.as_str()));
        assert_eq!(a, b);
        assert_ne!(a, Ident::new("depths:2"));
        assert_eq!(a, "depths:1");
        assert_eq!(std::mem::size_of::<Option<Ident>>(), 8);
    }

    /// A map keyed by idents walks, saves, and loads as one keyed by the same strings.
    #[test]
    fn orders_and_saves_as_its_text() {
        let texts = ["world:0", "depths:10", "depths:9", "a", "world:-1,2", ""];
        let strings: BTreeMap<String, u8> = (texts.iter().enumerate())
            .map(|(i, t)| (t.to_string(), i as u8))
            .collect();
        let idents: BTreeMap<Ident, u8> = (texts.iter().enumerate())
            .map(|(i, t)| (Ident::new(t), i as u8))
            .collect();
        assert!(
            strings
                .keys()
                .map(String::as_str)
                .eq(idents.keys().map(Ident::as_str))
        );
        let json = serde_json::to_string(&idents).expect("serializes");
        assert_eq!(json, serde_json::to_string(&strings).expect("serializes"));
        let back: BTreeMap<Ident, u8> = serde_json::from_str(&json).expect("loads");
        assert_eq!(back, idents);
        assert_eq!(idents.get("depths:9"), Some(&2));
        assert_eq!(format!("{:?}", Ident::new("a\"b")), format!("{:?}", "a\"b"));
    }

    #[test]
    fn one_name_is_one_pointer_and_saves_as_its_arg() {
        use crate::lang::Phrase;
        let arg = || Arg::from(Phrase::literal("Wealdham"));
        let (a, b) = (Name::new(arg()), Name::new(arg()));
        assert!(std::ptr::eq(&*a, &*b));
        assert_eq!(a, b);
        assert_eq!(a, arg());
        assert_ne!(a, Name::new(Arg::from(Phrase::literal("Ceaptun"))));
        assert_eq!(std::mem::size_of::<Name>(), 8);
        let json = serde_json::to_string(&a).expect("serializes");
        assert_eq!(json, serde_json::to_string(&arg()).expect("serializes"));
        let back: Name = serde_json::from_str(&json).expect("loads");
        assert_eq!(back, a);
        assert_eq!(format!("{a:?}"), format!("{:?}", arg()));
    }
}
