//! A special room's `loot` (a scriptorium's) and `offers`: parsed and checked, and refused when
//! they name nothing.

use super::{Content, ContentFiles, Offer, RoomEffectId, RoomEffects};

fn parse(extra: &str) -> Result<RoomEffects, String> {
    let text =
        format!("[[effect]]\nid = \"x\"\nname = \"x\"\nmark = \"x\"\nenter = \"In.\"\n{extra}\n");
    super::table::tests::in_builtin(|| RoomEffects::parse("e.toml", &text)).map_err(|e| e.message)
}

#[test]
fn loot_is_checked_and_resolved() {
    let effects = parse("loot = { class = \"scrolls\", count = [2, 4] }").expect("valid");
    let loot = effects.get(RoomEffectId(0)).loot.expect("loot");
    let scrolls = crate::test_support::builtin().item_class_id("scrolls");
    assert_eq!((Some(loot.class), loot.count), (scrolls, [2, 4]));
    let e = parse("loot = { class = \"scrolls\", count = [3, 2] }").unwrap_err();
    assert!(e.contains("loot.count"), "{e}");
    // A name that is no class is refused once the content loads.
    let mut files = ContentFiles::builtin();
    files.flatten_table("room_effects");
    files.edit_table("room_effects", |t| {
        t.replace("class = \"scrolls\"", "class = \"tomes\"")
    });
    let e = Content::load(&files).unwrap_err();
    assert!(
        e.message.contains("unknown item class `tomes`"),
        "{}",
        e.message
    );
}

#[test]
fn an_effect_offers_exactly_one_ability() {
    let offers = |offers: &str| parse(&format!("feature = \"altar\"\noffers = {offers}"));
    let ok = offers("{ pray = \"dead_altar\" }").expect("one offer");
    let one = Some((Offer::Pray, "dead_altar".to_string()));
    assert_eq!(ok.get(RoomEffectId(0)).offers, one);
    for (written, why) in [
        (
            "{ pray = \"dead_altar\", drink = \"spring\" }",
            "names one thing",
        ),
        ("{ }", "names nothing"),
    ] {
        let e = offers(written).unwrap_err();
        assert!(e.contains(why), "{written}: {e}");
    }
}
