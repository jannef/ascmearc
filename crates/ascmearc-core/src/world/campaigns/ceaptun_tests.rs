//! Cēaptūn, the Ascmearc's market town (#336; docs/design/campaign.md §6): entered from its
//! overworld cell and left by its edge, its two shops and their goods (and nothing sold before
//! #1248 left unsold), the crossroads at its centre (#3300), the town's animals (never a quest's kill), everyone in it at
//! peace with the player, the Mynster a sanctuary where Sister Hild cures and mends for gold, the
//! people known by their proper names, Eadric the smith teaching Metalcraft (#1394), Godgifu's rumours (never a reveal; the ways they mark are `rumour_tests.rs`), the dev scenario, and
//! a replay.

use crate::action::parse_actions;
use crate::content::{ContentFiles, DialogueId, ServiceKind, Stance};
use crate::dump::{self, Layer};
use crate::perception::CellView;
use crate::replay::Replay;
use crate::test_support::{run as act, texts};
use crate::world::*;
use std::sync::LazyLock;

const SCENARIO: &str =
    include_str!("../../../../../assets/campaigns/ascmearc/scenarios/ceaptun.toml");
const TOWN_CELL: Pos = Pos::new(18, 28);
const START: Pos = Pos::new(46, 17);
const HILD: Pos = Pos::new(27, 25);
const GODGIFU: Pos = Pos::new(56, 5);
const LEOFRIC: Pos = Pos::new(60, 26);
const WULFRUN: Pos = Pos::new(72, 26);
/// Eadric the smith, the smithy's keeper, at his post.
const EADRIC: Pos = Pos::new(39, 8);
/// Ceolred, his apprentice, beside the smith's fire.
const CEOLRED: Pos = Pos::new(36, 4);

/// Built-in content with nobody hungering (a disease takes days to show).
/// The dev scenario carries no pack; the tests give the player 60 gold, a cure's price.
static CONTENT: LazyLock<Arc<Content>> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    files.remove("data/hunger.toml");
    let text = format!("{SCENARIO}carry = [\"gold_coin*60\"]\n");
    files.insert("campaigns/ascmearc/scenarios/ceaptun.toml", &text);
    Arc::new(Content::load(&files).expect("builtin content"))
});

fn town() -> World {
    World::new(CONTENT.clone(), "ceaptun", None).expect("a run in Cēaptūn")
}

fn put_player(world: &mut World, at: Pos) {
    let id = world.state.player;
    world.state.actors.get_mut(&id).expect("player").pos = at;
    world.perceive(&mut Vec::new());
}

fn gold(world: &World) -> u32 {
    let coin = world.content().object_id("gold_coin").expect("gold");
    crate::world::people::shop::count_of(&world.state().player().inventory, coin)
}

/// The creature on `at` in the town.
fn who(world: &World, at: Pos) -> ActorId {
    (world.state.actor_at("ceaptun", at))
        .expect("someone there")
        .id
}

#[test]
fn the_town_is_come_down_into_from_its_map_cell_and_left_by_the_quick_leave() {
    let mut w = World::new(CONTENT.clone(), "ascmearc", None).expect("the Ascmearc");
    act(&mut w, "move:E*6");
    assert_eq!(w.player_pos(), TOWN_CELL);
    // Said on arriving; the early snow slows the walk, so weather news may follow it.
    assert!(
        texts(&w)
            .iter()
            .any(|t| t == "The way into Cēaptūn is here.")
    );
    // The town is its square of the walk (`world/levels/walk_map.rs`).
    act(&mut w, "descend");
    assert_eq!(w.state.current_level, crate::content::SURFACE);
    let square = crate::chunk::Chunk::new(TOWN_CELL.x, TOWN_CELL.y);
    assert_eq!(crate::chunk::Chunk::of(w.player_pos()), square);
    let words = texts(&w);
    assert!(words.contains(&"Market day in Cēaptūn: the square is loud.".to_string()));
    assert!(words.contains(&"You enter Cēaptūn.".to_string()));
    // No stairs up anywhere: `<` goes up to the map at the town's cell.
    act(&mut w, "ascend");
    assert_eq!(w.state.current_level, "ascmearc");
    assert_eq!(w.player_pos(), TOWN_CELL);
    assert_eq!(texts(&w).last().unwrap(), "You return to the Ascmearc.");
}

