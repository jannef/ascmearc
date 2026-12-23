//! `data/rules/cave_styles.toml`: the styles a cave grown from regions is worn into
//! (`ascmearc_floors::wear`), each the weights of its net.

use super::table::{Rules, Table, record};
use ascmearc_floors::wear::Net;
use serde::Deserialize;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaveStyle {
    pub id: String,
    pub net: Net,
}

record!(CaveStyle = "cave style");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StylesFile {
    #[serde(default)]
    cave_style: Vec<CaveStyle>,
}

/// Every style, in file order.
#[derive(Debug)]
pub(super) struct CaveStyles {
    pub list: Table<CaveStyle>,
}

impl Rules for CaveStyles {
    const PATH: &'static str = "data/rules/cave_styles.toml";
    type File = StylesFile;

    fn resolve(parsed: StylesFile, _: &super::Content) -> Result<Self, String> {
        for s in &parsed.cave_style {
            (s.net.check()).map_err(|m| format!("cave style `{}`: {m}", s.id))?;
        }
        Table::new((parsed.cave_style.into_iter()).map(|s| (Self::PATH, s)))
            .map(|list| Self { list })
            .map_err(|e| e.message)
    }
}
