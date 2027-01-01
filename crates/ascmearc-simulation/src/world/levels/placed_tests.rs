//! Location squares and hand-made levels stamped in their chunks (`docs/design/continuous-world.md`
//! §9.3, §9.4, §13 O16): a location's entrance in its square, leading on; a hidden
//! one plain ground until revealed; Cēaptūn in its chunk, joined to the land on every side by its
//! roads, its cellars' way down, its servant, and its shops' restocking while the chunk is stored;
//! its outskirts, the town's own place, their houses reached from the square.

use crate::chunk::{CHUNK, Chunk};
use crate::content::{LevelTemplate, SURFACE};
use crate::geom::{Dir, Pos};
use crate::test_support::walk::{cell, go, hidden_at, middle};
use crate::test_support::{replays_and_saves, run, scene, stand_at, world};
use crate::world::Departed;
use crate::world::World;
use crate::world::people::shop::ShopStatus;
use crate::world::turn::record::Residency;

/// The showcase's Hall, a location square beside the walk's start, leading to the hub.
const HALL: Chunk = Chunk::new(46, 23);
/// Cēaptūn's square on the Ascmearc's map.
const CEAPTUN: Chunk = Chunk::new(22, 10);
/// Cēaptūn's outskirts (`data/world.toml`): the squares north and south of the town's,
/// along the north and south roads, holding its private houses.
const OUTSKIRTS: [Chunk; 2] = [Chunk::new(22, 9), Chunk::new(22, 11)];
/// Wulfeshol's square in Deorcholt.
const WULFESHOL: Chunk = Chunk::new(10, 79);

/// The walk anchored at chunk `c`, its focus made.
fn walk_at(c: Chunk) -> World {
    let mut w = world("walk");
    go(&mut w, c);
    w
}

/// A run of the Ascmearc (it starts on the map) taken onto its surface, `world:0`, arriving in
/// the middle of chunk `c`: its focus made there as an arrival makes it.
fn ascmearc_at(mut w: World, c: Chunk) -> World {
    let (campaign, now) = (w.state.campaign.clone(), w.state.time);
    let surface = super::surface::world_level(&w.content, (&campaign, 0, now)).expect("a surface");
    w.state.insert_level(surface);
    w.travel(SURFACE, Some(middle(c))).expect("on the surface");
    w
}

/// The terrain id at `p` of the run's level.
fn id_at(w: &World, p: Pos) -> &str {
    let t = w.state.current().terrain.get(p).expect("loaded");
    &w.content.terrain(*t).id
}

/// Cēaptūn's map, and where its top-left cell lies in the world: centred in its chunk.
fn ceaptun(w: &World) -> (&LevelTemplate, Pos) {
    let level = w.content.level("ceaptun").expect("Cēaptūn");
    let (lw, lh) = (level.terrain.width(), level.terrain.height());
    (level, cell(CEAPTUN, (CHUNK - lw) / 2, (CHUNK - lh) / 2))
}

/// Cell `p` of Cēaptūn's map, in the world.
fn in_town(w: &World, p: Pos) -> Pos {
    let (_, o) = ceaptun(w);
    Pos::new(o.x + p.x, o.y + p.y)
}

#[test]
fn an_entrance_with_no_floor_under_it_stands_in_the_middle_and_leads_on() {
    let mut w = walk_at(HALL);
    assert_eq!(w.state.current().residency(HALL), Residency::Loaded);
    let at = middle(HALL);
    assert_eq!(id_at(&w, at), "hall");
    let link = w
        .state
        .current()
        .stairs_at(at)
        .expect("the way down")
        .clone();
    assert_eq!(link.to.as_deref(), Some("hub"));
    stand_at(&mut w, at);
    run(&mut w, "descend");
    assert_eq!(w.state.current_level, "hub");
}

