use super::*;
use crate::World;
use crate::content::ShopOdds;
use crate::content::{ContentFiles, Vault};
use crate::rng::parse_seed;
use crate::test_support::{rig_level, rigged_stream};
use proptest::prelude::*;
use std::collections::VecDeque;
use std::fmt::Write as _;
use std::sync::{Arc, LazyLock};

/// The built-in content plus scenarios starting on a rooms level and a caves level.
static CONTENT: LazyLock<Arc<Content>> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    for (name, level) in [("rooms", "depths:1"), ("caves", "depths:3")] {
        files.insert(
            &format!("scenarios/test_{name}.toml"),
            &format!("name = \"T\"\nstart_level = \"{level}\"\n"),
        );
    }
    Arc::new(Content::load(&files).expect("builtin content"))
});

fn level(seed: u64, depth: u32) -> LevelTemplate {
    generate(
        &CONTENT,
        ("showcase", seed),
        &format!("depths:{depth}"),
        Some("vast"),
    )
    .expect("generates")
}

/// Header (name, stairs, special rooms, shops, places) plus the terrain, for snapshots (#1526):
/// what the generator lays out, never what is put on it. Creatures, their gear, objects, traps,
/// and lights churn with every loot or roster change, so they are left out of the text and
/// checked instead ([`nothing_on_a_wall_in`]: on walkable ground, one creature to a cell).
pub(super) fn describe(level: &LevelTemplate) -> String {
    describe_in(&CONTENT, level)
}

/// [`describe`] with `content` (another branch's tests: `cealdhlaw_tests.rs`).
pub(super) fn describe_in(content: &Content, level: &LevelTemplate) -> String {
    if let Err(e) = nothing_on_a_wall_in(content, level) {
        panic!("{} places something wrongly: {e}", level.id);
    }
    let (w, h) = (level.terrain.width(), level.terrain.height());
    let mut out = format!("{} ({}) {w}x{h}\n", level.name, level.id);
    for s in &level.stairs {
        let to = s.to.as_deref().unwrap_or("nowhere");
        let _ = writeln!(out, "stairs {:?} at {} -> {to}", s.dir, s.pos);
    }
    for room in &level.rooms {
        let effect = content.room_effect(room.effect);
        let _ = writeln!(
            out,
            "special room {} at {}-{}",
            effect.id, room.min, room.max
        );
    }
    for shop in &level.shops {
        let def = content.shops().expect("shops").get(shop.kind);
        let _ = writeln!(
            out,
            "shop {} kept by {} at {}-{}, post {}",
            def.id, shop.keeper, shop.min, shop.max, shop.post
        );
    }
    // Named places stamped from vaults (an inscribed statue), with their notes.
    for (p, place) in &level.places {
        let note = place.note.as_deref().unwrap_or("");
        let _ = writeln!(out, "place {} at {p}: {note}", place.name);
    }
    out + &terrain_map(level, content)
}

/// The terrain as text (stairs are terrain): its glyphs, `&` for a locked door, `S` for a secret
/// door, `V` for a vein of ore, and the plain ground of each special room as its effect's mark;
/// no creatures, objects, traps, or lights (`mapgen::ascii` draws those). Trailing spaces are
/// trimmed.
fn terrain_map(level: &LevelTemplate, content: &Content) -> String {
    let veins = content.mining();
    let mut out = String::new();
    for y in 0..level.terrain.height() {
        let row: String = (0..level.terrain.width())
            .map(|x| {
                let p = Pos::new(x, y);
                let t = level.terrain[p];
                let room = (level.rooms.iter())
                    .find(|r| r.contains(p) && content.terrain(t).is_plain_ground());
                if level.chests.contains_key(&p) {
                    // A chest by its own glyph, whatever its lock.
                    content.terrain(t).glyph
                } else if level.locks.contains_key(&p) {
                    '&'
                } else if level.secrets.contains_key(&p) {
                    'S'
                } else if veins.is_some_and(|m| m.vein_of(t).is_some()) {
                    'V'
                } else if let Some(room) = room {
                    content.room_effect(room.effect).mark
                } else {
                    content.terrain(t).glyph
                }
            })
            .collect();
        out.push_str(row.trim_end());
        out.push('\n');
    }
    out
}

#[test]
fn rooms_snapshot() {
    insta::assert_snapshot!("rooms_seed_1_depth_1", describe(&level(1, 1)));
}

#[test]
fn caves_snapshot() {
    insta::assert_snapshot!("caves_seed_1_depth_3", describe(&level(1, 3)));
}

/// A rooms level and a caves level, each from the first seed with a special room, their plain
/// ground drawn as the effect's mark.
#[test]
fn special_room_snapshots() {
    let first = |depth| {
        (1..)
            .map(|seed| level(seed, depth))
            .find(|l| !l.rooms.is_empty())
    };
    let rooms = first(2).expect("a special room");
    insta::assert_snapshot!("rooms_depth_2_special", describe(&rooms));
    let caves = first(4).expect("a special chamber");
    insta::assert_snapshot!("caves_depth_4_special", describe(&caves));
}

#[test]
fn deepest_level_snapshot() {
    let seed = parse_seed("ascmearc").expect("word seed");
    insta::assert_snapshot!("rooms_seed_ascmearc_depth_8", describe(&level(seed, 8)));
}

/// Cells the player can walk to from `from` (8-way moves; closed doors open on a bump, and
/// secret doors once found).
fn player_reach(level: &LevelTemplate, from: Pos) -> Grid<bool> {
    let terrain = &level.terrain;
    let passable = |p: Pos| {
        level.secrets.contains_key(&p)
            || terrain.get(p).is_some_and(|t| {
                let def = CONTENT.terrain(*t);
                def.walkable || def.is_closed_door()
            })
    };
    let mut seen = Grid::new(terrain.width(), terrain.height(), false);
    seen[from] = true;
    let mut queue = VecDeque::from([from]);
    while let Some(p) = queue.pop_front() {
        for dir in Dir::ALL {
            let q = p.step(dir);
            if passable(q) && !seen[q] {
                seen[q] = true;
                queue.push_back(q);
            }
        }
    }
    seen
}