#[test]
fn two_shops_lay_out_only_what_they_trade() {
    let w = town();
    let shops = CONTENT.shops().expect("shops");
    let level = w.state.current();
    let kinds: Vec<&str> = (level.shops.iter())
        .map(|s| shops.get(s.kind).id.as_str())
        .collect();
    assert_eq!(kinds, ["town_store", "smithy"]);
    for shop in &level.shops {
        let def = shops.get(shop.kind);
        let goods: Vec<&Stack> = (level.objects.iter())
            .filter(|(p, _)| shop.contains(**p))
            .flat_map(|(_, pile)| pile)
            .collect();
        assert!(goods.len() >= 8, "{}: {} stacks", def.id, goods.len());
        for stack in goods {
            let name = &CONTENT.object(stack.object).id;
            assert!(
                shops.buys(&CONTENT, shop.kind, stack),
                "{} lays out {name}, which it does not trade",
                def.id
            );
        }
        let keeper = &w.state.actors[&shop.keeper];
        assert_eq!(keeper.pos, shop.post, "{}'s keeper at the post", def.id);
    }
    // Angelica root, the remedy, in the general store.
    let root = CONTENT.object_id("angelica_root").expect("root");
    let selling: Vec<&str> = (level.shops.iter())
        .filter(|s| {
            (level.objects.iter())
                .any(|(p, pile)| s.contains(*p) && pile.iter().any(|st| st.object == root))
        })
        .map(|s| shops.get(s.kind).id.as_str())
        .collect();
    assert_eq!(selling, ["town_store"]);
    // Arms and armour at the smithy, the rest at the general store, and nothing the four shops
    // before #1248 sold is missing.
    let sold_at = |id: &str| -> Vec<&str> {
        let object = CONTENT.object_id(id).expect(id);
        (level.shops.iter())
            .filter(|s| {
                (level.objects.iter())
                    .any(|(p, pile)| s.contains(*p) && pile.iter().any(|st| st.object == object))
            })
            .map(|s| shops.get(s.kind).id.as_str())
            .collect()
    };
    for id in [
        "dagger",
        "quarterstaff",
        "sling",
        "short_bow",
        "arrow",
        "leather_jerkin",
        "small_shield",
        "short_sword",
        "long_sword",
        "spear",
        "war_hammer",
        "hand_axe",
        "mace",
        "battle_axe",
        "javelin",
        "bolt",
        "leather_cap",
        "iron_helm",
        "padded_coat",
        "studded_leather",
        "chain_mail",
        "buckler",
        "large_shield",
        "leather_gloves",
        "leather_boots",
        "iron_shod_boots",
    ] {
        assert_eq!(sold_at(id), ["smithy"], "{id}");
    }
    for id in [
        "wool_cloak",
        "travelling_cloak",
        "fur_cloak",
        "potion_of_healing",
        "angelica_root",
        "rope",
        "candle",
        "scroll_of_light",
        "scroll_of_identify",
        "ration",
        "bread",
        "dried_meat",
        "apple",
        "pick_axe",
    ] {
        assert_eq!(sold_at(id), ["town_store"], "{id}");
    }
    // The two kinds are the town's own: no generated level draws them.
    let shared = crate::content::ShopOdds::shared(shops);
    for id in ["town_store", "smithy"] {
        let kind = (0..shops.defs().len())
            .map(|i| crate::content::ShopId(i as u8))
            .find(|&k| shops.get(k).id == id)
            .expect(id);
        assert!(!shared.kinds.contains(&kind), "{id} is generated");
    }
}

/// The crossroads at the town's centre (#3300): the north and south road ends lie on one line of
/// road from edge to edge (dirt road at the edges, flagstones in town), the west and east ones on
/// another, so the two roads cross on the square.
#[test]
fn the_four_roads_cross_at_the_centre() {
    let w = town();
    let level = w.state.current();
    let (lw, lh) = (level.terrain.width(), level.terrain.height());
    let id = |p: Pos| CONTENT.terrain(level.terrain[p]).id.as_str();
    let road = |p: Pos| matches!(id(p), "dirt_road" | "flagstones" | "bridge");
    let ends = |edge: Vec<Pos>| -> Vec<Pos> {
        edge.into_iter().filter(|p| id(*p) == "dirt_road").collect()
    };
    let north = ends((0..lw).map(|x| Pos::new(x, 0)).collect());
    let south = ends((0..lw).map(|x| Pos::new(x, lh - 1)).collect());
    let west = ends((0..lh).map(|y| Pos::new(0, y)).collect());
    let east = ends((0..lh).map(|y| Pos::new(lw - 1, y)).collect());
    let xs: Vec<i32> = north.iter().map(|p| p.x).collect();
    let ys: Vec<i32> = west.iter().map(|p| p.y).collect();
    assert_eq!(
        xs,
        south.iter().map(|p| p.x).collect::<Vec<_>>(),
        "N and S in line"
    );
    assert_eq!(
        ys,
        east.iter().map(|p| p.y).collect::<Vec<_>>(),
        "W and E in line"
    );
    for &x in &xs {
        for y in 0..lh {
            assert!(road(Pos::new(x, y)), "the N-S road broken at ({x}, {y})");
        }
    }
    for &y in &ys {
        for x in 0..lw {
            assert!(road(Pos::new(x, y)), "the W-E road broken at ({x}, {y})");
        }
    }
    // They cross on the square, by the arrival.
    assert!(xs.contains(&START.x), "the arrival on the crossing's line");
}