#[test]
fn a_hidden_locations_square_is_plain_ground_until_revealed() {
    let content = scene("").with_a_hidden_stair().content();
    let run_of = || World::new(content.clone(), "ascmearc", None).expect("a run");
    let mut w = ascmearc_at(run_of(), WULFESHOL);
    let at = hidden_at(&w, "wulfeshol");
    assert_eq!(w.state.current().residency(WULFESHOL), Residency::Loaded);
    assert_ne!(id_at(&w, at), "cave_mouth");
    assert!(w.state.current().stairs_at(at).is_none());
    let called = |w: &World| w.state.current().record_at(at).name;
    let land = called(&w);
    run(&mut w, "reveal:wulfeshol");
    assert_eq!(id_at(&w, at), "cave_mouth");
    let place: crate::lang::Arg =
        crate::content::place_word::hidden("ascmearc", "wulfeshol").into();
    let place = crate::ident::Name::new(place);
    assert_ne!(land, place, "the land's name until found");
    assert_eq!(called(&w), place);
    // Found before its square was made, too.
    let mut far = run_of();
    run(&mut far, "reveal:wulfeshol");
    assert_eq!(called(&ascmearc_at(far, WULFESHOL)), place);
    let link = w.state.current().stairs_at(at).expect("the way down");
    assert_eq!(link.to.as_deref(), Some("wulfeshol:1"));
}

#[test]
fn ceaptuns_chunk_joins_the_land_on_all_four_sides() {
    let w = ascmearc_at(world("ascmearc"), CEAPTUN);
    let level = w.state.current();
    let (town, _) = ceaptun(&w);
    let start = in_town(&w, town.player_start.expect("the square"));
    // Everything walkable in the chunk joined to the square, eight ways, doors opened.
    let inside = |p: Pos| Chunk::of(p) == CEAPTUN;
    let open = |p: Pos| {
        (level.terrain.get(p)).is_some_and(|t| {
            let def = w.content.terrain(*t);
            def.walkable || def.is_closed_door()
        })
    };
    let mut seen = std::collections::BTreeSet::from([start]);
    let mut queue = vec![start];
    while let Some(p) = queue.pop() {
        for d in Dir::ALL {
            let q = p.step(d);
            if inside(q) && open(q) && seen.insert(q) {
                queue.push(q);
            }
        }
    }
    for side in [Dir::N, Dir::E, Dir::S, Dir::W] {
        let across = seen.iter().any(|p| {
            let q = p.step(side);
            !inside(q) && open(q)
        });
        assert!(across, "no way from the square out of its {side:?} side");
    }
}

#[test]
fn a_stamped_levels_road_port_lines_up_with_its_road_end() {
    let w = ascmearc_at(world("ascmearc"), CEAPTUN);
    let (town, _) = ceaptun(&w);
    let (lw, lh) = (town.terrain.width(), town.terrain.height());
    let road = w.content.terrain_id("dirt_road").expect("dirt road");
    let o = CEAPTUN.origin();
    // Each side's road end on the map, and the rim cells in line with it: the chunk's own rim
    // and the neighbour's facing rim are road there.
    let sides = [
        (Dir::N, Pos::new(0, 0), (1, 0), lw),
        (Dir::S, Pos::new(0, lh - 1), (1, 0), lw),
        (Dir::W, Pos::new(0, 0), (0, 1), lh),
        (Dir::E, Pos::new(lw - 1, 0), (0, 1), lh),
    ];
    for (side, from, (dx, dy), len) in sides {
        let end = (0..len)
            .map(|k| Pos::new(from.x + dx * k, from.y + dy * k))
            .find(|p| town.terrain.get(*p) == Some(&road))
            .unwrap_or_else(|| panic!("a road end on Cēaptūn's {side:?} edge"));
        let at = in_town(&w, end);
        let rim = match side {
            Dir::N => Pos::new(at.x, o.y),
            Dir::S => Pos::new(at.x, o.y + CHUNK - 1),
            Dir::W => Pos::new(o.x, at.y),
            _ => Pos::new(o.x + CHUNK - 1, at.y),
        };
        let beside = Pos::new(rim.x + dx, rim.y + dy);
        for p in [rim, beside, rim.step(side), beside.step(side)] {
            assert_eq!(id_at(&w, p), "dirt_road", "{side:?}: {p:?}");
        }
    }
}

/// Winners enough that the square's pedestals are full and the reeve's trapdoor opens.
fn winners(n: usize) -> Vec<Departed> {
    (0..n)
        .rev()
        .map(|k| Departed {
            name: format!("Victor{k}"),
            race: "human".into(),
            class: "warrior".into(),
            ending: "over_beorggeat".into(),
            record: "Left the Ascmearc over Beorggeat with the ducal ring.".into(),
            score: Some(1000 - k as u32),
        })
        .collect()
}

