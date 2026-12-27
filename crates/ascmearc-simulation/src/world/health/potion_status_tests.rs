//! Potions that lend a status for a while: boosts, visions, quickness,
//! and resistances drunk through `eat:`; how they stack and wear off; Lasting draughts and
//! Cauldron-wise; the content checks of `vision` and `resist` on statuses; the helpful draughts
//! of kind `status` (the potions wave 2 design §4.1) and their checks.

use super::potion_tests::{drink_loads, drinks_refused};
use crate::content::{Draught, Trait};
use crate::stats::Stat;
use crate::test_support::{
    Scene, gives, last_text, replays_and_saves, run, said, scene, severity, status,
};
use crate::world::*;

/// A dark hall (no light at all), the player at `@` carrying `pack`.
fn hall(pack: &str) -> Scene {
    scene("############\n#@.........#\n############")
        .level("ambient = [0, 0, 0, 0]")
        .start(&format!("carry = {pack}"))
        .seed(7)
}

fn world(pack: &str) -> World {
    hall(pack).world()
}

/// The player waits until `minutes` of game time have passed.
fn pass(w: &mut World, minutes: u64) {
    let until = w.state.time + Duration::minutes(minutes);
    while w.state.time < until {
        run(w, "wait");
    }
}

fn score(w: &World, stat: Stat) -> u8 {
    w.state.player().effective_stats().scores()[stat]
}

#[test]
fn a_potion_of_might_raises_strength_for_ten_minutes_and_says_so() {
    let mut w = world("[\"potion_of_might\"]");
    let before = score(&w, Stat::Strength);
    run(&mut w, "eat:a");
    assert_eq!(severity(&w, w.state.player, "fortified"), Some(1));
    assert_eq!(score(&w, Stat::Strength), before + 2);
    let lines = said(&w);
    assert!(lines.iter().any(|m| m == "You feel stronger."), "{lines:?}");
    assert_eq!(w.state.player().rare().stat_marks[Stat::Strength], 15);
    pass(&mut w, 9);
    assert_eq!(
        severity(&w, w.state.player, "fortified"),
        Some(1),
        "still on"
    );
    pass(&mut w, 2);
    assert_eq!(severity(&w, w.state.player, "fortified"), None, "worn off");
    assert_eq!(score(&w, Stat::Strength), before);
}

#[test]
fn a_greater_boost_raises_twice_as_much_and_eases_to_a_common_one() {
    let mut w = world("[\"greater_potion_of_wit\"]");
    let before = score(&w, Stat::Intelligence);
    run(&mut w, "eat:a");
    assert_eq!(severity(&w, w.state.player, "keen"), Some(2));
    assert_eq!(score(&w, Stat::Intelligence), before + 4);
    pass(&mut w, 11);
    assert_eq!(severity(&w, w.state.player, "keen"), Some(1));
    assert_eq!(score(&w, Stat::Intelligence), before + 2);
}

#[test]
fn boosts_keep_the_stronger_dose() {
    // A greater one, then a second as strong and a weaker: highest, never added.
    let mut w = world("[\"greater_potion_of_grace*2\", \"potion_of_grace\"]");
    let before = score(&w, Stat::Dexterity);
    run(&mut w, "eat:a");
    for _ in 0..2 {
        run(&mut w, "eat:a");
        assert_eq!(severity(&w, w.state.player, "nimble"), Some(2));
        assert_eq!(score(&w, Stat::Dexterity), before + 4);
        assert_eq!(last_text(&w), "Nothing more comes of it.");
    }
    // A common one first, then a greater: it grows, and the line is said again.
    let mut w = world("[\"potion_of_grace\", \"greater_potion_of_grace\"]");
    run(&mut w, "eat:a eat:a");
    assert_eq!(severity(&w, w.state.player, "nimble"), Some(2));
    let nimble = said(&w).iter().filter(|m| *m == "You feel nimble.").count();
    assert_eq!(nimble, 2);
}

#[test]
fn a_vision_potion_lends_its_eyes_in_the_dark() {
    let mut w = world("[\"potion_of_owls_eyes\", \"potion_of_moths_eyes\"]");
    assert_eq!(w.eyes().darkvision, 0, "human eyes");
    let far = crate::geom::Pos::new(4, 1);
    assert!(!w.perception().is_visible(far), "the dark hides it");
    run(&mut w, "eat:a");
    assert_eq!(severity(&w, w.state.player, "owl_eyed"), Some(1));
    assert!(w.eyes().darkvision > 0);
    assert!(w.perception().is_visible(far), "the dark hall is seen");
    assert!(!w.eyes().sees_uv);
    run(&mut w, "eat:a");
    assert!(w.eyes().sees_uv, "and the moth's");
    assert!(w.eyes().darkvision > 0, "each part the better");
    assert_eq!(w.state.player().rare().stat_marks[Stat::Willpower], 30);
    pass(&mut w, 31);
    assert_eq!(w.eyes().darkvision, 0);
    assert!(!w.eyes().sees_uv);
}