/// Furniture cuts no one off (#3220): from the square, through the doors, every walkable cell of
/// the town this side of the mill race is reached, so every room stays whole, and with it every
/// townsman, keeper's post, and shop's goods.
#[test]
fn furniture_cuts_no_room_in_two() {
    let w = town();
    let level = w.state.current();
    let passable = |p: Pos| {
        level.terrain.get(p).is_some_and(|t| {
            let t = CONTENT.terrain(*t);
            t.walkable || t.opens_to.is_some()
        })
    };
    let mut reached = std::collections::BTreeSet::from([START]);
    let mut todo = vec![START];
    while let Some(p) = todo.pop() {
        for dir in Dir::ALL {
            let q = p.step(dir);
            if passable(q) && reached.insert(q) {
                todo.push(q);
            }
        }
    }
    let race = 86;
    for y in 0..level.terrain.height() {
        for x in 0..race {
            let p = Pos::new(x, y);
            if passable(p) {
                assert!(reached.contains(&p), "{p:?} is cut off from the square");
            }
        }
    }
    for actor in w.state.actors.values().filter(|a| a.level == "ceaptun") {
        assert!(reached.contains(&actor.pos), "{:?} is cut off", actor.pos);
    }
    for shop in &level.shops {
        assert!(reached.contains(&shop.post), "{:?} is cut off", shop.post);
    }
    for p in level.objects.keys() {
        assert!(reached.contains(p), "the goods on {p:?} are cut off");
    }
}

/// The dogs and cats of Cēaptūn and Holtwīc and Holtwīc's hens (#1248) are at peace with the
/// player, and no quest of any campaign, fixed or rolled (with every branch open), ever has
/// them killed.
#[test]
fn the_town_animals_are_never_a_quests_kill() {
    use crate::content::Goal;
    let animals: Vec<_> = ["hound", "cat", "chicken"]
        .map(|id| CONTENT.creature_id(id).expect(id))
        .to_vec();
    let w = town();
    let player = w.state.player;
    let kinds = |w: &World, level: &str| -> Vec<String> {
        let mut kinds: Vec<String> = (w.state.actors.values())
            .filter(|a| a.level == level && animals.contains(&a.creature))
            .map(|a| {
                assert_ne!(w.stance(a.id, player), Stance::Hostile);
                CONTENT.creature(a.creature).id.clone()
            })
            .collect();
        kinds.sort();
        kinds
    };
    assert_eq!(kinds(&w, "ceaptun"), ["cat", "cat", "hound", "hound"]);
    for def in CONTENT.quests() {
        if let Goal::Kill { target, .. } = &def.goal {
            for &a in &animals {
                assert!(!target.has(&CONTENT, a), "{}", def.id);
            }
        }
        for candidate in def.candidates(&CONTENT, &|_| true) {
            let members: Vec<_> = match candidate.target.strip_prefix("trait:") {
                Some(tag) => CONTENT.kinds_in(tag, def.campaign.as_deref()).collect(),
                None => CONTENT.creature_id(&candidate.target).into_iter().collect(),
            };
            for a in &animals {
                assert!(
                    !members.contains(a),
                    "{} draws {}",
                    def.id,
                    candidate.target
                );
            }
        }
    }
}

#[test]
fn everyone_in_town_is_at_peace_with_the_player() {
    let w = town();
    let player = w.state.player;
    let others: Vec<&Actor> = (w.state.actors.values())
        .filter(|a| a.level == "ceaptun" && a.id != player)
        .collect();
    assert!(!others.is_empty(), "the townsfolk");
    for actor in others {
        assert_ne!(
            w.stance(actor.id, player),
            Stance::Hostile,
            "{} at {:?}",
            CONTENT.creature(actor.creature).id,
            actor.pos
        );
    }
    assert_eq!(w.danger("ceaptun"), 0, "nothing comes to the town");
}

