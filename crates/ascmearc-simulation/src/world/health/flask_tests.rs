//! Flasks (`flask.rs`): a potion thrown shatters where it breaks,
//! a flask casting its spell there; who stands in the way catches it; the splash's kills are the
//! thrower's; an unknown flask is learned only when its breaking is seen; refusals; saves and
//! replays; the content checks.

use crate::action::{MissileEnd, SpellShape};
use crate::content::{Stance, ZoneKind};
use crate::test_support::{
    Scene, actor_at, carried, hp_lost, refuses, run, said as texts, scene, severity,
};
use crate::world::*;

// A training dummy takes a lot and never fights back.
const DUMMY: &str = "[[creature]]\nid = \"dummy\"\nname = \"training dummy\"\nglyph = \"D\"\n\
     fg = \"#806040\"\nweight = 30000\nfaction = \"wildlife\"\nbase_hp = 1000\n";

/// A fixture flask of `spell` (`id`, coloured `colour` in `fg`), its drink a harm.
fn flask(id: &str, spell: &str, (colour, fg): (&str, &str)) -> String {
    format!(
        "[[object]]\nid = \"{id}\"\nname = \"{id}\"\nglyph = \"!\"\nfg = \"{fg}\"\n\
         class = \"potions\"\nmaterials = [\"glass\"]\nweight = 250\nvalue = 10\n\
         stackable = true\n\n[object.drink]\nkind = \"harm\"\ndice = \"1\"\n\
         status = \"poisoned\"\ncolour = \"{colour}\"\n\n[object.throw]\nspell = \"{spell}\"\n"
    )
}

/// The pack every test starts with: a, three fire flasks (Fireball); b, two sleeping draughts;
/// c, two weakness flasks (Hex of weakness, a ray); d, a slick flask (Slick, a zone); e, a
/// potion of healing.
const PACK: &str = "carry = [\"fire_flask*3\", \"sleeping_draught*2\", \"weakness_flask*2\", \
     \"slick_flask\", \"potion_of_healing\"]";

/// A hall of `map` (`@` the player, `D` a dummy, `r` a giant rat) with the fixture flasks in the
/// pack (three greater potions out, so the labels go round), the shipped factions at peace.
fn hall(map: &str) -> Scene {
    let fire = flask("fire_flask", "fireball", ("scarlet", "#e04020"));
    let weakness = flask("weakness_flask", "hex_of_weakness", ("indigo", "#4830a0"));
    let slick = flask("slick_flask", "slick", ("colourless", "#c0c8cc"));
    let mut hall = (scene(map).at_peace())
        .legend('D', "creature = \"dummy\"")
        .legend('r', "creature = \"rat\"")
        .start(PACK)
        .file("data/objects/fire_flask.toml", &fire)
        .file("data/objects/weakness_flask.toml", &weakness)
        .file("data/objects/slick_flask.toml", &slick)
        .file("data/creatures/dummy.toml", DUMMY);
    for gone in ["wit", "will", "presence"] {
        // The potion and the brew that makes it.
        hall = (hall.without(&format!("data/objects/greater_potion_of_{gone}.toml"))).without(
            &format!("data/recipes/alchemy/greater_potion_of_{gone}.toml"),
        );
    }
    hall
}

fn world(map: &str) -> World {
    hall(map).world()
}

fn know(w: &mut World, object: &str) {
    let id = w.content.object_id(object).expect("object");
    w.state.known_scrolls.insert(id);
}

/// The missile's path and end, and where the splash's effect went off, from one throw's events.
fn flight(out: &Outcome) -> (Vec<Pos>, MissileEnd, Option<Pos>) {
    let (path, end) = (out.events.iter())
        .find_map(|e| match e {
            Event::Missile { path, end, .. } => Some((path.clone(), *end)),
            _ => None,
        })
        .expect("a missile");
    let center = out.events.iter().find_map(|e| match e {
        Event::Spell {
            shape: SpellShape::Burst { center, .. },
            ..
        } => Some(*center),
        _ => None,
    });
    (path, end, center)
}

