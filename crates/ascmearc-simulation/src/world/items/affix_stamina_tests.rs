//! The stamina and resource affixes in the world (the affixes design): what is worn raises a pool's
//! maximum (`resource_max`, read in `Actor::resource_max`), speeds its pace (`resource_rate`,
//! `World::resource_rate`), and takes stamina off every weapon active (`active_stamina`,
//! `Actor::weapon_stamina`), keyed by the pool the affix names; taking it off lowers what is held
//! at once (`World::keep_resources_within_max`). No shipped file has these affixes yet, so the
//! tests bring their own.

use crate::character::CharacterSpec;
use crate::content::ResourceId;
use crate::dump::{self, Layer};
use crate::stats::{PerStat, Stats};
use crate::test_support::{Noticed, affixed, beside, held, run, scene, take, wear};
use crate::world::*;

const AFFIXES: &str = r#"
[[prefix]]
id = "fixture_tireless"
name = "Tireless"
effect = "resource_max"
resource = "stamina"
category = "stamina"
bases = ["ring", "body"]
tiers = [{ level = 1, min = 1, max = 5 }]

[[suffix]]
id = "fixture_of_breath"
name = "of Breath"
effect = "resource_rate"
resource = "stamina"
category = "stamina_pace"
bases = ["ring", "amulet"]
tiers = [{ level = 1, min = 10, max = 60 }]

[[suffix]]
id = "fixture_of_ease"
name = "of Ease"
effect = "active_stamina"
resource = "stamina"
category = "stamina_cost"
bases = ["ring", "gloves"]
tiers = [{ level = 1, min = 1, max = 2 }]

[[suffix]]
id = "fixture_of_fury"
name = "of Fury"
effect = "resource_max"
resource = "rage"
category = "rage"
bases = ["ring"]
tiers = [{ level = 1, min = 2, max = 8 }]
"#;

fn content() -> Arc<Content> {
    // No background story: its stat points and things would move the pools these tests read.
    let place = scene("").without_stories();
    place
        .file("data/affixes/zz_fixture.toml", AFFIXES)
        .content()
}

/// A human of `class` in the showcase (seed 7) with their kit, born under no sign, every score
/// 14.
fn world(class: &str) -> World {
    let content = content();
    let spec: CharacterSpec = format!("human,{class}").parse().expect("a character");
    let spec = spec.with_talents(vec!["keen_ears".into(), "lean".into(), "pious".into()]);
    let mut w = World::start_run(
        content.clone(),
        "showcase",
        Some(7),
        Some(&spec),
        None,
        true,
    )
    .expect("world");
    crate::test_support::born_under(&mut w, None);
    w.edit_player().stats = Stats::new(PerStat::splat(14), PerStat::splat(40));
    w
}

/// The showcase's own player, its talents taken away: no pool until one is granted.
fn plain_world() -> World {
    let mut w = World::new(content(), "showcase", Some(7)).expect("world");
    w.edit_player().rare().talents = Default::default();
    w
}

fn pool(w: &World, id: &str) -> ResourceId {
    w.content().resource_id(id).expect(id)
}

fn max(w: &World, id: &str) -> u16 {
    let level = w.player_level();
    (w.state.player()).resource_max(w.content(), pool(w, id), level)
}

fn set(w: &mut World, id: &str, value: u16) {
    let id = pool(w, id);
    w.player_mut().rare_mut().resources.set(id, value);
}

/// Actor `who` puts on one `object` with the affix `id` at `value`, unidentified (affixes work
/// all the same).
fn puts_on(w: &mut World, who: ActorId, object: &str, id: &str, value: i32) {
    let stack = affixed(w.content(), object, &[(id, value)]);
    wear(w, who, stack);
}

/// The player puts on a ring with the affix `id` at `value`, on the left hand first.
fn ring(w: &mut World, id: &str, value: i32) {
    puts_on(w, w.player_id(), "iron_ring", id, value);
}

/// The player's stamina pace in percent.
fn pace(w: &World) -> u32 {
    w.resource_rate(w.player_id(), pool(w, "stamina"))
}

fn lunge(w: &World) -> u16 {
    let id = w.content().weapon_ability_id("lunge").expect("lunge");
    w.state.player().weapon_stamina(w.content(), id)
}

