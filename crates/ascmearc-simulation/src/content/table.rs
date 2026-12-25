//! The loader's one table machine: [`Table`], the rows of one kind of thing data names by id;
//! [`Ref`], such an id written by name in a file and resolved as serde reads it; and [`Rules`],
//! one required file read whole into one value. `registry.rs` lists every user in load order.

use super::parsed::{self, Parsed};
use super::{Content, ContentError, ContentFiles};
use serde::Deserialize;
use serde::de::{DeserializeOwned, Error as _};
use std::cell::RefCell;
use std::collections::BTreeMap;

/// A table's id: a row's index, in file order (saves and the fingerprint hold it).
pub trait TableId: Copy + Ord + std::fmt::Debug + 'static {
    /// `None` past what the id's integer holds.
    fn from_index(index: usize) -> Option<Self>;
    fn index(self) -> usize;
}

impl TableId for usize {
    fn from_index(index: usize) -> Option<Self> {
        Some(index)
    }
    fn index(self) -> usize {
        self
    }
}

/// One kind of thing other data names by id.
pub trait Record: 'static {
    type Id: TableId;
    /// What an error calls a row: "damage type".
    const KIND: &'static str;
    fn id(&self) -> &str;
}

/// Makes a row type with an `id: String` field a [`Record`] and its id newtype over an integer a
/// [`TableId`]: `record!(TerrainDef: TerrainId = "terrain");`. Without an id type the rows are
/// numbered by `usize`.
#[macro_export]
macro_rules! record {
    ($row:ty: $id:ty = $kind:literal) => {
        impl $crate::content::TableId for $id {
            fn from_index(index: usize) -> Option<Self> {
                index.try_into().ok().map(Self)
            }
            fn index(self) -> usize {
                usize::from(self.0)
            }
        }
        $crate::record!($row, $id, $kind);
    };
    ($row:ty = $kind:literal) => {
        $crate::record!($row, usize, $kind);
    };
    ($row:ty, $id:ty, $kind:literal) => {
        impl $crate::content::Record for $row {
            type Id = $id;
            const KIND: &'static str = $kind;
            fn id(&self) -> &str {
                &self.id
            }
        }
    };
}
pub(crate) use record;

/// The rows of one kind in id order, found by name, each with the file it came from.
#[derive(Clone, PartialEq, Eq)]
pub struct Table<T: Record> {
    rows: Vec<T>,
    names: BTreeMap<String, T::Id>,
    files: Vec<String>,
}