/// Everything a generated level promises.
fn check(level: &LevelTemplate, depth: u32) -> Result<(), TestCaseError> {
    let content = &**CONTENT;
    let def = content.dungeon("depths").expect("depths branch");
    let plan = def.plan(depth).expect("plan");
    let terrain = &level.terrain;
    prop_assert_eq!(
        (terrain.width(), terrain.height()),
        (plan.width, plan.height)
    );
    prop_assert_eq!(&level.name, &def.level_name(depth));

    // Stairs: up first (the arrival point), down unless deepest, linked to the neighbors.
    let up_to = if depth == 1 {
        "vast".to_string()
    } else {
        def.level_id(depth - 1)
    };
    let mut expected = vec![(StairsDir::Up, Some(up_to))];
    if depth < def.depth {
        expected.push((StairsDir::Down, Some(def.level_id(depth + 1))));
    }
    let links: Vec<_> = level
        .stairs
        .iter()
        .map(|s| (s.dir, s.to.map(String::from)))
        .collect();
    prop_assert_eq!(links, expected);
    prop_assert_eq!(level.player_start, Some(level.stairs[0].pos));
    for s in &level.stairs {
        prop_assert_eq!(content.terrain(terrain[s.pos]).stairs, Some(s.dir));
    }

    // Connectivity: the player reaches every stair and every walkable cell from the arrival, but
    // a sealed room's (a greater treasure room's), reached by breaking its breach.
    let reach = player_reach(level, level.stairs[0].pos);
    let sealed = |p: Pos| {
        (level.rooms.iter())
            .any(|r| content.room_effect(r.effect).sealed.is_some() && r.contains(p))
    };
    // Nor what a seal gate of the run keeps, an extra the floor never needs (`seals.rs`).
    let kept: Vec<Grid<bool>> = (level.seals.gates.iter())
        .map(|(g, gate)| player_reach(level, g.step(gate.inner)))
        .collect();
    let behind_gate = |p: Pos| kept.iter().any(|k| k[p]);
    for (p, t) in terrain.iter() {
        let def = content.terrain(*t);
        if (def.walkable || def.is_closed_door()) && !sealed(p) && !behind_gate(p) {
            prop_assert!(reach[p], "{} unreachable in {}", p, level.id);
        }
        let edge =
            p.x == 0 || p.y == 0 || p.x == terrain.width() - 1 || p.y == terrain.height() - 1;
        prop_assert!(!edge || !def.walkable, "walkable edge at {}", p);
    }

    // Secret doors: closed doors hidden in a wall, never locked, and only
    // where the stairs are reached without finding them.
    let plain = player_reach_unlocked(level, level.stairs[0].pos);
    for s in &level.stairs {
        prop_assert!(plain[s.pos], "stairs at {} behind a secret door", s.pos);
    }
    for (p, secret) in &level.secrets {
        let look = content.terrain(terrain[*p]);
        prop_assert!(content.terrain(secret.door).is_closed_door());
        prop_assert!(
            !look.walkable && !look.transparent,
            "secret door at {} shows",
            p
        );
        prop_assert!(
            !level.locks.contains_key(p),
            "a locked secret door at {}",
            p
        );
    }

    // Light: something shines.
    let emitters = terrain
        .cells()
        .iter()
        .filter(|t| content.terrain(**t).light.is_some())
        .count();
    prop_assert!(emitters + level.lights.len() > 0, "{} is dark", level.id);

    // Nothing lies or stands on a wall; patrols loop over walkable terrain.
    nothing_on_a_wall(level)?;
    for spawn in &level.creatures {
        crate::content::validate_route(level, content, spawn).map_err(TestCaseError::fail)?;
    }

    // Special rooms: at most `per_level`, apart, never where the player arrives, and creatures do
    // not patrol through one they shun.
    let effects = content.room_effects();
    // A hidden cave is made by its own step (`hidden_cave.rs`), not drawn.
    let drawn = (level.rooms.iter())
        .filter(|r| effects.get(r.effect).cave.is_none())
        .count();
    prop_assert!(drawn <= usize::from(effects.per_level));
    for (i, room) in level.rooms.iter().enumerate() {
        prop_assert!(room.is_valid_within(terrain.width(), terrain.height()));
        prop_assert!(level.rooms[..i].iter().all(|o| !o.overlaps(room)));
        prop_assert!(
            !room.contains(level.stairs[0].pos),
            "arrival in a special room"
        );
        let effect = content.room_effect(room.effect);
        if effect.shunned {
            for spawn in &level.creatures {
                let mut p = spawn.pos;
                prop_assert!(!room.contains(p));
                for dir in &spawn.route {
                    p = p.step(*dir);
                    prop_assert!(!room.contains(p), "a patrol through a {}", effect.id);
                }
            }
        }
    }

    // Objects stamped from vaults lie on walkable terrain, in piles that are never empty.
    for (p, pile) in &level.objects {
        prop_assert!(
            content.terrain(terrain[*p]).walkable,
            "objects on a wall at {}",
            p
        );
        prop_assert!(!pile.is_empty());
    }

    // Traps are hidden, on walkable ground that is not stairs, never next to
    // stairs (the player arrives there), and never on a patrol (creatures would spring them
    // every round).
    let mut patrolled = Vec::new();
    for spawn in &level.creatures {
        let mut p = spawn.pos;
        patrolled.push(p);
        for dir in &spawn.route {
            p = p.step(*dir);
            patrolled.push(p);
        }
    }
    for (p, trap) in &level.traps {
        let ground = content.terrain(terrain[*p]);
        // Known only where a vault lays it known (the Gauntlet's arrows, the Spiteful Coffer's).
        prop_assert!(
            !trap.known || laid_known_by_a_vault(content, level, *p),
            "a known trap at {}",
            p
        );
        // A chest's trap lies in the chest.
        if ground.is_shut_chest() && level.chests.contains_key(p) {
            prop_assert!(content.trap(trap.kind).effect.fits_fixture());
            continue;
        }
        prop_assert!(
            ground.walkable && ground.stairs.is_none() && ground.freeze.is_none(),
            "trap on {}",
            ground.id
        );
        prop_assert!(
            level.stairs.iter().all(|s| s.pos.chebyshev(*p) > 1),
            "trap at {} by the stairs",
            p
        );
        prop_assert!(!patrolled.contains(p), "trap at {} on a patrol", p);
    }
    // Locks: only on closed doors, and never in the way of the stairs or of a
    // key to every lock, which the player reaches without unlocking anything (the level is
    // solvable without kicking a door in).
    let unlocked = player_reach_unlocked(level, level.stairs[0].pos);
    for (p, lock) in &level.locks {
        // A chest's lock wants no key: Pick lock, Knock, or a kick.
        if content.terrain(terrain[*p]).is_shut_chest() && level.chests.contains_key(p) {
            continue;
        }
        prop_assert!(
            content.terrain(terrain[*p]).is_closed_door(),
            "lock at {}",
            p
        );
        prop_assert!(
            level.has_key_for(content, lock, |q| unlocked[q]),
            "no key to the lock at {} in {}",
            p,
            level.id
        );
    }
    for s in &level.stairs {
        prop_assert!(unlocked[s.pos], "stairs at {} locked away", s.pos);
    }
    Ok(())
}

