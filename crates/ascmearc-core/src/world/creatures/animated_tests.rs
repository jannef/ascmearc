//! Animated objects in play (#483): a household thing made of its
//! body (placed by a legend, or composed from its own stream), what it shows, its immunities,
//! stealing refused, the drop rule with Salvager, Unbinder, saves, and replays.

use crate::action::parse_actions;
use crate::content::ContentFiles;
use crate::geom::Dir;
use crate::replay::Replay;
use crate::test_support::last_text as last;
use crate::variant::Source;
use crate::world::combat::fight::Harm;
use crate::world::*;

// A lit hall: the player between an animated candlestick of silver (west) and an animated teapot
// (east), a rug further on, and a peaceful kobold below.
const HALL: &str = r##"
name = "Hall"
ambient = [255, 255, 255, 0]
map = '''
#########
#.......#
#.c@t.r.#
#...k...#
#########
'''
[legend]
"@" = { terrain = "floor", spawn = "player" }
"c" = { terrain = "floor", creature = "animated_candlestick", animated = { material = "silver" } }
"t" = { terrain = "floor", creature = "animated_teapot" }
"r" = { terrain = "floor", creature = "animated_rug" }
"k" = { terrain = "floor", creature = "kobold", faction = "peaceful" }
"##;

/// The built-in content with the hall, its `[drops] intact` set to `intact`.
fn files(intact: u8) -> ContentFiles {
    let mut files = ContentFiles::builtin();
    files.insert("levels/hall.toml", HALL);
    files.insert(
        "scenarios/hall.toml",
        "name = \"Hall\"\nstart_level = \"hall\"\n",
    );
    let rules = include_str!("../../../../../assets/data/animated.toml")
        .replace("intact = 50 ", &format!("intact = {intact} "));
    files.insert("data/animated.toml", &rules);
    files
}

fn content(intact: u8) -> Arc<Content> {
    Arc::new(Content::load(&files(intact)).expect("test content is valid"))
}

fn hall(intact: u8) -> World {
    World::new(content(intact), "hall", None).expect("run")
}

fn at(w: &World, p: Pos) -> ActorId {
    let level = &w.state.current_level;
    w.state.actor_at(level, p).expect("someone there").id
}

#[test]
fn a_legend_places_its_body_of_its_material() {
    let w = hall(50);
    let content = w.content();
    let candlestick = &w.state.actors[&at(&w, Pos::new(2, 2))];
    let object = content.object_id("candlestick").expect("the object");
    let body = candlestick.inventory.first().expect("a body");
    assert_eq!(body.object, object);
    assert_eq!(candlestick.inventory.len(), 1, "nothing else");
    assert!(candlestick.equipment().is_empty(), "in no slot");
    let silver = content.material_id("silver").expect("silver");
    assert_eq!(body.parts(content)[0].material, silver);
    // Seen by what it is made of: the candlestick's glyph in silver's colour.
    let view = w.perception();
    let seen = view.actor_at(Pos::new(2, 2)).expect("seen");
    let shape = seen.shape.expect("a shape");
    assert_eq!(shape.material, silver);
    assert_eq!(seen.glyph(content), content.object(object).glyph);
    assert_eq!(seen.fg(content), body.fg(content));
    assert_ne!(
        seen.fg(content),
        content.creature(seen.creature).fg,
        "silver, not brass"
    );
    // Anything else looks as its type does.
    assert!(
        view.actor_at(Pos::new(4, 3))
            .expect("the kobold")
            .shape
            .is_none()
    );
}

#[test]
fn a_body_is_composed_from_the_actors_own_stream() {
    let (a, b) = (hall(50), hall(50));
    let teapot = at(&a, Pos::new(4, 2));
    let content = a.content();
    let object = content.object_id("teapot").expect("the object");
    let body = &a.state.actors[&teapot].inventory;
    assert_eq!(body.len(), 1);
    assert_eq!(body[0].object, object);
    assert_eq!(
        body, &b.state.actors[&teapot].inventory,
        "the same every time"
    );
    // Its stream is `animated/<actor id>`: one draw for the material, as gear draws one.
    let creature = a.state.actors[&teapot].creature;
    let mut rng = crate::animated::stream(a.state.seed, &teapot.0.to_string());
    let made = crate::animated::compose(content, &mut rng, creature).expect("a body");
    assert_eq!(made, body[0]);
    // A type that is not animated has none.
    let kobold = a.state.actors[&at(&a, Pos::new(4, 3))].creature;
    assert!(crate::animated::compose(content, &mut rng, kobold).is_none());
}

/// The candlestick a stream of the run seed `seed` composes, and the material its main part is
/// made of.
fn candlestick_of(content: &Content, seed: u64) -> crate::content::MaterialId {
    let creature = content.creature_id("animated_candlestick").expect("type");
    let mut rng = crate::animated::stream(seed, "test");
    let body = crate::animated::compose(content, &mut rng, creature).expect("a body");
    body.parts(content)[0].material
}

