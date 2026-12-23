//! The rest of the gift table (P6): a fixture run
//! that eats all ten keepers each with its signature, Twice-born's rising beside the
//! Phoenix's, and the new relations at work.

use crate::character::CharacterSpec;
use crate::content::GiftTier;
use crate::dump::{self, Layer};
use crate::stats::Stat;
use crate::test_support::{CONTENT as BUILTIN, times_said};
use crate::world::character::craving_tests::eat;
use crate::world::combat::fight::Harm;
use crate::world::test_actors::born_on;
use crate::world::*;

/// The ten keepers of Grundlēas, from the shallowest.
const KEEPERS: [&str; 10] = [
    "gnaegan",
    "attorcoppe",
    "hrimwyrm",
    "wealaf",
    "grundwyrgen",
    "ligetdry",
    "staneoten",
    "nihtscinna",
    "waelcyrge",
    "nithdraca",
];

/// A human warrior with their kit in a pantry, food underfoot and nothing else about (seed 7):
/// born under the Phoenix, as it happens.
fn eater() -> World {
    crate::world::character::craving_tests::pantry()
        .character("human,warrior")
        .kit()
        .seed(7)
        .world()
}

fn holds(w: &World, id: &str) -> bool {
    let me = w.state.player();
    me.rare().talents.has(id) && me.rare().boons.iter().any(|b| b.id == id)
}

fn give(w: &mut World, id: &str) {
    w.apply(&Action::Profane(id.into()));
}

/// The acceptance's fixture run: a meal of each keeper in turn. Each gives its one signature
/// and a new gift for each of its rolls, and what may still be drawn only shrinks, past the
/// thirteenth gift received, which dooms (`profane_taken.rs`).
#[test]
fn ten_meals_give_ten_signatures_and_a_shrinking_pool() {
    let mut w = eater();
    let open = |w: &World| -> usize { GiftTier::ALL.iter().map(|&t| w.gift_pool(t).0).sum() };
    let mut pools = vec![open(&w)];
    for (meals, keeper) in KEEPERS.iter().enumerate() {
        let had = w.state.gifts_received.clone();
        eat(&mut w, keeper);
        let new: Vec<&String> = w.state.gifts_received.difference(&had).collect();
        let def = w.content.creature_id(keeper).expect("a keeper");
        let on_eat = w.content.creature(def).on_eat.as_ref().expect("a corpse");
        let rolls = on_eat.profane.as_ref().expect("its draws").rolls;
        assert_eq!(new.len(), 1 + usize::from(rolls), "{keeper}: a gift a roll");
        let signatures = new.into_iter().filter(|id| {
            let talent = w.content.talents().id(id).expect("a gift");
            !w.content.profane().gift(talent).expect("a gift").drawn()
        });
        assert_eq!(signatures.count(), 1, "{keeper}: meal {}", meals + 1);
        assert!(w.state.gifts_received.is_superset(&had));
        pools.push(open(&w));
    }
    assert!(
        pools.is_sorted_by(|a, b| a >= b) && pools[10] < pools[0],
        "{pools:?}"
    );
    assert!(w.death().is_none() && w.state.progress.doom.is_some());
}

/// A human warrior in the showcase (seed 7) born under the fire `animal`.
fn born(animal: &str) -> World {
    let spec: CharacterSpec = "human,warrior".parse().expect("a character");
    let mut w =
        World::with_character(BUILTIN.clone(), "showcase", Some(7), Some(&spec)).expect("world");
    born_on(&mut w, ("fire", animal), 2);
    w
}

fn talent_rows(w: &World) -> Vec<String> {
    dump::layer_rows(w, Layer::Talents)
}