/// The showcase's content with the Depths hiding no doors of their own (no `secret_doors`).
static PLAIN: LazyLock<Content> = LazyLock::new(|| {
    let text = include_str!("../../../../assets/campaigns/showcase/data/dungeons/showcase.toml");
    let without = text.replace("secret_doors = [1, 2]\n", "");
    assert_ne!(without, text, "the depths hide doors");
    let mut files = ContentFiles::builtin();
    files.insert("campaigns/showcase/data/dungeons/showcase.toml", &without);
    Content::load(&files).expect("content")
});

/// depths:1 from the first seed that hides a door of its own, the same seed's level made without
/// the stream, and the doors hidden by the stream alone.
fn hiding() -> (
    LevelTemplate,
    LevelTemplate,
    Vec<(Pos, crate::content::Secret)>,
) {
    let bare = |seed| generate(&PLAIN, ("showcase", seed), "depths:1", Some("vast")).expect("made");
    let own = |level: &LevelTemplate, bare: &LevelTemplate| -> Vec<_> {
        (level.secrets.iter())
            .filter(|(p, _)| !bare.secrets.contains_key(p))
            .map(|(p, s)| (*p, *s))
            .collect()
    };
    let (seed, level) = rig_level(
        &CONTENT,
        ("showcase", "depths:1"),
        Some("vast"),
        |seed, l| !own(l, &bare(seed)).is_empty(),
    );
    let bare = bare(seed);
    let hidden = own(&level, &bare);
    (level, bare, hidden)
}

/// Rooms levels hide a door or two from a stream of their own: with its secret doors opened, a
/// level is the one generated without any (that each hides a way the level can do without:
/// `check`).
#[test]
fn a_rooms_levels_hidden_doors_opened_give_the_level_made_without_them() {
    let (level, bare, hidden) = hiding();
    let mut opened = level.terrain.clone();
    for (p, secret) in &hidden {
        opened.set(*p, secret.door);
    }
    assert_eq!(opened, bare.terrain);
}

#[test]
fn a_rooms_level_hides_no_more_doors_than_its_branch_says() {
    let [_, most] = (CONTENT.dungeon("depths").and_then(|d| d.plan(1)))
        .expect("a floor")
        .secret_doors;
    let (_, _, hidden) = hiding();
    assert!(hidden.len() <= most as usize, "{hidden:?}");
}

/// A treasure room's doors are hidden either way (its effect's `secret_doors`, `treasury.rs`),
/// not by the stream: the level generated without the stream has them too, the same.
#[test]
fn without_the_stream_only_a_treasure_rooms_doors_are_hidden() {
    let (level, bare, _) = hiding();
    for (p, secret) in &bare.secrets {
        let treasury = (bare.rooms.iter())
            .any(|r| r.contains(*p) && PLAIN.room_effect(r.effect).secret_doors.is_some());
        assert!(treasury, "{p:?} hidden without the stream");
        assert_eq!(level.secrets.get(p), Some(secret));
    }
}

/// Cells the player can walk to from `from` without unlocking a door or finding a secret one
/// (8-way moves).
fn player_reach_unlocked(level: &LevelTemplate, from: Pos) -> Grid<bool> {
    let mut open = level.clone();
    open.secrets.clear();
    for p in level.locks.keys() {
        open.terrain
            .set(*p, CONTENT.terrain_id("wall").expect("wall"));
    }
    player_reach(&open, from)
}

/// The rooms the Depths' own key locks on `level`.
fn locked_rooms(level: &LevelTemplate) -> usize {
    (level.locks.values())
        .filter(|l| l.id.as_deref() == Some("depths"))
        .count()
}

/// The rusty keys lying on `level`.
fn keys_lying(level: &LevelTemplate) -> usize {
    let key = CONTENT.object_id("rusty_key").expect("rusty key");
    (level.objects.values().flatten())
        .filter(|s| s.object == key)
        .count()
}

/// depths:1 from the first seed that locks a room (`locks`) or none.
fn locking(locks: bool) -> LevelTemplate {
    let (_, level) = rig_level(&CONTENT, ("showcase", "depths:1"), Some("vast"), |_, l| {
        (locked_rooms(l) > 0) == locks
    });
    level
}

#[test]
fn a_rooms_level_locks_at_most_two_rooms() {
    assert!(locked_rooms(&locking(true)) <= 2);
}

/// Where its key lies the player reaches it without unlocking anything: `check`.
#[test]
fn a_rooms_level_that_locks_leaves_one_key() {
    assert_eq!(keys_lying(&locking(true)), 1);
}

