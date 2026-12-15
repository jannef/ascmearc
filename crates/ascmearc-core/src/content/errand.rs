//! A campaign's errand (`data/endings/errand.toml`'s `[errand]` table, beside the ending rows;
//! docs/dev/quests.md "The errand"): why the player came, as the quest log's first entry. It is
//! no quest: no giver, no turn-in, no record, so nothing that tallies quests sees it
//! (`QuestKind::Errand`, `PerceptionView::errand`).
//!
//! An [`ErrandDef`] names the unique item the errand is after (`carries`, `unique:ID`), what it
//! asks (`objective`), where to look (`where`), and its status while the item is not carried
//! (`seeking`) and while it is, in the pack or worn (`bearing`). Each text is a line of data
//! (`errand:<campaign>.<field>`, [`super::data_line::errand`]). A campaign has at most one.
//!
//! Its `motives` word the objective by why the character came: a story tag the run's story set
//! (`PerceptionView::motive`) names the objective said in its place (`errand:<campaign>.motives.<tag>`).

use super::Content;
use super::unique::UNIQUE;
use serde::Deserialize;
use std::collections::BTreeMap;

/// The background chapter whose told line sets the run's motive (`PerceptionView::motive`).
pub const ERRAND_CHAPTER: &str = "errand";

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
    /// The objective by motive: a story tag, and what the objective says for it.
    pub motives: BTreeMap<String, String>,
}

/// An `[errand]` as written (`ending.rs` reads the files).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ErrandSpec {
    carries: String,
    objective: String,
    #[serde(rename = "where")]
    where_: String,
    seeking: String,
    bearing: String,
    #[serde(default)]
    motives: BTreeMap<String, String>,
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

/// An errand as written in a file of campaign `campaign`'s `data/endings/`, checked against
/// `content` and the campaigns' errands read before it (`errands`).
pub(super) fn resolve(
    spec: ErrandSpec,
    campaign: Option<&str>,
    errands: &[ErrandDef],
    content: &Content,
) -> Result<ErrandDef, String> {
    let campaign = campaign.ok_or("an errand is a campaign's: put it in its `data/endings/`")?;
    if errands.iter().any(|e| e.campaign == campaign) {
        return Err(format!("campaign `{campaign}` has a second `[errand]`"));
    }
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
    check_motives(&spec.motives)?;
    check_story(&spec.motives, campaign, content)?;
    Ok(ErrandDef {
        campaign: campaign.to_string(),
        carries: carries.to_string(),
        texts,
        motives: spec.motives,
    })
}

/// Checks a `motives` table (an errand's, an ending's): each text there. A key is a story tag;
/// one no line sets is never read (a test fixture may strip the story's chapters).
pub(super) fn check_motives(motives: &BTreeMap<String, String>) -> Result<(), String> {
    match motives.iter().find(|(_, text)| text.trim().is_empty()) {
        Some((tag, _)) => Err(format!("`motives.{tag}` is empty")),
        None => Ok(()),
    }
}

/// Checks that every line of campaign `campaign`'s [`ERRAND_CHAPTER`] sets exactly one of the
/// errand's `motives`, when it words its objective by any and the story has that chapter (a test
/// fixture may strip it).
fn check_story(
    motives: &BTreeMap<String, String>,
    campaign: &str,
    content: &Content,
) -> Result<(), String> {
    let chapter = (content.background()).and_then(|b| b.chapter(campaign, ERRAND_CHAPTER));
    let Some(chapter) = chapter.filter(|_| !motives.is_empty()) else {
        return Ok(());
    };
    for line in &chapter.lines {
        let set = line
            .tags
            .iter()
            .filter(|t| motives.contains_key(*t))
            .count();
        if set != 1 {
            let how = if set == 0 {
                "no motive"
            } else {
                "more than one motive"
            };
            return Err(format!(
                "line `{}` of the story's `{ERRAND_CHAPTER}` chapter sets {how} of `motives`",
                line.id
            ));
        }
    }
    Ok(())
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
        assert!(content.errand("showcase").is_some());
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

    #[test]
    fn every_motive_has_its_text() {
        let text = "[errand]\ncarries = \"unique:stonebiter\"\nobjective = \"a\"\nwhere = \"b\"\n\
                    seeking = \"c\"\nbearing = \"d\"\n[errand.motives]\nhired = \" \"\n";
        let e = load(text).expect_err("empty");
        assert!(e.contains("`motives.hired` is empty"), "{e}");
    }

    /// The built-in content with the Ascmearc's errand file edited by `edit`.
    fn with_errand(edit: impl Fn(&str) -> String) -> Result<Content, String> {
        const ERRAND: &str = "campaigns/ascmearc/data/endings/errand.toml";
        let mut files = ContentFiles::builtin();
        let text = edit(files.get(ERRAND).expect("the errand"));
        files.insert(ERRAND, &text);
        Content::load(&files).map_err(|e| e.to_string())
    }

    #[test]
    fn every_line_of_the_errand_chapter_sets_one_motive() {
        // The `debt` motive gone: the line that sets it sets none of the errand's.
        let without = |t: &str| {
            let kept: Vec<&str> = t.lines().filter(|l| !l.starts_with("debt = ")).collect();
            kept.join("\n") + "\n"
        };
        let e = with_errand(without).expect_err("none");
        assert!(e.contains("sets no motive"), "{e}");
        // `pretender` a motive too: the pretender's agent's line sets two.
        let e = with_errand(|t| format!("{t}pretender = \"P\"\n")).expect_err("two");
        assert!(e.contains("sets more than one motive"), "{e}");
    }

    #[test]
    fn a_campaign_has_one_errand() {
        let mut files = ContentFiles::builtin();
        let text = files.get(FILE).expect("the showcase's errand").to_string();
        files.insert("campaigns/showcase/data/endings/zz.toml", &text);
        let e = Content::load(&files).expect_err("two").to_string();
        assert!(e.contains("second `[errand]`"), "{e}");
    }
}