#[test]
fn a_phoenix_who_is_twice_born_rises_twice() {
    let mut w = born("phoenix");
    give(&mut w, "twice_born");
    assert!(holds(&w, "twice_born"));
    let player = w.state.player;
    let mut events = Vec::new();
    assert!(
        !w.hurt(player, 999, Harm::Barbs(w.state.player), &mut events),
        "rises by the sign"
    );
    assert!(w.state.progress.happened(RISEN));
    assert!(!w.state.progress.happened(PROFANE_RISEN));
    let rows = talent_rows(&w);
    assert!(
        rows.contains(&"Rise from the ashes (sign, spent)".into()),
        "{rows:?}"
    );
    assert!(rows.contains(&"Twice-born (profane)".into()), "{rows:?}");
    assert!(
        !w.hurt(player, 999, Harm::Barbs(w.state.player), &mut events),
        "and by the gift"
    );
    assert!(w.state.progress.happened(PROFANE_RISEN));
    let rows = talent_rows(&w);
    assert!(
        rows.contains(&"Twice-born (profane, spent)".into()),
        "{rows:?}"
    );
    assert!(
        w.hurt(player, 999, Harm::Barbs(w.state.player), &mut events),
        "and then dies"
    );
    assert!(w.state.death.is_some());
}

#[test]
fn twice_born_alone_rises_once() {
    let mut w = born("griffin");
    give(&mut w, "twice_born");
    let player = w.state.player;
    let mut events = Vec::new();
    assert!(
        !w.hurt(player, 999, Harm::Barbs(w.state.player), &mut events),
        "rises"
    );
    assert!(times_said(&w, "You burst into flame and rise from your ashes!") > 0);
    assert!(w.state.progress.happened(PROFANE_RISEN));
    assert!(
        !w.state.progress.happened(RISEN),
        "the sign's once is not spent"
    );
    assert!(
        w.hurt(player, 999, Harm::Barbs(w.state.player), &mut events),
        "and then dies"
    );
}

#[test]
fn wyrm_blooded_replaces_ember_veined_and_its_glow() {
    let mut w = born("griffin");
    let fire = w.content.damage_type_id("fire").expect("fire");
    let total = |w: &World| w.resistances_of(w.state.player).total(Some(fire));
    let base = total(&w);
    give(&mut w, "ember_veined");
    let glow = w.content.light_id("ember_glow").expect("the preset");
    let mods = w.state.player().talent_mods(&w.content).clone();
    assert_eq!(mods.senses.inner_light, Some(glow));
    assert_eq!(total(&w), base + 50);
    give(&mut w, "wyrm_blooded");
    assert!(times_said(&w, "The glow under your skin goes out.") > 0);
    assert!(!holds(&w, "ember_veined") && holds(&w, "wyrm_blooded"));
    let mods = w.state.player().talent_mods(&w.content).clone();
    assert_eq!(mods.senses.inner_light, None);
    assert_eq!(total(&w), base + 50);
}

#[test]
fn palsied_undoes_adder_quick_and_nothing_more() {
    let mut w = born("griffin");
    let dex = |w: &World| w.state.player().stats.score(Stat::Dexterity);
    let before = dex(&w);
    give(&mut w, "adder_quick");
    assert_eq!(dex(&w), before + 2);
    give(&mut w, "palsied");
    assert!(times_said(&w, "Your hands slow, and their quickness drains away.") > 0);
    assert!(times_said(&w, "The palsy takes your quick hands, and nothing more.") > 0);
    assert!(!holds(&w, "adder_quick") && !holds(&w, "palsied"));
    assert_eq!(dex(&w), before);
    // Without the boon it is a bane in its own right.
    give(&mut w, "palsied");
    assert!(holds(&w, "palsied"));
    assert_eq!(dex(&w), before - 3);
}

#[test]
fn scaled_excludes_the_brittle_and_the_hollow() {
    let mut w = born("griffin");
    give(&mut w, "scaled");
    let content = w.content.clone();
    let book = content.talents();
    for other in ["paper_skinned", "glass_boned", "hollowed"] {
        let gift = (content.profane())
            .gift(book.id(other).expect(other))
            .expect("a gift");
        assert!(!w.may_take_gift(gift), "{other}");
    }
}

#[test]
fn wing_shouldered_bars_the_cloak() {
    let mut w = born("griffin");
    give(&mut w, "wing_shouldered");
    let mods = w.state.player().talent_mods(&w.content).clone();
    let cloak = w.content.slot_id("cloak").expect("a cloak slot");
    assert!(mods.slots.barred(cloak).is_some());
}