#[test]
fn ceaptuns_stamped_cellar_stairs_lead_to_the_cellars() {
    let mut w = world("ascmearc");
    w.set_graveyard(Vec::new(), winners(22));
    let mut w = ascmearc_at(w, CEAPTUN);
    let trapdoor = in_town(&w, Pos::new(63, 27));
    assert_eq!(id_at(&w, trapdoor), "cellar_stairs");
    let link = w.state.current().stairs_at(trapdoor).expect("the way down");
    assert_eq!(link.to.as_deref(), Some("ceaptun_cellar_01"));
    stand_at(&mut w, trapdoor);
    run(&mut w, "descend");
    assert_eq!(w.state.here().id, "ceaptun_cellar_01");
}

#[test]
fn a_stored_chunks_burial_is_out_of_the_state_hash() {
    let bare = ascmearc_at(world("ascmearc"), CEAPTUN);
    let mut w = world("ascmearc");
    w.set_graveyard(Vec::new(), winners(22));
    let mut w = ascmearc_at(w, CEAPTUN);
    let trapdoor = in_town(&w, Pos::new(63, 27));
    let away = Chunk::new(CEAPTUN.x + 6, CEAPTUN.y);
    let mut worlds = [bare, w.clone()];
    for w in &mut worlds {
        go(w, away);
        assert_eq!(w.state.current().residency(CEAPTUN), Residency::Stored);
    }
    let [bare, stored] = &mut worlds;
    assert_eq!(stored.state_hash(), bare.state_hash());
    // Loaded back, the dead lie as they did.
    go(stored, CEAPTUN);
    go(&mut w, CEAPTUN);
    let (a, b) = (stored.state.current(), w.state.current());
    assert_eq!(id_at(stored, trapdoor), "cellar_stairs");
    assert!(a.stairs_at(trapdoor).is_some());
    assert_eq!((&a.buried, &a.graves), (&b.buried, &b.graves));
    assert!((a.buried.keys()).all(|&p| a.terrain.get(p) == b.terrain.get(p)));
}

#[test]
fn a_burial_ground_stamped_before_the_graveyard_is_given_is_filled() {
    let mut given = world("ascmearc");
    given.set_graveyard(Vec::new(), winners(22));
    let given = ascmearc_at(given, CEAPTUN);
    let mut stamped = ascmearc_at(world("ascmearc"), CEAPTUN);
    stamped.set_graveyard(Vec::new(), winners(22));
    let (a, b) = (stamped.state.current(), given.state.current());
    assert!(!b.buried.is_empty(), "the winners stand");
    assert_eq!((&a.buried, &a.graves), (&b.buried, &b.graves));
    let trapdoor = in_town(&given, Pos::new(63, 27));
    assert_eq!(a.stairs_at(trapdoor), b.stairs_at(trapdoor));
    assert_eq!(id_at(&stamped, trapdoor), "cellar_stairs");
}

#[test]
fn travel_to_a_stamped_level_arrives_in_its_square() {
    let mut w = ascmearc_at(world("ascmearc"), CEAPTUN);
    let start = in_town(&w, ceaptun(&w).0.player_start.expect("its start"));
    run(&mut w, "travel:ceaptun");
    assert_eq!(w.state.current_level, SURFACE);
    assert!(!w.state.levels.contains_key("ceaptun"), "made once");
    assert!(w.player_pos().chebyshev(start) <= 1, "{:?}", w.player_pos());
}

