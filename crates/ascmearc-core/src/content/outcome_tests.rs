//! Outcome tables as data (`data/outcomes/`): what parses, and what is refused (a `lean`, which
//! went with the old altar's lean, among it).

use super::*;
use crate::content::{Content, Offer};

fn content() -> Content {
    Content::builtin().expect("content")
}

fn parse(text: &str) -> Result<OutcomeTables, ContentError> {
    let content = content();
    OutcomeTables::parse(std::iter::once(("data/outcomes/test.toml", text)), &content)
}

const HEAD: &str = "seconds = 60\nkinds = { boon = 35, nothing = 30, bane = 35 }\n\
                    spent = \"spent_altar\"\n";

const ONE_EACH: &str = "[[outcome]]\nkind = \"boon\"\ntier = \"minor\"\nid = \"a\"\nweight = 1\n\
                        message = \"A.\"\n\
                        [[outcome]]\nkind = \"nothing\"\ntier = \"minor\"\nid = \"b\"\nweight = 1\n\
                        message = \"B.\"\n\
                        [[outcome]]\nkind = \"bane\"\ntier = \"minor\"\nid = \"c\"\nweight = 1\n\
                        message = \"C.\"\n";

#[test]
fn every_outcome_of_the_old_altars_table_has_a_line() {
    let content = content();
    let table = content
        .outcomes()
        .get("dead_altar")
        .expect("the altar's table");
    assert!(table.outcomes.iter().all(|o| !o.messages.is_empty()));
}

#[test]
fn a_room_offers_pray_beside_its_feature_and_nothing_once_spent() {
    let content = content();
    let altar = content.terrain_id("altar").expect("altar");
    let spent = content.terrain_id("spent_altar").expect("spent");
    let (offer, table) = content.offer_at(altar).expect("the altar offers");
    assert_eq!((offer, table.id.as_str()), (Offer::Pray, "dead_altar"));
    assert!(content.offer_at(spent).is_none());
    let room = content.room_effects().id("altar").expect("the altar room");
    let def = content.room_effect(room);
    assert_eq!(def.feature, Some(altar));
    assert!(def.side_light(crate::alignment::Alignment::Good).is_some());
    assert!(
        def.side_light(crate::alignment::Alignment::Neutral)
            .is_none()
    );
    assert!(!def.can_pervade());
}

#[test]
fn a_small_table_parses_and_its_fields_default() {
    let tables = parse(&format!("{HEAD}{ONE_EACH}")).expect("valid");
    let table = tables.get("test").expect("named by its file");
    assert_eq!(table.exhaust, 50, "the owner's default");
    assert_eq!(table.outcomes.len(), 3);
    assert_eq!(table.outcomes[0].effect, OutcomeEffect::default());
}

#[test]
fn bad_tables_are_refused() {
    let cases = [
        ("seconds = 60\nkinds = { }\nexhaust = 0\n", "not all 0"),
        (
            "seconds = 60\nkinds = { boon = 10, bane = 5 }\nlean = 6\nexhaust = 0\n",
            "lean",
        ),
        ("seconds = 60\nkinds = { boon = 1 }\n", "needs `spent`"),
        (
            "seconds = 60\nkinds = { boon = 1 }\nexhaust = 0\n",
            "no outcome",
        ),
        // A draw sums the weights in a `u32` (#1594).
        (
            "seconds = 60\nkinds = { boon = 4294967295, bane = 1 }\nexhaust = 0\n",
            "add up to more",
        ),
    ];
    for (text, why) in cases {
        let e = parse(text).expect_err(text).to_string();
        assert!(e.contains(why), "{text}: {e}");
    }
}

#[test]
fn bad_outcomes_are_refused() {
    let outcome = |extra: &str| {
        format!(
            "seconds = 60\nkinds = {{ boon = 1 }}\nexhaust = 0\n[[outcome]]\nkind = \"boon\"\n\
             tier = \"minor\"\nid = \"x\"\nweight = 1\n{extra}"
        )
    };
    let cases = [
        ("", "message"),
        (
            "message = \"A.\"\neffect = { status = { id = \"nonesuch\" } }\n",
            "unknown status",
        ),
        (
            "message = \"A.\"\neffect = { status = { id = \"inspired\", degrees = 0 } }\n",
            "degrees",
        ),
        (
            "message = \"A.\"\neffect = { heal = \"1d2-2\" }\n",
            "below 0",
        ),
        (
            "message = \"A.\"\neffect = { lose_coins = 120 }\n",
            "percents",
        ),
        (
            "message = \"A.\"\neffect = { becomes = \"nonesuch\" }\n",
            "unknown terrain",
        ),
        (
            "message = \"A.\"\neffect = { objects = [{ object = \"nonesuch\", count = \"1\" }] }\n",
            "unknown object",
        ),
        (
            "message = \"A.\"\neffect = { wish = true }\n",
            "unknown field",
        ),
        (
            "message = \"A.\"\neffect = { objects = [{ object = \"dagger\", count = \"1\", \
             weight = 0 }] }\n",
            "not all 0",
        ),
        (
            "message = \"A.\"\neffect = { objects = [{ object = \"dagger\", count = \"1\", \
             weight = 4294967295 }, { object = \"dagger\", count = \"1\" }] }\n",
            "add up to more",
        ),
    ];
    for (extra, why) in cases {
        let text = outcome(extra);
        let e = parse(&text).expect_err(&text).to_string();
        assert!(e.contains(why), "{extra}: {e}");
    }
}
