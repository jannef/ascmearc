//! The bombers (the potions wave 2 design §5, §7; `hurl.rs`): a creature whose throw is a flask
//! hurls it, and it shatters and splashes as the player's does, its splash the thrower's; the
//! player who sees it is told and learns the flask; up close it fights in melee; nothing of the
//! throw lands; the three shipped bombers throw from a supply with a cooldown: made with
//! it, a flask spent a throw, none left none thrown, the rest dropped; the content check; replays.

use crate::action::AttackKind;
use crate::content::ZoneKind;
use crate::test_support::{
    attacks, builtin, events, first_of, outfit, replays_and_saves, run, said as texts, scene,
    weapon_values,
};
use crate::world::combat::fight::Harm;
use crate::world::turn::plan::{Plan, Throws};
use crate::world::*;

/// A lit hall of `map` (`@` the player, `k` a kobold alchemist, `g` a goblin firebomber, `c` a
/// cultist chymist), the player with plenty of hit points.
fn hall(map: &str) -> World {
    scene(map)
        .legend('k', "creature = \"kobold+alchemist\"")
        .legend('g', "creature = \"goblin+firebomber\"")
        .legend('c', "creature = \"cultist+chymist\"")
        .world()
}

/// Whether anything of `object` lies anywhere on the level.
fn lying(w: &World, object: &str) -> bool {
    let id = w.content.object_id(object).expect("object");
    let level = w.state.current();
    let (width, height) = (level.width(), level.height());
    (0..height).any(|y| {
        (0..width).any(|x| (level.objects_at(Pos::new(x, y)).iter()).any(|s| s.object == id))
    })
}

#[test]
fn the_kobold_alchemist_hurls_oil_and_the_floor_goes_slick_by_its_hand() {
    let mut w = hall("#########\n#@.....k#\n#########\n");
    let kobold = first_of(&w, "kobold+alchemist");
    let oil = w.content.object_id("flask_of_oil").expect("oil");
    run(&mut w, "wait*4");
    let said = texts(&w);
    assert!(
        said.contains(&"The kobold alchemist hurls a flask.".to_string()),
        "{said:?}"
    );
    assert!(
        said.contains(&"It was a flask of oil.".to_string()),
        "{said:?}"
    );
    assert!(w.state.known_scrolls.contains(&oil), "seen, so learned");
    let zones = w.zones();
    assert!(!zones.is_empty(), "the oil spread");
    assert!(zones.iter().all(|z| z.kind() == ZoneKind::Slick));
    assert!(
        zones.iter().all(|z| z.by() == kobold),
        "the zone is the thrower's"
    );
    assert!(!lying(&w, "flask_of_oil"), "nothing of the throw lands");
}

#[test]
fn the_firebombers_blast_hurts_and_is_no_attack_roll() {
    let mut w = hall("#########\n#@.....g#\n#########\n");
    let (bomber, player) = (first_of(&w, "goblin+firebomber"), w.state.player);
    let before = w.state.player().hp;
    let events = events(&mut w, "wait*4");
    assert!(w.state.player().hp < before, "the blast struck");
    let blows = attacks(&events, bomber, player);
    let rolled = blows.iter().any(|b| b.0 == AttackKind::Thrown);
    assert!(!rolled, "a flask has no to-hit roll");
    assert!(
        texts(&w).contains(&"It was a flask of fire.".to_string()),
        "{:?}",
        texts(&w)
    );
    assert!(!lying(&w, "flask_of_fire"));
}

#[test]
fn a_bomber_beside_its_foe_fights_in_melee() {
    let mut w = hall("#########\n#@k.....#\n#########\n");
    let (kobold, player) = (first_of(&w, "kobold+alchemist"), w.state.player);
    let events = events(&mut w, "wait*4");
    let blows = attacks(&events, kobold, player);
    assert!(!blows.is_empty(), "{events:?}");
    assert!(blows.iter().all(|b| b.0 == AttackKind::Melee), "{blows:?}");
    assert_eq!(throws(&w), 0, "{:?}", texts(&w));
}

