//! The raw content files a [`Content`](super::Content) is loaded from, and which of them were read.

use super::music::Prepacked;
use super::{CAMPAIGNS, ContentError, ModStamp, walk};
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::path::Path;

/// Raw content files keyed by path relative to the assets root, e.g. `data/creatures/rat.toml`.
/// A text compiled into the binary is borrowed ([`ContentFiles::insert_static`]), so the
/// languages a [`Content`](super::Content) keeps to load later cost no heap.
#[derive(Clone, Debug, Default)]
pub struct ContentFiles {
    pub(super) files: BTreeMap<String, Cow<'static, str>>,
    /// The paths a loader has looked up: [`Content::load`](super::Content::load) fails on any file
    /// it was given that is not among them ([`ContentFiles::check_all_read`]).
    pub(super) read: RefCell<BTreeSet<String>>,
    /// The mods laid over the files ([`ContentFiles::overlay`]), in order.
    pub(super) mods: Vec<ModStamp>,
    /// Whether each of `mods` is a text mod (every file under `lang/`).
    pub(super) text: Vec<bool>,
    /// Each file a mod supplied, with the index in `mods` of the last that did.
    pub(super) origin: BTreeMap<String, usize>,
    /// Every text of a language file mods were laid over, oldest first, each with the name an
    /// error gives it (`lang/...`, then `mods/<id>/lang/...`): it merges by id
    /// ([`ContentFiles::overlay`]), so [`ContentFiles::in_dir`] gives them all.
    pub(super) layers: BTreeMap<String, Vec<(String, String)>>,
    /// The language the content will be shown in ([`ContentFiles::will_show`]).
    pub(super) shown: Option<String>,
    /// Pieces packed ahead of the load ([`ContentFiles::insert_prepacked`]): the music's loader
    /// takes one in place of compiling it when the texts it was packed from are these files'.
    pub(super) prepacked: Vec<Prepacked>,
    /// [`ContentFiles::campaign_order`].
    pub(super) campaigns: Vec<String>,
}

impl ContentFiles {
    /// The content under the workspace's `assets/`, the test world included, read from disk once
    /// per test binary: the core embeds no content, so a data edit never rebuilds it or
    /// its tests. The binaries take the embedded copy from `ascmearc-assets`.
    #[cfg(test)]
    pub(crate) fn shipped() -> Self {
        static ASSETS: std::sync::OnceLock<BTreeMap<String, Cow<'static, str>>> =
            std::sync::OnceLock::new();
        let files = ASSETS.get_or_init(|| {
            let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
            Self::from_dir(&root, true).expect("read assets/").files
        });
        let mut files = Self {
            files: files.clone(),
            ..Self::default()
        };
        files.campaigns = files.order_campaigns();
        files
    }

    /// [`ContentFiles::shipped`] for a load of a test's own: the music packed already, and no
    /// language but English, a third of the load that a test of neither pays for. The shared
    /// content (`test_support::CONTENT`) loads and checks both.
    #[cfg(test)]
    pub(crate) fn builtin() -> Self {
        static PACKED: std::sync::OnceLock<Vec<Prepacked>> = std::sync::OnceLock::new();
        let mut files = Self::shipped();
        let packed = PACKED.get_or_init(|| super::music::prepack(&files).expect("the music packs"));
        files.insert_prepacked(packed.clone());
        (files.files).retain(|path, _| !path.starts_with("lang/") || path.starts_with("lang/en/"));
        files
    }

    /// Reads the `campaigns/`, `data/`, `lang/`, `music/`, and `vaults/` TOML files under
    /// `root`, subdirectories included (`data/creatures/kobold.toml`), and the scores
    /// (`music/*.abc`): the same set, under the same paths, as
    /// `ascmearc-assets` embeds from `assets/` (one walk, `content/walk.rs`), the test world,
    /// `campaigns/showcase/`, left out unless `showcase`.
    pub fn from_dir(root: &Path, showcase: bool) -> std::io::Result<Self> {
        let mut files = Self::default();
        for (rel, path) in walk::walk(root, showcase, &mut |_| {})? {
            files.insert(&rel, &std::fs::read_to_string(&path)?);
        }
        Ok(files)
    }

