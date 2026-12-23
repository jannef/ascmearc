//! The birth sign's gifts: a sign grants its animal's and its element's
//! talents, a lucky day one more and a title; a save holds them as they were; and each of the first gifts changes the one rule it names.

use crate::burden::Burden;
use crate::character::CharacterSpec;
use crate::combat::{self, Target};
use crate::content::Sign;
use crate::dump::{self, Layer};
use crate::rng::Rng;
use crate::test_support::{
    CONTENT as BUILTIN, actor_at, blow_label, refused, rig_each, run, scene, take,
};
use crate::world::skills::search::{Hidden, Look};
use crate::world::*;

/// A human warrior in the showcase, born under the `element` `animal` on day `day` of the
/// month.
fn born_under(animal: &str, element: &str, day: u32) -> World {
    born_with(BUILTIN.clone(), animal, element, day)
}

fn born_with(content: Arc<Content>, animal: &str, element: &str, day: u32) -> World {
    let spec: CharacterSpec = "human,warrior".parse().expect("a character");
    let mut w = World::with_character(content, "showcase", Some(7), Some(&spec)).expect("world");
    w.state.character.as_mut().expect("a character").born.day = day;
    let sign = Sign {
        animal: animal.into(),
        element: element.into(),
    };
    crate::test_support::born_under(&mut w, Some(sign));
    w
}

/// The talents held except a class's abilities (a warrior's come with the character: its
/// table's level-1 ones, a pickable such as Charge among them).
fn held(w: &World) -> Vec<String> {
    let book = w.content().talents();
    let class = (w.character()).and_then(|c| c.spec.class(w.content()).ok());
    let tabled =
        |id: &str| class.is_some_and(|c| c.abilities.iter().any(|(l, t)| *l == 1 && t == id));
    (w.state.player().rare().talents.iter())
        .filter(|t| {
            book.id(&t.id)
                .is_none_or(|id| !book.tree(book.get(id).tree).class)
        })
        .filter(|t| !tabled(&t.id))
        // A race's grant (the humans' Versatile) is no gift of the sign.
        .filter(|t| {
            book.id(&t.id)
                .is_none_or(|id| Some(book.get(id).tree) != book.tree_id("racial"))
        })
        .map(|t| t.id.clone())
        .collect()
}

fn player(w: &World) -> &Actor {
    w.state.player()
}

fn mods(w: &World) -> crate::talent::TalentMods {
    player(w).talent_mods(w.content()).clone()
}

#[test]
fn a_lucky_day_is_lucky_for_its_sign_alone_and_no_other_day_is() {
    let h = BUILTIN.horoscope();
    assert!(!h.lucky.is_empty());
    for lucky in &h.lucky {
        let sign = Sign {
            animal: lucky.animal.clone(),
            element: lucky.element.clone(),
        };
        let days: Vec<u32> = (1..=30).filter(|&d| h.lucky(&sign, d).is_some()).collect();
        assert_eq!(days, [lucky.day], "{}", lucky.title);
        let other = Sign {
            element: if lucky.element == "wood" {
                "fire"
            } else {
                "wood"
            }
            .into(),
            ..sign
        };
        assert!(h.lucky(&other, lucky.day).is_none(), "{}", lucky.title);
    }
}

#[test]
fn a_load_holds_the_gifts_as_saved() {
    // The race's grant (a human's), the sign's gifts, and a boon (any flaw not held).
    let mut w = born_under("roc", "earth", 9);
    let content = w.content().clone();
    let (_, flaw) = (content.talents().by_tree())
        .find(|(_, d)| d.flaw && !w.state.player().rare().talents.has(&d.id))
        .expect("a flaw");
    assert!(w.bestow(w.state.player, &flaw.id, None));
    let talents = |w: &World| {
        let me = w.state.player();
        (me.rare().talents.clone(), me.rare().boons.clone(), mods(w))
    };
    let loaded = crate::save::decode(&crate::save::encode(&w), content.clone()).expect("loads");
    assert_eq!(talents(&loaded), talents(&w));
    // A gift gone from the saved run stays gone: a load grants nothing.
    let slotted = w.state.player().slotted(&content);
    (w.edit_player().rare().talents).forget(&content, slotted, "stone_hide");
    let loaded = crate::save::decode(&crate::save::encode(&w), content).expect("loads");
    assert_eq!(talents(&loaded), talents(&w));
}