#[test]
fn ceolred_the_apprentice_stands_in_the_smithy_at_peace_and_keeps_no_shop() {
    let mut w = town();
    let id = who(&w, CEOLRED);
    assert_eq!(w.state.actors[&id].rare().npc.as_deref(), Some("ceolred"));
    assert_ne!(w.stance(id, w.state.player), Stance::Hostile);
    assert!((w.state.current().shops.iter()).all(|s| s.keeper != id));
    let smithy = (w.state.current().shops.iter())
        .find(|s| s.name == "Eadric")
        .expect("the smithy");
    let inside = |p: Pos| {
        (smithy.min.x..=smithy.max.x).contains(&p.x) && (smithy.min.y..=smithy.max.y).contains(&p.y)
    };
    assert!(inside(CEOLRED), "inside the smithy");
    put_player(&mut w, CEOLRED.step(Dir::S));
    act(&mut w, "chat:N");
    let line = texts(&w).last().unwrap().clone();
    assert!(line.starts_with("Ceolred says: \""), "{line}");
    // Every line is words, never a number.
    let d = CONTENT.dialogue_of_npc("ceolred").expect("a dialogue");
    assert!(
        CONTENT
            .dialogue(d)
            .lines
            .iter()
            .all(|l| !l.written().contains(char::is_numeric))
    );
}

#[test]
fn the_people_are_known_by_their_names() {
    let mut w = town();
    for (at, npc, name) in [
        (HILD, "hild", "Sister Hild"),
        (GODGIFU, "godgifu", "Godgifu"),
        (LEOFRIC, "leofric", "Reeve Leofric"),
        (WULFRUN, "wulfrun", "Factor Wulfrun"),
    ] {
        let id = who(&w, at);
        assert_eq!(w.state.actors[&id].rare().npc.as_deref(), Some(npc));
        put_player(&mut w, at.step(Dir::W));
        act(&mut w, "chat:E");
        let line = texts(&w).last().unwrap().clone();
        assert!(line.starts_with(&format!("{name} says: \"")), "{line}");
        let seen = (w.perception().actors().iter())
            .find(|a| a.id == id)
            .expect("seen");
        let d = seen.dialogue.expect("a dialogue");
        assert_eq!(CONTENT.dialogue(d).name.as_deref(), Some(name));
    }
}

/// Sister Hild's priced topics, by id.
fn hild_prices(w: &World) -> Vec<(String, u32)> {
    (w.topics(who(w, HILD)).into_iter())
        .filter_map(|t| Some((t.id, t.price?)))
        .collect()
}

#[test]
fn sister_hild_cures_mends_and_decurses_for_a_price() {
    let w = town();
    let services: Vec<String> = hild_prices(&w).into_iter().map(|(id, _)| id).collect();
    assert_eq!(services, ["cure", "mend", "decurse"]);
}

#[test]
fn nothing_ailing_the_player_she_cures_nothing_and_takes_nothing() {
    let mut w = town();
    put_player(&mut w, HILD.step(Dir::W));
    act(&mut w, "ask:E:cure");
    assert_eq!(
        texts(&w).last().unwrap(),
        "Sister Hild says: \"Nothing ails you, child.\""
    );
    assert_eq!(gold(&w), 60);
}

/// Beside Sister Hild, the shakes caught and showing (its incubation set over).
fn ailing() -> World {
    let mut w = town();
    put_player(&mut w, HILD.step(Dir::W));
    act(&mut w, "infect:the_shakes");
    let shakes = CONTENT.disease_id("the_shakes").expect("the shakes");
    let player = w.state.player;
    let me = w.state.actors.get_mut(&player).expect("player");
    me.rare_held_mut()
        .and_then(|r| r.diseases.get_mut(shakes))
        .expect("caught")
        .shown = true;
    assert!(w.state().player().rare().diseases.shows(), "the premise");
    w
}

#[test]
fn ailing_the_player_is_cured() {
    let mut w = ailing();
    act(&mut w, "ask:E:cure");
    assert!(
        w.state().player().rare().diseases.iter().next().is_none(),
        "cured"
    );
}

