//! The morphology modules by the name a `lang.toml` gives them: [`Morphologies`].

use super::Morphology;
use super::en::En;
use super::fi::Fi;
use super::generic::Generic;
use crate::lang::{LangError, LangFile};
use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::string::String;
use core::fmt;

/// Makes a language's morphology from its file: its `number_words`, its `[generic]` table.
type Make = dyn Fn(&LangFile) -> Result<Box<dyn Morphology>, LangError> + Send + Sync;

/// The morphology modules a loader knows, by the name `lang.toml`'s `morphology` gives
/// ([`crate::Language::from_file`]). [`Morphologies::default`] has the crate's own: `en` (with
/// no plural dictionary), `fi`, and `generic`; a program adds its own module, or replaces one
/// (`en` with its plural dictionary), with [`Morphologies::with`].
///
/// ```
/// use ascmearc_lang::{LangFile, Language, Morphologies, en::{En, Plurals}};
///
/// let mut plurals = Plurals::default();
/// plurals.insert("wolf", "wolves").unwrap();
/// let modules = Morphologies::default().with("en", move |file: &LangFile| {
///     Ok(Box::new(En::new(plurals.clone(), file.number_words)))
/// });
/// let english = Language::from_file(&LangFile::new("English", "en", "en"), &modules).unwrap();
/// assert_eq!(english.code(), "en");
/// ```
pub struct Morphologies {
    by_name: BTreeMap<String, Box<Make>>,
}

impl Default for Morphologies {
    fn default() -> Self {
        Self::empty()
            .with("en", |file: &LangFile| {
                Ok(Box::new(En::new(Default::default(), file.number_words)))
            })
            .with("fi", |file: &LangFile| {
                Ok(Box::new(Fi::new(file.number_words)))
            })
            .with("generic", |file: &LangFile| match &file.generic {
                Some(spec) => Ok(Box::new(
                    Generic::new(spec.clone()).with_plurals(file.plurals.clone()),
                )),
                None => Err(LangError::NoGenericTable),
            })
    }
}

impl Morphologies {
    /// No module at all.
    pub fn empty() -> Self {
        Self {
            by_name: BTreeMap::new(),
        }
    }

    /// These and `name`, made by `make`; a module of that name already here is replaced.
    pub fn with<M>(mut self, name: impl Into<String>, make: M) -> Self
    where
        M: Fn(&LangFile) -> Result<Box<dyn Morphology>, LangError> + Send + Sync + 'static,
    {
        self.by_name.insert(name.into(), Box::new(make));
        self
    }

    /// The morphology `file` names, made for it: [`LangError::UnknownMorphology`] for a name
    /// with no module.
    pub fn make(&self, file: &LangFile) -> Result<Box<dyn Morphology>, LangError> {
        match self.by_name.get(&file.morphology) {
            Some(make) => make(file),
            None => Err(LangError::UnknownMorphology(file.morphology.clone())),
        }
    }

    /// The names of the modules, in order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.by_name.keys().map(String::as_str)
    }
}

impl fmt::Debug for Morphologies {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_set().entries(self.names()).finish()
    }
}