#[test]
fn a_run_holds_exactly_its_signs_gifts_and_its_lucky_days() {
    let h = BUILTIN.horoscope();
    for animal in &h.animals {
        for element in &h.elements {
            let sign = Sign {
                animal: animal.id.clone(),
                element: element.id.clone(),
            };
            let lucky = h.lucky.iter().find(|l| h.lucky(&sign, l.day).is_some());
            // The 2nd is no sign's lucky day.
            for day in [Some(2), lucky.map(|l| l.day)].into_iter().flatten() {
                let w = born_under(&sign.animal, &sign.element, day);
                let more = lucky.filter(|l| l.day == day).map(|l| l.grants.clone());
                let mut gifts = [animal.grants.clone(), element.grants.clone()].concat();
                gifts.extend(more.into_iter().flatten());
                let mut held = held(&w);
                gifts.sort();
                held.sort();
                assert_eq!(held, gifts, "{sign:?}, the {day}th");
            }
        }
    }
}

#[test]
fn fleet_footed_and_winners_luck_are_quicker_and_ponderous_slower() {
    let normal = born_under("hydra", "fire", 5);
    let base = player(&normal).speed();
    assert_eq!(
        player(&born_under("salamander", "fire", 5)).speed(),
        base * 105 / 100
    );
    assert_eq!(
        player(&born_under("sphinx", "fire", 5)).speed(),
        base * 95 / 100
    );
    let racer = born_under("salamander", "wood", 1);
    assert_eq!(player(&racer).speed(), base * 110 / 100);
}

#[test]
fn slight_and_rocs_strength_move_the_carrying_limit() {
    let limit = |w: &World| w.actor_load(w.player_id()).expect("load").limit;
    let base = limit(&born_under("hydra", "fire", 5));
    let slight = limit(&born_under("salamander", "fire", 5));
    let roc = limit(&born_under("roc", "fire", 5));
    assert!(slight < base && base < roc, "{slight} < {base} < {roc}");
    assert_eq!(mods(&born_under("roc", "fire", 5)).delving.door_kick, 4);
}

#[test]
fn regrowth_heals_faster_and_eases_bleeding_twice_as_fast() {
    let mut plain = born_under("manticore", "fire", 5);
    let mut hydra = born_under("hydra", "fire", 5);
    let id = plain.player_id();
    assert_eq!(hydra.healing_rate(id) * 2, plain.healing_rate(id) * 3);
    let bleeding = BUILTIN.status_id("bleeding").expect("bleeding");
    let mut events = Vec::new();
    for w in [&mut plain, &mut hydra] {
        w.afflict(id, bleeding, 2, None, &mut events);
        // A minute: plain bleeding eases a degree, the hydra's two.
        let start = w.state.time;
        w.pass_time(std::iter::once(id), start, 60, &mut events);
    }
    let severity = |w: &World| player(w).effects.get(bleeding).map_or(0, |e| e.severity);
    assert_eq!(severity(&plain), 1);
    assert_eq!(severity(&hydra), 0);
}

#[test]
fn strong_swimmers_wade_as_on_dry_land() {
    let plain = born_under("manticore", "fire", 5);
    let hydra = born_under("hydra", "fire", 5);
    let water = BUILTIN.terrain(BUILTIN.terrain_id("water").expect("water"));
    let marsh = BUILTIN.terrain(BUILTIN.terrain_id("marsh").expect("marsh"));
    let floor = BUILTIN.terrain(BUILTIN.terrain_id("floor").expect("floor"));
    let id = plain.player_id();
    let dry = plain.step_price(id, floor, false);
    assert!(plain.step_price(id, water, false) > dry);
    assert_eq!(hydra.step_price(id, water, false), dry);
    assert_eq!(hydra.step_price(id, marsh, false), dry);
    assert!(super::stars::wading(&BUILTIN, marsh));
    assert!(!super::stars::wading(&BUILTIN, floor));
    assert!(mods(&hydra).movement.swimmer);
}