/// As the list of its rows: the names and files only repeat them.
impl<T: Record + std::fmt::Debug> std::fmt::Debug for Table<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.rows.fmt(f)
    }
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
    /// The table of `rows`, each with its file.
    pub fn new<'a>(rows: impl IntoIterator<Item = (&'a str, T)>) -> Result<Self, ContentError> {
        let mut table = Self::default();
        for (file, row) in rows {
            table.push(file, row)?;
        }
        Ok(table)
    }

    /// Adds a row from `file`.
    pub(super) fn push(&mut self, file: &str, row: T) -> Result<T::Id, ContentError> {
        let id = self.name(file, row.id())?;
        self.fill([row]);
        Ok(id)
    }

    /// Gives the next row its id before the row is built, so rows of one table name each other;
    /// [`Table::fill`] brings the rows. The id must be new and the id type must still have room;
    /// every [`Ref`] read after this finds it.
    pub(super) fn name(&mut self, file: &str, name: &str) -> Result<T::Id, ContentError> {
        let kind = T::KIND;
        let err = |m: String| ContentError::new(file, m);
        if name.trim().is_empty() {
            return Err(err(format!("a {kind}'s `id` must not be empty")));
        }
        if let Some(&first) = self.names.get(name) {
            return Err(duplicate_id(kind, name, file, self.file(first)));
        }
        let index = self.files.len();
        let id = T::Id::from_index(index)
            .ok_or_else(|| err(format!("too many {kind}s: at most {index}")))?;
        self.alias(name, id);
        self.files.push(file.to_string());
        Ok(id)
    }

    /// Names the rows `files` hold under `key` (`[[faction]]`) before any is read: an id-only
    /// first pass, so what loads before them, and their own rows, may name them;
    /// [`Table::fill`] brings the rows in the same order.
    pub fn name_rows<'r, 'a: 'r>(
        &mut self,
        files: impl IntoIterator<Item = &'r Parsed<'a>>,
        key: &str,
    ) -> Result<(), ContentError> {
        for file in files {
            for id in file.rows(key).filter_map(|row| parsed::text(row, "id")) {
                self.name(file.path, id)?;
            }
        }
        Ok(())
    }

    /// Names the rows of `dir`, one a file and named by it (`scenarios/`, `levels/`), in id
    /// order, before any is read: the id-only first pass of [`Table::name_rows`] for them.
    pub(super) fn name_files(
        &mut self,
        files: &super::ContentFiles,
        dir: &str,
    ) -> Result<(), ContentError> {
        for (path, id, _) in files.in_dir_by_id(dir) {
            self.name(path, id)?;
        }
        Ok(())
    }

    /// Lets `name` find `id` too.
    pub(super) fn alias(&mut self, name: &str, id: T::Id) {
        self.names.insert(name.to_string(), id);
        INDEX.with_borrow_mut(|index| {
            if let Some(names) = index {
                (names.entry(T::KIND).or_default()).insert(name.to_string(), id.index());
            }
        });
    }

    /// The next rows of the ids [`Table::name`] gave, in that order. A row whose id the first
    /// pass numbered elsewhere is a loader bug that would misnumber every id after it, so it
    /// panics in every build, not only in debug.
    pub fn fill(&mut self, rows: impl IntoIterator<Item = T>) {
        for row in rows {
            assert_eq!(self.id(row.id()).map(T::Id::index), Some(self.rows.len()));
            self.rows.push(row);
        }
    }

    pub fn at(&self, id: T::Id) -> &T {
        &self.rows[id.index()]
    }

    pub fn id(&self, name: &str) -> Option<T::Id> {
        self.names.get(name).copied()
    }

    /// The row named `name`.
    pub fn named(&self, name: &str) -> Option<&T> {
        self.id(name).map(|id| self.at(id))
    }

    pub fn named_mut(&mut self, name: &str) -> Option<&mut T> {
        let id = self.id(name)?;
        Some(&mut self.rows[id.index()])
    }

    /// The file `id`'s row came from, for an error about it.
    pub fn file(&self, id: T::Id) -> &str {
        &self.files[id.index()]
    }

    /// An error about the row `name`, in the file it came from: a templated creature's
    /// (`kobold+archer`, `layered.rs`) is its base's.
    pub fn err(&self, name: &str, message: impl std::fmt::Display) -> ContentError {
        let row = name.split('+').next().unwrap_or(name);
        let file = self.file(self.id(row).expect("a row of the table"));
        ContentError::new(file, format!("{} `{name}`: {message}", T::KIND))
    }

    /// Every row with its id, in id order.
    pub fn ids(&self) -> impl Iterator<Item = (T::Id, &T)> {
        let id = |i| T::Id::from_index(i).expect("push made the row's id");
        self.rows
            .iter()
            .enumerate()
            .map(move |(i, row)| (id(i), row))
    }
}

impl<T: Record> std::ops::Deref for Table<T> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        &self.rows
    }
}

impl<'a, T: Record> IntoIterator for &'a Table<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.rows.iter()
    }
}

impl<'a, T: Record> IntoIterator for &'a mut Table<T> {
    type Item = &'a mut T;
    type IntoIter = std::slice::IterMut<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.rows.iter_mut()
    }
}

impl<T: Record> std::ops::DerefMut for Table<T> {
    fn deref_mut(&mut self) -> &mut [T] {
        &mut self.rows
    }
}