#[test]
fn a_rooms_level_that_locks_nothing_leaves_no_key() {
    assert_eq!(keys_lying(&locking(false)), 0);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn every_depth_is_valid_and_deterministic(seed: u64) {
        for depth in 1..=8 {
            let a = level(seed, depth);
            check(&a, depth)?;
            prop_assert_eq!(&a, &level(seed, depth), "same seed, same level");
        }
    }

    /// Arriving on a fresh level, normal eyes without a lantern see more than their own cell:
    /// the arrival room has torches, the cave stairs a lamp.
    #[test]
    fn arrival_is_not_pitch_dark(seed: u64) {
        for scenario in ["test_rooms", "test_caves"] {
            let world = World::new(CONTENT.clone(), scenario, Some(seed)).expect("world");
            let view = world.perception();
            let visible = (0..view.height())
                .flat_map(|y| (0..view.width()).map(move |x| Pos::new(x, y)))
                .filter(|p| view.is_visible(*p))
                .count();
            prop_assert!(visible > 9, "{scenario} seed {seed}: only {visible} cells visible");
        }
    }
}

/// The built-in content with every room and chamber tried special (the shared `chance` 100).
static EVERY_ROOM: LazyLock<Content> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    files.flatten_table("room_effects");
    files.edit_table("room_effects", |text| {
        text.replace("chance = 33\n", "chance = 100\n")
    });
    Content::load(&files).expect("fixture content")
});

/// Rooms levels and caves levels both make special rooms (how often a room is tried:
/// `special_tests.rs`'s `roll`; which effect: its `draw`).
#[test]
fn rooms_and_caves_levels_both_make_special_rooms() {
    for id in ["depths:1", "depths:3"] {
        let level = generate(&EVERY_ROOM, ("showcase", 0), id, Some("vast")).expect("made");
        let drawn = |r: &&SpecialRoom| EVERY_ROOM.room_effect(r.effect).cave.is_none();
        assert!(level.rooms.iter().any(|r| drawn(&r)), "{id}");
    }
}

/// A canvas with one room for a shop, (3, 3) to (10, 7), walled, its door at (6, 8) leading
/// south, with `odds`; and that room.
fn shop_canvas<'c>((rooms, odds): (&'c RoomOdds, &'c ShopOdds)) -> (Canvas<'c>, shop::Candidate) {
    let pal = Palette::resolve(&CONTENT).expect("palette");
    let mut canvas = Canvas::new(&CONTENT, pal, (rooms, Some(odds)), Vec::new(), (14, 12));
    for y in 2..=8 {
        for x in 2..=11 {
            let inside = (3..=10).contains(&x) && (3..=7).contains(&y);
            canvas.set(Pos::new(x, y), if inside { pal.floor } else { pal.wall });
        }
    }
    canvas.set(Pos::new(6, 8), pal.door_closed);
    let room = shop::Candidate {
        min: Pos::new(3, 3),
        max: Pos::new(10, 7),
        door: Pos::new(6, 8),
        out: Dir::S,
    };
    (canvas, room)
}

fn shared_shop_odds() -> ShopOdds {
    ShopOdds::shared(CONTENT.shops().expect("shops"))
}

#[test]
fn a_shop_comes_when_its_chance_draw_falls_under_the_odds() {
    let (rooms, odds) = (RoomOdds::shared(CONTENT.room_effects()), shared_shop_odds());
    let chance = u32::from(odds.chance);
    for (at, comes) in [(chance - 1, true), (chance, false)] {
        let (mut canvas, room) = shop_canvas((&rooms, &odds));
        let mut rng = rigged_stream("tests", |r| r.below(100) == at);
        shop::place(&mut canvas, &mut rng, &[room]);
        assert_eq!(canvas.shops.len(), usize::from(comes), "{at}");
    }
}

#[test]
fn a_shops_kind_is_the_one_of_the_odds_its_draw_names() {
    let (rooms, odds) = (RoomOdds::shared(CONTENT.room_effects()), shared_shop_odds());
    for (i, &kind) in odds.kinds.iter().enumerate() {
        let (mut canvas, room) = shop_canvas((&rooms, &odds));
        // The chance, the room (one to pick from), then the kind.
        let mut rng = rigged_stream("tests", |r| {
            r.chance(u32::from(odds.chance)) && r.index(1) == 0 && r.index(odds.kinds.len()) == i
        });
        shop::place(&mut canvas, &mut rng, &[room]);
        assert_eq!(canvas.shops.first().map(|s| s.kind), Some(kind));
    }
}

/// Every kind generated levels draw is in the shared odds; a town's own never is (#1248).
#[test]
fn the_shared_shop_odds_draw_every_generated_kind_and_no_other() {
    let shops = CONTENT.shops().expect("shops");
    let kinds = shared_shop_odds().kinds;
    for i in 0..shops.defs().len() {
        let id = crate::content::ShopId(i as u8);
        assert_eq!(
            kinds.contains(&id),
            shops.get(id).generated,
            "{}",
            shops.get(id).id
        );
    }
}

/// depths:1 from the first seed that makes a shop, and the shop.
fn with_a_shop() -> (LevelTemplate, ShopPlan) {
    let (_, level) = rig_level(&CONTENT, ("showcase", "depths:1"), Some("vast"), |_, l| {
        !l.shops.is_empty()
    });
    let shop = level.shops[0].clone();
    (level, shop)
}

/// A generated shop's keeper stands at its post beside its one door, and stays there.
#[test]
fn a_shops_keeper_stands_by_its_one_door() {
    let (level, shop) = with_a_shop();
    let shops = CONTENT.shops().expect("shops");
    let keeper = (level.creatures.iter())
        .find(|c| c.pos == shop.post)
        .expect("a keeper at the post");
    assert_eq!(keeper.creature, shops.keeper.creature);
    assert!(keeper.route.is_empty(), "the keeper stays at its post");
    assert!(shop.contains(shop.post));
    // Its walls have one way in, next to the keeper.
    let ring: Vec<Pos> = (shop.min.x - 1..=shop.max.x + 1)
        .flat_map(|x| (shop.min.y - 1..=shop.max.y + 1).map(move |y| Pos::new(x, y)))
        .filter(|p| !shop.contains(*p))
        .collect();
    let doors: Vec<Pos> = (ring.iter().copied())
        .filter(|p| CONTENT.terrain(level.terrain[*p]).walkable || is_door(&level, *p))
        .collect();
    assert_eq!(doors.len(), 1, "one door: {doors:?}");
    assert_eq!(
        shop.post.chebyshev(doors[0]),
        1,
        "the keeper stands by the door"
    );
}

