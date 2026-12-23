//! The birth sign's gifts from the Roc to the Barghest: each changes the
//! one rule it names, and the Phoenix rises from its ashes once in a life.

use crate::character::CharacterSpec;
use crate::content::Sign;
use crate::dump::{self, Layer};
use crate::magic::loot::Finder;
use crate::object::Stack;
use crate::perception::Freshness;
use crate::stats::{PerStat, Stats};
use crate::test_support::{CONTENT as BUILTIN, Scene, act, said, scene};
use crate::time::Duration;
use crate::world::test_actors::Noticed;
use crate::world::*;

/// A human warrior in `scenario` born under the `element` `animal` (`None`: under no sign).
fn born_in(content: Arc<Content>, scenario: &str, sign: Option<(&str, &str)>) -> World {
    let spec: CharacterSpec = "human,warrior".parse().expect("a character");
    let mut w =
        World::with_character(content.clone(), scenario, Some(7), Some(&spec)).expect("world");
    // Never a lucky day: the 2nd is none's.
    w.state.character.as_mut().expect("a character").born.day = 2;
    crate::test_support::born_under(
        &mut w,
        sign.map(|(animal, element)| Sign {
            animal: animal.into(),
            element: element.into(),
        }),
    );
    w
}

fn born_under(animal: &str, element: &str) -> World {
    born_in(BUILTIN.clone(), "showcase", Some((animal, element)))
}

fn unborn() -> World {
    born_in(BUILTIN.clone(), "showcase", None)
}

fn mods(w: &World) -> crate::talent::TalentMods {
    w.state.player().talent_mods(w.content()).clone()
}

/// How many cells the player sees.
fn seen(w: &World) -> usize {
    (dump::layer_rows(w, Layer::Fov).iter())
        .map(|row| row.matches('*').count())
        .sum()
}

#[test]
fn eyes_of_the_heights_see_farther_on_the_overworld_by_day_and_by_night() {
    let roc = |sign| born_in(BUILTIN.clone(), "world", sign);
    let (mut high, mut low) = (roc(Some(("roc", "fire"))), roc(None));
    // Clear weather, so the sky is the same and the difference is the gift's.
    for w in [&mut high, &mut low] {
        w.apply(&"weather:clear".parse::<Action>().expect("an action"));
        w.apply(&"skip:4h".parse::<Action>().expect("an action"));
    }
    assert!(daylight_phase(&high) == crate::daylight::DayPhase::Day);
    assert!(seen(&high) > seen(&low), "farther by day");
    for w in [&mut high, &mut low] {
        w.apply(&"skip:12h".parse::<Action>().expect("an action"));
    }
    assert!(daylight_phase(&high) == crate::daylight::DayPhase::Night);
    assert!(seen(&high) > seen(&low), "farther by night");
}

fn daylight_phase(w: &World) -> crate::daylight::DayPhase {
    crate::daylight::phase(&crate::light::Sun::at(w.state.time, w.content.sky()))
}

#[test]
fn hoard_sense_leaves_the_map_as_it_is() {
    // Only what the loot rolls changes.
    let luck = Finder::of(&mods(&born_under("griffin", "fire")));
    let content = &*BUILTIN;
    let id = "depths:2";
    let plain = crate::mapgen::generate(content, ("showcase", 5), id, None).expect("level");
    let visit = crate::mapgen::Visit {
        finder: luck,
        ..Default::default()
    };
    let lucky =
        crate::mapgen::generate_for(content, ("showcase", 5), id, None, &visit).expect("level");
    assert_eq!(plain.terrain, lucky.terrain);
}

#[test]
fn those_set_in_their_ways_take_a_moment_to_change_stance() {
    let stance = "stance:aggressive".parse::<Action>().expect("an action");
    let mut free = unborn();
    let before = free.state.time;
    free.apply(&stance);
    assert_eq!(free.state.time, before, "free for others");
    let mut set = born_under("griffin", "fire");
    let wait = set.price_of(set.state.player, ActionKind::Wait) / 1000;
    let took = act(&mut set, "stance:aggressive").elapsed;
    assert_eq!(
        took.as_seconds(),
        u64::try_from(wait).expect("a price"),
        "a wait's time"
    );
    assert_eq!(
        set.state.player().stance,
        crate::content::CombatStance::Aggressive
    );
    assert!(
        said(&set)
            .iter()
            .any(|m| m == "You take an aggressive stance.")
    );
}

/// A creature of type `creature` with `hp` hit points beside the player, to the east.
fn beside(world: &mut World, creature: &str, hp: i32) -> ActorId {
    crate::test_support::beside(world, creature, crate::geom::Dir::E, hp, Noticed::ByPlayer)
}

fn ashen(w: &World) -> bool {
    let status = w.content().status_id("ashen").expect("ashen");
    w.state.player().effects.has(status)
}