/// The error for an id defined twice: in `path`, and before that in `first` (the same file, or
/// another).
pub fn duplicate_id(kind: &str, id: &str, path: &str, first: &str) -> ContentError {
    let also = if first == path {
        String::new()
    } else {
        format!(" (also in {first})")
    };
    ContentError::new(path, format!("duplicate {kind} id `{id}`{also}"))
}

/// The rows of each table by name, by [`Record::KIND`].
pub(super) type Index = BTreeMap<&'static str, BTreeMap<String, usize>>;

thread_local! {
    /// The names of the tables built so far in this thread's load.
    static INDEX: RefCell<Option<Index>> = const { RefCell::new(None) };
}

/// Runs one load: inside `load`, a [`Ref`] resolves against every table built before it is read.
pub(super) fn scope<R>(load: impl FnOnce() -> R) -> R {
    lending(Index::new(), load)
}

/// [`scope`], with the tables of `index` named.
fn lending<R>(index: Index, load: impl FnOnce() -> R) -> R {
    let outer = INDEX.replace(Some(index));
    let result = load();
    INDEX.set(outer);
    result
}

/// The names of the load running, at its end: nothing reads a [`Ref`] in it after.
pub(super) fn take_index() -> Index {
    INDEX.take().unwrap_or_default()
}

impl Content {
    /// Runs `load` in a load of its own with this content's tables named: a file read beside the
    /// content (the client's looks) reads its [`Ref`]s so.
    pub fn naming<R>(&self, load: impl FnOnce() -> R) -> R {
        lending(self.index.clone(), load)
    }
}

/// The id of a `T`, written by name in data and resolved as it is read, so an unknown name is
/// the file's own error with its line and column.
pub struct Ref<T: Record>(T::Id);

impl<T: Record> Ref<T> {
    pub fn id(self) -> T::Id {
        self.0
    }

    /// The row `id`, for a record code writes (a mimic's grip).
    pub(super) fn of(id: T::Id) -> Self {
        Self(id)
    }

    /// Reads a name straight to its id: `#[serde(deserialize_with = "Ref::<StatusDef>::read")]`.
    pub fn read<'de, D: serde::Deserializer<'de>>(d: D) -> Result<T::Id, D::Error> {
        Self::deserialize(d).map(Self::id)
    }

    /// [`Ref::read`] of a name that may be left out: `#[serde(default, deserialize_with = ...)]`.
    pub(super) fn maybe<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<T::Id>, D::Error> {
        Self::read(d).map(Some)
    }

    /// Reads a list of names straight to their ids.
    pub fn ids<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<T::Id>, D::Error> {
        Vec::<Self>::deserialize(d).map(|refs| refs.into_iter().map(Self::id).collect())
    }

    /// [`Ref::ids`] of a list that names each row once: a name listed twice is refused.
    pub fn once<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<T::Id>, D::Error> {
        let names = Vec::<String>::deserialize(d)?;
        if let Some(twice) = (names.iter().enumerate()).find(|&(i, n)| names[..i].contains(n)) {
            return Err(D::Error::custom(format!("`{}` is listed twice", twice.1)));
        }
        let ids = names
            .iter()
            .map(|name| find::<T>(name).map_err(D::Error::custom));
        ids.collect()
    }

    /// Reads a name a `T` has, kept as written (for a `String` or an `Option<String>` field).
    pub fn name<'de, D, N>(d: D) -> Result<N, D::Error>
    where
        D: serde::Deserializer<'de>,
        N: From<String>,
    {
        let name = String::deserialize(d)?;
        find::<T>(&name).map_err(D::Error::custom)?;
        Ok(name.into())
    }

