//! `data/encounters.toml` and the campaigns' encounter tables: parsing and the load checks.

use super::encounter::*;
use super::table::tests::in_builtin;
use super::{Content, ContentError};
use crate::content::table::Rules as _;
use crate::test_support::{builtin, refused_by, scene};

const SHIPPED: &str = include_str!("../../../../assets/data/encounters.toml");

#[test]
fn a_file_with_no_tables_meets_nobody() {
    let rules = EncounterRules::read("", &Default::default()).unwrap();
    assert_eq!(rules.meetings, None, "no tables: nobody meets anybody");
}

#[test]
fn the_shipped_meetings_hold_together() {
    let rules = EncounterRules::read(SHIPPED, &Default::default()).unwrap();
    let m = rules.meetings.expect("meetings");
    // Ambushed, a member `ambushed` cells off closes and strikes within the owed turns.
    assert!(m.owed_turns >= u32::try_from(m.positions.ambushed).unwrap());
    let p = m.positions.player;
    // The more the encounter favours the player, the nearer the edge they stand.
    assert!(p.ambush < p.fight && p.fight < p.close && p.close < p.ambushed);
}

#[test]
fn the_meetings_are_all_given_or_none() {
    let some = "[phase]\nday = 100\ntwilight = 100\nnight = 100\n";
    let err = EncounterRules::read(some, &Default::default())
        .unwrap_err()
        .to_string();
    assert!(err.contains("all given or none"), "{err}");
    for (from, to, says) in [
        ("swamp = 800\n", "", "names no `swamp`"),
        ("recruit_days = 7", "recruit_days = 0", "nonzero"),
    ] {
        let edited = SHIPPED.replace(from, to);
        let err = EncounterRules::read(&edited, &Default::default())
            .unwrap_err()
            .to_string();
        assert!(err.contains(says), "{err}");
    }
}

/// A fixture table in the showcase campaign.
pub(crate) const TABLE: &str = r#"
[[table]]
id = "wilds"
[[table.entry]]
id = "kobolds"
name = "a band of kobolds"
weight = 3
group = [{ creature = "kobold", count = "1d2+1" }]
"#;

/// The tables of `text`, a file of campaign `campaign`'s read alone.
fn read_in(campaign: &str, text: &str) -> Result<Vec<EncounterTable>, ContentError> {
    let path = format!("campaigns/{campaign}/data/encounters/test.toml");
    in_builtin(|| parse(std::iter::once((&*path, text)), &builtin()))
}

/// The one entry of `text`, of the showcase.
fn read_entry(text: &str) -> EncounterEntry {
    read_in("showcase", text).expect("valid")[0].entries[0].clone()
}

/// [`TABLE`] with `lines` in its entry.
fn with(lines: &str) -> String {
    TABLE.replacen("weight = 3", &format!("weight = 3\n{lines}"), 1)
}

#[test]
fn a_campaigns_table_loads() {
    let path = "campaigns/showcase/data/encounters/test.toml";
    let content: std::sync::Arc<Content> = scene("").file(path, TABLE).content();
    let tables: Vec<_> = content.view("showcase").encounter_tables().collect();
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].rate_percent, 100);
    let (_, entry) = content
        .view("showcase")
        .encounter_entry("kobolds")
        .expect("entry");
    assert_eq!(entry.weight, 3);
    assert_eq!(entry.lead, content.creature_id("kobold"));
    assert_eq!(entry.stance, EntryStance::Hostile);
    // Another campaign's tables are its own.
    assert!((content.view("ascmearc").encounter_tables()).all(|t| t.campaign == "ascmearc"));
}

