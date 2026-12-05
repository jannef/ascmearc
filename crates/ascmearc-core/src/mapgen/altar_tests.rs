//! Altars in generated levels (`special.rs`): one altar a room at the free floor nearest its
//! middle, never beside a door, the room still whole; its record's kind and faith drawn by the
//! level's altar weights (every faith alike by default, #2808), shown by its faith's light, and
//! a dungeon's `altar_faith` alone in its kind.

use super::*;
use crate::alignment::Alignment;
use crate::content::{ContentFiles, SpecialRoom};
use crate::test_support::{CONTENT, rig_level, rigged_stream};

/// The built-in content with every room of a generated level special and altars drawn often.
fn content() -> Content {
    let mut files = ContentFiles::builtin();
    files.flatten_table("room_effects");
    files.edit_table("room_effects", |text| {
        let text = text.replace("chance = 12\n", "chance = 100\n");
        text.replace(
            "weight = 8\nmin_cells = 9\nfeature",
            "weight = 100\nmin_cells = 9\nfeature",
        )
    });
    Content::load(&files).expect("fixture content")
}

/// depths:2 of the fixture, from the first seed that makes an altar room.
fn with_an_altar_room(content: &Content) -> (LevelTemplate, Vec<SpecialRoom>) {
    let effect = content.room_effects().id("altar").expect("altar room");
    let (_, level) = rig_level(content, ("showcase", "depths:2"), None, |_, l| {
        l.rooms.iter().any(|r| r.effect == effect)
    });
    let rooms = (level.rooms.iter().filter(|r| r.effect == effect).cloned()).collect();
    (level, rooms)
}

/// The altar cells of `room`.
fn altars_in(content: &Content, level: &LevelTemplate, room: &SpecialRoom) -> Vec<Pos> {
    let altar = content.terrain_id("altar").expect("altar");
    (room.cells().into_iter())
        .filter(|&p| level.terrain.get(p) == Some(&altar))
        .collect()
}

#[test]
fn an_altar_room_stands_one_altar_never_beside_a_door() {
    let content = content();
    let (level, rooms) = with_an_altar_room(&content);
    for room in rooms {
        let at = altars_in(&content, &level, &room);
        assert_eq!(at.len(), 1, "one altar a room");
        for d in Dir::ALL {
            let t = level.terrain.get(at[0].step(d)).copied().expect("inside");
            assert!(!content.terrain(t).is_door(), "no door beside it");
        }
    }
}

#[test]
fn an_altar_rooms_altar_is_a_faiths_lit_by_its_glow_and_the_room_has_no_side() {
    let content = content();
    let (level, rooms) = with_an_altar_room(&content);
    for room in rooms {
        // The side is the altar's record's, not the room's; a faith's, never a home.
        assert_eq!(room.side, None);
        let at = altars_in(&content, &level, &room)[0];
        let record = level.altars.get(&at).copied().expect("a record");
        assert!(record.faith.is_some() && !record.home);
        assert_eq!(level.lights.get(&at).copied(), content.altar_glow(&record));
    }
}

/// The altar table of depths:2's plan.
fn depths_table(content: &Content) -> Vec<(Altar, u32)> {
    let plan = content
        .dungeon("depths")
        .and_then(|d| d.plan(2))
        .expect("plan");
    content.altar_table(&plan.altars, plan.altar_faith)
}

#[test]
fn a_generated_altar_is_the_table_entry_its_draw_falls_in() {
    let content = content();
    let plan = content
        .dungeon("depths")
        .and_then(|d| d.plan(2))
        .expect("plan");
    let pal = Palette::resolve(&content).expect("palette");
    let odds = RoomOdds::shared(content.room_effects());
    let mut canvas = Canvas::new(&content, pal, (&odds, None), Vec::new(), (10, 10));
    canvas.altar_odds = (plan.altars, plan.altar_faith);
    let table = depths_table(&content);
    let total = crate::content::table_total(&table);
    let mut lo = 0;
    for &(altar, weight) in &table {
        for at in [lo, lo + weight - 1] {
            let mut rng = rigged_stream("altar_tests", |r| r.below(total) == at);
            assert_eq!(
                special::roll_altar(&canvas, &mut rng),
                altar,
                "{at} of {total}"
            );
        }
        lo += weight;
    }
}

