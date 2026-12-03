//! A campaign's errand (`data/endings/errand.toml`'s `[errand]` table, beside the ending rows;
//! docs/dev/quests.md "The errand"): why the player came, as the quest log's first entry. It is
//! no quest: no giver, no turn-in, no record, so nothing that tallies quests sees it
//! (`QuestKind::Errand`, `PerceptionView::errand`).
//!
//! An [`ErrandDef`] names the unique item the errand is after (`carries`, `unique:ID`), what it
//! asks (`objective`), where to look (`where`), and its status while the item is not carried
//! (`seeking`) and while it is, in the pack or worn (`bearing`). Each text is a line of data
//! (`errand:<campaign>.<field>`, [`super::data_line::errand`]). A campaign has at most one.

use super::unique::UNIQUE;
use super::{Content, ContentError};
use serde::Deserialize;

/// The fields of an errand that are lines of data, in file order.
pub const ERRAND_TEXTS: [&str; 4] = ["objective", "where", "seeking", "bearing"];

/// A campaign's errand, checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ErrandDef {
    /// The campaign whose `data/endings/` it is in.
    pub campaign: String,
    /// The unique item (its id) the errand is after.
    pub carries: String,
    /// Its texts, in [`ERRAND_TEXTS`] order: what it asks, where, and the two statuses.
    pub texts: [String; 4],
}

/// An endings file as the errand reads it: only its `[errand]` table (the `[[ending]]` rows
/// are `ending.rs`'s).
#[derive(Deserialize)]
struct ErrandFile {
    #[serde(default)]
    errand: Option<ErrandSpec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ErrandSpec {
    carries: String,
    objective: String,
    #[serde(rename = "where")]
    where_: String,
    seeking: String,
    bearing: String,
}

impl Content {
    /// The errand of campaign `campaign`, if it has one.
    pub fn errand(&self, campaign: &str) -> Option<&ErrandDef> {
        self.errands.iter().find(|e| e.campaign == campaign)
    }

    /// Every campaign's errand, in table order.
    pub fn errands(&self) -> &[ErrandDef] {
        &self.errands
    }
}

/// Reads and checks the errands in the `endings` table's files (`ContentFiles::table("endings")`).
pub(super) fn parse<'a>(
    table: impl Iterator<Item = (&'a str, &'a str)>,
    content: &Content,
) -> Result<Vec<ErrandDef>, ContentError> {
    let mut errands: Vec<ErrandDef> = Vec::new();
    for (file, text) in table {
        let err = |m: String| ContentError::new(file, m);
        let parsed: ErrandFile = toml::from_str(text).map_err(|e| err(e.to_string()))?;
        let Some(spec) = parsed.errand else {
            continue;
        };
        let campaign = (super::campaign::of_path(file)).ok_or_else(|| {
            err("an errand is a campaign's: put it in its `data/endings/`".into())
        })?;
        if errands.iter().any(|e| e.campaign == campaign) {
            return Err(err(format!(
                "campaign `{campaign}` has a second `[errand]`"
            )));
        }
        let def = resolve(spec, campaign, content).map_err(|m| err(format!("errand: {m}")))?;
        errands.push(def);
    }
    Ok(errands)
}

/// The errand as written, checked against `content`.
fn resolve(spec: ErrandSpec, campaign: &str, content: &Content) -> Result<ErrandDef, String> {
    let carries = (spec.carries.strip_prefix(UNIQUE))
        .filter(|id| content.unique(id).is_some())
        .ok_or_else(|| {
            format!(
                "`carries`: `{}` names no unique item (`unique:ID`)",
                spec.carries
            )
        })?;
    let texts = [spec.objective, spec.where_, spec.seeking, spec.bearing];
    if let Some((field, _)) = (ERRAND_TEXTS.iter().zip(&texts)).find(|(_, t)| t.trim().is_empty()) {
        return Err(format!("`{field}` is empty"));
    }
    Ok(ErrandDef {
        campaign: campaign.to_string(),
        carries: carries.to_string(),
        texts,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::ContentFiles;

    const FILE: &str = "campaigns/showcase/data/endings/errand.toml";

    /// The built-in content with the showcase's errand file replaced by `text`.
    fn load(text: &str) -> Result<Content, String> {
        let mut files = ContentFiles::builtin();
        files.insert(FILE, text);
        Content::load(&files).map_err(|e| e.to_string())
    }

    #[test]
    fn the_showcase_errand_is_after_stonebiter() {
        let content = crate::test_support::builtin();
        let errand = content.errand("showcase").expect("the showcase's errand");
        assert_eq!(errand.carries, "stonebiter");
        assert!(content.errand("no_such_campaign").is_none());
    }

    #[test]
    fn an_errand_must_name_an_existing_unique() {
        let text = "[errand]\ncarries = \"unique:no_such\"\nobjective = \"a\"\nwhere = \"b\"\n\
                    seeking = \"c\"\nbearing = \"d\"\n";
        let e = load(text).expect_err("no such unique");
        assert!(e.contains("names no unique item"), "{e}");
        let text = text.replace("unique:no_such", "stonebiter");
        let e = load(&text).expect_err("no prefix");
        assert!(e.contains("names no unique item"), "{e}");
    }

    #[test]
    fn every_text_of_an_errand_is_there() {
        let text = "[errand]\ncarries = \"unique:stonebiter\"\nobjective = \"a\"\nwhere = \" \"\n\
                    seeking = \"c\"\nbearing = \"d\"\n";
        let e = load(text).expect_err("empty");
        assert!(e.contains("`where` is empty"), "{e}");
        let missing = "[errand]\ncarries = \"unique:stonebiter\"\nobjective = \"a\"\n";
        assert!(load(missing).is_err(), "missing fields");
    }
}