#[test]
fn tireless_pieces_add_to_the_pool_and_fill_nothing() {
    let mut w = world("warrior");
    let (most, full) = (max(&w, "stamina"), held(&w, "stamina").expect("the pool"));
    ring(&mut w, "fixture_tireless", 3);
    ring(&mut w, "fixture_tireless", 2);
    assert_eq!(max(&w, "stamina"), most + 5);
    assert_eq!(held(&w, "stamina"), Some(full));
    let (header, shown) = (dump::ascii(&w, &[]), format!("stamina {full}/{}", most + 5));
    assert!(header.contains(&shown), "{header}");
}

#[test]
fn taking_it_off_lowers_what_is_held_at_once() {
    let mut w = world("warrior");
    let most = max(&w, "stamina");
    ring(&mut w, "fixture_tireless", 3);
    set(&mut w, "stamina", most + 3);
    run(&mut w, "remove:left_ring");
    assert_eq!(
        (max(&w, "stamina"), held(&w, "stamina")),
        (most, Some(most))
    );
}

#[test]
fn of_breath_speeds_its_own_pools_pace_beside_the_talents() {
    let mut w = world("warrior");
    let own = pace(&w);
    ring(&mut w, "fixture_of_breath", 30);
    assert_eq!(pace(&w), own + 30);
    let rage = pool(&w, "rage");
    assert_eq!(w.resource_rate(w.player_id(), rage), 100, "another pool's");
    take(&mut w, "steady_breathing");
    let both = pace(&w);
    assert!(both > own + 30);
    run(&mut w, "remove:left_ring");
    assert_eq!(pace(&w), both - 30);
}

#[test]
fn of_ease_cuts_every_active_down_to_one() {
    let mut w = world("warrior");
    let own = lunge(&w);
    assert!(own > 2, "{own}");
    ring(&mut w, "fixture_of_ease", 1);
    assert_eq!(lunge(&w), own - 1);
    ring(&mut w, "fixture_of_ease", 40);
    assert_eq!(lunge(&w), 1);
}

#[test]
fn a_wearer_without_talents_gets_the_affixes_too() {
    let mut w = plain_world();
    run(&mut w, "resource:stamina");
    let (most, own) = (max(&w, "stamina"), lunge(&w));
    ring(&mut w, "fixture_tireless", 2);
    ring(&mut w, "fixture_of_ease", 1);
    let me = w.player_id();
    puts_on(&mut w, me, "jade_amulet", "fixture_of_breath", 50);
    assert!(w.state.player().rare().talents.is_empty());
    assert_eq!(
        (max(&w, "stamina"), lunge(&w), pace(&w)),
        (most + 2, own - 1, 150)
    );
}

#[test]
fn one_without_the_pool_gets_nothing() {
    let mut w = world("wizard");
    let stamina = pool(&w, "stamina");
    w.player_mut().rare_mut().resources.remove(stamina);
    ring(&mut w, "fixture_tireless", 5);
    ring(&mut w, "fixture_of_fury", 4);
    run(&mut w, "wait*20");
    assert_eq!((held(&w, "stamina"), held(&w, "rage")), (None, None));
    assert!(w.resource_paces(w.player_id()).is_empty());
}

#[test]
fn of_fury_raises_rage_alone_until_taken_off() {
    let mut w = world("berserker");
    let (rage, stamina) = (max(&w, "rage"), max(&w, "stamina"));
    ring(&mut w, "fixture_of_fury", 4);
    assert_eq!((max(&w, "rage"), max(&w, "stamina")), (rage + 4, stamina));
    run(&mut w, "use:rage");
    assert!(held(&w, "rage").is_some(), "raging");
    set(&mut w, "rage", rage + 4);
    let slot = w.content().slot_id("left_ring").expect("slot");
    let item = w.state.player().equipment().get(slot).expect("worn");
    // Slipped off by hand: a turn would burn some of it.
    let content = w.content.clone();
    w.edit_player().inventory.take_off(item, &content);
    w.keep_resources_within_max(w.player_id());
    assert_eq!(held(&w, "rage"), Some(rage));
}

#[test]
fn a_creatures_gear_does_nothing_for_it() {
    let mut w = world("warrior");
    let kobold = beside(&mut w, "kobold", Dir::E, 50, Noticed::ByPlayer);
    puts_on(&mut w, kobold, "iron_ring", "fixture_tireless", 5);
    run(&mut w, "wait*3");
    let me = &w.state.actors[&kobold];
    assert!(me.rare().resources.is_empty(), "creatures hold no pools");
    assert!(w.resource_paces(kobold).is_empty());
    let actors = dump::layer_rows(&w, Layer::Actors).join("\n");
    assert!(actors.contains("Tireless"), "the gear as it is: {actors}");
}