#[test]
fn a_cure_costs_her_price() {
    let mut w = ailing();
    let price = (hild_prices(&w).into_iter())
        .find(|(id, _)| id == "cure")
        .map(|(_, p)| p)
        .expect("a price");
    act(&mut w, "ask:E:cure");
    assert_eq!(gold(&w), 60 - price);
    assert!(texts(&w).contains(&format!("You pay Sister Hild {price} gold.")));
}

#[test]
fn factor_wulfrun_identifies_what_the_player_carries_for_gold() {
    let mut w = town();
    let content = w.content.clone();
    let wulfrun = who(&w, WULFRUN);
    let service = (w.topics(wulfrun).into_iter())
        .find(|t| t.id == "identify")
        .expect("Wulfrun appraises");
    assert_eq!((service.price, service.items), (Some(100), Some(0)));
    put_player(&mut w, WULFRUN.step(Dir::W));
    act(&mut w, "ask:E:identify");
    assert!(
        texts(&w)
            .last()
            .unwrap()
            .starts_with("Factor Wulfrun says: \"You know everything")
    );
    assert_eq!(gold(&w), 60);
    // An unidentified scroll: 100 gold, more than the player has.
    let scroll = CONTENT.object_id("scroll_of_fireball").expect("fireball");
    w.edit_player()
        .inventory
        .push(crate::object::Stack::one(scroll), &content);
    act(&mut w, "ask:E:identify");
    assert_eq!(texts(&w).last().unwrap(), "You cannot pay.");
    assert_eq!(w.unidentified().len(), 1);
    // Nobody else in the campaigns offers it but Gimmwīc's gem dealer (#1434).
    let appraisers: Vec<String> = (0..CONTENT.dialogues().len())
        .map(|i| DialogueId(i as u16))
        .filter(|&d| (CONTENT.dialogue(d).services.iter()).any(|s| s.does == ServiceKind::Identify))
        .map(|d| CONTENT.speaker_name(d))
        .collect();
    assert_eq!(appraisers, ["Factor Wulfrun", "Kerensa"]);
}

/// The player's Metalcraft, if trained.
fn metalcraft(world: &World) -> Option<u16> {
    let id = CONTENT.skill_id("metalcraft").expect("Metalcraft");
    world.state().player().skills.value(id)
}

/// The town with the player (untrained in Metalcraft) holding `n` gold coins, west of Eadric.
fn at_the_smithy(n: u32) -> World {
    let mut w = town();
    let content = w.content.clone();
    assert_eq!(metalcraft(&w), None, "Wulfstan never learnt it");
    let coin = CONTENT.object_id("gold_coin").expect("gold");
    let player = w.player_mut();
    player
        .edit(&content)
        .inventory
        .edit_stacks(&content, |v| v.retain(|stack| stack.object != coin));
    if n > 0 {
        let mut gold = crate::object::Stack::one(coin);
        gold.count = n;
        player.edit(&content).inventory.push(gold, &content);
    }
    put_player(&mut w, EADRIC.step(Dir::W));
    w
}

#[test]
fn eadric_the_smith_teaches_metalcraft_for_two_thousand_gold() {
    let mut w = at_the_smithy(2100);
    let eadric = who(&w, EADRIC);
    assert_eq!(
        w.state.actors[&eadric].rare().npc.as_deref(),
        Some("eadric")
    );
    let shop = (w.state.current().shops.iter())
        .find(|s| s.keeper == eadric)
        .expect("he keeps the smithy");
    assert_eq!(CONTENT.shops().expect("shops").get(shop.kind).id, "smithy");
    let listed: Vec<(String, Option<u32>)> = (w.topics(eadric).into_iter())
        .map(|t| (t.id, t.price))
        .collect();
    assert_eq!(
        listed,
        [
            ("forge".to_string(), None),
            ("smithing".to_string(), None),
            ("mines".to_string(), None),
            ("train_metalcraft".to_string(), Some(2000)),
        ]
    );
    act(&mut w, "chat:E");
    assert!(
        texts(&w)
            .last()
            .unwrap()
            .starts_with("Eadric says: \"Mind the sparks")
    );
    let time = w.time();
    act(&mut w, "ask:E:train_metalcraft");
    assert_eq!((gold(&w), metalcraft(&w)), (100, Some(5)));
    assert!(texts(&w).contains(&"You pay Eadric 2000 gold.".to_string()));
    assert!(texts(&w).contains(&"Eadric trains you in metalcraft.".to_string()));
    assert!(w.time() > time, "a chat's time");
    // Gone once trained; asked for anyway, his `nothing`, for no time or gold.
    assert!((w.topics(eadric).iter()).all(|t| t.id != "train_metalcraft"));
    let time = w.time();
    act(&mut w, "ask:E:train_metalcraft");
    assert!(
        texts(&w)
            .last()
            .unwrap()
            .starts_with("Eadric says: \"You know yer way")
    );
    assert_eq!((gold(&w), w.time(), metalcraft(&w)), (100, time, Some(5)));
}