/// The run seed under which a candlestick's material draw, the one draw of its body (a body of
/// one, `variant::draw` at its own level), comes to `material`.
fn candlestick_drawn(content: &Content, material: &str) -> u64 {
    let creature = content.creature_id("animated_candlestick").expect("type");
    let level = content.creature(creature).level;
    let def = content.object(content.object_id("candlestick").expect("object"));
    let own = &content.material(def.material()).id;
    crate::test_support::rig_seed("animated/test", |rng| {
        let drawn = crate::variant::draw(content, rng, def, Source::gear(level), level);
        drawn.as_ref().map_or(own.as_str(), |part| part.of.as_str()) == material
    })
}

#[test]
fn a_candlestick_drawn_silver_is_made_of_silver() {
    let content = content(50);
    let seed = candlestick_drawn(&content, "silver");
    let silver = content.material_id("silver").expect("silver");
    assert_eq!(candlestick_of(&content, seed), silver);
}

#[test]
fn a_candlestick_drawn_its_own_brass_is_made_of_brass() {
    let content = content(50);
    let seed = candlestick_drawn(&content, "brass");
    let brass = content.material_id("brass").expect("brass");
    assert_eq!(candlestick_of(&content, seed), brass);
}

#[test]
fn a_candlesticks_own_brass_weighs_what_its_variants_leave() {
    let content = content(50);
    let creature = content.creature_id("animated_candlestick").expect("type");
    let level = content.creature(creature).level;
    let def = content.object(content.object_id("candlestick").expect("object"));
    let weights = crate::variant::weights(&content, def, Source::gear(level), level);
    let of = |m: &str| {
        let id = content.material_id(m).expect(m);
        weights
            .iter()
            .find(|(w, _)| *w == id)
            .map_or(0, |&(_, w)| w)
    };
    let own = (100 - crate::variant::variant_percent(level)) * 10_000;
    assert_eq!(of("brass"), own);
}

/// How many pieces a clatter of cutlery composed from a stream rigged so that its count draw
/// (its first, `below(most - least + 1)`) comes to its lowest (`highest` false) or its highest
/// is, beside its type's least and most.
fn cutlery_of(highest: bool) -> (u32, (u32, u32)) {
    let content = content(50);
    let creature = content.creature_id("animated_cutlery").expect("type");
    let (least, most) = content.animated_body(creature).expect("a body").count;
    let drawn = if highest { most - least } else { 0 };
    let seed =
        crate::test_support::rig_seed("animated/test", |rng| rng.below(most - least + 1) == drawn);
    let mut rng = crate::animated::stream(seed, "test");
    let body = crate::animated::compose(&content, &mut rng, creature).expect("a body");
    (body.count, (least, most))
}

#[test]
fn the_lowest_count_draw_makes_the_least_clatter() {
    let (count, (least, _)) = cutlery_of(false);
    assert_eq!(count, least);
}

#[test]
fn the_highest_count_draw_makes_the_most_clatter() {
    let (count, (_, most)) = cutlery_of(true);
    assert_eq!(count, most);
}

#[test]
fn animated_things_are_never_poisoned_bleeding_or_diseased() {
    let mut w = hall(50);
    let content = w.content().clone();
    let candlestick = at(&w, Pos::new(2, 2));
    let kobold = at(&w, Pos::new(4, 3));
    let status = |id: &str| content.status_id(id).expect("status");
    let disease = content.disease_id("filth_fever").expect("disease");
    for id in [candlestick, kobold] {
        for s in ["poisoned", "bleeding", "frightened"] {
            w.afflict(id, status(s), 3, None, &mut Vec::new());
        }
        // Exposed until it catches it, or always refused.
        let caught = (0..50).any(|_| w.expose(id, disease, None));
        let has = |s: &str| w.state.actors[&id].effects.has(status(s));
        if id == candlestick {
            assert!(!has("poisoned") && !has("bleeding"), "immune");
            assert!(has("frightened"), "only those three");
            assert!(!caught, "nothing lives in it to sicken");
        } else {
            assert!(
                has("poisoned") && has("bleeding"),
                "the kobold suffers them"
            );
            assert!(caught, "and catches the disease in the end");
        }
    }
}

#[test]
fn stealing_from_one_is_refused_and_takes_no_time() {
    let spec = "human,female,thief".parse().expect("character");
    let mut w = World::with_character(content(50), "hall", None, Some(&spec)).expect("world");
    let turn = w.state.turn;
    w.apply(&Action::Steal(Dir::W));
    assert_eq!(last(&w), "It is all of a piece.");
    assert_eq!(w.state.turn, turn);
    assert_eq!(w.state.actors[&at(&w, Pos::new(2, 2))].inventory.len(), 1);
}

/// Kills the actor at `p` by the player's hand, and returns what lies there.
fn kill_at(w: &mut World, p: Pos) -> Vec<crate::object::Stack> {
    let id = at(w, p);
    let player = w.player_id();
    assert!(
        w.hurt(id, 10_000, Harm::Actor(player), &mut Vec::new()),
        "it died"
    );
    w.say_news();
    w.state.current().objects_at(p).to_vec()
}

