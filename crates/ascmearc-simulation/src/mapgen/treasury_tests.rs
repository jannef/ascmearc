//! Treasure rooms in generated levels (`treasury.rs`): every door of a rooms level's treasure
//! room secret; a cave's a box in the rock with one secret door; chests, gold, and gems as the
//! dice say, from their own stream. Each is checked on the first seed whose level has one.

use super::*;
use crate::content::ContentFiles;
use crate::test_support::{CONTENT, rig_level};

/// The built-in content with every generated level's one special room drawn, a treasure room
/// most often; without its `treasure` when `treasure` is false.
fn content(treasure: bool) -> Content {
    let mut files = ContentFiles::builtin();
    files.flatten_table("room_effects");
    files.edit_table("room_effects", |text| {
        let text = text.replace("chance = 33\n", "chance = 100\n");
        let text = text.replace(
            "weight = 3\nmin_cells = 9\nsecret_doors",
            "weight = 100\nmin_cells = 9\nsecret_doors",
        );
        if treasure {
            text
        } else {
            let start = text.find("treasure = {").expect("treasure");
            let end = start + text[start..].find('\n').expect("line");
            format!("{}{}", &text[..start], &text[end + 1..])
        }
    });
    Content::load(&files).expect("fixture content")
}

/// The cells of `room`'s rim.
fn rim(room: &SpecialRoom) -> Vec<Pos> {
    (room.cells().into_iter())
        .filter(|p| {
            p.x == room.min.x || p.x == room.max.x || p.y == room.min.y || p.y == room.max.y
        })
        .collect()
}

/// How many of object `object` lie on `cells`.
fn count_in(level: &LevelTemplate, cells: &[Pos], object: ObjectId) -> u32 {
    (cells.iter())
        .filter_map(|p| level.objects.get(p))
        .flatten()
        .filter(|s| s.object == object)
        .map(|s| s.count)
        .sum()
}

/// The cells of `map` outside `room`.
fn outside<T>(map: &BTreeMap<Pos, T>, room: &SpecialRoom) -> Vec<Pos> {
    map.keys().copied().filter(|p| !room.contains(*p)).collect()
}

/// Level `id` of `content` from the first seed (from 0) that makes a room of `effect` and
/// shows `premise`, with that room. Generation leaves the level valid (`connect::validate`).
fn with_room(
    content: &Content,
    (id, effect): (&str, &str),
    mut premise: impl FnMut(u64, &SpecialRoom) -> bool,
) -> (u64, LevelTemplate, SpecialRoom) {
    let effect = content.room_effects().id(effect).expect(effect);
    let room = |l: &LevelTemplate| l.rooms.iter().find(|r| r.effect == effect).cloned();
    let (seed, level) = rig_level(content, ("showcase", id), None, |seed, l| {
        room(l).is_some_and(|r| premise(seed, &r))
    });
    let room = room(&level).expect("the room");
    (seed, level, room)
}

/// [`with_room`] for any treasure room.
fn treasure_room(content: &Content, id: &str) -> (LevelTemplate, SpecialRoom) {
    let (_, level, room) = with_room(content, (id, "treasury"), |_, _| true);
    (level, room)
}

#[test]
fn a_rooms_levels_treasure_room_has_a_secret_way_in_and_no_other() {
    let content = content(true);
    let (level, room) = treasure_room(&content, "depths:2");
    let secrets = (rim(&room).into_iter()).filter(|p| level.secrets.contains_key(p));
    assert!(secrets.count() >= 1, "a way in");
    for p in rim(&room) {
        let def = content.terrain(level.terrain[p]);
        assert!(!def.walkable && !def.is_door(), "{p} on the rim is open");
    }
}

#[test]
fn a_rooms_levels_treasure_room_holds_no_stairs_and_no_one_but_a_mimic() {
    let content = content(true);
    let (level, room) = treasure_room(&content, "depths:2");
    assert!(
        !level.stairs.iter().any(|s| room.contains(s.pos)),
        "no stairs"
    );
    // A treasure room's chest may be a mimic (the band's chance, design §5.3).
    let someone =
        (level.creatures.iter()).any(|c| room.contains(c.pos) && !content.is_mimic(c.creature));
    assert!(!someone, "no one inside");
}