#[test]
fn a_bombers_flasks_are_its_supply_and_no_gear_lines() {
    // A creature that throws flasks from a supply carries none in its gear.
    let content = builtin();
    let bombers = (content.creature_defs().iter()).filter_map(|d| Some((d, d.throw.as_ref()?)));
    for (def, throw) in bombers {
        if throw.supply.is_none() || content.object(throw.object).flask.is_none() {
            continue;
        }
        let geared = (def.gear.lines.iter())
            .flat_map(|l| &l.one_of)
            .flat_map(|(stacks, _)| stacks)
            .any(|s| s.object == throw.object);
        assert!(!geared, "{}", def.id);
    }
}

/// How many of `object` actor `id` carries.
fn carried(w: &World, id: ActorId, object: &str) -> u32 {
    let object = w.content.object_id(object).expect("object");
    (w.state.actors[&id].inventory.iter())
        .filter(|s| s.object == object)
        .map(|s| s.count)
        .sum()
}

/// Sets how many of `object` actor `id` carries to `count`, in one stack, and takes off what it
/// wears.
fn give(w: &mut World, id: ActorId, object: &str, count: u32) {
    let content = w.content.clone();
    let object = w.content.object_id(object).expect("object");
    let me = w.state.actors.get_mut(&id).expect("there");
    me.edit(&content)
        .inventory
        .edit_stacks(&content, |v| v.retain(|s| s.object != object));
    me.edit(&content)
        .inventory
        .set_equipment(Default::default(), &content);
    if count > 0 {
        me.edit(&content)
            .inventory
            .push(crate::object::Stack::new(object, count), &content);
    }
}

/// How many flasks the player has seen thrown so far.
fn throws(w: &World) -> usize {
    (texts(w).iter())
        .filter(|l| l.ends_with("hurls a flask."))
        .count()
}

#[test]
fn a_firebomber_placed_with_no_kit_carries_its_flasks() {
    let w = hall("#########\n#@.....g#\n#########\n");
    let bomber = first_of(&w, "goblin+firebomber");
    let throw = (w
        .content()
        .creature(w.state.actors[&bomber].creature)
        .throw
        .as_ref())
    .expect("a throw");
    let supply = throw.supply.expect("a supply");
    let flasks = i32::try_from(carried(&w, bomber, "flask_of_fire")).expect("a few");
    assert!((supply.min()..=supply.max()).contains(&flasks), "{flasks}");
}

#[test]
fn a_firebomber_throws_then_not_again_until_its_cooldown_is_over() {
    // The player walks away down a long hall, the firebomber after them.
    let mut w =
        hall("#######################\n#..................@..g#\n#######################\n");
    let bomber = first_of(&w, "goblin+firebomber");
    give(&mut w, bomber, "flask_of_fire", 6);
    let thrown = w.content.status_id("thrown").expect("the cooldown status");
    run(&mut w, "wait");
    assert_eq!(throws(&w), 1, "{:?}", texts(&w));
    assert_eq!(
        carried(&w, bomber, "flask_of_fire"),
        5,
        "the throw spent one"
    );
    assert!(w.state.actors[&bomber].effects.has(thrown));
    let (player, at) = (w.state.player, w.player_pos());
    assert!(!w.hurls_at(bomber, player, at), "not while it cools");
    // While the cooldown lasts it throws nothing, its foe in range all along.
    let mut turns = 0;
    while w.state.actors[&bomber].effects.has(thrown) {
        assert_eq!(throws(&w), 1, "turn {turns}: {:?}", texts(&w));
        run(&mut w, "move:W");
        turns += 1;
        assert!(turns < 10, "the cooldown ends");
    }
    assert!(turns >= 4, "{turns}");
    run(&mut w, "move:W*2");
    assert_eq!(throws(&w), 2, "ready again, it throws: {:?}", texts(&w));
}