#[test]
fn the_flasks_of_smoke_and_brilliance_and_the_vial_of_acid_throw_and_drink() {
    let mut w = world("##############\n#@.....D.....#\n##############\n");
    let dummy = actor_at(&w, 7, 1);
    let content = w.content.clone();
    for (id, spell) in [
        ("vial_of_acid", "acid_splash"),
        ("flask_of_brilliance", "flare"),
        ("flask_of_smoke", "fume"),
        ("flask_of_brilliance", "flare"),
    ] {
        let object = content.object_id(id).expect(id);
        let flask = content.object(object).flask.as_ref().expect("a flask");
        assert_eq!(content.spell(flask.spell).id, spell);
        w.edit_player().inventory.push(Stack::one(object), &content);
    }
    run(&mut w, "throw:f:7,1");
    assert!(hp_lost(&w, dummy) > 0, "acid");
    // Then (each throw takes its stack away) a flash that stuns it.
    run(&mut w, "throw:f:7,1");
    assert!(texts(&w).contains(&"The training dummy is stunned.".to_string()));
    // Smoke over it, and the player no longer sees it.
    run(&mut w, "throw:f:7,1");
    let level = w.state.current();
    let smoke = level
        .zone_at(Pos::new(7, 1), w.state.time)
        .map(|z| z.kind());
    assert_eq!(smoke, Some(ZoneKind::Smoke));
    assert!(!w.perception.sees_actors_at(Pos::new(7, 1)));
    assert!(texts(&w).contains(&"Smoke billows from the shards.".to_string()));
    // Drunk, the flask of brilliance lights its drinker up.
    run(&mut w, "eat:f");
    assert_eq!(severity(&w, w.state.player, "lit"), Some(1));
}

#[test]
fn a_flask_flies_shatters_on_whom_it_is_thrown_at_and_casts_its_spell_there() {
    let mut w = world("############\n#@....D....#\n############\n");
    know(&mut w, "fire_flask");
    let dummy = actor_at(&w, 6, 1);
    let out = run(&mut w, "throw:a:6,1");
    assert!(out[0].took_turn);
    assert_eq!(carried(&w, "fire_flask"), 2, "one thrown, never kept");
    let (path, end, center) = flight(&out[0]);
    assert_eq!(path.last(), Some(&Pos::new(6, 1)));
    assert_eq!(end, MissileEnd::Struck);
    assert_eq!(
        center,
        Some(Pos::new(6, 1)),
        "the fireball goes off on the dummy"
    );
    assert!(hp_lost(&w, dummy) > 0);
    // Nothing lands: the flask broke.
    let level = w.state.current();
    assert!((1..11).all(|x| level.objects_at(Pos::new(x, 1)).is_empty()));
    assert!(texts(&w).contains(&"You throw the fire_flask.".to_string()));
}

#[test]
fn the_first_creature_in_the_way_catches_it_and_its_kills_are_the_throwers() {
    let mut w = world("############\n#@.r....D..#\n############\n");
    let rat = actor_at(&w, 3, 1);
    let dummy = actor_at(&w, 8, 1);
    w.state.actors.get_mut(&rat).expect("rat").hp = 1;
    assert_eq!(w.state.experience, 0);
    let out = run(&mut w, "throw:a:7,1");
    let (path, end, center) = flight(&out[0]);
    assert_eq!(path, vec![Pos::new(2, 1), Pos::new(3, 1)]);
    assert_eq!((end, center), (MissileEnd::Struck, Some(Pos::new(3, 1))));
    assert!(!w.state.actors.contains_key(&rat), "the splash killed it");
    assert!(
        w.state.experience > 0,
        "the rat's experience is the thrower's"
    );
    assert!(texts(&w).contains(&"The giant rat dies.".to_string()));
    assert_eq!(hp_lost(&w, dummy), 0, "out of the burst");
}

#[test]
fn an_unknown_flask_is_learned_when_its_breaking_is_seen() {
    let mut w = world("############\n#@....D....#\n############\n");
    let dummy = actor_at(&w, 6, 1);
    let draught = w.content.object_id("sleeping_draught").expect("draught");
    let unknown = w.lore().title(&Stack::one(draught));
    assert!(unknown.ends_with("pink potion"), "{unknown}");
    run(&mut w, "throw:b:6,1");
    assert_eq!(severity(&w, dummy, "drowsy"), Some(2));
    assert!(w.state.known_scrolls.contains(&draught));
    let said = texts(&w);
    let i = |line: &str| said.iter().position(|l| l == line).expect(line);
    let throw = i(&format!("You throw the {unknown}."));
    let words = i("A sweet, heavy mist puffs from the shards.");
    let learned = i("It was a sleeping draught.");
    let dozes = i("The training dummy is drowsy.");
    assert!(
        throw < words && words < learned && learned < dozes,
        "{said:?}"
    );
    assert_eq!(
        severity(&w, w.state.player, "drowsy"),
        None,
        "the thrower is spared"
    );
}