#[test]
fn pure_blood_spares_the_scores_from_poison() {
    let poisoned = BUILTIN.status_id("poisoned").expect("poisoned");
    let mut events = Vec::new();
    let mut plain = born_under("manticore", "fire", 5);
    let mut unicorn = born_under("unicorn", "fire", 5);
    let id = plain.player_id();
    let before = player(&plain).effective_stats().scores();
    plain.afflict(id, poisoned, 6, None, &mut events);
    unicorn.afflict(id, poisoned, 6, None, &mut events);
    let after = player(&plain).effective_stats().scores();
    assert_ne!(before, after, "strong poison weakens");
    assert_eq!(
        player(&unicorn).effective_stats().scores(),
        player(&unicorn).raised_stats().scores(),
        "but not the pure of blood"
    );
    assert_eq!(mods(&unicorn).vigour.disease_checks, 4);
}

#[test]
fn always_a_way_moves_every_search_check() {
    let plain = born_under("manticore", "fire", 5);
    let water = born_under("manticore", "water", 5);
    for look in [Look::Active, Look::Passive] {
        let base = plain.search_modifier(look, Hidden::Door(0));
        // 3, and 2 more in Water's season, which the default start (Darkening) is in
        // (`flavour_tests.rs`).
        assert_eq!(water.search_modifier(look, Hidden::Door(0)), base + 3 + 2);
    }
    assert_eq!(mods(&water).delving.search_reach, 1);
}

#[test]
fn the_unloved_get_worse_prices() {
    let shops = BUILTIN.shops();
    let plain = born_under("hydra", "fire", 5);
    let base = favour(&BUILTIN, shops, player(&plain));
    for animal in ["manticore", "barghest"] {
        let w = born_under(animal, "fire", 5);
        assert_eq!(favour(&BUILTIN, shops, player(&w)), base - 10, "{animal}");
    }
}

#[test]
fn supple_dodges_and_stone_hide_soaks() {
    let plain = born_under("hydra", "fire", 5);
    let wood = born_under("hydra", "wood", 5);
    let earth = born_under("hydra", "earth", 5);
    let defence = |w: &World, burden| player(w).defence(&BUILTIN, burden, None).total();
    assert_eq!(
        defence(&wood, Burden::Unburdened),
        defence(&plain, Burden::Unburdened) + 1
    );
    let soak = |w: &World| player(w).protection(&BUILTIN, None).against(None);
    assert_eq!(soak(&earth), soak(&plain) + 1);
    assert_eq!(mods(&wood).movement.burden_dex, 1);
    assert_eq!(mods(&wood).hunger.hunger_percent, -15);
    assert_eq!(mods(&wood).hunger.rot_harm_percent, -50);
}

#[test]
fn stonewise_notices_on_stone() {
    let earth = born_under("hydra", "earth", 5);
    // On stone it notices in passing, as a dwarf does; the human it is would not.
    let plain = born_under("hydra", "fire", 5);
    let level = earth.state.current();
    let stone = (level.terrain.iter())
        .find(|(_, t)| BUILTIN.terrain(**t).stone)
        .map(|(p, _)| p)
        .expect("stone somewhere");
    assert!(earth.notices(stone, Hidden::Door(0)));
    assert!(!plain.notices(stone, Hidden::Door(0)));
}

#[test]
fn keen_edge_threatens_lower_and_riddlers_mind_learns_more() {
    let plain = born_under("hydra", "fire", 5);
    let metal = born_under("hydra", "metal", 5);
    let threat = |w: &World| player(w).melee(&BUILTIN).threat;
    assert_eq!(threat(&metal), threat(&plain) - 1);
    assert_eq!(mods(&born_under("sphinx", "fire", 5)).growth.xp_percent, 10);
}