#[test]
fn a_resistance_potion_resists_as_gear_never_immunity() {
    let mut w = world("[\"potion_of_warmth\"]");
    let fire = w.content.damage_type_id("fire").expect("fire");
    let player = w.state.player;
    assert_eq!(w.resistances_of(player).get(Some(fire)), 0);
    run(&mut w, "eat:a");
    assert_eq!(severity(&w, w.state.player, "warmed"), Some(1));
    assert_eq!(w.resistances_of(player).get(Some(fire)), 50);
    // With a talent's ward too, it adds up as gear does, capped short of immunity.
    let mut w = world("[\"potion_of_warmth\"]");
    w.player_takes("kindled", None);
    run(&mut w, "eat:a");
    let player = w.state.player;
    let resisted = w.resistances_of(player).get(Some(fire));
    assert_eq!(resisted, 75);
    assert!(resisted < crate::damage::IMMUNE);
}

#[test]
fn a_potion_of_quickness_hastes() {
    let mut w = world("[\"potion_of_quickness\"]");
    run(&mut w, "eat:a");
    assert_eq!(severity(&w, w.state.player, "hasted"), Some(1));
    let lines = said(&w);
    assert!(
        lines.iter().any(|m| m == "The world slows around you."),
        "{lines:?}"
    );
    assert_eq!(w.state.player().rare().stat_marks[Stat::Dexterity], 15);
    pass(&mut w, 2);
    assert_eq!(severity(&w, w.state.player, "hasted"), None);
}

#[test]
fn lasting_draughts_makes_boosts_and_visions_last_half_again() {
    let mut w = world("[\"potion_of_vigour\", \"potion_of_cats_eyes\", \"potion_of_frost\"]");
    w.player_takes("lasting_draughts", None);
    run(&mut w, "eat:a eat:a eat:a");
    pass(&mut w, 14);
    assert_eq!(
        severity(&w, w.state.player, "hale"),
        Some(1),
        "15 minutes, not 10"
    );
    pass(&mut w, 2);
    assert_eq!(severity(&w, w.state.player, "hale"), None);
    pass(&mut w, 25);
    assert_eq!(
        severity(&w, w.state.player, "cat_eyed"),
        Some(1),
        "45 minutes, not 30"
    );
    assert_eq!(
        severity(&w, w.state.player, "chill_proof"),
        None,
        "a resistance as ever"
    );
    pass(&mut w, 60);
    assert_eq!(severity(&w, w.state.player, "cat_eyed"), None);
}

/// Lasting draughts lets a boost go on past its status's own pace: a save holds it all the same.
#[test]
fn a_lengthened_easing_replays_and_is_saved() {
    // A merchant has it from the start, in place of Haggler.
    let (haggler, lasting) = ("talent = \"haggler\"", "talent = \"lasting_draughts\"");
    let w = hall("[\"potion_of_vigour\"]")
        .edit("classes", haggler, lasting)
        .character("human,merchant")
        .world();
    let (_, loaded) = replays_and_saves(w, "eat:a wait*120");
    let status = status(&loaded, "hale");
    let wear = loaded
        .state
        .player()
        .effects
        .get(status)
        .expect("hale")
        .wear;
    let own = loaded.content.status(status).eases;
    assert!(
        Some(wear) >= own,
        "past the status's own pace {own:?}: {wear}"
    );
}

#[test]
fn potions_of_every_new_kind_describe_themselves_in_words() {
    let mut w = world("[\"potion_of_might\", \"potion_of_owls_eyes\", \"potion_of_earthing\"]");
    run(&mut w, "identify");
    let text = |w: &World, i: usize| {
        let stack = &w.state.player().inventory[i];
        crate::magic::describe::appraised(stack, w.lore(), Default::default())
            .iter()
            .map(|l| l.english(w.content()))
            .collect::<Vec<_>>()
            .join("\n")
    };
    assert!(text(&w, 0).contains("Makes you stronger for a while"));
    assert!(text(&w, 1).contains("Lets you see in the dark for a while"));
    assert!(text(&w, 2).contains("Wards you against electricity for a while"));
}

