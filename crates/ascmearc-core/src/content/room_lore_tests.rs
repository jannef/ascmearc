//! A special room's `loot` (a scriptorium's): parsed and checked, resolved once the objects are
//! known, and refused when it names nothing.

use super::{Content, ContentFiles, ItemClassId, RoomEffectId, RoomEffects};

fn parse(extra: &str) -> Result<RoomEffects, String> {
    let text =
        format!("[[effect]]\nid = \"x\"\nname = \"x\"\nmark = \"x\"\nenter = \"In.\"\n{extra}\n");
    RoomEffects::parse("e.toml", &text, |_| None).map_err(|e| e.message)
}

#[test]
fn loot_is_checked_and_resolved() {
    let mut effects = parse("loot = { class = \"scrolls\", count = [2, 4] }").expect("valid");
    assert_eq!(effects.get(RoomEffectId(0)).loot, None, "until resolved");
    (effects.resolve_loot(|n| (n == "scrolls").then_some(ItemClassId(7)))).expect("resolves");
    let loot = effects.get(RoomEffectId(0)).loot.expect("loot");
    assert_eq!((loot.class, loot.count), (ItemClassId(7), [2, 4]));
    let e = parse("loot = { class = \"c\", count = [3, 2] }").unwrap_err();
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
