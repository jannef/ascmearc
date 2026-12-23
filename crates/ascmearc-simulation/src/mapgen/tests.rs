use super::*;
use crate::World;
use crate::content::ShopOdds;
use crate::content::{ContentFiles, Vault};
use crate::rng::parse_seed;
use crate::test_support::{rig_level, rigged_stream};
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

/// Header (name, stairs, special rooms, shops, places) plus the terrain, for snapshots:
/// what the generator lays out, never what is put on it. Creatures, their gear, objects, traps,
/// and lights churn with every loot or roster change, so they are left out of the text and
/// checked instead ([`nothing_on_a_wall`]: on walkable ground, one creature to a cell).
pub(super) fn describe(level: &LevelTemplate) -> String {
    describe_in(&CONTENT, level)
}

/// [`describe`] with `content` (a fixture's: `hidden_cave_tests.rs`).
pub(super) fn describe_in(content: &Content, level: &LevelTemplate) -> String {
    if let Err(e) = nothing_on_a_wall(content, level) {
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
        let def = content.shops().get(shop.kind);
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
                } else if veins.vein_of(t).is_some() {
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

/// The showcase's content with the Depths hiding no doors of their own (no `secret_doors`).
static PLAIN: LazyLock<Content> = LazyLock::new(|| {
    let text = include_str!("../../../../assets/campaigns/showcase/data/dungeons/showcase.toml");
    let without = text.replace("secret_doors = [1, 2]\n", "");
    assert_ne!(without, text, "the depths hide doors");
    let mut files = ContentFiles::builtin();
    files.insert("campaigns/showcase/data/dungeons/showcase.toml", &without);
    Content::load(&files).expect("content")
});

/// `id` from the first seed where the stream hides a door on it and `premise` holds of the same
/// seed's level made without the stream; both levels.
fn hiding(id: &str, premise: impl Fn(&LevelTemplate) -> bool) -> [LevelTemplate; 2] {
    let bare = |seed| generate(&PLAIN, ("showcase", seed), id, Some("vast")).expect("made");
    let (seed, level) = rig_level(&CONTENT, ("showcase", id), Some("vast"), |seed, level| {
        let bare = bare(seed);
        level.secrets.len() > bare.secrets.len() && premise(&bare)
    });
    [level, bare(seed)]
}

/// Rooms levels hide a door or two from a stream of their own: with its secret doors opened, a
/// level is the one generated without any (that each hides a way the level can do without:
/// `check`).
#[test]
fn a_rooms_levels_hidden_doors_opened_give_the_level_made_without_them() {
    let [level, bare] = hiding("depths:1", |_| true);
    let mut opened = level.terrain.clone();
    for (p, secret) in level
        .secrets
        .iter()
        .filter(|(p, _)| !bare.secrets.contains_key(p))
    {
        opened.set(*p, secret.door);
    }
    assert_eq!(opened, bare.terrain);
}

/// A treasure room's doors are hidden either way (its effect's `secret_doors`, `treasury.rs`),
/// not by the stream: the level generated without the stream has them too, the same.
#[test]
fn a_treasure_rooms_doors_are_hidden_without_the_stream() {
    let [level, bare] = hiding("depths:7", |bare| !bare.secrets.is_empty());
    for (p, secret) in &bare.secrets {
        let treasury = bare.in_room(&PLAIN, *p, |e| e.secret_doors.is_some());
        assert!(treasury, "{p:?} hidden without the stream");
        assert_eq!(level.secrets.get(p), Some(secret));
    }
}

/// Arriving on a fresh level, normal eyes without a lantern see more than their own cell:
/// the arrival room has torches, the cave stairs a lamp.
#[test]
fn arrival_is_not_pitch_dark() {
    for scenario in ["test_rooms", "test_caves"] {
        for seed in 0..8 {
            let world = World::new(CONTENT.clone(), scenario, Some(seed)).expect("world");
            let view = world.perception();
            let visible = (0..view.height())
                .flat_map(|y| (0..view.width()).map(move |x| Pos::new(x, y)))
                .filter(|p| view.is_visible(*p))
                .count();
            assert!(
                visible > 9,
                "{scenario} seed {seed}: only {visible} cells visible"
            );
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
    ShopOdds::shared(CONTENT.shops())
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

#[test]
fn a_shops_cases_stand_in_its_corners() {
    let (rooms, odds) = (RoomOdds::shared(CONTENT.room_effects()), shared_shop_odds());
    let (mut canvas, room) = shop_canvas((&rooms, &odds));
    let cells = 40 / usize::from(CONTENT.shops().places.room.get());
    let mut rng = rigged_stream("tests", |r| r.chance(u32::from(odds.chance)));
    shop::place(&mut canvas, &mut rng, &[room]);
    let case = CONTENT.case_terrain().expect("a glass case");
    let corners = [(3, 3), (10, 3), (3, 7), (10, 7)].map(|(x, y)| Pos::new(x, y));
    let stand = |cells: &[Pos]| cells.iter().filter(|&&p| canvas.get(p) == case).count();
    let floor: Vec<Pos> = (3..=7)
        .flat_map(|y| (3..=10).map(move |x| Pos::new(x, y)))
        .collect();
    assert_eq!(stand(&corners), cells.min(4));
    assert_eq!(stand(&floor), stand(&corners), "nowhere else");
}

#[test]
fn a_shops_case_closes_no_way() {
    let (rooms, odds) = (RoomOdds::shared(CONTENT.room_effects()), shared_shop_odds());
    let (mut canvas, room) = shop_canvas((&rooms, &odds));
    canvas.up = Some(Pos::new(6, 9));
    canvas.set(Pos::new(6, 9), canvas.pal.stairs_up);
    // The cell under the first corner is reached through that corner alone.
    let corner = Pos::new(3, 3);
    for p in [Pos::new(4, 4), Pos::new(3, 5)] {
        canvas.set(p, canvas.pal.wall);
    }
    let mut rng = rigged_stream("tests", |r| r.chance(u32::from(odds.chance)));
    shop::place(&mut canvas, &mut rng, &[room]);
    let case = CONTENT.case_terrain().expect("a glass case");
    assert_ne!(canvas.get(corner), case);
    assert_eq!(canvas.get(Pos::new(10, 3)), case, "the next corner has one");
}

/// Every kind generated levels draw is in the shared odds; a town's own never is.
#[test]
fn the_shared_shop_odds_draw_every_generated_kind_and_no_other() {
    let shops = CONTENT.shops();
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
    let shops = CONTENT.shops();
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
    let shops = CONTENT.shops();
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

/// The built-in content plus two branches with odds of their own: one whose special rooms are only
/// ever springs and that has no shops, rooms on top and caves below; one that always tries for a
/// general store kept by a kobold, Durin, and has no special rooms.
static FIXTURE: LazyLock<Content> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    let fixture = "\n\
         [[dungeon]]\nid = \"fixture_springs\"\ndepth = 2\n[dungeon.level]\ngenerator = { kind = \"voronoi\" }\n\
         size = [80, 21]\n\
         danger = 1\npopulation = [\"rat\"]\npopulation_count = 0\nspawn = { chance = 0 }\n\
         room_effects = { chance = 60, per_level = 3, favoured = { spring = 100 } }\n\
         shops = { chance = 0 }\n\
         [[dungeon.levels]]\nfrom = 2\ngenerator = { kind = \"caves\" }\nsize = [100, 40]\n\
         [[dungeon]]\nid = \"fixture_traders\"\ndepth = 1\n[dungeon.level]\ngenerator = { kind = \"voronoi\" }\n\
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
    let shops = FIXTURE.shops();
    let store = shops.id("general_store").expect("general store");
    let kobold = FIXTURE.creature_id("kobold").expect("kobold");
    let level = traders_floor();
    let shop = level.shops.first().expect("a shop");
    assert_eq!((shop.kind, shop.keeper.as_str()), (store, "Durin"));
    let keeper = (level.creatures.iter())
        .find(|c| c.pos == shop.post)
        .expect("a keeper at the post");
    assert_eq!(keeper.creature, kobold);
    let purse = Stack::new(shops.currency, shops.get(store).purse.at(1));
    let kit = [shops.keeper.carry.clone(), vec![purse]].concat();
    assert_eq!(
        keeper.carry, kit,
        "the shared keeper's kit and the trade's purse"
    );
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
    let shared_shops = crate::content::ShopOdds::shared(CONTENT.shops());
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

/// The shared vaults.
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
/// creatures shun (a proptest seed had a mimic standing in one). Every chest a mimic, one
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

/// What generation lays or stands somewhere, against the terrain it ends on: objects lie and
/// creatures stand on walkable terrain, one creature to a cell; every chest is shut chest terrain
/// with nothing lying on it; traps and locks are on walkable ground, a door, or a chest.
pub(super) fn nothing_on_a_wall(content: &Content, level: &LevelTemplate) -> Result<(), String> {
    let terrain = |p: &Pos| content.terrain(level.terrain[*p]);
    let chest = |p: &Pos| level.chests.contains_key(p);
    let mut stood = BTreeSet::new();
    let wrong = (level.objects.iter())
        .filter(|(p, pile)| !terrain(p).walkable || pile.is_empty() || chest(p))
        .map(|(p, _)| ("objects", *p))
        .chain(
            (level.creatures.iter().map(|c| c.pos))
                .filter(|p| !terrain(p).walkable || !stood.insert(*p))
                .map(|p| ("a creature", p)),
        )
        .chain(
            (level.chests.keys())
                .filter(|p| !terrain(p).is_shut_chest())
                .map(|p| ("a chest", *p)),
        )
        .chain(
            (level.traps.keys().chain(level.locks.keys()))
                .filter(|p| !terrain(p).walkable && !terrain(p).is_door() && !chest(p))
                .map(|p| ("a trap or lock", *p)),
        )
        .next();
    wrong.map_or(Ok(()), |(what, p)| {
        Err(format!("{what} at {p} on {}", terrain(&p).id))
    })
}

/// A branch offers a random vault on one floor in four, so none repeats within four floors, and the
/// deal is the same every time it is asked.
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