#[test]
fn what_an_entry_names_must_be_there() {
    let edited = |from: &str, to: &str| TABLE.replacen(from, to, 1);
    refused_by(
        |text| read_in("showcase", text),
        &[
            (edited("1d2+1", "1d2-1"), "at least 1"),
            (edited("\"kobold\"", "\"nobody\""), "unknown creature"),
            (with("when = { regions = [\"Nowhere\"] }"), "no region"),
            (with("when = { landscapes = [\"sea\"] }"), "no landscape"),
            (with("when = { quest_active = \"nope\" }"), "no quest"),
            (with("when = { revealed = \"nope\" }"), "no hidden location"),
            (
                with("shout = [{ by = \"orc\", first = [\"A!\"], known = [\"B!\"] }]"),
                "none of the group",
            ),
            (
                with("shout = [{ by = \"kobold\", first = [\"A!\"], known = [] }]"),
                "for `known`",
            ),
            (
                edited("id = \"wilds\"", "id = \"wilds\"\nreplaces = [\"gone\"]"),
                "no other table",
            ),
        ],
    );
    let least = read_entry(&with("when = { level = { max = 8 } }"));
    assert_eq!(least.when.level_max, Some(8));
}

/// A draw: a branch of the campaign with a population, instead of a group.
#[test]
fn an_entry_may_draw_from_a_branch_of_its_campaign() {
    let group = "group = [{ creature = \"kobold\", count = \"1d2+1\" }]";
    let draw = "draw = { pool = \"wulfeshol\", danger = 3, count = \"1d3\" }";
    let drawn = |lines: &str| TABLE.replacen(group, &format!("{draw}\n{lines}"), 1);
    let tables = read_in("ascmearc", &drawn("")).expect("a draw");
    let entry = &tables[0].entries[0];
    let of = entry.draw.as_ref().expect("the draw");
    assert_eq!((&*of.pool, of.danger, entry.lead), ("wulfeshol", 3, None));
    assert!(entry.group.is_empty());
    refused_by(
        |text| read_in("showcase", text),
        &[(drawn(""), "no branch `wulfeshol` of the campaign")],
    );
    refused_by(
        |text| read_in("ascmearc", text),
        &[
            (drawn("").replace("1d3", "1d3-1"), "gives at least 1"),
            (drawn("stance = \"wildlife\""), "only a hostile"),
            (drawn("lead = \"kobold\""), "no `lead`"),
            (with(draw), "not both"),
        ],
    );
}

/// An npc speaks a dialogue of the campaign's, for a peaceful party; a quest's variant is one of a
/// quest of the campaign.
#[test]
fn an_entrys_npc_and_quest_variant_are_its_campaigns() {
    let variant = |variant: &str| {
        let of = "quest_variant = { quest = \"guild_wanted\", variant = ";
        with(&format!("when = {{ {of}\"{variant}\" }} }}"))
    };
    let road_folk = with("npc = \"road_folk\"");
    refused_by(
        |text| read_in("ascmearc", text),
        &[
            (with("npc = \"nobody\""), "no dialogue of npc"),
            (road_folk.clone(), "only a peaceful"),
            (variant("nobody"), "has no variant `nobody`"),
        ],
    );
    refused_by(
        |text| read_in("showcase", text),
        &[
            (road_folk, "no dialogue of npc"),
            (variant("wystan"), "no quest `guild_wanted` of the campaign"),
        ],
    );
}

#[test]
fn talk_past_is_only_for_a_hostile_group() {
    assert!(!read_entry(TABLE).talk_past, "unless flagged");
    assert!(read_entry(&with("talk_past = true")).talk_past);
    for stance in ["peaceful", "wildlife"] {
        let table = with(&format!("talk_past = true\nstance = \"{stance}\""))
            .replace("kobold\"", "hermit\"");
        refused_by(
            |text| read_in("showcase", text),
            &[(table, "only a hostile entry is talked past")],
        );
    }
}

#[test]
fn a_table_outside_every_campaign_is_refused() {
    let read = || {
        parse(
            [("data/encounters/loose.toml", TABLE)].into_iter(),
            &builtin(),
        )
    };
    let err = in_builtin(read).expect_err("loose");
    assert!(err.message.contains("belong to a campaign"), "{err}");
}