#[test]
fn with_its_flasks_spent_a_firebomber_clubs_and_its_leftovers_fall_where_it_dies() {
    let mut w = hall("#########\n#@.....g#\n#########\n");
    let content = w.content.clone();
    let bomber = first_of(&w, "goblin+firebomber");
    give(&mut w, bomber, "flask_of_fire", 1);
    run(&mut w, "wait");
    assert_eq!(throws(&w), 1);
    assert_eq!(carried(&w, bomber, "flask_of_fire"), 0);
    // None left: its cooldown over, it still throws nothing, and comes to club.
    let thrown = w.content.status_id("thrown").expect("the cooldown status");
    let me = w.state.actors.get_mut(&bomber).expect("there");
    me.edit(&content).effects.remove(thrown);
    let (player, at) = (w.state.player, w.player_pos());
    assert!(!w.hurls_at(bomber, player, at));
    let events = events(&mut w, "wait*8");
    assert_eq!(throws(&w), 1, "{:?}", texts(&w));
    let blows = attacks(&events, bomber, player);
    assert!(blows.iter().any(|b| b.0 == AttackKind::Melee), "{blows:?}");
    // What it has left falls where it dies.
    give(&mut w, bomber, "flask_of_fire", 3);
    let mut events = Vec::new();
    assert!(w.hurt(bomber, 100_000, Harm::Actor(player), &mut events));
    assert!(lying(&w, "flask_of_fire"), "its flasks fell");
}

#[test]
fn a_throw_without_damage_must_be_of_a_flask() {
    let creature = |object: &str| {
        format!(
            "[[creature]]\nid = \"odd\"\nname = \"odd\"\nglyph = \"o\"\nfg = \"#808080\"\n\
             weight = 30000\n[creature.throw]\nobject = \"{object}\"\nrange = 6\nverb = \"hurls\"\n"
        )
    };
    let odd = |object: &str| scene("").file("data/creatures/odd.toml", &creature(object));
    let err = odd("rock").refusal();
    assert!(err.contains("no `damage`"), "{err}");
    odd("flask_of_tar").load().expect("a flask needs none");
}

#[test]
fn a_bombers_throws_replay_and_save() {
    let map = "##########\n#@......c#\n##########\n";
    let (w, _) = replays_and_saves(hall(map), "wait*5");
    assert!(throws(&w) > 0, "{:?}", texts(&w));
}

/// A flask is glass, not a weapon: skill at throwing hurries no one's throw of it.
#[test]
fn skill_at_throwing_hurries_no_flask() {
    let w = hall("#########\n#@.....k#\n#########\n");
    let kobold = first_of(&w, "kobold+alchemist");
    for (id, what) in [(w.state.player, Throws::Carried(0)), (kobold, Throws::Own)] {
        let price = |value| {
            let mut w = w.clone();
            outfit(&mut w, id, []);
            give(&mut w, id, "flask_of_oil", 2);
            weapon_values(&mut w, id, &[("thrown", value)]);
            let at = w.state.actors[&id].pos.step(Dir::N);
            w.carry_out(id, Plan::Throw { what, at }, &mut Vec::new())
        };
        assert_eq!(price(100), price(1), "{what:?}");
    }
}

/// A bomber of two kinds of flask is made with a supply of each and throws the kind it has most
/// of, so they fly in turn.
#[test]
fn a_bomber_of_two_kinds_throws_them_in_turn() {
    let one = "object = \"flask_of_fire\"";
    let bomber = |to: &str, more: &str| {
        scene("#########\n#@.....g#\n#########\n")
            .legend('g', "creature = \"goblin+firebomber\"")
            .edit("templates", one, to)
            .edit("templates", "supply = \"2d3\"", more)
    };
    let two = format!("{one}\nalso = [\"flask_of_tar\"]");
    let mut w = bomber(&two, "supply = \"1d1+1\"").world();
    let goblin = first_of(&w, "goblin+firebomber");
    let left = |w: &World| {
        ["flask_of_fire", "flask_of_tar"].map(|id| {
            let id = w.content.object_id(id).expect("a flask");
            (w.state.actors[&goblin].inventory.iter())
                .filter(|s| s.object == id)
                .map(|s| s.count)
                .sum::<u32>()
        })
    };
    let at = w.player_pos();
    let mut counts = vec![left(&w)];
    for _ in 0..4 {
        w.throw_at(goblin, Throws::Own, at, &mut Vec::new());
        counts.push(left(&w));
    }
    assert_eq!(counts, [[2, 2], [1, 2], [1, 1], [0, 1], [0, 0]]);

    let err = bomber(&two, "").refusal();
    assert!(err.contains("`also` needs a `supply`"), "{err}");
    let rock = format!("{one}\nalso = [\"rock\"]");
    let err = bomber(&rock, "supply = \"2d3\"").refusal();
    assert!(err.contains("also `rock`, which is no flask"), "{err}");
}
