//! Altars in generated levels (`special.rs`): one altar a room at the free floor nearest its
//! middle, never beside a door, the room still whole; its record's kind and faith drawn by the
//! level's altar weights (every faith alike by default, #2808), shown by its faith's light, and
//! a dungeon's `altar_faith` alone in its kind.

use super::*;
use crate::alignment::Alignment;
use crate::content::ContentFiles;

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

#[test]
fn altars_stand_inside_their_rooms_with_their_faiths_lights() {
    let content = content();
    let altar = content.terrain_id("altar").expect("altar");
    let effect = content.room_effects().id("altar").expect("altar room");
    let mut kinds = [0u32; 4];
    for seed in 0..160 {
        let level = generate(&content, ("showcase", seed), "depths:2", None).expect("level");
        for room in level.rooms.iter().filter(|r| r.effect == effect) {
            let cells = room.cells();
            let feature: Vec<Pos> = (cells.iter().copied())
                .filter(|&p| level.terrain.get(p) == Some(&altar))
                .collect();
            assert_eq!(feature.len(), 1, "seed {seed}: one altar a room");
            let at = feature[0];
            for d in Dir::ALL {
                let t = level.terrain.get(at.step(d)).copied().expect("inside");
                assert!(
                    !content.terrain(t).is_door(),
                    "seed {seed}: no door beside it"
                );
            }
            // The side is the altar's record's, not the room's; a faith's, never a home.
            assert_eq!(room.side, None, "seed {seed}");
            let record = level.altars.get(&at).copied().expect("a record");
            assert!(record.faith.is_some() && !record.home, "seed {seed}");
            kinds[record.kind() as usize] += 1;
            assert_eq!(
                level.lights.get(&at).copied(),
                content.altar_glow(&record),
                "seed {seed}"
            );
        }
        assert!(connect::validate(&level, &content).is_ok(), "seed {seed}");
    }
    let total: u32 = kinds.iter().sum();
    assert!(total >= 60, "{kinds:?}");
    // Five hallowed to six unhallowed to two crude, no old.
    let share = |n: u32| n * 100 / total;
    use crate::content::AltarKindId as K;
    assert_eq!(kinds[K::Old as usize], 0, "{kinds:?}");
    assert!(
        share(kinds[K::Good as usize]).abs_diff(38) <= 12,
        "{kinds:?}"
    );
    assert!(
        share(kinds[K::Evil as usize]).abs_diff(46) <= 12,
        "{kinds:?}"
    );
    assert!(
        share(kinds[K::Crude as usize]).abs_diff(15) <= 10,
        "{kinds:?}"
    );
}

/// A dungeon level's own weights draw only the sides they give, and its `altar_faith` names the
/// altars of its church's side: Fennmynster's upper floors hallowed and the Mynster's, the
/// drowned ones unhallowed and the Dark's (its minster generator's altar and its altar rooms).
/// The vaults that bring an altar of their own church are left out: a random one may fall on any
/// floor.
#[test]
fn a_dungeons_weights_and_church_name_its_altars() {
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
    let content = Content::load(&files).expect("content without the altar vaults");
    let faith = |id: &str| content.faiths().id(id);
    let mut seen = [0u32; 2];
    for seed in 0..40 {
        for (depth, side, church) in [
            (2, Alignment::Good, "mynster"),
            (6, Alignment::Evil, "dark"),
        ] {
            let id = format!("fennmynster:{depth}");
            let level = generate(&content, ("ascmearc", seed), &id, None).expect("level");
            for altar in level.altars.values() {
                assert_eq!(altar.side, side, "seed {seed}, {id}");
                assert_eq!(altar.faith, faith(church), "seed {seed}, {id}");
                seen[usize::from(depth > 4)] += 1;
            }
        }
    }
    assert!(seen.iter().all(|&n| n > 0), "{seen:?}");
    // Cealdhlāw's are old altars only.
    let plan = content
        .dungeon("cealdhlaw")
        .and_then(|d| d.plan(3))
        .expect("plan");
    assert_eq!(
        content.altar_table(&plan.altars, plan.altar_faith),
        vec![(Altar::of(Alignment::Neutral), 1)]
    );
}

/// Every generated altar anywhere a dungeon draws by default belongs to a faith, and over the
/// seeds every one of the thirteen faiths has some, of its own kind (#2808).
#[test]
fn generated_altars_belong_to_every_faith() {
    let content = content();
    let mut seen = std::collections::BTreeSet::new();
    for seed in 0..400 {
        let level = generate(&content, ("showcase", seed), "depths:2", None).expect("level");
        for altar in level.altars.values() {
            let faith = altar.faith.expect("every free altar is a faith's");
            let side = content.faith(faith).side.unwrap_or(Alignment::Neutral);
            assert_eq!(altar.side, side, "seed {seed}");
            seen.insert(faith);
        }
        if seen.len() == content.faiths().list().count() {
            return;
        }
    }
    panic!("only {} faiths seen", seen.len());
}
