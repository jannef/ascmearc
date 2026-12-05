//! Scriptoria in generated levels (`room_loot.rs`): shelves at the
//! room's middle, two to four scrolls on its floor from the loot stream, and the rest of the
//! level the same as without them.

use super::*;
use crate::content::ContentFiles;
use crate::test_support::rig_level;

/// The built-in content with every room of a generated level special and scriptoria drawn
/// often; without their `loot` when `loot` is false.
fn content(loot: bool) -> Content {
    let mut files = ContentFiles::builtin();
    files.flatten_table("room_effects");
    files.edit_table("room_effects", |text| {
        let text = text.replace("chance = 12\n", "chance = 100\n");
        let text = text.replace(
            "weight = 5\nmin_cells = 9\nfeature",
            "weight = 100\nmin_cells = 9\nfeature",
        );
        if loot {
            text
        } else {
            text.replace("loot = { class = \"scrolls\", count = [2, 4] }\n", "")
        }
    });
    Content::load(&files).expect("fixture content")
}

/// How many items of item class `class` lie on `cells`.
fn count_in(level: &LevelTemplate, content: &Content, cells: &[Pos], class: &str) -> u32 {
    let class = content.item_class_id(class).expect("class");
    (cells.iter())
        .filter_map(|p| level.objects.get(p))
        .flatten()
        .filter(|s| content.object(s.object).class == class)
        .map(|s| s.count)
        .sum()
}

/// depths:2 with a scriptorium, and the same seed's level whose scriptoria lay no loot; and the
/// scriptoria.
fn with_and_without() -> (LevelTemplate, LevelTemplate, Vec<SpecialRoom>) {
    let (with, without) = (content(true), content(false));
    let effect = with.room_effects().id("scriptorium").expect("scriptorium");
    let (seed, level) = rig_level(&with, ("showcase", "depths:2"), None, |_, l| {
        l.rooms.iter().any(|r| r.effect == effect)
    });
    let plain = generate(&without, ("showcase", seed), "depths:2", None).expect("level");
    let rooms = (level.rooms.iter().filter(|r| r.effect == effect).cloned()).collect();
    (level, plain, rooms)
}

#[test]
fn a_scriptorium_stands_one_shelf() {
    let content = content(true);
    let shelves = content.terrain_id("shelves").expect("shelves");
    let (level, _, rooms) = with_and_without();
    for room in rooms {
        let feature = (room.cells().iter())
            .filter(|&&p| level.terrain.get(p) == Some(&shelves))
            .count();
        assert_eq!(feature, 1, "one shelf a room");
    }
}

#[test]
fn a_scriptorium_lays_two_to_four_scrolls() {
    let (with, without) = (content(true), content(false));
    let (level, plain, rooms) = with_and_without();
    for room in rooms {
        let cells = room.cells();
        let laid = count_in(&level, &with, &cells, "scrolls")
            - count_in(&plain, &without, &cells, "scrolls");
        assert!((2..=4).contains(&laid), "{laid} scrolls");
    }
}

#[test]
fn a_scriptoriums_scrolls_leave_the_map_and_its_creatures_as_they_were() {
    let (level, plain, _) = with_and_without();
    assert_eq!(level.terrain, plain.terrain, "the same map");
    assert_eq!(level.creatures, plain.creatures, "the same creatures");
}

/// depths:2 with a scriptorium and a hoard made of its cells, its seed, and the scriptorium.
fn hoard_and_scriptorium(content: &Content) -> (u64, LevelTemplate) {
    let (hoard, scriptorium) = (
        content.room_effects().id("hoard").expect("hoard"),
        content
            .room_effects()
            .id("scriptorium")
            .expect("scriptorium"),
    );
    let (seed, level) = rig_level(content, ("showcase", "depths:2"), None, |_, l| {
        l.rooms.iter().any(|r| r.effect == scriptorium)
    });
    let room = (level.rooms.iter())
        .find(|r| r.effect == scriptorium)
        .expect("room");
    let mut base = level.clone();
    base.rooms.push(SpecialRoom::blob(hoard, room.cells()));
    (seed, base)
}

/// Once a den's hoard, a tempting hoard, and a room's own loot each started the swarm stream
/// afresh, so on one level they drew the same sequence; now each goes on from where the one
/// before left the level's loot stream: a hoard's fill moves it on, and the room's loot moves it
/// on again from there.
#[test]
fn a_hoard_and_a_scriptorium_go_on_drawing_from_one_loot_stream() {
    let content = content(true);
    let pal = Palette::resolve(&content).expect("palette");
    let visit = Visit::default();
    let (seed, base) = hoard_and_scriptorium(&content);
    let fresh = Loot::new(seed, &base.id, &visit).rng;
    let mut on = base.clone();
    let mut loot = Loot::new(seed, &on.id, &visit);
    hoard::fill(&mut on, &content, (pal, 3), (&visit, &mut loot));
    let after_hoard = loot.rng.clone();
    assert_ne!(after_hoard, fresh, "the hoard drew from the stream");
    room_loot::fill(&mut on, &content, pal, &mut loot);
    assert_ne!(
        loot.rng, after_hoard,
        "the scrolls drew on from the hoard's place"
    );
}

#[test]
fn a_hoard_and_a_scriptorium_lay_the_same_loot_from_the_same_seed() {
    let content = content(true);
    let pal = Palette::resolve(&content).expect("palette");
    let visit = Visit::default();
    let (seed, base) = hoard_and_scriptorium(&content);
    let lay = || {
        let mut t = base.clone();
        let mut loot = Loot::new(seed, &t.id, &visit);
        hoard::fill(&mut t, &content, (pal, 3), (&visit, &mut loot));
        room_loot::fill(&mut t, &content, pal, &mut loot);
        t.objects
    };
    assert_eq!(lay(), lay());
}
