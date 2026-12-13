//! The forge as data (#418, #1022): the room, its anvil and what it
//! offers (Temper names no outcome table), and what is refused.

use super::*;

fn content() -> Content {
    Content::builtin().expect("content")
}

#[test]
fn an_effect_offers_exactly_one_ability() {
    let content = content();
    let anvil = content.terrain_id("anvil").expect("anvil");
    let def = content.terrain(anvil).clone();
    let room = |offers: &str| {
        format!(
            "[[effect]]\nid = \"x\"\nname = \"x\"\nmark = \"x\"\nenter = \"X.\"\n\
             feature = \"anvil\"\noffers = {offers}\n"
        )
    };
    let parse = |text: &str| RoomEffects::parse("e.toml", text, |_| Some((anvil, &def)));
    let ok = parse(&room("{ temper = true }")).expect("one offer");
    assert_eq!(ok.defs()[0].offers, Some((Offer::Temper, None)));
    let both = parse(&room("{ pray = \"dead_altar\", temper = true }"));
    assert!(both.expect_err("two").to_string().contains("one thing"));
    let none = parse(&room("{ }"));
    assert!(
        none.expect_err("none")
            .to_string()
            .contains("names nothing")
    );
    let not = parse(&room("{ temper = false }"));
    assert!(not.expect_err("none").to_string().contains("names nothing"));
    assert!(parse(&room("{ temper = \"forge\" }")).is_err(), "a table");
}