    /// Every file's path, in path order.
    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.files.keys().map(String::as_str)
    }

    /// Puts `text` at `path`, replacing a file there whole (with any language layers under it).
    pub fn insert(&mut self, path: &str, text: &str) {
        self.layers.remove(path);
        self.files
            .insert(path.to_string(), Cow::Owned(text.to_string()));
        self.reorder(path);
    }

    /// Names the language the content will be shown in (the settings' `language`): the load
    /// holds it parsed from its check, so showing it parses it no second time.
    pub fn will_show(&mut self, code: &str) {
        self.shown = Some(code.to_string());
    }

    /// [`ContentFiles::insert`] for a text compiled into the binary, borrowed, not copied.
    pub fn insert_static(&mut self, path: &str, text: &'static str) {
        self.layers.remove(path);
        self.files.insert(path.to_string(), Cow::Borrowed(text));
        self.reorder(path);
    }

    /// Hands the music's loader pieces packed ahead of it (`music::prepack`; the embedded
    /// content's, packed by ascmearc-assets' build script with its `packed-music` feature): each
    /// is taken as it is when the texts it was packed from are the ones loaded (its
    /// [`Prepacked::key`]), and the piece is compiled at load otherwise, as a mod's is.
    pub fn insert_prepacked(&mut self, pieces: Vec<Prepacked>) {
        self.prepacked = pieces;
    }

    /// The piece `id` packed ahead of the load from texts whose hash is `key`, if there is one.
    pub(super) fn prepacked(&self, id: &str, key: u64) -> Option<&Prepacked> {
        (self.prepacked.iter()).find(|p| p.key == key && p.piece.id == id)
    }

    /// Leaves a file out, e.g. `data/weather.toml` for an always clear sky, or a whole directory
    /// (`data/creatures/`, with or without the slash) for a test that brings its own table.
    pub fn remove(&mut self, path: &str) {
        self.files.remove(path);
        self.layers.remove(path);
        let dir = format!("{}/", path.trim_end_matches('/'));
        self.files.retain(|p, _| !p.starts_with(&dir));
        self.layers.retain(|p, _| !p.starts_with(&dir));
        if path.starts_with(CAMPAIGNS) {
            self.campaigns = self.order_campaigns();
        }
    }

    /// The files of the content table `name`, in the order its entries are numbered:
    /// `data/<name>.toml` first, if there is one, then every file under `data/<name>/`
    /// (subdirectories included) in path order, then every campaign's `data/<name>/` the same
    /// way, the campaigns in [`ContentFiles::campaign_order`]. Each is `(path, text)`.
    pub fn table<'a>(&'a self, name: &str) -> impl Iterator<Item = (&'a str, &'a str)> {
        let all = self.table_unread(name);
        self.mark(all.iter().map(|(p, _)| *p));
        all.into_iter()
    }

    /// [`ContentFiles::table`], without counting its files as read.
    pub(super) fn table_unread<'a>(&'a self, name: &str) -> Vec<(&'a str, &'a str)> {
        let single = format!("data/{name}.toml");
        let mut all: Vec<(&str, &str)> = (self.files.get_key_value(&single).into_iter())
            .map(|(p, t)| (p.as_str(), t.as_ref()))
            .collect();
        let campaigns = self.campaign_order();
        let dirs = std::iter::once(format!("data/{name}/")).chain(
            campaigns
                .iter()
                .map(|c| format!("{CAMPAIGNS}/{c}/data/{name}/")),
        );
        for dir in dirs {
            let files = (self.files.range(dir.clone()..))
                .take_while(|(p, _)| p.starts_with(&dir))
                .filter(|(p, _)| p.ends_with(".toml"));
            all.extend(files.map(|(p, t)| (p.as_str(), t.as_ref())));
        }
        all
    }

    /// Rewrites every file of table `name` with `edit` (tests: a built-in creature with a line
    /// changed, whichever file it is in).
    pub fn edit_table(&mut self, name: &str, mut edit: impl FnMut(&str) -> String) {
        let edited: Vec<(String, String)> = (self.table_unread(name).into_iter())
            .map(|(p, t)| (p.to_string(), edit(t)))
            .collect();
        for (path, text) in edited {
            self.insert(&path, &text);
        }
    }

    /// Replaces `from` with `to` in every file of table `name` (tests: a built-in entry changed,
    /// whichever file holds it; a `name` ending in `.toml` is one file's path). Panics when no file
    /// holds `from`, so a test never edits nothing.
    #[cfg(test)]
    pub(crate) fn replace_in_table(&mut self, name: &str, from: &str, to: &str) {
        let mut found = false;
        let mut edit = |text: &str| {
            found |= text.contains(from);
            text.replace(from, to)
        };
        if name.ends_with(".toml") {
            let edited = edit(self.get(name).expect("the file"));
            self.insert(name, &edited);
        } else {
            self.edit_table(name, edit);
        }
        assert!(found, "no file of table `{name}` holds {from:?}");
    }

    /// The built-in English alone, `lang/en/`: what a test's own files without English load it
    /// from (`english.rs`).
    #[cfg(test)]
    pub(super) fn builtin_lang() -> Self {
        let builtin = Self::builtin();
        let mut lang = Self::default();
        for (path, text) in builtin.files.range("lang/".to_string()..) {
            if !path.starts_with("lang/") {
                break;
            }
            lang.insert(path, text);
        }
        lang
    }

    /// The files of table `name` as one text, in the table's order (tests: a fixture built from
    /// a shipped table, for [`ContentFiles::replace_table`]).
    #[cfg(test)]
    pub(crate) fn table_text(&self, name: &str) -> String {
        let mut out = String::new();
        for (_, text) in self.table_unread(name) {
            out.push_str(text);
            if !out.ends_with('\n') {
                out.push('\n');
            }
        }
        out
    }

    /// Puts `text` in place of the whole shared table `name`: `data/<name>.toml` holds it all,
    /// `data/<name>/` is gone (tests).
    #[cfg(test)]
    pub(crate) fn replace_table(&mut self, name: &str, text: &str) {
        self.remove(&format!("data/{name}/"));
        self.insert(&format!("data/{name}.toml"), text);
    }

    /// Puts the shared table `name` whole into `data/<name>.toml`, in its order (tests that edit
    /// it as one text with [`ContentFiles::edit_table`]: an entry appended at its end).
    #[cfg(test)]
    pub(crate) fn flatten_table(&mut self, name: &str) {
        let text = self.table_text(name);
        self.replace_table(name, &text);
    }

    pub(super) fn get(&self, path: &str) -> Result<&str, ContentError> {
        self.get_optional(path)
            .ok_or_else(|| ContentError::new(path, "file is missing"))
    }

    /// The required file at `path` as `parse` reads it, given its path and text.
    pub(super) fn one<T>(
        &self,
        path: &str,
        parse: impl FnOnce(&str, &str) -> Result<T, ContentError>,
    ) -> Result<T, ContentError> {
        parse(path, self.get(path)?)
    }

    pub(super) fn get_optional(&self, path: &str) -> Option<&str> {
        self.mark([path]);
        self.files.get(path).map(AsRef::as_ref)
    }

    /// Counts `paths` as read by a loader.
    pub(super) fn mark<'a>(&self, paths: impl IntoIterator<Item = &'a str>) {
        let mut read = self.read.borrow_mut();
        for path in paths {
            if !read.contains(path) {
                read.insert(path.to_string());
            }
        }
    }

    /// Fails on the first file no loader read: a misnamed file (`data/feints.toml`) or
    /// directory (`data/town/`), or a file in a place nothing looks, would otherwise load cleanly
    /// with its feature quietly off. `README.toml` files, comments for the authors, are never
    /// read. Checks whatever set was loaded, so a file added on top of the built-in set is held to
    /// it too.
    pub(super) fn check_all_read(&self) -> Result<(), ContentError> {
        let read = self.read.borrow();
        let unread = (self.files.keys())
            .filter(|p| !p.ends_with("/README.toml") && p.as_str() != "README.toml")
            .find(|p| !read.contains(p.as_str()));
        match unread {
            Some(path) => Err(ContentError::new(
                path,
                "no loader reads this file: is its name or directory misspelt?",
            )),
            None => Ok(()),
        }
    }

    /// The files of the language `code` alone, kept to load it again when it is shown
    /// (`Content::shown_language`): `lang/<code>/` and each campaign's, with the layers
    /// a mod laid them over, and the campaigns' `campaign.toml`, which order them. A text
    /// compiled into the binary stays borrowed.
    pub(super) fn language(&self, code: &str) -> Kept {
        let own = format!("lang/{code}/");
        let campaign = |path: &str| {
            let rest = path.strip_prefix(CAMPAIGNS)?.strip_prefix('/')?;
            let (_, rest) = rest.split_once('/')?;
            Some(rest == "campaign.toml" || rest.starts_with(&own))
        };
        let keep = |path: &str| path.starts_with(&own) || campaign(path).unwrap_or(false);
        Kept {
            files: (self.files.iter())
                .filter(|(path, _)| keep(path))
                .map(|(path, text)| (path.clone(), text.clone()))
                .collect(),
            layers: (self.layers.iter())
                .filter(|(path, _)| keep(path))
                .map(|(path, texts)| (path.clone(), texts.clone()))
                .collect(),
        }
    }

    /// Every file under `dir` (with its slash: `music/`), subfolders included, in path order,
    /// each `(path, text)`. Not counted as read: the caller marks what it reads ([`Self::mark`]).
    pub(super) fn under<'a>(&'a self, dir: &str) -> Vec<(&'a str, &'a str)> {
        (self.files.range(dir.to_string()..))
            .take_while(|(p, _)| p.starts_with(dir))
            .map(|(p, t)| (p.as_str(), t.as_ref()))
            .collect()
    }

    /// Files directly under `dir/` with their stem (`levels/hub.toml` → `hub`), then those
    /// directly under each campaign's `dir/` (`campaigns/showcase/levels/hub.toml`), the
    /// campaigns in [`ContentFiles::campaign_order`]: each `(path, stem, text)`. A language file
    /// a mod was laid over comes once per layer, the oldest first, its path the layer's name
    /// (`layers`), so a reader that adds each in turn merges them by id, the last laid winning.
    pub(super) fn in_dir<'a>(&'a self, dir: &'a str) -> Vec<(&'a str, &'a str, &'a str)> {
        let under = |prefix: String| {
            self.files.iter().flat_map(move |(path, text)| {
                let stem = (path.strip_prefix(&prefix))
                    .and_then(|rest| rest.strip_suffix(".toml"))
                    .filter(|stem| !stem.contains('/'));
                if stem.is_some() {
                    self.mark([path.as_str()]);
                }
                let layers = self.layers.get(path);
                let whole = (layers.is_none()).then_some((path.as_str(), text.as_ref()));
                (layers.into_iter().flatten())
                    .map(|(name, text)| (name.as_str(), text.as_str()))
                    .chain(whole)
                    .filter_map(move |(name, text)| Some((name, stem?, text)))
            })
        };
        let mut all: Vec<_> = under(format!("{dir}/")).collect();
        for campaign in self.campaign_order() {
            all.extend(under(format!("{CAMPAIGNS}/{campaign}/{dir}/")));
        }
        all
    }

    /// [`ContentFiles::in_dir`] in stem order: the order of a table whose rows are one a file
    /// (`levels/`, `scenarios/`), kept by id.
    pub(super) fn in_dir_by_id<'a>(&'a self, dir: &'a str) -> Vec<(&'a str, &'a str, &'a str)> {
        let mut files = self.in_dir(dir);
        files.sort_by_key(|&(_, id, _)| id);
        files
    }
}

/// Some of a [`ContentFiles`]' files, kept after the load ([`ContentFiles::language`]): unlike
/// it, shared between threads, as the content is.
#[derive(Clone, Debug, Default)]
pub(super) struct Kept {
    files: BTreeMap<String, Cow<'static, str>>,
    layers: BTreeMap<String, Vec<(String, String)>>,
}

impl Kept {
    /// Whether every file of the language is compiled into the binary, with no mod's laid over it.
    pub(super) fn built_in(&self) -> bool {
        let mut texts = (self.files.iter()).filter(|(path, _)| !path.ends_with("/campaign.toml"));
        self.layers.is_empty() && texts.all(|(_, text)| matches!(text, Cow::Borrowed(_)))
    }

    pub(super) fn paths(&self) -> impl Iterator<Item = &str> {
        self.files.keys().map(String::as_str)
    }

    /// The files to load from again.
    pub(super) fn files(&self) -> ContentFiles {
        let mut files = ContentFiles {
            files: self.files.clone(),
            layers: self.layers.clone(),
            ..ContentFiles::default()
        };
        files.campaigns = files.order_campaigns();
        files
    }
}