#[test]
fn a_flask_breaking_unseen_is_heard_and_teaches_nothing() {
    let mut w = (hall("############\n#@..D......#\n############"))
        .level("ambient = [0, 0, 0, 0]")
        .world();
    let dummy = actor_at(&w, 4, 1);
    let draught = w.content.object_id("sleeping_draught").expect("draught");
    assert!(!w.perception.is_visible(Pos::new(4, 1)), "dark");
    let out = run(&mut w, "throw:b:4,1");
    assert!(out[0].took_turn);
    assert_eq!(
        severity(&w, dummy, "drowsy"),
        Some(2),
        "it works all the same"
    );
    assert!(!w.state.known_scrolls.contains(&draught));
    assert!(!texts(&w).iter().any(|l| l.starts_with("It was")));
    assert!(texts(&w).contains(&"You hear a crash of glass.".to_string()));
}

#[test]
fn a_hex_flask_of_a_ray_falls_on_whoever_stands_where_it_breaks() {
    let mut w = world("############\n#@...r.....#\n############\n");
    know(&mut w, "weakness_flask");
    let rat = actor_at(&w, 5, 1);
    run(&mut w, "throw:c:5,1");
    assert!(severity(&w, rat, "weakened").is_some());
    // On no one: it shatters, and nothing more.
    let out = run(&mut w, "throw:c:3,1");
    assert!(out[0].took_turn);
    assert_eq!(carried(&w, "weakness_flask"), 0);
}

#[test]
fn a_zone_flask_lays_its_zone_by_the_thrower() {
    let mut w = world("############\n#@.........#\n############\n");
    run(&mut w, "throw:d:5,1");
    let zones = w.zones();
    assert_eq!(zones.len(), 1);
    assert_eq!(zones[0].kind(), ZoneKind::Slick);
    assert_eq!(zones[0].by(), w.state.player);
    assert!(zones[0].cells().any(|p| p == Pos::new(5, 1)));
}

#[test]
fn a_potion_without_a_throw_table_spills_uselessly_on_an_empty_cell() {
    let mut w = world("############\n#@.........#\n############\n");
    let healing = w.content.object_id("potion_of_healing").expect("healing");
    let out = run(&mut w, "throw:e:4,1");
    assert!(out[0].took_turn);
    assert_eq!(carried(&w, "potion_of_healing"), 0);
    assert!(!w.state.known_scrolls.contains(&healing), "nothing learned");
    assert!(texts(&w).contains(&"The potion shatters; the draught soaks away.".to_string()));
    assert!(
        !out[0]
            .events
            .iter()
            .any(|e| matches!(e, Event::Spell { .. }))
    );
}

/// The potion of healing thrown at a creature of type `letter` (`D`, `s`) four cells off, five
/// hundred hit points short of its maximum, an "ally", a "foe", or a bystander: the world, the
/// creature, and the hit points it had before and has after.
fn healed(letter: char, side: &str) -> (World, ActorId, i32, i32) {
    let map = format!("############\n#@..{letter}......#\n############\n");
    let bones = DUMMY.replacen("\"dummy\"", "\"bones\"\ntraits = [\"undead\"]", 1);
    let mut w = (hall(&map).legend('s', "creature = \"bones\""))
        .file("data/creatures/bones.toml", &bones)
        .world();
    let them = actor_at(&w, 4, 1);
    let player = w.state.player;
    if side == "foe" {
        let outraged = w.content.factions().id("outraged");
        (w.state.actors.get_mut(&them).expect("there").rare_mut()).faction_override = outraged;
    }
    if side == "ally" {
        let ally = crate::world::Ally {
            master: player,
            order: Order::Follow,
            source: AllySource::Summoned { spell: None },
            retinue: false,
            until: None,
            rooted: false,
        };
        let content = w.content.clone();
        w.state.actors.set_ally(&content, them, Some(ally));
    }
    let hp = w.state.actors[&them].max_hp() - 500;
    w.state.actors.get_mut(&them).expect("there").hp = hp;
    run(&mut w, "throw:e:4,1");
    assert_eq!(carried(&w, "potion_of_healing"), 0);
    let after = w.state.actors[&them].hp;
    (w, them, hp, after)
}

