//! Webs (`assets/data/rules/webs.toml`; docs/dev/world.md): the numbers of the web terrain's catch.
//! The rule itself lives in `world/levels/web.rs`; a web burns as any burnable terrain does, by
//! its own `burn` table (docs/dev/world.md).

use super::{Content, ContentError, StatusId, TerrainId};
use serde::Deserialize;
use std::collections::BTreeMap;

/// The rules of webs that live in data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WebRules {
    /// The terrain that catches.
    pub web: TerrainId,
    /// The status a caught creature suffers, and its degrees.
    pub status: StatusId,
    pub severity: u16,
    /// The catch check's difficulty.
    pub difficulty: i32,
    /// What a size adds to the catch check, by its index in [`Content::sizes`].
    pub size: Vec<i32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct WebFile {
    web: String,
    status: String,
    severity: u16,
    difficulty: i32,
    #[serde(default)]
    size: BTreeMap<String, i32>,
}

impl WebRules {

    /// What size `index` adds to the catch check.
    pub fn size_bonus(&self, index: usize) -> i32 {
        self.size.get(index).copied().unwrap_or(0)
    }
}

impl super::table::Rules for WebRules {
    const PATH: &'static str = "data/rules/webs.toml";
    type File = WebFile;

    fn resolve(f: WebFile, content: &super::Content) -> Result<Self, String> {
        let terrain = |id: &str| {
            (content.terrain_id(id)).ok_or_else(|| format!("unknown terrain `{id}`"))
        };
        let web = terrain(&f.web)?;
        if !content.terrain(web).walkable {
            return Err(format!("terrain `{}` must be walkable", f.web));
        }
        let status = (content.status_id(&f.status))
            .ok_or_else(|| format!("unknown status `{}`", f.status))?;
        if f.severity == 0 {
            return Err("`severity` is at least 1".into());
        }
        let mut size = vec![0; content.sizes().len()];
        for (id, add) in &f.size {
            let i = (content.sizes().iter().position(|s| &s.id == id))
                .ok_or_else(|| format!("unknown size `{id}`"))?;
            size[i] = *add;
        }
        Ok(Self {
            web,
            status,
            severity: f.severity,
            difficulty: f.difficulty,
            size,
        })
    }
}
