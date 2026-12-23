//! A content file's TOML, parsed once and read twice: for its rows' ids
//! ([`Table::name_rows`](super::table::Table::name_rows)), then, once every table it names is
//! built, for the rows.

use super::{ContentError, ContentFiles};
use serde::de::DeserializeOwned;
use toml::Spanned;
use toml::de::{DeTable, DeValue};

/// One file, parsed.
#[derive(Clone, Debug)]
pub struct Parsed<'a> {
    pub path: &'a str,
    pub text: &'a str,
    table: Spanned<DeTable<'a>>,
}

impl<'a> Parsed<'a> {
    pub(super) fn new(path: &'a str, text: &'a str) -> Result<Self, ContentError> {
        let table = DeTable::parse(text).map_err(|e| ContentError::new(path, e.to_string()))?;
        Ok(Self { path, text, table })
    }

    /// The rows under `key` (`[[faction]]`) as written; none without it.
    pub(super) fn rows(&self, key: &str) -> impl Iterator<Item = &DeValue<'a>> {
        let rows = (self.table.get_ref().get(key)).and_then(|rows| rows.get_ref().as_array());
        rows.into_iter().flatten().map(Spanned::get_ref)
    }

    /// The whole file as an `F`: the value and the errors `toml::from_str` gives for its text.
    pub fn read<F: DeserializeOwned>(self) -> Result<F, ContentError> {
        F::deserialize(toml::Deserializer::from(self.table)).map_err(|mut e| {
            e.set_input(Some(self.text));
            ContentError::new(self.path, e.to_string())
        })
    }
}

/// The text a row gives `key`.
pub(super) fn text<'r>(row: &'r DeValue<'_>, key: &str) -> Option<&'r str> {
    row.get(key)?.get_ref().as_str()
}

impl ContentFiles {
    /// [`ContentFiles::table`], each file parsed.
    pub fn parsed(&self, name: &str) -> Result<Vec<Parsed<'_>>, ContentError> {
        (self.table(name).map(|(path, text)| Parsed::new(path, text))).collect()
    }
}

/// The entries of `files`, each with the file it came from, so an error names it; `entries`
/// takes a file apart.
pub(super) fn read_rows<'a, F: DeserializeOwned, T>(
    files: Vec<Parsed<'a>>,
    entries: impl Fn(F) -> Vec<T>,
) -> Result<Vec<(&'a str, T)>, ContentError> {
    let mut all = Vec::new();
    for file in files {
        let path = file.path;
        all.extend(entries(file.read()?).into_iter().map(|e| (path, e)));
    }
    Ok(all)
}