#[test]
fn the_depths_altars_are_five_hallowed_to_six_unhallowed_to_two_crude_and_no_old() {
    use crate::content::AltarKindId as K;
    let content = content();
    let table = depths_table(&content);
    let total = crate::content::table_total(&table);
    let of = |kind: K| -> u32 {
        (table.iter().filter(|(a, _)| a.kind() == kind))
            .map(|(_, w)| w)
            .sum()
    };
    assert_eq!(of(K::Old), 0);
    assert_eq!(13 * of(K::Good), 5 * total);
    assert_eq!(13 * of(K::Evil), 6 * total);
    assert_eq!(13 * of(K::Crude), 2 * total);
}

/// A dungeon level's own weights draw only the sides they give, and its `altar_faith` names the
/// altars of its church's side: Fennmynster's upper floors hallowed and the Mynster's, the
/// drowned ones unhallowed and the Dark's (its minster generator's altar and its altar rooms).
/// The vaults that bring an altar of their own church are left out: a random one may fall on any
/// floor.
#[test]
fn a_dungeons_weights_and_church_give_its_altar_table() {
    let content = &*CONTENT;
    let faith = |id: &str| content.faiths().id(id);
    for (depth, side, church) in [
        (2, Alignment::Good, "mynster"),
        (6, Alignment::Evil, "dark"),
    ] {
        let plan = content
            .dungeon("fennmynster")
            .and_then(|d| d.plan(depth))
            .expect("plan");
        let table = content.altar_table(&plan.altars, plan.altar_faith);
        assert!(!table.is_empty());
        for (altar, _) in table {
            assert_eq!(
                (altar.side, altar.faith),
                (side, faith(church)),
                "fennmynster:{depth}"
            );
        }
    }
}

/// The vaults that bring an altar of their own church are left out: a random one may fall on any
/// floor.
fn without_altar_vaults() -> Content {
    let mut files = ContentFiles::builtin();
    for vault in [
        "conventicle",
        "dark_chapel",
        "reliquary",
        "ruined_chapel",
        "shrine",
        "stone_circle",
    ] {
        files.remove(&format!("vaults/{vault}.toml"));
    }
    Content::load(&files).expect("content without the altar vaults")
}

/// Fennmynster's upper floors' altars hallowed and the Mynster's, the drowned ones' unhallowed
/// and the Dark's: its minster generator's altar and its altar rooms both draw from its table.
#[test]
fn fennmynsters_floors_stand_altars_of_their_church() {
    let content = without_altar_vaults();
    let faith = |id: &str| content.faiths().id(id);
    for (depth, side, church) in [
        (2, Alignment::Good, "mynster"),
        (6, Alignment::Evil, "dark"),
    ] {
        let id = format!("fennmynster:{depth}");
        let (_, level) = rig_level(&content, ("ascmearc", &id), None, |_, l| {
            !l.altars.is_empty()
        });
        for altar in level.altars.values() {
            assert_eq!((altar.side, altar.faith), (side, faith(church)), "{id}");
        }
    }
}

#[test]
fn cealdhlaws_altars_are_old_only() {
    let plan = (CONTENT.dungeon("cealdhlaw").and_then(|d| d.plan(3))).expect("plan");
    assert_eq!(
        CONTENT.altar_table(&plan.altars, plan.altar_faith),
        vec![(Altar::of(Alignment::Neutral), 1)]
    );
}

/// Every faith's altar is in the table a dungeon draws by default, of its own side (#2808).
#[test]
fn the_default_table_holds_an_altar_of_every_faith_of_its_side() {
    let content = content();
    let table = content.altar_table(&content.altars().weights, None);
    let living = || {
        table
            .iter()
            .filter(|(a, _)| a.kind() != crate::content::AltarKindId::Old)
    };
    for (altar, weight) in living() {
        assert!(*weight > 0);
        let faith = altar.faith.expect("every free altar is a faith's");
        assert_eq!(
            altar.side,
            content.faith(faith).side.unwrap_or(Alignment::Neutral)
        );
    }
    let faiths: std::collections::BTreeSet<_> = living().filter_map(|(a, _)| a.faith).collect();
    assert_eq!(faiths.len(), content.faiths().list().count());
}