#[test]
fn a_stamped_levels_hidden_location_goes_by_its_own_maps_name() {
    let table = "campaigns/ascmearc/levels/ceaptun.toml";
    let hidden = r#""x" = { terrain = "grass", hidden = { id = "hollow", terrain = "cellar_stairs", to = "ceaptun_cellar_01", name = "the Hollow" } }"#;
    let scene = scene("").edit(table, r#""x" = "dead_tree""#, hidden);
    let mut w = ascmearc_at(scene.world_of("ascmearc"), CEAPTUN);
    let (at, _) = (w.content.hidden_location("ascmearc", "hollow")).expect("hidden");
    run(&mut w, "reveal:hollow");
    let link = (w.state.current().stairs_at(in_town(&w, at))).expect("the way down");
    let name = crate::content::place_word::hidden("ceaptun", "hollow");
    assert_eq!(link.name, Some(name.into()));
}

/// An aristocrat's run of the Ascmearc: the Stipend from level one.
fn aristocrat() -> World {
    let spec: crate::character::CharacterSpec = "human,aristocrat".parse().expect("a character");
    let content = crate::test_support::CONTENT.clone();
    let book = content.talents();
    let heritage = book.tree_id("heritage").expect("heritage");
    let draft = World::draft(content.clone(), "ascmearc", None, &spec).expect("a draft");
    let mut picks: Vec<String> = Vec::new();
    loop {
        let (left, offers) = draft.creation_offers(&picks).expect("the picks hold");
        if left == 0 {
            break;
        }
        let (id, ways) = (offers.iter())
            .find(|(id, _)| book.get(*id).tree != heritage)
            .expect("a talent to pick");
        picks.push(crate::world::pick_text(
            &book.get(*id).id,
            ways[0].as_deref(),
        ));
    }
    let spec = spec.with_talents(picks);
    World::start_run(content, "ascmearc", None, Some(&spec), None, true).expect("a run")
}

#[test]
fn the_stipend_servant_stands_at_its_stamped_cell_once_the_chunk_is_committed() {
    let w = ascmearc_at(aristocrat(), CEAPTUN);
    let content = w.content();
    let servant = (w.state.actors.values())
        .find(|a| {
            (content.dialogue_of(a.creature, a.rare().npc.as_deref()))
                .is_some_and(|d| content.dialogue(d).stipend.is_some())
        })
        .expect("the servant");
    assert_eq!(servant.level.as_str(), SURFACE);
    assert_eq!(servant.pos, in_town(&w, Pos::new(50, 4)));
}

#[test]
fn a_shop_on_a_stored_chunk_is_not_marked_restocked() {
    let mut w = ascmearc_at(world("ascmearc"), CEAPTUN);
    let town = |w: &World| -> Vec<u8> {
        let level = w.state.current();
        (level.shops.iter())
            .filter(|s| Chunk::of(s.min) == CEAPTUN)
            .map(|s| s.stocked)
            .collect()
    };
    let before = town(&w);
    assert!(!before.is_empty(), "Cēaptūn's shops");
    // Far down the east road: the town's chunk is stored.
    go(&mut w, Chunk::new(CEAPTUN.x + 6, CEAPTUN.y));
    assert_eq!(w.state.current().residency(CEAPTUN), Residency::Stored);
    run(&mut w, "xp:2500");
    assert!(w.player_level() > 1);
    assert_eq!(town(&w), before);
    // Back in town, they catch up.
    go(&mut w, CEAPTUN);
    let level = w.player_level();
    assert!(town(&w).iter().all(|&s| s == level), "{:?}", town(&w));
}

#[test]
fn a_run_come_down_into_ceaptuns_square_replays() {
    let actions = format!(
        "goto:{},{} descend wait move:E move:E move:S wait",
        CEAPTUN.x, CEAPTUN.y
    );
    let (w, _) = replays_and_saves(world("ascmearc"), &actions);
    assert_eq!(Chunk::of(w.player_pos()), CEAPTUN);
}

#[test]
fn the_outskirts_are_the_towns_own_place() {
    // An item level the land round it does not have.
    let table = "campaigns/ascmearc/levels/ceaptun.toml";
    let scene = scene("").edit(table, "item_level = 1", "item_level = 5");
    let w = ascmearc_at(scene.world_of("ascmearc"), CEAPTUN);
    let level = w.state.current();
    let town = level.record_at(middle(CEAPTUN));
    assert_eq!(town.item_level, 5);
    for c in OUTSKIRTS {
        let r = level.record_at(middle(c));
        assert_eq!((r.id, &r.name), (town.id, &town.name), "{c:?}");
        assert_eq!(r.item_level, town.item_level, "{c:?}");
    }
}

#[test]
fn each_outskirt_house_has_its_townsfolk_at_home_reached_from_the_square() {
    let w = ascmearc_at(world("ascmearc"), CEAPTUN);
    let level = w.state.current();
    let (town, _) = ceaptun(&w);
    let start = in_town(&w, town.player_start.expect("the square"));
    // Everything walkable of the focus joined to the square, eight ways, doors opened.
    let open = |p: Pos| {
        (level.terrain.get(p)).is_some_and(|t| {
            let def = w.content.terrain(*t);
            def.walkable || def.is_closed_door()
        })
    };
    let mut seen = std::collections::BTreeSet::from([start]);
    let mut queue = vec![start];
    while let Some(p) = queue.pop() {
        for d in Dir::ALL {
            let q = p.step(d);
            if open(q) && seen.insert(q) {
                queue.push(q);
            }
        }
    }
    let ceaptun = w.content.factions().id("ceaptun");
    for c in OUTSKIRTS {
        let folk: Vec<Pos> = (w.state.actors.values())
            .filter(|a| a.level == SURFACE && Chunk::of(a.pos) == c)
            .filter(|a| a.faction(&w.content) == ceaptun)
            .map(|a| a.pos)
            .collect();
        assert!(!folk.is_empty(), "nobody at home in {c:?}");
        for p in folk {
            assert!(
                seen.contains(&p),
                "{p:?} in {c:?} is cut off from the square"
            );
        }
    }
}

#[test]
fn an_outrage_in_the_outskirts_turns_the_town_and_shuts_its_shops() {
    let mut w = ascmearc_at(world("ascmearc"), CEAPTUN);
    stand_at(&mut w, middle(OUTSKIRTS[0]));
    w.outrage_town_here();
    let faction = w.content.factions().id("ceaptun").expect("the town's folk");
    assert!(w.state.progress.turned_factions.contains(&faction));
    let shops: Vec<_> = (w.state.current().shops.iter())
        .filter(|s| Chunk::of(s.min) == CEAPTUN)
        .map(|s| s.status)
        .collect();
    assert!(!shops.is_empty(), "Cēaptūn's shops");
    assert!(
        shops.iter().all(|s| *s == ShopStatus::Outraged),
        "{shops:?}"
    );
}

#[test]
fn the_towns_trade_talk_is_heard_in_its_outskirts() {
    let mut w = ascmearc_at(world("ascmearc"), CEAPTUN);
    stand_at(&mut w, middle(OUTSKIRTS[1]));
    let villager = w.content.creature_id("villager").expect("villagers");
    let d = w.content.dialogue_of(villager, None).expect("they talk");
    let d = w.content.dialogue(d).clone();
    let economy = d.economy.clone().expect("trade talk");
    assert_eq!(w.economy_lines(&d), economy.hard.as_slice());
}

#[test]
fn a_rite_in_the_outskirts_asks_first() {
    let mut w = ascmearc_at(world("ascmearc"), CEAPTUN);
    stand_at(&mut w, middle(OUTSKIRTS[0]));
    let defile = crate::ability::Ability::Spell(w.content.spell_id("defile").expect("Defile"));
    assert!(w.perception().rite_turns_town(defile));
}

/// Mylenburna's squares on the map either side of Cēaptūn's: the one that runs into the town's
/// square, and the one the town's square runs on into.
const BROOK: [Chunk; 2] = [Chunk::new(23, 11), Chunk::new(23, 9)];

/// Cēaptūn's mill race is Mylenburna's course through the town, for every seed (the
/// course is held to the race's ends whatever the winding): the race's water (or its ice, in the
/// winter the run starts in) runs on, unbroken, into the brook's squares upstream and
/// downstream.
#[test]
fn ceaptuns_race_runs_on_as_its_brook() {
    for seed in [1, 2] {
        let mut w = world("ascmearc");
        w.reseed(seed);
        race_runs_on(&ascmearc_at(w, CEAPTUN), seed);
    }
}

/// [`ceaptuns_race_runs_on_as_its_brook`] for the run `w` made with `seed`.
fn race_runs_on(w: &World, seed: u64) {
    let level = w.state.current();
    let (town, _) = ceaptun(w);
    let race = (town.terrain.iter())
        .find(|(_, t)| w.content.terrain(**t).id == "running_water")
        .map(|(p, _)| in_town(w, p))
        .expect("the race");
    let wet = |p: Pos| {
        (level.terrain.get(p)).is_some_and(|t| {
            let id = w.content.terrain(*t).id.as_str();
            id.ends_with("water") || id.ends_with("ice") || id == "bridge"
        })
    };
    let mut seen = std::collections::BTreeSet::from([race]);
    let mut queue = vec![race];
    while let Some(p) = queue.pop() {
        for d in Dir::ALL {
            let q = p.step(d);
            if wet(q) && seen.insert(q) {
                queue.push(q);
            }
        }
    }
    for brook in BROOK {
        assert!(
            seen.iter().any(|p| Chunk::of(*p) == brook),
            "seed {seed}: the race's water does not run on into the brook's square {brook:?}"
        );
    }
}