/// Goods of its kind lie on a shop's floor, one stack a cell, and no creature but the keeper.
#[test]
fn a_shops_floor_holds_goods_of_its_kind_and_no_one_else() {
    let (level, shop) = with_a_shop();
    let shops = CONTENT.shops().expect("shops");
    let goods: Vec<&Stack> = (level.objects.iter())
        .filter(|(p, _)| shop.contains(**p))
        .flat_map(|(_, pile)| pile)
        .collect();
    let (least, _) = shops.get(shop.kind).items;
    assert!(goods.len() >= usize::from(least).min(4), "{goods:?}");
    // A grimoire is a spell scroll drawn that turned out to be one; what the kind always lays
    // out may be of a class it does not otherwise stock (the alchemist's herbs).
    for stack in goods {
        let grimoire = CONTENT.object(stack.object).grimoire.is_some();
        let always = shops.get(shop.kind).always.contains(&stack.object);
        let stocked = shops.stocks(&CONTENT, shop.kind, stack.object);
        assert!(grimoire || always || stocked, "{stack:?}");
    }
    let others = (level.creatures.iter()).filter(|c| shop.contains(c.pos) && c.pos != shop.post);
    assert_eq!(others.count(), 0);
}

#[test]
fn a_shop_is_lit() {
    let (level, shop) = with_a_shop();
    let lit = (shop.min.x..=shop.max.x)
        .flat_map(|x| (shop.min.y..=shop.max.y).map(move |y| Pos::new(x, y)))
        .any(|p| {
            level.lights.contains_key(&p) || CONTENT.terrain(level.terrain[p]).light.is_some()
        });
    assert!(lit);
}

/// Caverns have no shops: only the rooms generator offers rooms for one, at most one a level.
#[test]
fn a_level_has_at_most_one_shop_and_a_cavern_none() {
    for depth in 1..=8 {
        let level = level(0, depth);
        assert!(level.shops.len() <= 1, "depth {depth}");
        if (3..=5).contains(&depth) {
            assert!(level.shops.is_empty(), "depth {depth}: a cavern");
        }
    }
}

/// The built-in content plus two branches with odds of their own: one whose special rooms are only
/// ever springs and that has no shops, rooms on top and caves below; one that always tries for a
/// general store kept by a kobold, Durin, and has no special rooms.
static FIXTURE: LazyLock<Content> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    let fixture = "\n\
         [[dungeon]]\nid = \"fixture_springs\"\ndepth = 2\n[dungeon.level]\ngenerator = { kind = \"rooms\" }\n\
         size = [80, 21]\n\
         danger = 1\npopulation = [\"rat\"]\npopulation_count = 0\nspawn = { chance = 0 }\n\
         room_effects = { chance = 60, per_level = 3, favoured = { spring = 100 } }\n\
         shops = { chance = 0 }\n\
         [[dungeon.levels]]\nfrom = 2\ngenerator = { kind = \"caves\" }\nsize = [100, 40]\n\
         [[dungeon]]\nid = \"fixture_traders\"\ndepth = 1\n[dungeon.level]\ngenerator = { kind = \"rooms\" }\n\
         size = [80, 21]\nroom_effects = { chance = 0 }\n\
         danger = 1\npopulation = [\"rat\"]\npopulation_count = 0\nspawn = { chance = 0 }\n\
         shops = { chance = 100, kinds = [\"general_store\"], names = [\"Durin\"], \
         keeper = \"kobold\" }\n";
    // Appended once, to the first of the table's files.
    let mut once = Some(fixture);
    files.edit_table("dungeons", |text| {
        format!("{text}{}", once.take().unwrap_or_default())
    });
    Content::load(&files).expect("fixture content")
});

/// A floor of the springs fixture branch (rooms on 1, caves on 2) from the first seed with a
/// special room drawn (a hidden cave is made by its own step, `hidden_cave.rs`, not drawn).
fn springs_floor(depth: u32) -> (LevelTemplate, Vec<SpecialRoom>) {
    let id = format!("fixture_springs:{depth}");
    let drawn = |l: &LevelTemplate| -> Vec<SpecialRoom> {
        (l.rooms.iter())
            .filter(|r| FIXTURE.room_effect(r.effect).cave.is_none())
            .cloned()
            .collect()
    };
    let (_, level) = rig_level(&FIXTURE, ("showcase", &id), None, |_, l| {
        !drawn(l).is_empty()
    });
    let rooms = drawn(&level);
    (level, rooms)
}

/// A branch's own `room_effects` replace the shared odds: a feature favoured with every share is
/// the only one drawn.
#[test]
fn a_branch_whose_odds_favour_one_feature_draws_only_it() {
    let spring = FIXTURE.room_effects().id("spring").expect("spring");
    for depth in 1..=2 {
        let (_, rooms) = springs_floor(depth);
        assert!(rooms.iter().all(|r| r.effect == spring), "depth {depth}");
    }
}

#[test]
fn a_branch_draws_as_many_special_rooms_a_level_as_its_per_level_at_most() {
    for depth in 1..=2 {
        let (_, rooms) = springs_floor(depth);
        assert!(rooms.len() <= 3, "depth {depth}: per_level");
    }
}

/// `shops = { chance = 0 }` means never a shop.
#[test]
fn a_branch_whose_shop_chance_is_nought_has_no_shop() {
    for depth in 1..=2 {
        let (level, _) = springs_floor(depth);
        assert!(level.shops.is_empty(), "depth {depth}");
    }
}

/// fixture_traders:1 from the first seed that makes a shop.
fn traders_floor() -> LevelTemplate {
    rig_level(&FIXTURE, ("showcase", "fixture_traders:1"), None, |_, l| {
        !l.shops.is_empty()
    })
    .1
}

/// A branch's own `shops`: its kind, its keepers' names and creature.
#[test]
fn a_branch_with_traders_keeps_its_own_shops() {
    let shops = FIXTURE.shops().expect("shops");
    let store = shops.id("general_store").expect("general store");
    let kobold = FIXTURE.creature_id("kobold").expect("kobold");
    let level = traders_floor();
    let shop = level.shops.first().expect("a shop");
    assert_eq!((shop.kind, shop.keeper.as_str()), (store, "Durin"));
    let keeper = (level.creatures.iter())
        .find(|c| c.pos == shop.post)
        .expect("a keeper at the post");
    assert_eq!(keeper.creature, kobold);
    assert_eq!(keeper.carry, shops.keeper.carry, "the shared keeper's kit");
}