#[test]
fn a_cave_s_treasure_room_is_a_box_with_one_secret_door() {
    let content = content(true);
    let (level, room) = treasure_room(&content, "depths:3");
    let rim = rim(&room);
    let secrets: Vec<_> = (rim.iter())
        .filter(|p| level.secrets.contains_key(p))
        .collect();
    assert_eq!(secrets.len(), 1, "one secret door");
    for p in rim.iter().filter(|p| !level.secrets.contains_key(p)) {
        let walkable = content.terrain(level.terrain[*p]).walkable;
        assert!(!walkable, "{p} on the rim is walled");
    }
}

#[test]
fn a_cave_s_treasure_room_is_floor_and_chests_inside() {
    let content = content(true);
    let floor = content.terrain_id("floor").expect("floor");
    let (level, room) = treasure_room(&content, "depths:3");
    let rim = rim(&room);
    for p in room.cells().into_iter().filter(|p| !rim.contains(p)) {
        let t = level.terrain[p];
        assert!(
            t == floor || content.terrain(t).is_shut_chest(),
            "{p} inside is floor or a chest"
        );
    }
}

/// depths:2 with a treasure room (whose treasure stream rolls `chests` chests, when given) and
/// the same seed's level without treasure, with the room.
fn with_and_without(chests: Option<i32>) -> (LevelTemplate, LevelTemplate, SpecialRoom) {
    let (with, without) = (content(true), content(false));
    let effect = with.room_effects().id("treasury").expect("treasury");
    let dice = with.room_effect(effect).treasure.expect("treasure").chests;
    let (seed, level, room) = with_room(&with, ("depths:2", "treasury"), |seed, _| {
        chests.is_none_or(|n| dice.roll(&mut Rng::treasure(seed, "depths:2")) == n)
    });
    let plain = generate(&without, ("showcase", seed), "depths:2", None).expect("level");
    (level, plain, room)
}

#[test]
fn a_treasure_room_leaves_the_chests_and_objects_outside_it_as_they_were() {
    let (level, plain, room) = with_and_without(None);
    assert_eq!(outside(&level.chests, &room), outside(&plain.chests, &room));
    assert_eq!(
        outside(&level.objects, &room),
        outside(&plain.objects, &room)
    );
}

/// The chests `level` has in `room` and `plain` not (a mimic counts as the chest it stands in
/// for, design §5.3).
fn chests_laid(
    content: &Content,
    (level, plain): (&LevelTemplate, &LevelTemplate),
    room: &SpecialRoom,
) -> usize {
    let cells = room.cells();
    let mimics = (level.creatures.iter())
        .filter(|c| room.contains(c.pos) && content.is_mimic(c.creature))
        .count();
    let chests = |l: &LevelTemplate| cells.iter().filter(|p| l.chests.contains_key(p)).count();
    chests(level) + mimics - chests(plain)
}

#[test]
fn a_treasure_room_holds_as_many_chests_as_its_dice_roll() {
    let content = content(true);
    for n in [1, 2] {
        let (level, plain, room) = with_and_without(Some(n));
        let laid = chests_laid(&content, (&level, &plain), &room);
        assert_eq!(laid, n as usize, "{n} rolled");
    }
}

#[test]
fn a_treasure_rooms_gold_and_gems_are_within_their_dice() {
    let content = content(true);
    let gold = content.object_id("gold_coin").expect("gold");
    let gems = content.gems().object;
    let (level, plain, room) = with_and_without(None);
    let cells = room.cells();
    let coins = count_in(&level, &cells, gold) - count_in(&plain, &cells, gold);
    assert!((12..=180).contains(&coins), "{coins} gold");
    let stones = count_in(&level, &cells, gems) - count_in(&plain, &cells, gems);
    assert!((1..=3).contains(&stones), "{stones} gems");
}

