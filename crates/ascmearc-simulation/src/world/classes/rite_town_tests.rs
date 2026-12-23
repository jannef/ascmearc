//! The rite in a town (`world/classes/rite.rs`, `world/people/town_outrage.rs`):
//! an altar made old there turns the town, its people, shops, and a creature made later, the
//! player's allies left alone; it asks first; a town never forgives; a save.

use crate::ability::Ability;
use crate::alignment::Score;
use crate::content::FactionId;
use crate::piety::Piety;
use crate::test_support::{run, said, scene};
use crate::world::people::shop::ShopStatus;
use crate::world::*;

/// A town of the Mynster's altar, three cottars west of it and a weaponsmith's east; a priest of
/// the Dark below the altar, leaning evil, holding Defile, which always goes off, with mana to
/// spare.
fn town() -> World {
    let map = "\
##########
#c.A.#...#
#c.@.'...#
#c...#...#
##########";
    let shop = "name = \"Test\"\n[[shop]]\nkind = \"weaponsmith\"\nkeeper = \"Orvald\"\n\
                area = [6, 1, 8, 3]\npost = [8, 2]\n";
    let mut w = (scene(map).level(shop).without_miscasts())
        .legend('A', "terrain = \"altar\", faith = \"mynster\"")
        .legend('c', "creature = \"cottar\"")
        .legend('\'', "terrain = \"door_open\"")
        .file(
            "data/towns/test_town.toml",
            "[[town]]\nid = \"test_town\"\nname = \"Testwīc\"\nlevels = [\"scene\"]\n\
             faction = \"peaceful\"\n",
        )
        .world();
    let dark = w.content.faiths().id("dark").expect("the Dark");
    w.state.progress.piety.insert(dark, Piety::new(0));
    let content = w.content.clone();
    let me = w.player_mut();
    me.rare_mut().faith = Some(dark);
    me.rare_mut().alignment = Some(Score::new(-1));
    me.take_talent(&content, "defile", None);
    me.edit(&content).mana_base = 200;
    me.mana = 200;
    w.perceive(&mut Vec::new());
    w
}

/// The town's folk's faction.
fn townsfolk(w: &World) -> FactionId {
    w.content.factions().id("peaceful").expect("peaceful")
}

/// The creatures of the town's faction.
fn folk(w: &World) -> Vec<ActorId> {
    let faction = townsfolk(w);
    (w.state.actors.values())
        .filter(|a| a.id != w.state.player && a.faction(&w.content) == Some(faction))
        .map(|a| a.id)
        .collect()
}

/// Whether actor `id` is hostile to the player.
fn hostile(w: &World, id: ActorId) -> bool {
    w.stance(id, w.state.player) == crate::content::Stance::Hostile
}

#[test]
fn the_rite_asks_before_it_makes_a_towns_altar_old() {
    let w = town();
    assert!(w.perception().rite_turns_town(Ability::Spell(
        w.content.spell_id("defile").expect("Defile")
    )));
}

#[test]
fn an_altar_made_old_in_a_town_turns_it() {
    let mut w = town();
    let rat = w.content.creature_id("rat").expect("rat");
    let ally = w.make_ally(
        rat,
        Pos::new(3, 3),
        AllySource::Summoned { spell: None },
        None,
    );
    let theirs = folk(&w);
    assert!(theirs.len() >= 3, "the town's folk are its faction");
    assert!(theirs.iter().all(|&id| !hostile(&w, id)));
    run(&mut w, "use:defile");
    assert!(said(&w).iter().any(|l| l == "Test will not forgive this."));
    for &id in &theirs {
        assert!(hostile(&w, id), "{id:?}");
    }
    assert!(!hostile(&w, ally), "the player's own stays theirs");
    let shops = &w.state.current().shops;
    assert!(!shops.is_empty());
    assert!(
        shops.iter().all(|s| s.status != ShopStatus::Open),
        "no shop trades"
    );
}

#[test]
fn a_creature_made_in_a_turned_town_is_against_the_player() {
    let mut w = town();
    run(&mut w, "use:defile");
    let spawn = crate::content::CreatureSpawn {
        creature: w.content.creature_id("cottar").expect("cottar"),
        faction: Some(townsfolk(&w)),
        alignment: None,
        npc: None,
        pos: Pos::new(4, 3),
        route: Vec::new(),
        carry: Vec::new(),
        equipment: Default::default(),
        rolls_gear: false,
        asleep: false,
        status: Vec::new(),
    };
    let content = w.content.clone();
    let made = crate::world::levels::travel::make_creature(&mut w.state, &content, "scene", &spawn);
    assert!(hostile(&w, made));
}

#[test]
fn a_town_never_forgives() {
    let mut w = town();
    run(&mut w, "use:defile");
    let theirs = folk(&w);
    // A year later, nothing has changed.
    w.state.time += crate::time::Duration::hours(24 * 365);
    run(&mut w, "wait");
    for id in theirs {
        if w.state.actors.get(&id).is_some() {
            assert!(hostile(&w, id), "{id:?}");
        }
    }
}

#[test]
fn a_town_outraged_again_says_nothing() {
    let mut w = town();
    run(&mut w, "use:defile");
    let since = said(&w).len();
    w.outrage_town_here();
    assert_eq!(said(&w).len(), since);
}

#[test]
fn an_outraged_town_is_saved() {
    let mut w = town();
    run(&mut w, "use:defile");
    let bytes = crate::save::encode(&w);
    let loaded = crate::save::decode(&bytes, w.content.clone()).expect("loads");
    assert!(
        (loaded.state.progress.turned_factions).contains(&townsfolk(&w)),
        "the town stays turned"
    );
}