/// `room_effects = { chance = 0 }` means never a special room.
#[test]
fn a_branch_whose_room_chance_is_nought_has_no_special_room() {
    assert!(traders_floor().rooms.is_empty());
}

/// The odds a branch without tables reads are the shared ones, so the Depths generate as they
/// did before branches had odds of their own (the snapshots above hold the maps).
#[test]
fn branches_without_tables_read_the_shared_odds() {
    let depths = CONTENT.dungeon("depths").expect("the Depths");
    let shared_rooms = crate::content::RoomOdds::shared(CONTENT.room_effects());
    let shared_shops = crate::content::ShopOdds::shared(CONTENT.shops().expect("shops"));
    for depth in 1..=depths.depth {
        assert_eq!(depths.room_odds(depth), Some(&shared_rooms));
        assert_eq!(depths.shop_odds(depth), Some(&shared_shops));
    }
}

fn is_door(level: &LevelTemplate, p: Pos) -> bool {
    let def = CONTENT.terrain(level.terrain[p]);
    def.is_closed_door() || def.is_open_door()
}

#[test]
fn seeds_and_levels_give_different_maps() {
    assert_ne!(ascii(&level(1, 1), &CONTENT), ascii(&level(2, 1), &CONTENT));
    assert_ne!(ascii(&level(1, 1), &CONTENT), ascii(&level(1, 2), &CONTENT));
    let from_nowhere = generate(&CONTENT, ("showcase", 1), "depths:1", None).expect("generates");
    assert_eq!(from_nowhere.stairs[0].to, None);
    assert_eq!(
        from_nowhere.terrain,
        level(1, 1).terrain,
        "the map ignores the entry"
    );
}

/// The traps of `level` its own stream laid: neither a vault's (whichever way round each lies)
/// nor a chest's.
fn own_traps(level: &LevelTemplate) -> Vec<Pos> {
    let mut from_vaults = std::collections::BTreeSet::new();
    for vault in CONTENT.vaults() {
        for turn in crate::content::Turn::ALL {
            let turned = vault.turned(turn);
            for at in stamped_at(level, &turned) {
                let shift = |p: &Pos| Pos::new(at.x + p.x, at.y + p.y);
                from_vaults.extend(turned.template.traps.keys().map(shift));
            }
        }
    }
    (level.traps.keys().copied())
        .filter(|p| !from_vaults.contains(p) && !level.chests.contains_key(p))
        .collect()
}

/// Each generated level hides its branch's few traps (vaults may bring more).
#[test]
fn generated_levels_hide_a_few_traps_of_their_own() {
    let def = CONTENT.dungeon("depths").expect("depths");
    let [least, most] = def.plan(1).expect("a floor").traps_per_level;
    for depth in 1..=8 {
        let own = own_traps(&level(0, depth)).len();
        assert!(
            (least as usize..=most as usize).contains(&own),
            "{own} on depths:{depth}"
        );
    }
}

/// A level's own traps are of its branch's kinds.
#[test]
fn a_levels_own_traps_are_of_its_branchs_kinds() {
    for depth in 1..=8 {
        let level = level(0, depth);
        let kinds = &CONTENT
            .dungeon("depths")
            .and_then(|d| d.plan(depth))
            .expect("a floor")
            .traps;
        for p in own_traps(&level) {
            assert!(kinds.contains(&level.traps[&p].kind), "depths:{depth}: {p}");
        }
    }
}

/// The traps come from a stream of their own: without traps in the branch the map is the same.
#[test]
fn a_level_without_traps_is_the_same_map() {
    let mut files = ContentFiles::builtin();
    let dungeons =
        include_str!("../../../../assets/campaigns/showcase/data/dungeons/showcase.toml")
            .replace("traps = [", "# traps = [");
    files.insert("campaigns/showcase/data/dungeons/showcase.toml", &dungeons);
    let bare = Content::load(&files).expect("content");
    let plain = generate(&bare, ("showcase", 1), "depths:1", Some("vast")).expect("generates");
    assert_eq!(plain.terrain, level(1, 1).terrain);
    assert!(plain.traps.is_empty());
}

#[test]
fn only_branch_levels_generate() {
    let err = |id: &str| generate(&CONTENT, ("showcase", 1), id, None).unwrap_err();
    assert_eq!(err("hub"), GenError::NotAGeneratedLevel("hub".into()));
    assert_eq!(
        err("depths:9"),
        GenError::NotAGeneratedLevel("depths:9".into())
    );
    assert_eq!(
        err("caves:1"),
        GenError::NotAGeneratedLevel("caves:1".into())
    );
}

/// Whether a vault stamped on `level`, some way round, lays a known trap on `p`.
fn laid_known_by_a_vault(content: &Content, level: &LevelTemplate, p: Pos) -> bool {
    (content.vaults().iter()).any(|vault| {
        crate::content::Turn::ALL.into_iter().any(|turn| {
            let turned = vault.turned(turn);
            let known = |at: Pos| {
                let q = Pos::new(p.x - at.x, p.y - at.y);
                turned.template.traps.get(&q).is_some_and(|t| t.known)
            };
            stamped_at(level, &turned).into_iter().any(known)
        })
    })
}

/// Positions where `vault`'s terrain appears verbatim in `level`.
fn stamped_at(level: &LevelTemplate, vault: &Vault) -> Vec<Pos> {
    let v = &vault.template.terrain;
    let fits = |at: Pos| {
        v.iter()
            .all(|(p, t)| level.terrain.get(Pos::new(at.x + p.x, at.y + p.y)) == Some(t))
    };
    (0..level.terrain.height())
        .flat_map(|y| (0..level.terrain.width()).map(move |x| Pos::new(x, y)))
        .filter(|at| fits(*at))
        .collect()
}

