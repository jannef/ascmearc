//! Cēaptūn, the Ascmearc's market town: entered from its overworld cell and left by its edge, its
//! two shops and their goods, the crossroads at its
//! centre, the town's animals (never a quest's kill), everyone in it at peace with the player, the
//! Mynster a sanctuary where Sister Hild cures and mends for gold, the people known by their proper
//! names, Eadric the smith teaching Metalcraft, Godgifu's rumours (never a reveal; the ways they
//! mark are `rumour_tests.rs`), the dev scenario, and a replay.

use crate::content::{DialogueId, ServiceKind, Stance};
use crate::dump::{self, Layer};
use crate::perception::CellView;
use crate::test_support::{
    QUIET as CONTENT, ask, beside_person, carried, gives, last_text, person, quests_done, quiet,
    replays_and_saves, run as act, stand_and_look, texts, topics,
};
use crate::world::*;

/// The price of a service: a topic of `npc`'s, by id.
fn price(w: &World, npc: &str, topic: &str) -> Option<u32> {
    let topics = w.topics(person(w, npc)).into_iter();
    topics.filter(|t| t.id == topic).find_map(|t| t.price)
}

const TOWN_CELL: Pos = Pos::new(18, 28);
const START: Pos = Pos::new(46, 17);

#[test]
fn the_town_is_come_down_into_from_its_map_cell_and_left_by_the_quick_leave() {
    let mut w = quiet("ascmearc");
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

/// Every shop of the hand-made levels, its goods whatever the level's file lays there.
#[test]
fn a_town_s_shops_lay_out_only_what_they_trade_with_their_keepers_at_their_posts() {
    let shops = CONTENT.shops();
    let mut seen = 0;
    for town in ["ceaptun", "gimmwic"] {
        let w = quiet(town);
        let level = w.state.current();
        for shop in &level.shops {
            let id = &shops.get(shop.kind).id;
            let goods = (level.objects.iter()).filter(|(p, _)| shop.contains(**p));
            let goods: Vec<&Stack> = goods.flat_map(|(_, pile)| pile).collect();
            assert!(!goods.is_empty(), "{town}: {id} is bare");
            for stack in goods {
                let name = &CONTENT.object(stack.object).id;
                let trades = shops.buys(&CONTENT, shop.kind, stack);
                assert!(trades, "{town}: {id} lays out {name}");
            }
            assert_eq!(w.state.actors[&shop.keeper].pos, shop.post, "{town}: {id}");
            seen += 1;
        }
    }
    assert!(seen > 2, "{seen} shops");
}

/// The town's kinds of shop are its own: no generated level draws them.
#[test]
fn the_towns_kinds_of_shop_are_on_no_generated_level() {
    let shared = crate::content::ShopOdds::shared(CONTENT.shops()).kinds;
    assert!(!shared.is_empty());
    let w = quiet("ceaptun");
    let shops = &w.state.current().shops;
    assert_eq!(shops.len(), 2);
    assert!(shops.iter().all(|s| !shared.contains(&s.kind)));
}

/// The crossroads at the town's centre: the north and south road ends lie on one line of
/// road from edge to edge (dirt road at the edges, flagstones in town), the west and east ones on
/// another, so the two roads cross on the square.
#[test]
fn the_four_roads_cross_at_the_centre() {
    let w = quiet("ceaptun");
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

/// Furniture cuts no one off: from the square, through the doors, every walkable cell of
/// the town this side of the mill race is reached, so every room stays whole, and with it every
/// townsman, keeper's post, and shop's goods.
#[test]
fn furniture_cuts_no_room_in_two() {
    let w = quiet("ceaptun");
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
        // What a glass case holds is reached from beside it.
        let beside = Dir::ALL.iter().any(|&dir| reached.contains(&p.step(dir)));
        assert!(
            reached.contains(p) || !passable(*p) && beside,
            "the goods on {p:?} are cut off"
        );
    }
}

/// The dogs and cats of Cēaptūn and Holtwīc and Holtwīc's hens are at peace with the
/// player, and no quest of any campaign, fixed or rolled (with every branch open), ever has
/// them killed.
#[test]
fn the_town_animals_are_never_a_quests_kill() {
    use crate::content::Goal;
    let animals: Vec<_> = ["hound", "cat", "chicken"]
        .map(|id| CONTENT.creature_id(id).expect(id))
        .to_vec();
    let w = quiet("ceaptun");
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
    let w = quiet("ceaptun");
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
fn ceolred_the_apprentice_stands_in_the_smithy_and_keeps_no_shop() {
    let w = quiet("ceaptun");
    let id = person(&w, "ceolred");
    let shops = &w.state.current().shops;
    assert!(shops.iter().all(|s| s.keeper != id));
    let smithy = shops.iter().find(|s| s.name == "Eadric");
    let (smithy, at) = (smithy.expect("the smithy"), w.state.actors[&id].pos);
    let inside = (smithy.min.x..=smithy.max.x).contains(&at.x)
        && (smithy.min.y..=smithy.max.y).contains(&at.y);
    assert!(inside, "{at}");
}

#[test]
fn the_people_speak_by_their_names() {
    for (npc, name) in [
        ("hild", "Sister Hild"),
        ("godgifu", "Godgifu"),
        ("leofric", "Reeve Leofric"),
        ("wulfrun", "Factor Wulfrun"),
        ("ceolred", "Ceolred"),
    ] {
        let mut w = quiet("ceaptun");
        let to = beside_person(&mut w, npc);
        act(&mut w, &format!("chat:{to}"));
        let line = last_text(&w);
        assert!(line.starts_with(&format!("{name} says: \"")), "{line}");
    }
}

#[test]
fn a_person_seen_is_told_with_their_name() {
    let mut w = quiet("ceaptun");
    beside_person(&mut w, "hild");
    let id = person(&w, "hild");
    let seen = w.perception().actors().iter().find(|a| a.id == id);
    let d = seen.expect("seen").dialogue.expect("a dialogue");
    assert_eq!(CONTENT.dialogue(d).name.as_deref(), Some("Sister Hild"));
}

/// A cure's price, in gold.
fn cure(w: &World) -> u32 {
    price(w, "hild", "cure").expect("a price")
}

#[test]
fn sister_hild_cures_mends_and_decurses_for_a_price() {
    let w = quiet("ceaptun");
    let topics = w.topics(person(&w, "hild")).into_iter();
    let priced = topics.filter(|t| t.price.is_some()).map(|t| t.id);
    assert_eq!(priced.collect::<Vec<_>>(), ["cure", "mend", "decurse"]);
}

#[test]
fn nothing_ailing_the_player_she_cures_nothing_and_takes_nothing() {
    let mut w = quiet("ceaptun");
    gives(&mut w, "gold_coin", 500);
    ask(&mut w, "hild", "cure");
    let nothing = "Sister Hild says: \"Nothing ails you, child.\"";
    assert_eq!(last_text(&w), nothing);
    assert_eq!(carried(&w, "gold_coin"), 500);
}

/// The shakes caught and showing (its incubation set over), and 500 gold.
fn ailing() -> World {
    let mut w = quiet("ceaptun");
    gives(&mut w, "gold_coin", 500);
    act(&mut w, "infect:the_shakes");
    let shakes = CONTENT.disease_id("the_shakes").expect("the shakes");
    let me = w.player_mut();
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
    ask(&mut w, "hild", "cure");
    let diseases = &w.state().player().rare().diseases;
    assert!(diseases.iter().next().is_none(), "cured");
}

#[test]
fn a_cure_costs_her_price() {
    let mut w = ailing();
    let price = cure(&w);
    assert!((1..500).contains(&price), "{price}: the purse covers it");
    ask(&mut w, "hild", "cure");
    assert_eq!(carried(&w, "gold_coin"), 500 - price);
    assert!(texts(&w).contains(&format!("You pay Sister Hild {price} gold.")));
}

#[test]
fn factor_wulfrun_asked_with_nothing_unknown_takes_nothing() {
    let mut w = quiet("ceaptun");
    gives(&mut w, "gold_coin", 500);
    ask(&mut w, "wulfrun", "identify");
    let line = last_text(&w);
    let nothing = "Factor Wulfrun says: \"You know everything";
    assert!(line.starts_with(nothing), "{line}");
    assert_eq!(carried(&w, "gold_coin"), 500);
}

#[test]
fn factor_wulfrun_identifies_what_the_player_carries_for_his_price_and_no_less() {
    let price = price(&quiet("ceaptun"), "wulfrun", "identify").expect("a price");
    for (gold, left, unknown) in [(price - 1, price - 1, 1), (price, 0, 0)] {
        let mut w = quiet("ceaptun");
        gives(&mut w, "gold_coin", gold);
        gives(&mut w, "scroll_of_fireball", 1);
        assert_eq!(w.unidentified().len(), 1, "the premise");
        ask(&mut w, "wulfrun", "identify");
        assert_eq!(w.unidentified().len(), unknown, "{gold} gold");
        assert_eq!(carried(&w, "gold_coin"), left);
        let refused = texts(&w).contains(&"You cannot pay.".to_string());
        assert_eq!(refused, gold < price, "{gold} gold");
    }
}

#[test]
fn only_wulfrun_and_gimmwics_gem_dealer_identify() {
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

/// The town, the player untrained in Metalcraft and with `n` gold coins.
fn at_the_smithy(n: u32) -> World {
    let mut w = quiet("ceaptun");
    assert_eq!(metalcraft(&w), None, "the premise");
    gives(&mut w, "gold_coin", n);
    w
}

/// What his teaching costs, undiscounted.
const TEACHING: u32 = 2000;

#[test]
fn eadric_keeps_the_smithy_and_offers_to_teach_the_untrained() {
    let w = at_the_smithy(0);
    let eadric = person(&w, "eadric");
    let shop = w.state.current().shops.iter().find(|s| s.keeper == eadric);
    let kind = shop.expect("his shop").kind;
    assert_eq!(CONTENT.shops().get(kind).id, "smithy");
    let offers = ["forge", "smithing", "mines", "train_metalcraft"];
    assert_eq!(topics(&w, "eadric"), offers);
    assert_eq!(price(&w, "eadric", "train_metalcraft"), Some(TEACHING));
}

#[test]
fn eadric_paid_trains_the_player_in_metalcraft() {
    let mut w = at_the_smithy(TEACHING + 100);
    let time = w.time();
    ask(&mut w, "eadric", "train_metalcraft");
    assert_eq!((carried(&w, "gold_coin"), metalcraft(&w)), (100, Some(5)));
    assert!(texts(&w).contains(&"You pay Eadric 2000 gold.".to_string()));
    assert!(texts(&w).contains(&"Eadric trains you in metalcraft.".to_string()));
    assert!(w.time() > time, "a chat's time");
}

#[test]
fn eadric_teaches_the_trained_no_more_for_no_time_or_gold() {
    let mut w = at_the_smithy(TEACHING);
    crate::test_support::trained(&mut w, "metalcraft", Some(5));
    assert!(!topics(&w, "eadric").contains(&"train_metalcraft".to_string()));
    let time = w.time();
    ask(&mut w, "eadric", "train_metalcraft");
    let line = last_text(&w);
    let way = "Eadric says: \"You know yer way";
    assert!(line.starts_with(way), "{line}");
    let after = (carried(&w, "gold_coin"), w.time(), metalcraft(&w));
    assert_eq!(after, (TEACHING, time, Some(5)));
}

#[test]
fn the_smith_s_teaching_is_refused_a_coin_short() {
    let mut w = at_the_smithy(TEACHING - 1);
    let time = w.time();
    ask(&mut w, "eadric", "train_metalcraft");
    assert_eq!(last_text(&w), "You cannot pay.");
    let after = (carried(&w, "gold_coin"), w.time(), metalcraft(&w));
    assert_eq!(after, (TEACHING - 1, time, None));
}

#[test]
fn the_smith_s_teaching_is_cheaper_with_the_towns_goodwill() {
    // A quest done for the town takes 5% off, as off the town's other services.
    let mut w = at_the_smithy(1900);
    quests_done(&mut w, &["barrow_rats"]);
    assert_eq!(price(&w, "eadric", "train_metalcraft"), Some(1900));
    ask(&mut w, "eadric", "train_metalcraft");
    assert_eq!((carried(&w, "gold_coin"), metalcraft(&w)), (0, Some(5)));
}

#[test]
fn godgifu_tells_of_the_march_but_reveals_nothing() {
    let mut w = quiet("ceaptun");
    let topics = topics(&w, "godgifu");
    assert!(!topics.is_empty());
    for topic in &topics {
        let before = texts(&w).len();
        ask(&mut w, "godgifu", topic);
        assert!(texts(&w)[before].starts_with("Godgifu says: \""));
    }
    assert!(w.state.revealed.is_empty(), "rumours are never a reveal");
}

/// The wall torches set in the wall either side of the Gæsthūs's shut door.
const INN_TORCHES: [Pos; 2] = [Pos::new(54, 9), Pos::new(56, 9)];

#[test]
fn the_torches_by_the_inn_door_show_nothing_of_the_inn() {
    let mut w = quiet("ceaptun");
    for at in [START, Pos::new(55, 11), Pos::new(54, 10)] {
        stand_and_look(&mut w, at);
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
    let w = quiet("ceaptun");
    let rows = dump::layer_rows(&w, Layer::View).join("\n");
    insta::with_settings!({ snapshot_path => "../../snapshots" }, {
        insta::assert_snapshot!("ceaptun_start", rows);
    });
}

/// The dev scenario's town is a level of its own: coming down onto the walk beside it
/// makes its square without placing its people a second time.
#[test]
fn the_dev_town_left_and_the_walk_beside_it_come_down_onto_keep_one_of_each_person() {
    let mut w = quiet("ceaptun");
    act(&mut w, "ascend move:E descend");
    assert_eq!(w.state.current_level, crate::content::SURFACE);
    let twice: Vec<_> = w.state.actors.voices().map(|(npc, _)| npc).collect();
    assert!(twice.is_empty(), "named twice: {twice:?}");
}

#[test]
fn a_run_in_the_town_replays_and_saves() {
    let mut there = quiet("ceaptun");
    let to = beside_person(&mut there, "hild");
    let by = there.player_pos();
    let actions = format!(
        "goto:{},{} chat:{to} ask:{to}:mynster infect:the_shakes ask:{to}:cure",
        by.x, by.y
    );
    replays_and_saves(quiet("ceaptun"), &actions);
}
