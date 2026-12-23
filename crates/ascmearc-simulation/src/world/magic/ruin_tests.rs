//! Ruin: an area spell's damage type ruins the items lying in
//! it by `data/ruin.toml`; quest objects, uniques, and what is carried are spared; the draws are
//! the ruin stream's alone.

use super::spell::Caster;
use crate::content::{Burst, DamageTypeId};
use crate::magic::Rarity;
use crate::object::Stack;
use crate::test_support::{
    affixed, builtin, carried, draws, enchanted, gives, learn, level_to_spent, object, said, scene,
    showcase_caster,
};
use crate::world::*;

fn kind(w: &World, id: &str) -> DamageTypeId {
    w.content().damage_type_id(id).expect("a damage type")
}

/// A burst of `kind`, radius 1, doing no harm worth a roll.
fn burst(kind: Option<DamageTypeId>) -> Burst {
    Burst {
        spell: String::new(),
        radius: 1,
        damage: "1".parse().expect("a roll"),
        reroll: 0,
        kind,
        blast: 0,
        ice: None,
    }
}

/// A pile of `count` of `object` two cells east of the player, the player seeing it; its cell.
fn lay(w: &mut World, object: &str, count: u32) -> Pos {
    let content = w.content().clone();
    let object = content.object_id(object).expect("an object");
    let here = w.player_pos();
    let at = Pos::new(here.x + 2, here.y);
    let mut pile = w
        .state
        .current()
        .objects
        .get(&at)
        .cloned()
        .unwrap_or_default();
    pile.push(Stack::new(object, count));
    w.state.current_mut().set_pile(at, pile);
    *w.perception = w.computed_perception();
    at
}

/// How many of `object` lie at `at`.
fn lying(w: &World, at: Pos, object: &str) -> u32 {
    let object = w.content().object_id(object).expect("an object");
    (w.state.current().objects.get(&at).into_iter().flatten())
        .filter(|s| s.object == object)
        .map(|s| s.count)
        .sum()
}

/// `caster` bursts `burst` over `at`.
fn blow(w: &mut World, caster: Caster, at: Pos, burst: &Burst) {
    let here = w.player_pos();
    w.cast_burst(caster, (here, at), burst, &mut Vec::new());
}

fn wizard() -> World {
    showcase_caster(builtin(), "wizard")
}

/// The scrolls of fireball that fire's ruin row takes, of `count` lying, under `w`'s ruin stream
/// (mirrored: one draw each at the row's chance).
fn burnt(w: &World, count: u32) -> u32 {
    let content = w.content();
    let scroll = Stack::one(content.object_id("scroll_of_fireball").expect("a scroll"));
    let row = (content.ruin().row(content, kind(w, "fire"), &scroll)).expect("fire burns scrolls");
    let mut rng = crate::rng::Rng::ruin(w.state.seed);
    (0..count).filter(|_| rng.chance(row.percent)).count() as u32
}

#[test]
fn fire_burns_each_scroll_by_the_tables_chance() {
    let mut w = wizard();
    let at = lay(&mut w, "scroll_of_fireball", 200);
    let lost = burnt(&w, 200);
    let (player, fire) = (w.state.player, Some(kind(&w, "fire")));
    blow(&mut w, Caster::Actor(player), at, &burst(fire));
    assert_eq!(lying(&w, at, "scroll_of_fireball"), 200 - lost);
}

#[test]
fn fire_leaves_steel() {
    let mut w = wizard();
    let at = lay(&mut w, "long_sword", 1);
    let (player, fire) = (w.state.player, Some(kind(&w, "fire")));
    blow(&mut w, Caster::Actor(player), at, &burst(fire));
    assert_eq!(lying(&w, at, "long_sword"), 1);
}

#[test]
fn unread_scrolls_burnt_are_told_by_their_label_and_count() {
    // "102 scrolls labelled LORZUN burn up."
    let mut w = wizard();
    let at = lay(&mut w, "scroll_of_fireball", 200);
    let lost = burnt(&w, 200);
    let (player, fire) = (w.state.player, Some(kind(&w, "fire")));
    blow(&mut w, Caster::Actor(player), at, &burst(fire));
    assert!(
        (said(&w).iter()).any(
            |m| m.starts_with(&format!("{lost} scrolls labelled ")) && m.ends_with(" burn up.")
        ),
        "{:?}",
        said(&w)
    );
}

/// One scroll of fireball burnt by a fire whose ruin draw is rigged to take it.
fn one_burnt() -> (World, Pos) {
    let mut w = wizard();
    let at = lay(&mut w, "scroll_of_fireball", 1);
    let seed = (0..1000)
        .find(|&seed| {
            let mut copy = w.clone();
            copy.reseed(seed);
            burnt(&copy, 1) == 1
        })
        .expect("a seed whose first draw burns");
    w.reseed(seed);
    let (player, fire) = (w.state.player, Some(kind(&w, "fire")));
    blow(&mut w, Caster::Actor(player), at, &burst(fire));
    (w, at)
}