/// The built-in content with every generated level's one special room drawn, a greater treasure
/// room most often.
fn great() -> Content {
    let mut files = ContentFiles::builtin();
    files.flatten_table("room_effects");
    files.edit_table("room_effects", |text| {
        text.replace("chance = 33\n", "chance = 100\n").replace(
            "weight = 1\nmin_cells = 9\nsealed",
            "weight = 100\nmin_cells = 9\nsealed",
        )
    });
    Content::load(&files).expect("fixture content")
}

/// The cells reached from `level`'s up staircase, as `connect::validate` reaches them.
fn reached(level: &LevelTemplate, content: &Content) -> Grid<bool> {
    level
        .ways(content)
        .reached(level.player_start.expect("a start"))
}

/// A greater treasure room of `id`, with its level.
fn great_room(content: &Content, id: &str) -> (LevelTemplate, SpecialRoom) {
    let (_, level, room) = with_room(content, (id, "great_treasury"), |_, _| true);
    (level, room)
}

/// Checks a greater treasure room: no door or way in on its rim, its breach a stone wall beside a
/// cell reached from the up staircase, nothing inside reached until the breach is broken, and
/// all of it once it is.
fn walled_up(content: &Content, level: &LevelTemplate, room: &SpecialRoom) {
    let wall = content.terrain_id("wall").expect("wall");
    let floor = content.terrain_id("floor").expect("floor");
    let breach = room.breach.expect("a breach");
    let rim = rim(room);
    assert!(rim.contains(&breach), "the breach on the rim");
    assert_eq!(level.terrain[breach], wall, "the breach is wall");
    for p in &rim {
        let def = content.terrain(level.terrain[*p]);
        assert!(!def.walkable && !def.is_door(), "{p} open");
        assert!(!level.secrets.contains_key(p), "{p} secret");
    }
    let reached = reached(level, content);
    for p in room.cells() {
        assert!(!reached[p], "{p} reached without digging");
    }
    let beside = [Dir::N, Dir::E, Dir::S, Dir::W].map(|d| breach.step(d));
    assert!(
        beside.iter().any(|&p| !room.contains(p) && reached[p]),
        "the breach beside a reached cell"
    );
    let mut dug = level.clone();
    dug.terrain.set(breach, floor);
    let reached = self::reached(&dug, content);
    for p in room.cells().into_iter().filter(|p| !rim.contains(p)) {
        let def = content.terrain(level.terrain[p]);
        assert!(reached[p] || !def.walkable, "{p} reached once dug");
    }
}

/// Checks that a greater treasure room holds no stairs, no creature but a mimic in a chest's
/// place, and no trap but a chest's.
fn empty_of_all_but_treasure(content: &Content, level: &LevelTemplate, room: &SpecialRoom) {
    assert!(!level.stairs.iter().any(|s| room.contains(s.pos)));
    let creature =
        (level.creatures.iter()).any(|c| room.contains(c.pos) && !content.is_mimic(c.creature));
    assert!(!creature, "no creature but a mimic inside");
    let trap = (level.traps.keys()).any(|p| room.contains(*p) && !level.chests.contains_key(p));
    assert!(!trap, "no trap but a chest's");
}

#[test]
fn a_rooms_level_s_greater_treasure_room_is_walled_up_with_its_breach() {
    let content = great();
    let (level, room) = great_room(&content, "depths:2");
    walled_up(&content, &level, &room);
}

#[test]
fn a_cave_s_greater_treasure_room_is_walled_up_with_its_breach() {
    let content = great();
    let (level, room) = great_room(&content, "depths:3");
    walled_up(&content, &level, &room);
}

#[test]
fn a_greater_treasure_room_holds_nothing_but_its_treasure() {
    let content = great();
    for id in ["depths:2", "depths:3"] {
        let (level, room) = great_room(&content, id);
        empty_of_all_but_treasure(&content, &level, &room);
    }
}