/// Which status suits which kind is the author's, and a severity past the max is the max.
#[test]
fn a_drink_may_lend_any_status() {
    drink_loads("kind = \"boost\"\nstatus = \"poisoned\"\nseverity = 1");
    drink_loads("kind = \"vision\"\nstatus = \"fortified\"");
    drink_loads("kind = \"resistance\"\nstatus = \"owl_eyed\"");
    drink_loads("kind = \"boost\"\nstatus = \"fortified\"\nseverity = 3");
    // One that eases by actions too.
    drink_loads("kind = \"status\"\nstatus = \"staggered\"\nseverity = 1\ntags = [\"guard\"]");
}

#[test]
fn a_drink_that_lends_a_status_takes_its_kinds_fields_alone() {
    let barkskin = "kind = \"status\"\nstatus = \"barkskin\"";
    drinks_refused(&[
        (
            "kind = \"haste\"\nseverity = 1\nstatus = \"hasted\"",
            "a haste has no `status`",
        ),
        (
            "kind = \"vision\"\nstatus = \"owl_eyed\"\ndice = \"1d4\"",
            "a vision has no `dice`",
        ),
        (barkskin, "a status needs `severity`"),
        (
            &format!("{barkskin}\nseverity = 1"),
            "a status needs `tags`",
        ),
        (
            "kind = \"haste\"\nseverity = 1\ntags = [\"flee\"]",
            "a haste has no `tags`",
        ),
        (
            &format!("{barkskin}\nseverity = 1\ndice = \"1d4\""),
            "a status has no `dice`",
        ),
        (
            "kind = \"status\"\nseverity = 1",
            "a status names its `status`",
        ),
    ]);
}

// The helpful draughts (kind `status`; the potions wave 2 design §4.1): any status that ends,
// lent through the same path as the boosts.

#[test]
fn each_helpful_draught_lends_its_status_and_gives_its_marks() {
    let content = hall("[]").content();
    let mut lent = 0;
    for def in content.object_defs() {
        let Some(drink) = &def.drink else { continue };
        let Draught::Status {
            status,
            severity: degrees,
        } = drink.does
        else {
            continue;
        };
        let mut w = world("[]");
        gives(&mut w, &def.id, 1);
        run(&mut w, "eat:a");
        let status = content.status(status);
        assert_eq!(
            severity(&w, w.state.player, &status.id),
            Some(degrees),
            "{}",
            def.id
        );
        for &(stat, count) in &drink.marks {
            let marks = w.state.player().rare().stat_marks[stat];
            assert_eq!(marks, i32::from(count), "{}", def.id);
        }
        let start = status.start.clone().expect("a start line");
        assert!(said(&w).contains(&start), "{}: {:?}", def.id, said(&w));
        lent += 1;
    }
    assert!(lent > 0);
}

/// The potion of barkskin's status eases a degree a minute.
#[test]
fn a_helpful_draught_wears_off() {
    let mut w = world("[\"potion_of_barkskin\"]");
    run(&mut w, "eat:a");
    let degrees = severity(&w, w.state.player, "barkskin").expect("lent");
    let eases = w
        .content
        .status(status(&w, "barkskin"))
        .eases
        .expect("it eases");
    let lasts = u64::from(eases) * u64::from(degrees) / 60;
    pass(&mut w, lasts - 1);
    assert!(
        severity(&w, w.state.player, "barkskin").is_some(),
        "still on"
    );
    pass(&mut w, 1);
    assert_eq!(severity(&w, w.state.player, "barkskin"), None, "worn off");
}

#[test]
fn the_unseen_and_sea_legs_do_what_their_statuses_do() {
    let mut w = world("[\"potion_of_the_unseen\", \"potion_of_sea_legs\"]");
    assert!(!w.state.player().is(Trait::Invisible));
    assert!(!w.state.player().is(Trait::WadesFree));
    run(&mut w, "eat:a eat:a");
    assert!(w.state.player().is(Trait::Invisible));
    assert!(w.state.player().is(Trait::WadesFree));
}

#[test]
fn helpful_draughts_describe_themselves_in_words() {
    for (potion, words) in [
        ("potion_of_barkskin", "Makes you harder to hit for a while"),
        ("potion_of_glamour", "Makes you harder to hit for a while"),
        (
            "potion_of_renewal",
            "Closes your wounds quicker for a while",
        ),
        (
            "potion_of_the_quick",
            "Lets you feel the living about you for a while",
        ),
        ("potion_of_the_unseen", "Hides you from sight for a while"),
        ("potion_of_sea_legs", "Lets you walk on water for a while"),
    ] {
        let mut w = world(&format!("[\"{potion}\"]"));
        run(&mut w, "identify");
        let stack = &w.state.player().inventory[0];
        let text = crate::magic::describe::appraised(stack, w.lore(), Default::default());
        let mut lines = text.iter().map(|l| l.english(w.content()));
        assert!(lines.any(|l| l.contains(words)), "{potion}");
    }
}