#[test]
fn the_body_falls_whole_by_the_drop_rule_or_not_at_all() {
    let content = content(100);
    let object = content.object_id("candlestick").expect("the object");
    let mut w = hall(100);
    let pile = kill_at(&mut w, Pos::new(2, 2));
    assert_eq!(pile.len(), 1);
    assert_eq!(pile[0].object, object, "whole, of silver still");
    assert_eq!(
        pile[0].parts(&content)[0].material,
        content.material_id("silver").expect("silver")
    );
    assert!(!last(&w).contains("breaks apart"), "nothing broke");
}

#[test]
fn a_broken_body_falls_as_the_parts_it_is_made_of() {
    // No corpse, no loot: its pieces only, and a line for each the player sees break.
    let mut w = hall(0);
    let content = w.content().clone();
    for p in [Pos::new(2, 2), Pos::new(4, 2), Pos::new(6, 2)] {
        let body = w.state.actors[&at(&w, p)].inventory[0].clone();
        let before = w.messages().len();
        let pile = kill_at(&mut w, p);
        assert!(!pile.is_empty(), "its pieces fall");
        assert_eq!(pile, crate::object::break_up(&body, &content, 50));
        // Said first, with the death, before what the kill taught the player.
        let (name, _) = body.names(&content);
        let log = w.messages();
        let said = log.get(before).expect("a line");
        assert_eq!(said.text, format!("The {name} breaks apart."));
    }
    // The candlestick of silver: a silver ingot, worth real coin.
    let silver = content.material_id("silver").expect("silver");
    let mut w = hall(0);
    let pile = kill_at(&mut w, Pos::new(2, 2));
    assert_eq!(pile.len(), 1);
    assert_eq!(pile[0].parts(&content)[0].material, silver);
    assert_eq!(pile[0].describe(&content), "a silver ingot");
    assert!(pile[0].value(&content) > 0);
}

#[test]
fn a_gem_falls_loose_and_paper_falls_as_nothing() {
    let mut w = hall(0);
    let content = w.content().clone();
    let gems = content.gems().expect("gems");
    let ruby = content.material_id("ruby").expect("ruby");
    let silver = crate::item_parts::ItemPart::material(
        &content,
        None,
        content.material_id("silver").expect("silver"),
    );
    let set = crate::item_parts::ItemPart::gem(&content, None, ruby, gems.plain());
    // The candlestick set with a ruby (an added part, as an ornament is): a loose ruby too.
    let set = crate::item_parts::ItemPart {
        part: Some("pommel".into()),
        ..set
    };
    let candlestick = at(&w, Pos::new(2, 2));
    let mut edit = w.edit_actor(candlestick).expect("it");
    let pack = &mut edit.inventory;
    pack.change(0, &content, |body| {
        *body = crate::object::Stack::one(body.object).with_parts(vec![silver, set]);
    });
    assert!(pack[0].is_valid_for(&content));
    drop(edit);
    let pile = kill_at(&mut w, Pos::new(2, 2));
    let names: Vec<String> = pile.iter().map(|s| s.describe(&content)).collect();
    assert_eq!(names, ["a silver ingot", "a ruby"]);
    // A book is paper with a leather trim: the leather falls, nothing of the paper.
    let book = content.object_id("book").expect("a book");
    let teapot = at(&w, Pos::new(4, 2));
    let mut w2 = hall(0);
    let actor = w2.state.actors.get_mut(&teapot).expect("it");
    actor.edit(&content).creature = content.creature_id("animated_book").expect("the type");
    actor
        .edit(&content)
        .inventory
        .set_stacks(vec![crate::object::Stack::one(book)], &content);
    let pile = kill_at(&mut w2, Pos::new(4, 2));
    let names: Vec<String> = pile.iter().map(|s| s.describe(&content)).collect();
    assert_eq!(names, ["a leather hide"]);
}

#[test]
fn an_animated_thing_survives_a_save() {
    let w = hall(50);
    let loaded = crate::save::decode(&crate::save::encode(&w), content(50)).expect("decodes");
    assert_eq!(loaded.state_hash(), w.state_hash());
}

#[test]
fn an_animated_things_body_survives_a_save() {
    let w = hall(50);
    let loaded = crate::save::decode(&crate::save::encode(&w), content(50)).expect("decodes");
    let candlestick = at(&loaded, Pos::new(2, 2));
    assert_eq!(
        loaded.state.actors[&candlestick].inventory,
        w.state.actors[&candlestick].inventory
    );
}

#[test]
fn a_fight_with_animated_things_replays_exactly() {
    let mut w = hall(50);
    let mut replay = Replay::new(&w);
    for action in parse_actions("move:W move:W wait*3 move:E move:E").expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    let (again, divergence) = replay.play(content(50)).expect("plays");
    assert!(divergence.is_none(), "the replay verifies");
    assert_eq!(again.state_hash(), w.state_hash());
}
