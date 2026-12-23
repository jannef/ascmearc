//! A campaign's errand (`data/endings/errand.toml`'s `[errand]` table, beside the ending rows;
//! docs/dev/creatures.md "Quests"): why the player came, as the quest log's first entry. It is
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
    let chapter = content.view(campaign).chapter(ERRAND_CHAPTER);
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
    use crate::test_support::{builtin, refused, refused_by};

    /// `[errand]`'s fields as `campaign`'s, in the built-in content with `before` read before it.
    fn read(text: &str, campaign: Option<&str>, before: &[ErrandDef]) -> Result<ErrandDef, String> {
        let spec: ErrandSpec = toml::from_str(text).map_err(|e| e.to_string())?;
        resolve(spec, campaign, before, &builtin())
    }

    fn errand(carries: &str, where_: &str, motives: &str) -> String {
        format!(
            "carries = \"{carries}\"\nobjective = \"a\"\nwhere = \"{where_}\"\n\
             seeking = \"c\"\nbearing = \"d\"\n{motives}"
        )
    }

    const OWN: &str = "unique:stonebiter";

    #[test]
    fn a_campaigns_errand_is_found_by_its_campaign() {
        let content = builtin();
        assert!(content.errand("showcase").is_some());
        assert!(content.errand("no_such_campaign").is_none());
    }

    #[test]
    fn an_errand_is_refused_for_what_it_names_or_lacks() {
        refused_by(
            |text| read(text, Some("showcase"), &[]),
            &[
                (errand("unique:no_such", "b", ""), "names no unique item"),
                (errand("stonebiter", "b", ""), "names no unique item"),
                (errand(OWN, " ", ""), "`where` is empty"),
                (
                    format!("carries = \"{OWN}\"\nobjective = \"a\"\n"),
                    "missing field `where`",
                ),
                (
                    errand(OWN, "b", "[motives]\nhired = \" \"\n"),
                    "`motives.hired` is empty",
                ),
            ],
        );
    }

    #[test]
    fn a_campaign_has_one_errand_and_nothing_else_has_any() {
        let text = errand(OWN, "b", "");
        let first = read(&text, Some("showcase"), &[]).expect("valid");
        let before = [first];
        assert!(read(&text, Some("another"), &before).is_ok());
        let second = [(&text, "`showcase` has a second `[errand]`")];
        refused_by(|text| read(text, Some("showcase"), &before), &second);
        refused_by(|text| read(text, None, &[]), &[(&text, "a campaign's")]);
    }

    #[test]
    fn every_line_of_the_errand_chapter_sets_one_motive() {
        let debt = "debt = \"Take the ducal ring out over Beorggeat and pay what you owe.\"\n";
        refused(&[
            // The `debt` motive gone: the line that sets it sets none of the errand's.
            ("endings", debt, "", "sets no motive"),
            // `pretender` a motive too: the pretender's agent's line sets two.
            (
                "endings",
                debt,
                &format!("{debt}pretender = \"P\"\n"),
                "sets more than one motive",
            ),
        ]);
    }
}