#[test]
fn winners_luck_rolls_a_fumble_again_drawing_only_then() {
    // A seed whose first attack roll is a fumble and whose second hits.
    let profile = player(&born_under("hydra", "fire", 5)).melee(&BUILTIN);
    let target = Target::bare(crate::combat::Defence::from_bonuses([]));
    let seed = (0u64..)
        .find(|&s| {
            let rng = &mut Rng::stream(s, "fumble");
            combat::roll_natural(rng) == combat::FUMBLE && combat::roll_natural(rng) >= 12
        })
        .expect("a fumble");
    let plain = combat::strike(&profile, &target, &mut Rng::stream(seed, "fumble"));
    let lucky = combat::strike_with(&profile, &target, &mut Rng::stream(seed, "fumble"), true);
    assert_eq!(plain.strike, combat::Strike::Missed { by: None });
    assert!(
        matches!(lucky.strike, combat::Strike::Hit { .. }),
        "the second roll decides: {lucky:?}"
    );
    // Without a fumble the luck draws nothing more.
    let other = (seed + 1..)
        .find(|&s| combat::roll_natural(&mut Rng::stream(s, "fumble")) != combat::FUMBLE)
        .expect("no fumble");
    let mut a = Rng::stream(other, "fumble");
    let mut b = Rng::stream(other, "fumble");
    assert_eq!(
        combat::strike(&profile, &target, &mut a),
        combat::strike_with(&profile, &target, &mut b, true)
    );
    assert_eq!(a.below(1000), b.below(1000));
}

/// The hit points a kobold loses to a blow of the player's, who holds `talent`, whose attack roll
/// is a fumble and, rolled again, a sure hit.
fn fumbled_blow(talent: Option<&str>) -> i32 {
    let mut w = scene("#####\n#@k.#\n#####")
        .legend('k', "creature = \"kobold\"")
        .world();
    if let Some(id) = talent {
        take(&mut w, id);
    }
    let kobold = actor_at(&w, 2, 1);
    w.state.actors.get_mut(&kobold).expect("a kobold").hp = 50;
    let label = blow_label(&w, w.state.player, kobold);
    let fumble = |rng: &mut Rng| {
        combat::roll_natural(rng) == combat::FUMBLE && combat::roll_natural(rng) >= combat::SURE_HIT
    };
    rig_each(&mut w, &[(&label, &fumble)]);
    run(&mut w, "move:E");
    50 - w.state.actors[&kobold].hp
}

#[test]
fn a_blow_that_fumbles_is_rolled_again_with_either_luck() {
    assert_eq!(fumbled_blow(None), 0, "a fumble misses");
    for luck in ["winners_luck", "lucky"] {
        assert!(fumbled_blow(Some(luck)) > 0, "{luck}");
    }
}

#[test]
fn sign_prerequisites_are_read_off_the_birth_and_said_in_words() {
    let w = born_under("roc", "fire", 10);
    let who = w.candidate();
    let content = w.content();
    use crate::content::Need;
    assert!(who.meets(content, &Need::Animal("roc".into()), None, None));
    assert!(!who.meets(content, &Need::Animal("hydra".into()), None, None));
    assert!(who.meets(content, &Need::Element("fire".into()), None, None));
    assert!(!who.meets(content, &Need::Lucky, None, None));
    assert!(born_under("phoenix", "fire", 10).candidate().lucky);
    assert_eq!(
        Need::Animal("roc".into()).words(content),
        "to be born in the year of the Roc"
    );
    assert_eq!(
        Need::Element("fire".into()).words(content),
        "to be Fire-born"
    );
    assert_eq!(Need::Lucky.words(content), "to be born on a lucky day");
}

#[test]
fn dumps_mark_a_signs_gifts_and_flaws() {
    let w = born_under("salamander", "wood", 1);
    let rows = dump::ascii(&w, &[Layer::Stats, Layer::Talents]);
    for row in [
        "Sign Wood Salamander, the Racer",
        "Brisk (sign)",
        "Slight (sign, flaw)",
    ] {
        assert!(rows.contains(row), "{row}: {rows}");
    }
    let json = dump::json(&w, &[], false);
    assert_eq!(json["character"]["lucky"], "the Racer");
    let slight = (json["talents"].as_array().expect("talents").iter())
        .find(|t| t["id"] == "slight")
        .expect("the flaw");
    assert_eq!(slight["flaw"], true);
}

#[test]
fn the_horoscopes_gifts_are_talents() {
    refused(&[(
        "horoscope",
        "\"fleet_footed\"",
        "\"fleet_footeder\"",
        "unknown talent `fleet_footeder`",
    )]);
}
