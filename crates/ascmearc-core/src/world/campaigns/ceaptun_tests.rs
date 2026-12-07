//! Cēaptūn, the Ascmearc's market town (#336; docs/design/campaign.md §6): entered from its
//! overworld cell and left by its edge, its two shops and their goods (and nothing sold before
//! #1248 left unsold), the private houses, the town's animals (never a quest's kill), everyone in it at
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
const GODGIFU: Pos = Pos::new(46, 26);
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
fn the_town_is_entered_from_its_overworld_cell_and_left_by_its_edge() {
    let mut w = World::new(CONTENT.clone(), "ascmearc", None).expect("the Ascmearc");
    act(&mut w, "move:E*6");
    assert_eq!(w.player_pos(), TOWN_CELL);
    assert_eq!(texts(&w).last().unwrap(), "The way into Cēaptūn is here.");
    act(&mut w, "descend");
    assert_eq!(w.state.current_level, "ceaptun");
    assert_eq!(w.player_pos(), START, "on the square");
    let words = texts(&w);
    assert!(words.contains(&"Market day in Cēaptūn: the square is loud.".to_string()));
    assert!(words.contains(&"You enter Cēaptūn.".to_string()));
    // No stairs anywhere: the town is left by its edge, like any outdoor area.
    let level = CONTENT.level("ceaptun").expect("the town's level");
    assert!(level.stairs.is_empty(), "{:?}", level.stairs);
    let exit = level.exit.as_ref().expect("an edge exit");
    assert_eq!((exit.to.as_str(), exit.pos), ("ascmearc", TOWN_CELL));
    // West along the main street, out of the gate, and off the edge.
    put_player(&mut w, Pos::new(0, 16));
    act(&mut w, "move:W");
    assert_eq!(w.state.current_level, "ascmearc");
    assert_eq!(w.player_pos(), TOWN_CELL);
    assert_eq!(texts(&w).last().unwrap(), "You return to the Ascmearc.");
}