/// The shared vaults (a campaign's stamp in its own branches: `cealdhlaw_tests.rs`).
fn shared_vaults() -> Vec<&'static Vault> {
    (CONTENT.vaults().iter())
        .filter(|v| v.campaign.is_none())
        .collect()
}

/// Each shared vault, every way round, stamped on rock: `at` is its top-left corner.
fn each_stamped(mut check: impl FnMut(&Vault, &Canvas, Pos)) {
    let pal = Palette::resolve(&CONTENT).expect("palette");
    let odds = RoomOdds::shared(CONTENT.room_effects());
    for vault in shared_vaults() {
        for turn in crate::content::Turn::ALL {
            let turned = vault.turned(turn);
            let size = (turned.width() + 6, turned.height() + 6);
            let mut canvas = Canvas::new(&CONTENT, pal, (&odds, None), Vec::new(), size);
            let at = Pos::new(3, 3);
            vault::stamp(&mut canvas, &turned, at);
            check(&turned, &canvas, at);
        }
    }
}

#[test]
fn a_vault_is_stamped_whole() {
    each_stamped(|vault, canvas, at| {
        for (p, t) in vault.template.terrain.iter() {
            let q = Pos::new(at.x + p.x, at.y + p.y);
            assert_eq!(canvas.get(q), *t, "{} at {p:?}", vault.id());
        }
    });
}

#[test]
fn a_vault_is_stamped_with_its_lights_and_traps() {
    each_stamped(|vault, canvas, at| {
        let shift = |p: &Pos| Pos::new(at.x + p.x, at.y + p.y);
        for (p, light) in &vault.template.lights {
            assert_eq!(canvas.lights.get(&shift(p)), Some(light), "{}", vault.id());
        }
        for (p, trap) in &vault.template.traps {
            assert_eq!(canvas.traps.get(&shift(p)), Some(trap), "{}", vault.id());
        }
    });
}

#[test]
fn a_vault_is_stamped_with_its_creatures_and_their_patrols() {
    each_stamped(|vault, canvas, at| {
        for spawn in &vault.template.creatures {
            let pos = Pos::new(at.x + spawn.pos.x, at.y + spawn.pos.y);
            let here = (canvas.creatures.iter()).any(|c| c.pos == pos && c.route == spawn.route);
            assert!(here, "{}: {pos}", vault.id());
        }
    });
}

/// Dungeons are offered their dungeon vaults at random (`spaced_vaults` less the pinned ones,
/// which `vault::shuffled` leaves to the levels that name them), never the ruins meant for the
/// overworld's local areas nor one whose `danger` the floor is outside of. That every dungeon
/// vault is offered over a branch's phases: `random_vaults_are_spaced_by_phase`.
#[test]
fn the_depths_are_offered_only_their_dungeon_vaults() {
    let def = CONTENT.dungeon("depths").expect("the depths");
    for seed in 0..4 {
        for depth in 1..=8 {
            let id = format!("depths:{depth}");
            let (rule, at, _) = CONTENT.spawning(&id).expect("spawning");
            let danger = rule.at(at, 0);
            let offered = spaced_vaults(&CONTENT, seed, (def, depth), danger);
            for v in offered.into_iter().filter(|v| !v.pinned) {
                assert!(!v.is_outdoor(), "{id}: outdoor vault `{}`", v.id());
                assert!(v.suits(danger), "{id}: `{}` out of its danger", v.id());
            }
        }
    }
}

/// A treasure room's chest never goes on loot already lying there (a gem under a chest was a
/// pile on a wall: the proptest's seed 3114281943497575297, depth 7, once C4's mimic draw moved
/// the treasure stream). Checked on the first floor with a treasure room, every room tried
/// special and a treasure room drawn most often.
#[test]
fn a_treasure_room_s_chest_never_covers_loot() {
    let mut files = ContentFiles::builtin();
    files.flatten_table("room_effects");
    files.edit_table("room_effects", |text| {
        text.replace("chance = 33\n", "chance = 100\n").replace(
            "weight = 3\nmin_cells = 9\nsecret_doors",
            "weight = 100\nmin_cells = 9\nsecret_doors",
        )
    });
    let content = Content::load(&files).expect("fixture content");
    let effect = content.room_effects().id("treasury").expect("treasury");
    let (_, a) = rig_level(&content, ("showcase", "depths:7"), Some("vast"), |_, l| {
        l.rooms.iter().any(|r| r.effect == effect)
    });
    for room in a.rooms.iter().filter(|r| r.effect == effect) {
        assert!(
            room.cells().iter().any(|p| a.chests.contains_key(p)),
            "a chest"
        );
    }
    for p in a.objects.keys() {
        assert!(
            content.terrain(a.terrain[*p]).walkable,
            "objects on a wall at {p}"
        );
        assert!(!a.chests.contains_key(p), "objects under a chest at {p}");
    }
}