    /// Reads a list of names each a `T` has, kept as written.
    pub(super) fn names<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
        let names = Vec::<String>::deserialize(d)?;
        for name in &names {
            find::<T>(name).map_err(D::Error::custom)?;
        }
        Ok(names)
    }

    /// A table keyed by names each a `T` has, kept as written:
    /// `#[serde(default, deserialize_with = "Ref::<QuestDef>::keys")]`.
    pub(super) fn keys<'de, D, V>(d: D) -> Result<BTreeMap<String, V>, D::Error>
    where
        D: serde::Deserializer<'de>,
        V: Deserialize<'de>,
    {
        let map = BTreeMap::<String, V>::deserialize(d)?;
        for name in map.keys() {
            find::<T>(name).map_err(D::Error::custom)?;
        }
        Ok(map)
    }

    /// [`Ref::names`] of a list that may be left out: `#[serde(default, deserialize_with = ...)]`.
    pub(super) fn some_names<'de, D>(d: D) -> Result<Option<Vec<String>>, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        Self::names(d).map(Some)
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
        self.0.fmt(f)
    }
}

impl<'de, T: Record> Deserialize<'de> for Ref<T> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let name = String::deserialize(d)?;
        find::<T>(&name).map(Ref).map_err(D::Error::custom)
    }
}

/// The id of the row of table `T` named `name`, among the tables named so far.
fn find<T: Record>(name: &str) -> Result<T::Id, String> {
    let kind = T::KIND;
    INDEX.with_borrow(|index| match index {
        None => Err(format!("a {kind} is named outside a content load")),
        Some(tables) => (tables.get(kind).and_then(|names| names.get(name)))
            .and_then(|&i| T::Id::from_index(i))
            .ok_or_else(|| format!("unknown {kind} `{name}`")),
    })
}

/// A table keyed by names (`skills = { alchemy = 5 }`): each name read to its id as a [`Ref`]
/// reads it, in the names' order.
pub(super) struct Keyed<T: Record, V>(pub Vec<(T::Id, V)>);