#[test]
fn the_phoenix_rises_from_its_ashes_once_in_a_life() {
    let mut w = born_under("phoenix", "fire");
    w.edit_player().stats = Stats::new(PerStat::splat(14), PerStat::splat(18));
    let player = w.state.player;
    let kobold = beside(&mut w, "kobold", 50);
    let mut events = Vec::new();
    // A blow that would kill: the Phoenix rises instead, Ashen, with a third of its hit points.
    assert!(!w.hurt(
        player,
        999,
        crate::world::combat::fight::Harm::Actor(kobold),
        &mut events
    ));
    assert!(w.state.death.is_none());
    assert!(ashen(&w));
    let max = w.state.player().max_hp();
    assert_eq!(w.state.player().hp, (max * 33 / 100).max(1));
    assert!(w.state.progress.happened(RISEN));
    assert!(said(&w).contains(&"You burst into flame and rise from your ashes!".to_string()));
    // Flames burst from them: the effect over the cells around, and the kobold beside burns.
    assert!(events.iter().any(|e| matches!(
        e,
        Event::Spell { effect, shape: crate::action::SpellShape::Burst { radius: 1, .. }, .. }
            if effect == "phoenix_fire"
    )));
    assert!(w.state.actors[&kobold].hp < 50, "the kobold is burned");
    // The Talents page and the dump say it is spent.
    let rows = dump::layer_rows(&w, Layer::Talents);
    assert!(
        rows.contains(&"Rise from the ashes (sign, spent)".to_string()),
        "{rows:?}"
    );
    // Saved and restored, it stays spent: the next deadly blow kills.
    let mut w = crate::save::decode(&crate::save::encode(&w), w.content().clone()).expect("loads");
    assert!(w.state.progress.happened(RISEN));
    assert!(w.hurt(
        player,
        999,
        crate::world::combat::fight::Harm::Actor(kobold),
        &mut events
    ));
    assert!(w.state.death.is_some());
}

#[test]
fn the_phoenix_still_starves_and_others_never_rise() {
    let mut w = born_under("phoenix", "fire");
    let player = w.state.player;
    let when = w.state.time;
    assert!(w.hurt(
        player,
        999,
        crate::world::combat::fight::Harm::Starving(when),
        &mut Vec::new()
    ));
    assert!(w.state.death.is_some(), "starving kills");
    assert!(!w.state.progress.happened(RISEN));
    let mut other = unborn();
    let player = other.state.player;
    let kobold = beside(&mut other, "kobold", 5);
    assert!(other.hurt(
        player,
        999,
        crate::world::combat::fight::Harm::Actor(kobold),
        &mut Vec::new()
    ));
    // And a run without the gift writes nothing of it.
    assert!(other.state.progress.once.is_empty());
}

#[test]
fn the_phoenix_is_frail() {
    let w = born_under("phoenix", "fire");
    let content = w.content.clone();
    let mut whole = w.state.player().clone();
    whole.edit(&content).rare().talents = Default::default();
    let full = whole.max_hp();
    assert_eq!(w.state.player().max_hp(), (full * 90 / 100).max(1));
}

/// A dark room (no light at all) with the player in it.
fn cellar() -> Scene {
    scene("#######\n#.....#\n#..@..#\n#.....#\n#######").level("ambient = [0, 0, 0, 0]")
}

#[test]
fn inner_light_shows_the_cells_beside_in_the_dark() {
    let content = cellar().content();
    let lit = born_in(content.clone(), "scene", Some(("phoenix", "fire")));
    let dark = born_in(content, "scene", None);
    let next = lit.player_pos().step(crate::geom::Dir::E);
    assert!(
        lit.perception().light(next).is_some(),
        "the ember lights it"
    );
    assert!(dark.perception().light(next).is_none(), "dark without it");
    // Two cells away it is dark again: the ember reaches one.
    let far = next.step(crate::geom::Dir::E);
    assert!(lit.perception().light(far).is_none());
}

#[test]
fn hounds_nose_smells_blood_and_rot() {
    let mut w = born_under("barghest", "fire");
    let content = w.content().clone();
    let bleeding = content.status_id("bleeding").expect("bleeding");
    assert_eq!(mods(&w).senses.scent[0].0, bleeding);
    let bread = content.object_id("bread").expect("bread");
    let now = w.state.time;
    let made = |days: u64| {
        let mut stack = Stack::one(bread);
        stack.set_died(Some(crate::time::GameTime::from_seconds(
            now.seconds() - Duration::hours(24 * days).as_seconds(),
        )));
        stack
    };
    w.edit_player().inventory.set_stacks(Vec::new(), &content);
    let view = w.perception();
    assert_eq!(view.smell(&made(1)), Some(Freshness::Fresh));
    assert_eq!(view.smell(&made(3)), Some(Freshness::Turning));
    assert_eq!(view.smell(&made(6)), Some(Freshness::Rotten));
    // A dagger smells of nothing, and those without the nose smell nothing.
    let dagger = Stack::one(content.object_id("dagger").expect("dagger"));
    assert_eq!(view.smell(&dagger), None);
    assert_eq!(unborn().perception().smell(&made(6)), None);
}