#[test]
fn a_thrown_healing_potion_heals_whoever_it_breaks_on_and_angers_no_one() {
    for side in ["ally", "bystander", "foe"] {
        let (w, them, before, after) = healed('D', side);
        assert!(
            (2..=16).contains(&(after - before)),
            "2d8 back: {before}, {after}"
        );
        assert_eq!(w.state.actors[&them].master().is_some(), side == "ally");
        let hostile = w.stance(w.state.player, them) == Stance::Hostile;
        assert_eq!(hostile, side == "foe", "{side}");
        let healing = w.content.object_id("potion_of_healing").expect("healing");
        assert!(w.state.known_scrolls.contains(&healing), "seen to work");
        let said = texts(&w);
        assert!(
            said.contains(&"The potion shatters.".to_string()),
            "{said:?}"
        );
        assert!(
            said.contains(&"It was a potion of healing.".to_string()),
            "{said:?}"
        );
    }
}

#[test]
fn a_thrown_healing_potion_sears_an_undead_and_is_an_attack_on_it() {
    let (w, them, before, after) = healed('s', "bystander");
    assert!(
        (2..=16).contains(&(before - after)),
        "2d8 of fire: {before}, {after}"
    );
    assert_eq!(w.stance(w.state.player, them), Stance::Hostile);
    let healing = w.content.object_id("potion_of_healing").expect("healing");
    assert!(w.state.known_scrolls.contains(&healing), "seen to work");
}

#[test]
fn a_healing_draught_that_sears_cures_nothing() {
    let dice = "1d1".parse().expect("dice");
    let cures = ["antidote".to_owned()];
    for (letter, left) in [('s', Some(2)), ('D', None)] {
        let (mut w, them, ..) = healed(letter, "bystander");
        let poisoned = w.content.status_id("poisoned").expect("poisoned");
        let content = w.content.clone();
        let effects = &mut w.edit_actor(them).expect("there").effects;
        effects.add(poisoned, content.status(poisoned), 2, None);
        let by = w.state.player;
        w.healing_draught((by, them), None, (&dice, &cures), &mut Vec::new());
        assert_eq!(severity(&w, them, "poisoned"), left, "{letter}");
    }
}

#[test]
fn refused_throws_take_no_time_and_keep_the_flask() {
    let mut w = world(
        "##########################\n#@.......................#\n##########################\n",
    );
    let refusals = [
        ("throw:a:1,1", "You cannot throw at yourself."),
        ("throw:a:12,1", "That is out of range."),
        // A potion with no throw table flies as far as an improvised weapon.
        ("throw:e:6,1", "That is out of range."),
        ("throw:z:3,1", "You carry no such thing."),
    ];
    for (action, said) in refusals {
        refuses(&mut w, action, said);
    }
}

#[test]
fn a_flask_thrown_too_close_catches_its_thrower_and_may_kill_them() {
    let mut w = (hall("############\n#@.........#\n############"))
        .start("hp = 0")
        .world();
    w.player_mut().hp = 1;
    run(&mut w, "throw:a:2,1");
    let death = w.state.death.as_ref().expect("dead");
    assert_eq!(
        death.cause,
        Some(Cause::Flask(
            w.content.object_id("fire_flask").expect("flask")
        ))
    );
}

#[test]
fn throwing_flasks_survives_saves_and_replays() {
    let w = world("############\n#@....D....#\n#..r.......#\n############\n");
    crate::test_support::replays_and_saves(w, "throw:a:6,1 wait throw:b:3,2 throw:d:8,2");
}

#[test]
fn content_refuses_a_flask_of_no_spell_and_nothing_else() {
    let flask = |throw: &str| {
        format!(
            "[[object]]\nid = \"odd_flask\"\nname = \"odd flask\"\nglyph = \"!\"\n\
             fg = \"#5a4030\"\nclass = \"potions\"\nmaterials = [\"glass\"]\n\
             weight = 250\nvalue = 10\nstackable = true\n\n[object.throw]\n{throw}\n"
        )
    };
    let bad = flask("spell = \"no_such\"");
    let err = (hall("#@#").file("data/objects/odd_flask.toml", &bad)).refusal();
    assert!(err.contains("unknown spell `no_such`"), "{err}");
    // The data author is trusted: any spell, rung, and range load.
    let odd = flask("spell = \"haste\"\nrungs = 9\nrange = 1");
    let odd = hall("#@#").file("data/objects/odd_flask.toml", &odd);
    odd.load().expect("loads");
}