impl<T: Record, V: Clone> Clone for Keyed<T, V> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T: Record, V: std::fmt::Debug> std::fmt::Debug for Keyed<T, V> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl<T: Record, V> Default for Keyed<T, V> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<'de, T: Record, V: Deserialize<'de>> Deserialize<'de> for Keyed<T, V> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let map = BTreeMap::<String, V>::deserialize(d)?;
        let row = |(name, v): (String, V)| Ok((find::<T>(&name).map_err(D::Error::custom)?, v));
        map.into_iter()
            .map(row)
            .collect::<Result<_, _>>()
            .map(Keyed)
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

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::test_support::refused_by;

    /// Runs `load` with the built-in content's tables named (a test's lone file reads its `Ref`s
    /// so).
    pub(in crate::content) fn in_builtin<R>(load: impl FnOnce() -> R) -> R {
        crate::test_support::builtin().naming(load)
    }

    /// The rules `text` holds, its `Ref`s read by the built-in content's names: a file's own
    /// checks, with no load of the content.
    pub(in crate::content) fn read_rules<T: Rules>(text: &str) -> Result<T, String> {
        in_builtin(|| T::read(text, &crate::test_support::builtin()))
    }

    /// The shipped file at `path` with its first `from` replaced by `to`.
    pub(in crate::content) fn edited(path: &str, from: &str, to: &str) -> String {
        let files = ContentFiles::builtin();
        let text = files.get(path).expect("the shipped file");
        assert!(text.contains(from), "{path} holds no {from:?}");
        text.replacen(from, to, 1)
    }

    /// Each row `(from, to, message)`: `parse`, which reads a file by the built-in content's
    /// names, refuses the shipped file at `path` [`edited`] so, and the error says `message`.
    pub(in crate::content) fn refused_edits<T, E: std::fmt::Display>(
        path: &str,
        parse: impl Fn(&str) -> Result<T, E>,
        rows: &[(&str, &str, &str)],
    ) {
        for (from, to, message) in rows {
            let text = edited(path, from, to);
            refused_by(|text| in_builtin(|| parse(text)), &[(text, *message)]);
        }
    }

    /// [`refused_edits`] of the shipped file of rules `T`.
    pub(in crate::content) fn refused_rules<T: Rules>(rows: &[(&str, &str, &str)]) {
        refused_edits(T::PATH, read_rules::<T>, rows);
    }

    /// What `parse` makes of one file of a table, holding `text`, by the built-in content's names:
    /// the rows' own checks, with no load of the content.
    pub(in crate::content) fn read_table<T>(
        text: &str,
        parse: impl FnOnce(std::iter::Once<(&str, &str)>, &Content) -> Result<T, ContentError>,
    ) -> Result<T, ContentError> {
        let content = crate::test_support::builtin();
        in_builtin(|| parse(std::iter::once(("test.toml", text)), &content))
    }

    /// Names `rows` in the load running, as their table did.
    pub(in crate::content) fn named<T: Record>(rows: &[T]) {
        let mut table = Table::<T>::default();
        for row in rows {
            table.name("", row.id()).expect("a loaded table's names");
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    struct Small(u8);

    #[derive(Debug)]
    struct Row {
        id: String,
    }
    record!(Row: Small = "test row");

    fn rows<'a>(names: impl IntoIterator<Item = &'a str>) -> Result<Table<Row>, ContentError> {
        Table::new(
            names
                .into_iter()
                .map(|n| ("a.toml", Row { id: n.to_string() })),
        )
    }

    #[test]
    fn a_table_numbers_its_rows_in_order_and_finds_them_by_name() {
        let mut table = rows(["one", "two"]).expect("two rows");
        let three = table
            .push("b.toml", Row { id: "three".into() })
            .expect("a third");
        assert_eq!(
            (three, table.id("two"), table.id("four")),
            (Small(2), Some(Small(1)), None)
        );
        assert_eq!(
            (table.at(three).id(), table.file(three)),
            ("three", "b.toml")
        );
        assert_eq!(
            table.ids().map(|(id, row)| (id.0, row.id())).last(),
            Some((2, "three"))
        );
    }

    #[test]
    fn a_table_refuses_what_its_ids_cannot_tell_apart() {
        let twice = table_err(|t| t.push("b.toml", Row { id: "one".into() }));
        assert_eq!(
            (twice.file.as_str(), twice.message.as_str()),
            ("b.toml", "duplicate test row id `one` (also in a.toml)")
        );
        assert_eq!(
            table_err(|t| t.push("a.toml", Row { id: " ".into() })).message,
            "a test row's `id` must not be empty"
        );
        let names: Vec<String> = (0..=256).map(|i| i.to_string()).collect();
        let full = rows(names.iter().map(String::as_str)).expect_err("a u8 holds 256");
        assert_eq!(full.message, "too many test rows: at most 256");
    }

    fn table_err(
        push: impl FnOnce(&mut Table<Row>) -> Result<Small, ContentError>,
    ) -> ContentError {
        push(&mut rows(["one"]).expect("one row")).expect_err("refused")
    }

    #[derive(Debug, Deserialize)]
    struct Names {
        row: Ref<Row>,
    }

    #[test]
    fn a_reference_resolves_by_name_inside_a_load_and_says_where_it_fails() {
        let outside = toml::from_str::<Names>("row = \"one\"").expect_err("no load");
        assert!(
            outside.message().contains("outside a content load"),
            "{outside}"
        );
        scope(|| {
            let early = toml::from_str::<Names>("row = \"one\"").expect_err("not built yet");
            assert_eq!(early.message(), "unknown test row `one`");
            rows(["one", "two"]).expect("two rows");
            let two: Names = toml::from_str("row = \"two\"").expect("a known name");
            assert_eq!(two.row.id(), Small(1));
            let unknown = toml::from_str::<Names>("\nrow = \"three\"").expect_err("unknown");
            assert_eq!(unknown.message(), "unknown test row `three`");
            assert_eq!(unknown.span(), Some(7..14), "the error points at the value");
        });
    }
}