#[test]
fn the_smith_s_teaching_is_refused_short_of_gold_and_cheaper_with_goodwill() {
    let mut w = at_the_smithy(1999);
    let eadric = who(&w, EADRIC);
    let time = w.time();
    act(&mut w, "ask:E:train_metalcraft");
    assert_eq!(texts(&w).last().unwrap(), "You cannot pay.");
    assert_eq!((gold(&w), w.time(), metalcraft(&w)), (1999, time, None));
    // A quest done for the town takes 5% off, as off the town's other services.
    let json = r#"{"records": {"barrow_rats": {"stage": "done", "completed": 1}}}"#;
    w.state.quests = serde_json::from_str(json).expect("quests");
    w.state.quests.rebuild(&w.content);
    let price = (w.topics(eadric).into_iter())
        .find(|t| t.id == "train_metalcraft")
        .and_then(|t| t.price);
    assert_eq!(price, Some(1900));
    act(&mut w, "ask:E:train_metalcraft");
    assert_eq!((gold(&w), metalcraft(&w)), (99, Some(5)));
}

#[test]
fn godgifu_tells_of_the_march_but_reveals_nothing() {
    let mut w = town();
    let godgifu = who(&w, GODGIFU);
    let topics: Vec<String> = (w.topics(godgifu).into_iter()).map(|t| t.id).collect();
    assert_eq!(
        topics,
        ["barrows", "marsh", "mines", "volcano", "pass", "seat"]
    );
    put_player(&mut w, GODGIFU.step(Dir::W));
    act(&mut w, "chat:E");
    for topic in &topics {
        let before = texts(&w).len();
        act(&mut w, &format!("ask:E:{topic}"));
        assert!(texts(&w)[before].starts_with("Godgifu says: \""));
    }
    assert!(w.state.revealed.is_empty(), "rumours are never a reveal");
}

/// The wall torches set in the wall either side of the Gæsthūs's shut door.
const INN_TORCHES: [Pos; 2] = [Pos::new(54, 9), Pos::new(56, 9)];

#[test]
fn the_torches_by_the_inn_door_show_nothing_of_the_inn() {
    let mut w = town();
    for at in [START, Pos::new(55, 11), Pos::new(54, 10)] {
        put_player(&mut w, at);
        let view = w.perception();
        for torch in INN_TORCHES {
            assert!(
                matches!(view.cell(torch), CellView::Visible(_)),
                "{torch} from {at}"
            );
        }
        // The inn's inside, behind its south wall.
        for y in 3..=8 {
            for x in 49..=61 {
                let p = Pos::new(x, y);
                assert!(
                    !matches!(view.cell(p), CellView::Visible(_)),
                    "{p} inside the inn, seen from {at}"
                );
            }
        }
    }
}

#[test]
fn the_town_at_the_start() {
    let w = town();
    let rows = dump::layer_rows(&w, Layer::View).join("\n");
    insta::with_settings!({ snapshot_path => "../../snapshots" }, {
        insta::assert_snapshot!("ceaptun_start", rows);
    });
}

/// The dev scenario's town is a level of its own (#3505): coming down onto the walk beside it
/// makes its square without placing its people a second time.
#[test]
fn the_dev_town_left_and_the_walk_beside_it_come_down_onto_keep_one_of_each_person() {
    let mut w = town();
    act(&mut w, "ascend move:E descend");
    assert_eq!(w.state.current_level, crate::content::SURFACE);
    let twice: Vec<_> = w.state.actors.voices().map(|(npc, _)| npc).collect();
    assert!(twice.is_empty(), "named twice: {twice:?}");
}

#[test]
fn a_run_in_the_town_replays_exactly() {
    let mut w = town();
    let mut replay = Replay::new(&w);
    let by = HILD.step(Dir::W);
    let actions = format!(
        "goto:{},{} chat:E ask:E:mynster infect:the_shakes ask:E:cure",
        by.x, by.y
    );
    for action in parse_actions(&actions).expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    let verified = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(CONTENT.clone())
        .expect("the replay verifies");
    assert_eq!(verified.state_hash(), w.state_hash());
}