#[test]
fn a_greater_treasure_room_holds_more() {
    let content = great();
    let gold = content.object_id("gold_coin").expect("gold");
    let gems = content.gems().object;
    let (level, room) = great_room(&content, "depths:2");
    let cells = room.cells();
    let chests = (cells.iter())
        .filter(|p| level.chests.contains_key(p))
        .count();
    // Two to four drawn; a cramped room fits fewer (no chest beside a door, on the floor's
    // loot, or cut off from the rest: `treasury::fill`).
    assert!((1..=4).contains(&chests), "{chests} chests");
    let coins = count_in(&level, &cells, gold);
    assert!((80..=1200).contains(&coins), "{coins} gold");
    let stones = count_in(&level, &cells, gems);
    assert!((2..=6).contains(&stones), "{stones} gems");
}

#[test]
fn validate_refuses_a_sealed_room_without_a_breach() {
    let content = great();
    let (level, room) = great_room(&content, "depths:2");
    let i = level.rooms.iter().position(|r| *r == room).expect("room");
    let mut none = level.clone();
    none.rooms[i].breach = None;
    assert_eq!(
        connect::validate(&none, &content),
        Err(connect::Invalid::NoBreach(room.min))
    );
}

#[test]
fn validate_refuses_a_sealed_room_whose_breach_touches_none_of_its_floor() {
    let content = great();
    let (level, room) = great_room(&content, "depths:2");
    let i = level.rooms.iter().position(|r| *r == room).expect("room");
    // A corner of the ring touches no floor of the room.
    let mut corner = level.clone();
    corner.rooms[i].breach = Some(room.min);
    assert_eq!(
        connect::validate(&corner, &content),
        Err(connect::Invalid::BadBreach(room.min))
    );
}

#[test]
fn a_box_is_stamped_only_in_rock_beside_a_reached_cell() {
    let content = great();
    let pal = Palette::resolve(&content).expect("palette");
    let odds = content
        .dungeon("depths")
        .and_then(|d| d.room_odds(1))
        .expect("odds");
    let effect = content
        .room_effects()
        .id("great_treasury")
        .expect("greater");
    // A canvas of all rock (all floor with `open`), a corridor along row 10, and the up staircase
    // at `up`, if any: whether a box is stamped.
    let stamps = |open: bool, corridor: bool, up: Option<Pos>| {
        let mut canvas = Canvas::new(&content, pal, (odds, None), Vec::new(), (30, 20));
        let cells: Vec<Pos> = canvas.cells().collect();
        for p in cells {
            let along = corridor && p.y == 10 && (2..28).contains(&p.x);
            if open || along || Some(p) == up {
                canvas.set(p, pal.floor);
            }
        }
        canvas.up = up;
        treasury::stamp(&mut canvas, &mut Rng::stream(0, "treasury_tests"), effect)
    };
    assert!(
        !stamps(false, false, None),
        "all rock and no stairs: nothing reached"
    );
    assert!(stamps(false, true, Some(Pos::new(2, 10))));
    assert!(
        !stamps(false, true, Some(Pos::new(1, 1))),
        "the corridor not reached"
    );
    assert!(
        !stamps(true, false, Some(Pos::new(2, 2))),
        "no rock for the box"
    );
}

/// A room's fallen wall is a way in the seal must hide too: one or two cells of it look like the
/// wall beside them, the middle of three has none beside it (a castle's treasure room was lost so,
/// #4045).
#[test]
fn a_room_with_a_breach_too_wide_to_hide_takes_no_secret_doors() {
    let pal = Palette::resolve(&CONTENT).expect("palette");
    let odds = RoomOdds::shared(CONTENT.room_effects());
    let fits = |wide: i32| {
        let mut canvas = Canvas::new(&CONTENT, pal, (&odds, None), Vec::new(), (20, 12));
        let floor = (1..=5).flat_map(|y| (1..=5).chain(7..=12).map(move |x| Pos::new(x, y)));
        for p in floor.chain((0..wide).map(|i| Pos::new(6, 2 + i))) {
            canvas.set(p, pal.floor);
        }
        canvas.up = Some(Pos::new(1, 1));
        treasury::fits_room(&canvas, (Pos::new(6, 0), Pos::new(13, 6)))
    };
    assert_eq!([0, 1, 2, 3].map(fits), [false, true, true, false]);
}