/// The built-in content with every chest a mimic (the bands' `mimic` at 100).
fn every_chest_a_mimic() -> Content {
    let mut files = ContentFiles::builtin();
    files.edit_table("chests", |text| {
        (text.lines())
            .map(|l| {
                if l.starts_with("mimic = ") {
                    "mimic = 100"
                } else {
                    l
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
            + "\n"
    });
    Content::load(&files).expect("fixture content")
}

/// A floor chest in a sanctuary stays a chest: its mimic draw never puts a creature in a room
/// creatures shun (#661: a proptest seed had a mimic standing in one). Every chest a mimic, one
/// laid inside a sanctuary.
#[test]
fn a_mimic_never_stands_in_a_sanctuary() {
    let content = every_chest_a_mimic();
    let shut = (content.chest_terrain(crate::chest::ChestState::Shut)).expect("chest terrain");
    let sanctuary = content.room_effects().id("sanctuary").expect("sanctuary");
    let mut a = generate(&content, ("showcase", 3), "depths:1", None).expect("level");
    let at = Pos::new(1, 1);
    a.rooms
        .push(SpecialRoom::rect(sanctuary, Pos::new(0, 0), Pos::new(2, 2)));
    let (visit, mut taken) = (Visit::default(), std::collections::BTreeSet::new());
    let mut rng = crate::rng::Rng::chests(0, "x");
    chest::lay(
        &mut a,
        &content,
        &mut rng,
        (at, shut),
        (&[], &visit, &mut taken),
    );
    assert!(a.chests.contains_key(&at), "a chest");
    assert!(a.creatures.iter().all(|c| c.pos != at), "no mimic");
}

/// What generation lays or stands somewhere, against the terrain it ends on (#661): objects lie
/// and creatures stand on walkable terrain (one creature to a cell, never in a room creatures
/// shun), every chest is shut chest terrain with nothing lying or standing on it, and traps and
/// locks are on walkable ground, a door, or a chest.
fn nothing_on_a_wall(level: &LevelTemplate) -> Result<(), TestCaseError> {
    nothing_on_a_wall_in(&CONTENT, level)
}

/// [`nothing_on_a_wall`] with `content` (another branch's).
fn nothing_on_a_wall_in(content: &Content, level: &LevelTemplate) -> Result<(), TestCaseError> {
    let terrain = |p: Pos| content.terrain(level.terrain[p]);
    for (p, pile) in &level.objects {
        prop_assert!(terrain(*p).walkable, "objects on a wall at {}", p);
        prop_assert!(!pile.is_empty());
    }
    let mut stood = std::collections::BTreeSet::new();
    for c in &level.creatures {
        prop_assert!(terrain(c.pos).walkable, "a creature on a wall at {}", c.pos);
        prop_assert!(stood.insert(c.pos), "two creatures at {}", c.pos);
        let shunned = (level.rooms.iter())
            .any(|r| r.contains(c.pos) && content.room_effect(r.effect).shunned);
        prop_assert!(!shunned, "a creature in a shunned room at {}", c.pos);
    }
    for p in level.chests.keys() {
        prop_assert!(terrain(*p).is_shut_chest(), "a chest on {}", terrain(*p).id);
        prop_assert!(
            !level.objects.contains_key(p),
            "objects under a chest at {}",
            p
        );
    }
    for p in level.traps.keys().chain(level.locks.keys()) {
        let t = terrain(*p);
        prop_assert!(
            t.walkable || t.is_door() || level.chests.contains_key(p),
            "a trap or lock on {} at {}",
            t.id,
            p
        );
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(16))]

    /// [`every_floor_is_laid_right`] on many seeds.
    #[test]
    fn nothing_lies_or_stands_on_a_wall_or_shares_a_cell(seed: u64) {
        every_floor_is_laid_right(seed)?;
    }
}

/// A seed whose floor loot lay on a hidden trap (fennmynster:8, before `free_for`).
#[test]
fn loot_keeps_off_a_trap() {
    every_floor_is_laid_right(3_471_564_449_816_087_300).expect("laid right");
}

/// [`nothing_on_a_wall`] on every floor of every branch, and off its vaults (hand-made, exempt)
/// no two things share a cell they can't share ([`Canvas::is_free_floor`],
/// `LevelTemplate::free_for`).
fn every_floor_is_laid_right(seed: u64) -> Result<(), TestCaseError> {
    for dungeon in CONTENT.dungeons() {
        let campaign = dungeon.campaign.as_deref().unwrap_or("showcase");
        let depth = if dungeon.endless.is_some() {
            2
        } else {
            dungeon.depth
        };
        for floor in 1..=depth {
            let id = match dungeon.portal {
                Some(_) => dungeon.pit_level_id(1, floor),
                None => dungeon.level_id(floor),
            };
            let shape = Shape::of(&CONTENT, &id, &Visit::default());
            let Ok(made) = terrain(&CONTENT, (campaign, seed), &id, None, shape) else {
                continue;
            };
            let stamped = made.stamped().expect("a branch floor").clone();
            let level = contents(
                &CONTENT,
                made,
                &Visit {
                    campaign,
                    ..Visit::default()
                },
            );
            nothing_on_a_wall(&level)?;
            shares_nothing(&level, &stamped)?;
        }
    }
    Ok(())
}

/// Off `stamped` cells, a trap or a light shares its cell with nothing, a pile or a creature
/// with nothing but each other, and no trap lies in a shop.
fn shares_nothing(level: &LevelTemplate, stamped: &Grid<bool>) -> Result<(), TestCaseError> {
    let stood: BTreeSet<Pos> = level.creatures.iter().map(|c| c.pos).collect();
    let cells =
        (level.objects.keys().chain(&stood).chain(level.traps.keys())).filter(|p| !stamped[**p]);
    for p in cells {
        let what = [
            level.objects.contains_key(p),
            stood.contains(p),
            level.traps.contains_key(p),
            level.lights.contains_key(p),
        ];
        let things = what.iter().filter(|b| **b).count();
        let alone = !(what[2] || what[3]);
        prop_assert!(things == 1 || alone, "{what:?} share {p} on {}", level.id);
        let shop = level.shops.iter().any(|s| s.contains(*p));
        prop_assert!(
            !(what[2] && shop),
            "a trap in a shop at {p} on {}",
            level.id
        );
    }
    Ok(())
}

/// A branch offers a random vault on one floor in four, so none repeats within four floors
/// (#960), and the deal is the same every time it is asked.
#[test]
fn random_vaults_are_spaced_by_phase() {
    let def = CONTENT.dungeon("depths").expect("the depths");
    for seed in 0..20 {
        let ids = |depth: u32| -> Vec<String> {
            spaced_vaults(&CONTENT, seed, (def, depth), 0)
                .iter()
                .filter(|v| !v.pinned)
                .map(|v| v.id().to_string())
                .collect()
        };
        let mut seen: Vec<String> = Vec::new();
        for depth in 1..=4 {
            let floor = ids(depth);
            assert_eq!(floor, ids(depth));
            assert!(floor.iter().all(|v| !seen.contains(v)), "seed {seed}");
            seen.extend(floor);
        }
        // Of those the deal makes, the ones the Depths' danger (none: 0) suits.
        let all = (CONTENT.vaults().iter())
            .filter(|v| v.stamps_on(def, 1) && !v.pinned && v.suits(0))
            .count();
        assert_eq!(seen.len(), all);
        assert_eq!(ids(1), ids(5));
    }
}