#[test]
fn the_dev_scenario_starts_on_the_square() {
    let w = town();
    assert_eq!(w.state.current_level, "ceaptun");
    assert_eq!(w.player_pos(), START);
    assert_eq!(w.campaign(), "ascmearc");
    assert_eq!(gold(&w), 60, "the tests' purse");
    let level = CONTENT.level("ceaptun").expect("the town's level");
    assert_eq!(level.kind, crate::content::LevelKind::Outdoor);
    assert_eq!(level.terrain.width(), 90);
    assert_eq!(level.terrain.height(), 32);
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

/// The houses freed by the shops (#1248): closed doors, furniture, and a townsman at home, no
/// shop.
#[test]
fn the_private_houses_have_doors_furniture_and_folk() {
    let w = town();
    let level = w.state.current();
    let terrain = |x, y| CONTENT.terrain(level.terrain[Pos::new(x, y)]).id.as_str();
    for door in [(53, 9), (65, 9), (70, 9)] {
        assert_eq!(terrain(door.0, door.1), "door_closed", "{door:?}");
    }
    for (x, y, what) in [(49, 4), (51, 4), (63, 4), (68, 8)].map(|(x, y)| (x, y, "bed")) {
        assert_eq!(terrain(x, y), what, "({x}, {y})");
    }
    assert_eq!(terrain(53, 6), "table");
    assert_eq!(terrain(52, 6), "stool");
    for at in [Pos::new(56, 8), Pos::new(70, 7)] {
        assert_eq!(
            CONTENT.creature(w.state.actors[&who(&w, at)].creature).id,
            "villager"
        );
        assert!(
            !level.shops.iter().any(|s| s.contains(at)),
            "{at:?} is no shop"
        );
    }
}

/// Every building is furnished to its use (#3220): each named room holds at least one of each
/// furniture kind its use calls for.
#[test]
fn every_building_is_furnished_to_its_use() {
    let w = town();
    let level = w.state.current();
    let buildings: [(&str, [i32; 4], &[&str]); 10] = [
        ("the granary", [9, 3, 14, 7], &["sacks"]),
        (
            "the general store",
            [20, 4, 30, 8],
            &["wall_shelves", "counter"],
        ),
        ("the smithy", [35, 4, 43, 8], &["anvil", "brazier"]),
        (
            "the family's house",
            [49, 4, 57, 8],
            &["bed", "table", "brazier"],
        ),
        (
            "the west cottage",
            [63, 4, 66, 8],
            &["bed", "table", "brazier"],
        ),
        (
            "the east cottage",
            [68, 4, 71, 8],
            &["bed", "table", "brazier"],
        ),
        (
            "the Mynster",
            [20, 23, 32, 28],
            &["altar", "column", "fountain"],
        ),
        (
            "the reeve's house",
            [57, 23, 63, 27],
            &["desk", "chair", "wall_shelves", "coffer"],
        ),
        ("the factor's office", [69, 23, 75, 27], &["desk", "coffer"]),
        ("the Gildhalle", [78, 23, 84, 27], &["table", "weapon_rack"]),
    ];
    for (name, [x0, y0, x1, y1], wanted) in buildings {
        let mut kinds = Vec::new();
        for y in y0..=y1 {
            for x in x0..=x1 {
                kinds.push(CONTENT.terrain(level.terrain[Pos::new(x, y)]).id.as_str());
            }
        }
        for kind in wanted {
            assert!(kinds.contains(kind), "{name} has no {kind}");
        }
    }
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
            let members: Vec<_> = match candidate.target.strip_prefix("tag:") {
                Some(tag) => CONTENT.tagged_in(tag, def.campaign.as_deref()).collect(),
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
    // Eight townsfolk, six people (the smith's apprentice among them), the Gæsthūs's organist, two
    // keepers, four training dummies, two dogs, and two cats.
    assert_eq!(others.len(), 25);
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
    assert_eq!(w.state.actors[&id].npc.as_deref(), Some("ceolred"));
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
        assert_eq!(w.state.actors[&id].npc.as_deref(), Some(npc));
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

#[test]
fn the_mynster_is_a_sanctuary() {
    let w = town();
    let room = (w.state.current().room_at(HILD)).expect("the Mynster is a special room");
    assert_eq!(CONTENT.room_effect(room.effect).id, "sanctuary");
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
    me.diseases.get_mut(shakes).expect("caught").shown = true;
    assert!(w.state().player().diseases.shows(), "the premise");
    w
}

#[test]
fn ailing_the_player_is_cured() {
    let mut w = ailing();
    act(&mut w, "ask:E:cure");
    assert!(w.state().player().diseases.iter().next().is_none(), "cured");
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
    w.player_mut()
        .inventory
        .push(crate::object::Stack::one(scroll));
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
    assert_eq!(metalcraft(&w), None, "Wulfstan never learnt it");
    let coin = CONTENT.object_id("gold_coin").expect("gold");
    let player = w.player_mut();
    player.inventory.retain(|stack| stack.object != coin);
    if n > 0 {
        let mut gold = crate::object::Stack::one(coin);
        gold.count = n;
        player.inventory.push(gold);
    }
    put_player(&mut w, EADRIC.step(Dir::W));
    w
}

#[test]
fn eadric_the_smith_teaches_metalcraft_for_two_thousand_gold() {
    let mut w = at_the_smithy(2100);
    let eadric = who(&w, EADRIC);
    assert_eq!(w.state.actors[&eadric].npc.as_deref(), Some("eadric"));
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
const INN_TORCHES: [Pos; 2] = [Pos::new(44, 22), Pos::new(46, 22)];

#[test]
fn the_torches_by_the_inn_door_show_nothing_of_the_inn() {
    let mut w = town();
    for at in [START, Pos::new(45, 20), Pos::new(44, 21)] {
        put_player(&mut w, at);
        let view = w.perception();
        for torch in INN_TORCHES {
            assert!(
                matches!(view.cell(torch), CellView::Visible(_)),
                "{torch} from {at}"
            );
        }
        // The inn's inside, behind its north wall.
        for y in 23..=28 {
            for x in 39..=51 {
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