#[test]
fn one_lost_is_told_by_its_name() {
    let (w, _) = one_burnt();
    let told = (said(&w).iter())
        .filter(|m| m.ends_with(" burns up."))
        .count();
    assert_eq!(told, 1, "{:?}", said(&w));
}

#[test]
fn a_whole_stack_lost_takes_its_pile_with_it() {
    let (w, at) = one_burnt();
    assert_eq!(lying(&w, at, "scroll_of_fireball"), 0);
    assert!(!w.state.current().objects.contains_key(&at));
}

#[test]
fn quest_objects_and_uniques_survive_any_number_of_casts() {
    // Fire takes every apple and every long sword it reaches, here.
    let mut w = showcase_caster(
        scene("")
            .file(
                "data/ruin.toml",
                "[[ruin]]\ntype = \"fire\"\nclass = \"food\"\npercent = 100\n\
             says = [\"a\", \"b\"]\n[[ruin]]\ntype = \"fire\"\n\
             class = \"melee_weapons\"\npercent = 100\nsays = [\"a\", \"b\"]\n",
            )
            .content(),
        "wizard",
    );
    // The showcase's apples quest asks for apples; its letter is delivered.
    let at = lay(&mut w, "apple", 5);
    lay(&mut w, "bread", 3);
    let sword = object(&w, "long_sword");
    let mut unique = enchanted(w.content(), "long_sword", (Rarity::Unique, 1), Vec::new());
    unique.magic_mut().expect("magic").unique = Some("widowmaker".into());
    let mut pile = w.state.current().objects[&at].clone();
    pile.push(unique);
    pile.push(affixed(w.content(), "long_sword", &[("of_proof", 1)]));
    pile.push(Stack::new(sword, 1));
    // Nor does adamantium, which nothing harms.
    let adamantium = w.content().material_id("adamantium").expect("adamantium");
    let part = crate::item_parts::ItemPart::material(w.content(), None, adamantium);
    pile.push(Stack::new(sword, 1).with_parts(vec![part]));
    w.state.current_mut().set_pile(at, pile);
    let fire = Some(kind(&w, "fire"));
    let player = w.state.player;
    for _ in 0..20 {
        blow(&mut w, Caster::Actor(player), at, &burst(fire));
    }
    assert_eq!(lying(&w, at, "apple"), 5);
    assert_eq!(
        lying(&w, at, "long_sword"),
        3,
        "a unique, one of Proof, and one of adamantium never burn, a plain one does"
    );
    assert_eq!(lying(&w, at, "bread"), 0, "food no quest asks for burns");
}

#[test]
fn what_is_carried_is_untouched() {
    let mut w = wizard();
    gives(&mut w, "scroll_of_fireball", 50);
    let (here, player) = (w.player_pos(), w.state.player);
    let fire = Some(kind(&w, "fire"));
    blow(&mut w, Caster::Actor(player), here, &burst(fire));
    assert_eq!(carried(&w, "scroll_of_fireball"), 50);
}

#[test]
fn a_traps_burst_and_a_typeless_one_ruin_nothing_and_draw_nothing() {
    let mut w = wizard();
    let at = lay(&mut w, "scroll_of_fireball", 50);
    let trap = w.content().trap_id("fireball").expect("a fireball trap");
    let (player, fire) = (w.state.player, Some(kind(&w, "fire")));
    for (caster, kind) in [(Caster::Trap(trap), fire), (Caster::Actor(player), None)] {
        w.state.ruin_rng = None;
        blow(&mut w, caster, at, &burst(kind));
        assert_eq!(lying(&w, at, "scroll_of_fireball"), 50);
        assert!(w.state.ruin_rng.is_none(), "no draw from the ruin stream");
    }
}

#[test]
fn a_fireball_cast_burns_and_draws_from_its_own_stream() {
    let mut w = wizard();
    level_to_spent(&mut w, 40);
    learn(&mut w, "fireball");
    w.player_mut().mana = 100;
    let at = lay(&mut w, "scroll_of_fireball", 100);
    let rng = draws(&w);
    let mut other = w.clone();
    w.apply(&Action::Cast("fireball".into(), Some(at)));
    assert!(lying(&w, at, "scroll_of_fireball") < 100);
    // The same cast over no pile rolls the gameplay stream the same.
    other.state.current_mut().set_pile(at, Vec::new());
    other.apply(&Action::Cast("fireball".into(), Some(at)));
    assert_eq!(draws(&w), draws(&other));
    assert_ne!(draws(&w), rng, "the cast rolled its damage");
    assert!(other.state.ruin_rng.is_none());
}
