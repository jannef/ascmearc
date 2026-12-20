//! The loader's one table machine: [`Table`], the rows of one kind of thing data names by id;
//! [`Ref`], such an id written by name in a file and resolved as serde reads it; and [`Rules`],
//! one required file read whole into one value. `registry.rs` lists every user in load order.

use super::{Content, ContentError, ContentFiles};
use serde::Deserialize;
use serde::de::{DeserializeOwned, Error as _};
use std::cell::RefCell;
use std::collections::BTreeMap;

/// A table's id: a row's index, in file order (saves and the fingerprint hold it).
pub trait TableId: Copy + Ord + 'static {
    /// `None` past what the id's integer holds.
    fn from_index(index: usize) -> Option<Self>;
    fn index(self) -> usize;
}

/// Makes id newtypes over an integer [`TableId`]s.
macro_rules! table_id {
    ($($id:ty),* $(,)?) => {$(
        impl $crate::content::table::TableId for $id {
            fn from_index(index: usize) -> Option<Self> {
                index.try_into().ok().map(Self)
            }
            fn index(self) -> usize {
                usize::from(self.0)
            }
        }
    )*};
}
pub(crate) use table_id;

/// One kind of thing other data names by id.
pub trait Record: 'static {
    type Id: TableId;
    /// What an error calls a row: "damage type".
    const KIND: &'static str;
    fn id(&self) -> &str;
}

/// The rows of one kind in id order, found by name, each with the file it came from.
#[derive(Clone, Debug)]
pub struct Table<T: Record> {
    rows: Vec<T>,
    names: BTreeMap<String, T::Id>,
    files: Vec<String>,
}

impl<T: Record> Default for Table<T> {
    fn default() -> Self {
        Self {
            rows: Vec::new(),
            names: BTreeMap::new(),
            files: Vec::new(),
        }
    }
}

impl<T: Record> Table<T> {
    /// The table of `rows`, each with its file, and its names known to every [`Ref`] read after
    /// it.
    pub(super) fn new<'a>(
        rows: impl IntoIterator<Item = (&'a str, T)>,
    ) -> Result<Self, ContentError> {
        let mut table = Self::default();
        for (file, row) in rows {
            table.push(file, row)?;
        }
        Ok(table)
    }

    /// Adds a row from `file`: its id must be new, and the id type must still have room.
    pub(super) fn push(&mut self, file: &str, row: T) -> Result<T::Id, ContentError> {
        let kind = T::KIND;
        let name = row.id();
        let err = |m: String| ContentError::new(file, m);
        if name.trim().is_empty() {
            return Err(err(format!("a {kind}'s `id` must not be empty")));
        }
        if let Some(&first) = self.names.get(name) {
            let first = self.file(first);
            let also = if first == file {
                String::new()
            } else {
                format!(" (also in {first})")
            };
            return Err(err(format!("duplicate {kind} id `{name}`{also}")));
        }
        let id = T::Id::from_index(self.rows.len())
            .ok_or_else(|| err(format!("too many {kind}s: at most {}", self.rows.len())))?;
        self.names.insert(name.to_string(), id);
        INDEX.with_borrow_mut(|index| {
            if let Some(names) = index {
                (names.entry(T::KIND).or_default()).insert(name.to_string(), self.rows.len());
            }
        });
        self.files.push(file.to_string());
        self.rows.push(row);
        Ok(id)
    }

    pub fn get(&self, id: T::Id) -> &T {
        &self.rows[id.index()]
    }

    pub fn id(&self, name: &str) -> Option<T::Id> {
        self.names.get(name).copied()
    }

    /// The file `id`'s row came from, for an error about it.
    pub fn file(&self, id: T::Id) -> &str {
        &self.files[id.index()]
    }

    /// Every row with its id, in id order.
    pub fn ids(&self) -> impl Iterator<Item = (T::Id, &T)> {
        let id = |i| T::Id::from_index(i).expect("push made the row's id");
        self.rows.iter().enumerate().map(move |(i, row)| (id(i), row))
    }
}

impl<T: Record> std::ops::Deref for Table<T> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        &self.rows
    }
}

impl<T: Record> std::ops::DerefMut for Table<T> {
    fn deref_mut(&mut self) -> &mut [T] {
        &mut self.rows
    }
}

thread_local! {
    /// The names of the tables built so far in this thread's load, by [`Record::KIND`].
    static INDEX: RefCell<Option<BTreeMap<&'static str, BTreeMap<String, usize>>>> =
        const { RefCell::new(None) };
}

/// Runs one load: inside `load`, a [`Ref`] resolves against every table built before it is read.
pub(super) fn scope<R>(load: impl FnOnce() -> R) -> R {
    let outer = INDEX.replace(Some(BTreeMap::new()));
    let result = load();
    INDEX.set(outer);
    result
}

/// The id of a `T`, written by name in data and resolved as it is read, so an unknown name is
/// the file's own error with its line and column.
pub struct Ref<T: Record>(T::Id);

impl<T: Record> Ref<T> {
    pub fn id(self) -> T::Id {
        self.0
    }
}

impl<T: Record> Clone for Ref<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: Record> Copy for Ref<T> {}

impl<T: Record> PartialEq for Ref<T> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl<T: Record> Eq for Ref<T> {}

impl<T: Record> PartialOrd for Ref<T> {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl<T: Record> Ord for Ref<T> {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.cmp(&other.0)
    }
}

impl<T: Record> std::fmt::Debug for Ref<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} #{}", T::KIND, self.0.index())
    }
}

impl<'de, T: Record> Deserialize<'de> for Ref<T> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let name = String::deserialize(d)?;
        let kind = T::KIND;
        let found = INDEX.with_borrow(|index| match index {
            None => Err(format!("a {kind} is named outside a content load")),
            Some(tables) => (tables.get(kind).and_then(|names| names.get(&name)))
                .and_then(|&i| T::Id::from_index(i))
                .ok_or_else(|| format!("unknown {kind} `{name}`")),
        });
        found.map(Ref).map_err(D::Error::custom)
    }
}

/// One required file read whole into one value.
pub(super) trait Rules: Sized {
    /// Where it is in the content set: `data/rules/steal.toml`.
    const PATH: &'static str;
    /// The file as serde reads it: `Self`, unless its loaded form differs.
    type File: DeserializeOwned;

    /// What serde cannot say, with what is loaded before it at hand.
    fn resolve(file: Self::File, content: &Content) -> Result<Self, String>;

    /// The value `text` holds.
    fn read(text: &str, content: &Content) -> Result<Self, String> {
        Self::resolve(toml::from_str(text).map_err(|e| e.to_string())?, content)
    }

    fn load(files: &ContentFiles, content: &Content) -> Result<Self, ContentError> {
        (Self::read(files.get(Self::PATH)?, content)).map_err(|m| ContentError::new(Self::PATH, m))
    }
}

/// A [`Rules`] file read as itself: `rules!(StealRules, "data/rules/steal.toml");`.
macro_rules! rules {
    ($rules:ty, $path:literal) => {
        impl $crate::content::table::Rules for $rules {
            const PATH: &'static str = $path;
            type File = Self;

            fn resolve(file: Self, _: &$crate::content::Content) -> Result<Self, String> {
                Ok(file)
            }
        }
    };
}
pub(crate) use rules;
