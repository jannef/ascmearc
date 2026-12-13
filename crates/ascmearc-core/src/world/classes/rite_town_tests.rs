//! The rite in a town (`world/classes/rite.rs`, `world/people/town_outrage.rs`; the designs
//! `docs/design/defile.md` §6 and `docs/design/faithless-priest-paladin.md` §1): an altar made
//! old there turns the town, its people, shops, and a creature made later, the player's allies
//! left alone; it asks first; a town never forgives; a save.

use crate::ability::Ability;
use crate::alignment::Score;
use crate::content::FactionId;
use crate::piety::Piety;
use crate::test_support::{run, said};
use crate::world::people::shop::ShopStatus;
use crate::world::*;

// Cēaptūn, its Mynster altar at (26, 27), the priest below it.

/// A priest of the Dark at Cēaptūn below its altar, leaning evil, holding Defile, with mana and
/// hit points to spare. No Spellcraft check after a cast: Defile always goes off.
fn town() -> World {
    let quiet = Arc::new(crate::world::magic::caster_tests::quiet());
    let mut w = World::new(quiet, "ceaptun", None).expect("Cēaptūn");
    let dark = w.content.faiths().id("dark").expect("the Dark");
    w.state.progress.piety.insert(dark, Piety::new(0));
    let content = w.content.clone();
    let me = w.player_mut();
    me.rare_mut().faith = Some(dark);
    me.rare_mut().alignment = Some(Score::new(-1));
    me.take_talent(&content, "defile", None);
    me.edit(&content).mana_base = 200;
    me.mana = 200;
    me.edit(&content).hp_base = 5000;
    let max = w.state.player().max_hp();
    w.player_mut().hp = max;
    let me = w.state.player;
    w.state.actors.get_mut(&me).expect("player").pos = Pos::new(26, 28);
    w.perceive(&mut Vec::new());
    w
}

/// Cēaptūn's folk's faction (its town's `faction`).
fn townsfolk(w: &World) -> FactionId {
    w.content.factions().id("ceaptun").expect("ceaptun")
}

/// The creatures of Cēaptūn's faction.
fn folk(w: &World) -> Vec<ActorId> {
    let faction = townsfolk(w);
    (w.state.actors.on_level("ceaptun"))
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
        Pos::new(25, 28),
        AllySource::Summoned { spell: None },
        None,
    );
    let theirs = folk(&w);
    assert!(theirs.len() > 10, "the town's folk are its faction");
    assert!(theirs.iter().all(|&id| !hostile(&w, id)));
    run(&mut w, "use:defile");
    assert!(
        said(&w)
            .iter()
            .any(|l| l == "Cēaptūn will not forgive this.")
    );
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
        creature: w.content.creature_id("villager").expect("villager"),
        faction: Some(townsfolk(&w)),
        alignment: None,
        npc: None,
        pos: Pos::new(30, 30),
        route: Vec::new(),
        carry: Vec::new(),
        equipment: Default::default(),
        rolls_gear: false,
        asleep: false,
        status: Vec::new(),
    };
    let content = w.content.clone();
    let made =
        crate::world::levels::travel::make_creature(&mut w.state, &content, "ceaptun", &spawn);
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
