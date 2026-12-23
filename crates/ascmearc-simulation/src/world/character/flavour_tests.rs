//! The calendar and moon flavour of the gifts (`[flavour]`): the
//! birthday heals faster and is noted at its dawn, the birth month halves the sign actives'
//! cooldowns, and a full moon lengthens the gifts' reaches; content without the table has none
//! of it.

use super::flavour::{BIRTHDAY, shortened};
use crate::ability::Ability;
use crate::character::CharacterSpec;
use crate::content::{Sign, SignActive};
use crate::lang::MessageId;
use crate::test_support::{CONTENT as BUILTIN, Scene, run, scene};
use crate::time::{Duration, GameTime};
use crate::world::*;
use std::sync::LazyLock;

/// The built-in content with the horoscope's `[flavour]` table replaced by `table`.
fn with_flavour(table: &str) -> Scene {
    scene("").rewrite("horoscope", |text| {
        let start = text.find("\n[flavour]\n").expect("the table") + 1;
        let end = start + text[start..].find("\n\n").expect("its end");
        let mut cut = text.to_owned();
        cut.replace_range(start..end, table);
        cut
    })
}

/// The built-in content without the horoscope's `[flavour]` table.
static PLAIN: LazyLock<Arc<Content>> = LazyLock::new(|| with_flavour("").content());

/// 11 Darkening 1444 (the default start) at `hour`:`minute`, plus `days`.
fn at(days: u64, hour: u32, minute: u32) -> GameTime {
    GameTime::from_calendar(1444, 11, 11, hour, minute).expect("a date")
        + Duration::hours(24 * days)
}

/// A human warrior in the showcase born under the `element` `animal` on `month`/`day`, the
/// clock at `time`.
fn born(content: &Arc<Content>, sign: (&str, &str), month: u32, day: u32, time: GameTime) -> World {
    let spec: CharacterSpec = "human,warrior".parse().expect("a character");
    let w =
        World::with_character(content.clone(), "showcase", Some(7), Some(&spec)).expect("world");
    let mut state = w.state().clone();
    let character = state.character.as_mut().expect("a character");
    (character.born.month, character.born.day) = (month, day);
    state.time = time;
    let mut w = World::from_state(content.clone(), state).expect("restores");
    let sign = Sign {
        animal: sign.1.into(),
        element: sign.0.into(),
    };
    crate::test_support::born_under(&mut w, Some(sign));
    w
}

/// How often the log has line `id`.
fn said(w: &World, id: MessageId) -> usize {
    w.log().iter().filter(|e| e.id == id).count()
}

/// Hit points (and the banked part) actor `id` gets back over `seconds` from `start`, lived
/// through in `parts` equal pieces.
fn healed(w: &World, start: GameTime, seconds: u64, parts: u64) -> (i32, u32) {
    let mut w = w.clone();
    let id = w.state.player;
    w.player_mut().hp = 1;
    w.player_mut().regen = 0;
    let mut events = Vec::new();
    for i in 0..parts {
        let from = start + Duration::seconds(i * seconds / parts);
        w.pass_time(std::iter::once(id), from, seconds / parts, &mut events);
    }
    let me = w.state.player();
    (me.hp, me.regen)
}

#[test]
fn the_birthday_heals_a_quarter_faster_from_midnight_to_midnight() {
    // Born on the 12th of Darkening; today is the 11th.
    let w = born(&BUILTIN, ("wood", "salamander"), 11, 12, at(0, 12, 0));
    let id = w.state.player;
    let today = w.healing_rate_at(id, at(0, 23, 59));
    assert_eq!(w.healing_rate_at(id, at(1, 0, 0)), today * 125 / 100);
    assert_eq!(w.healing_rate_at(id, at(1, 23, 59)), today * 125 / 100);
    assert_eq!(
        w.healing_rate_at(id, at(2, 0, 0)),
        today,
        "over at midnight"
    );
    // Exact however the time is cut: across both midnights, in one piece or in many.
    let start = at(0, 20, 0);
    let whole = healed(&w, start, 2 * 24 * 3600, 1);
    assert_eq!(whole, healed(&w, start, 2 * 24 * 3600, 7));
    assert_eq!(whole, healed(&w, start, 2 * 24 * 3600, 48));
    // Without the table, a birthday is a day like any other.
    let plain = born(&PLAIN, ("wood", "salamander"), 11, 12, at(0, 12, 0));
    assert_eq!(plain.healing_rate_at(id, at(1, 12, 0)), today);
}

#[test]
fn the_birthday_is_noted_at_its_dawn_and_when_a_run_begins_on_it() {
    let mut w = born(&BUILTIN, ("wood", "salamander"), 11, 12, at(1, 5, 50));
    w.perceived_at = w.state.time;
    w.rest_until(w.time() + Duration::minutes(5), &mut Vec::new());
    assert_eq!(said(&w, BIRTHDAY), 0, "not before dawn");
    run(&mut w, "rest");
    assert_eq!(said(&w, BIRTHDAY), 1, "at dawn, once");
    // Another day's dawn says nothing.
    let mut other = born(&BUILTIN, ("wood", "salamander"), 11, 13, at(1, 5, 50));
    run(&mut other, "rest");
    assert_eq!(said(&other, BIRTHDAY), 0);
    // A run that begins on the birthday says so; without the table, nothing.
    let w = born(&BUILTIN, ("wood", "salamander"), 11, 11, at(0, 12, 0));
    assert_eq!(w.birthday_welcome(), Some(BIRTHDAY));
    let w = born(&BUILTIN, ("wood", "salamander"), 11, 12, at(0, 12, 0));
    assert_eq!(w.birthday_welcome(), None);
    let plain = born(&PLAIN, ("wood", "salamander"), 11, 11, at(0, 12, 0));
    assert_eq!(plain.birthday_welcome(), None);
}

#[test]
fn a_shortened_status_keeps_its_time_to_the_second() {
    for (before, every, percent, after) in [
        ((3, 0), 100, 50, (2, 50)),
        ((3, 1), 100, 50, (2, 50)), // 149.5 s are 150.
        ((3, 100), 100, 50, (1, 0)),
        ((1, 99), 100, 50, (1, 99)), // Never less than a second.
        ((2, 30), 100, 100, (2, 30)),
    ] {
        assert_eq!(shortened(before, every, percent), after, "{before:?}");
    }
}

#[test]
fn in_the_birth_month_a_sign_actives_cooldown_lasts_half_as_long() {
    let graceless = |w: &World| {
        let status = w.content().status_id("graceless").expect("graceless");
        w.state.player().effects.get(status).copied()
    };
    let used = |content: &Arc<Content>, month: u32| {
        let mut w = born(content, ("wood", "unicorn"), month, 2, at(0, 12, 0));
        run(&mut w, "afflict:bleeding");
        assert!(
            w.apply(&Action::Gift(SignActive::HornsGrace, None))
                .took_turn
        );
        w
    };
    // Three degrees of eight hours: a day.
    let other = used(&BUILTIN, 3);
    let e = graceless(&other).expect("graceless");
    // (The use's own seconds have worn it a little since.)
    let worn = e.wear;
    assert_eq!(e.severity, 3);
    // In Darkening, the birth month: twelve hours, two degrees with the second's first four
    // hours worn.
    let mut w = used(&BUILTIN, 11);
    let e = graceless(&w).expect("graceless");
    assert_eq!((e.severity, e.wear), (2, 4 * 3600 + worn));
    run(&mut w, "rest*11");
    assert!(graceless(&w).is_some(), "eleven hours on, still");
    run(&mut w, "rest");
    assert!(graceless(&w).is_none(), "twelve, gone");
    // Without the table, a day in any month.
    let plain = used(&PLAIN, 11);
    assert_eq!(graceless(&plain).map(|e| e.severity), Some(3));
}

#[test]
fn a_full_moon_lengthens_the_gifts_reaches() {
    // The built-in moon is full at the start of the 16th; at midnight it is high.
    let full = at(5, 0, 0);
    let content = &**BUILTIN;
    assert_eq!(content.full_moon_reach(full), 2);
    assert_eq!(content.full_moon_reach(at(5, 12, 0)), 0, "by day");
    assert_eq!(content.full_moon_reach(at(1, 0, 0)), 0, "a waxing moon");
    assert_eq!(content.full_moon_reach(at(6, 0, 0)), 0, "a day past full");
    assert_eq!(PLAIN.full_moon_reach(full), 0, "no table, no flavour");
    let stare = Ability::Sign(SignActive::TransfixingStare);
    assert_eq!(stare.reach_at(content, full), Some(6 + 2));
    assert_eq!(stare.reach_at(content, at(5, 12, 0)), Some(6));
    // Only the gifts' reaches: Hound's nose's scent and Eyes of the heights' night sight are
    // marked, Blood scent and Moon-eyed are not.
    let hound = born(&BUILTIN, ("wood", "barghest"), 3, 2, full);
    let mods = hound.state.player().talent_mods(content);
    let bleeding = content.status_id("bleeding").expect("bleeding");
    assert_eq!(mods.gift_reach.scent, [bleeding]);
    let roc = born(&BUILTIN, ("wood", "roc"), 3, 2, full);
    assert!(
        roc.state
            .player()
            .talent_mods(content)
            .gift_reach
            .night_sight
    );
    let mut plain = crate::talent::Talents::default();
    plain.take(content, true, "blood_scent", None);
    let none = Default::default();
    assert_eq!(
        plain.mods(content, &none, true).gift_reach,
        Default::default()
    );
    // Inner light burns as its full-moon preset.
    let flavour = content.flavour().expect("the table");
    let ember = content.light_id("ember_full");
    assert_eq!(flavour.inner_light_at(full, content.sky()), ember);
    assert_eq!(flavour.inner_light_at(at(5, 12, 0), content.sky()), None);
}

#[test]
fn the_flavour_table_is_checked() {
    let bad = |table: &str, why: &str| {
        let e = with_flavour(table).load().expect_err("refused");
        assert!(e.to_string().contains(why), "{why}: {e}");
    };
    bad(
        "[flavour]\nfull_moon_light = \"nope\"",
        "unknown light `nope`",
    );
    bad("[flavour]\nbirthday = 1", "unknown field");
    // Content without the table has none.
    assert!(PLAIN.flavour().is_none());
    // The seasons name elements and months, and are small.
    let season = |line: &str| format!("[flavour]\nseasons.{line}");
    bad(
        &season("ice = { from = \"Seedtide\", to = \"Greenleaf\", more = 1 }"),
        "unknown element `ice`",
    );
    bad(
        &season("wood = { from = \"Spring\", to = \"Greenleaf\", more = 1 }"),
        "unknown month `Spring`",
    );
    bad(
        &season("wood = { from = \"Seedtide\", to = \"Greenleaf\", more = 11 }"),
        "`more` must be 0 to 10",
    );
}

/// `month`/`day` 1444 at `hour`:`minute`.
fn on(month: u32, day: u32, hour: u32, minute: u32) -> GameTime {
    GameTime::from_calendar(1444, month, day, hour, minute).expect("a date")
}

/// Seasons of the test's own: wood's within a year, water's over its end.
#[test]
fn a_season_holds_its_months_whole_and_wraps_the_years_end() {
    let table = "[flavour]\n\
        seasons.wood = { from = \"Seedtide\", to = \"Greenleaf\", more = 3 }\n\
        seasons.water = { from = \"Darkening\", to = \"Thawmonth\", more = 5 }\n";
    let content = with_flavour(table).content();
    let flavour = content.flavour().expect("the table");
    let seasons: [(&str, &[u32], i32); 3] = [
        ("wood", &[3, 4, 5], 3),
        ("water", &[11, 12, 1, 2], 5),
        ("fire", &[], 0),
    ];
    for (element, months, more) in seasons {
        for month in 1..=12 {
            let want = if months.contains(&month) { more } else { 0 };
            // The first moment of the month and the last minute of its last day.
            for time in [on(month, 1, 0, 0), on(month, 30, 23, 59)] {
                let held = flavour.season_more(element, time);
                assert_eq!(held, want, "{element} in month {month}");
            }
        }
    }
}

/// The game says it in words: each first gift's description names its season's months.
#[test]
fn each_elements_first_gift_names_its_season() {
    let flavour = BUILTIN.flavour().expect("the table");
    for element in &BUILTIN.horoscope().elements {
        let season = flavour.seasons[&element.id];
        let talents = BUILTIN.talents();
        let gift = talents.get(talents.id(&element.grants[0]).expect("the gift"));
        for month in [season.from, season.to] {
            let name = BUILTIN.calendar().month(month);
            assert!(gift.description.contains(name), "{}: {name}", gift.id);
        }
    }
}

/// What `read` reads of one born under `element`, in the last minute before its season, its
/// first and last, and the first after it, each less the reading before it.
fn over_its_season(element: &str, read: impl Fn(&World) -> i32) -> [i32; 3] {
    let season = BUILTIN.flavour().expect("the table").seasons[element];
    let first = on(season.from, 1, 0, 0);
    let last = on(season.to, 30, 23, 59);
    let at = |time| read(&born(&BUILTIN, (element, "salamander"), 1, 2, time));
    let minute = Duration::minutes(1);
    let before = on(
        if season.from == 1 {
            12
        } else {
            season.from - 1
        },
        30,
        23,
        59,
    );
    [first, last, last + minute].map(|time| at(time) - at(before))
}

#[test]
fn in_its_season_an_elements_first_gift_is_a_little_stronger() {
    use crate::combat::Category;
    use crate::world::skills::search::{Hidden, Look};
    let me = |w: &World| w.state.player;
    // Wood's Supple dodges, Earth's Stone hide protects, Water's Always a way finds.
    let dodge = |w: &World| w.defence_of(me(w)).bonus(Category::Dodge);
    assert_eq!(over_its_season("wood", dodge), [1, 1, 0]);
    let pv = |w: &World| w.protection_of(me(w)).base;
    assert_eq!(over_its_season("earth", pv), [1, 1, 0]);
    let search = |w: &World| w.search_modifier(Look::Active, Hidden::Door(0));
    assert_eq!(over_its_season("water", search), [2, 2, 0]);
    // Metal's Keen edge threatens on one less.
    let threat = |w: &World| {
        let blow = w.state.player().melee(w.content());
        i32::from(w.season_threat(me(w), blow).threat)
    };
    assert_eq!(over_its_season("metal", threat), [-1, -1, 0]);
    // Fire's Blaze has a die more (`element_gift_tests.rs` rolls it).
    let dice = |w: &World| w.in_season(me(w), "blaze");
    assert_eq!(over_its_season("fire", dice), [1, 1, 0]);
}

#[test]
fn only_the_players_own_first_gift_has_a_season_and_only_with_the_table() {
    let more = |content, element, month, who: fn(&World) -> ActorId, gift: &str| {
        let w = born(content, (element, "salamander"), 1, 2, on(month, 1, 0, 0));
        w.in_season(who(&w), gift)
    };
    let me = |w: &World| w.state.player;
    let other = |w: &World| {
        let others = w.state.actors.keys().find(|&&id| id != w.state.player);
        *others.expect("a creature")
    };
    assert_eq!(more(&BUILTIN, "wood", 3, me, "supple"), 1);
    assert_eq!(more(&BUILTIN, "fire", 3, me, "supple"), 0, "another's");
    assert_eq!(more(&BUILTIN, "wood", 3, me, "evergreen"), 0, "the second");
    assert_eq!(
        more(&BUILTIN, "wood", 3, other, "supple"),
        0,
        "not the player"
    );
    assert_eq!(
        more(&PLAIN, "wood", 3, me, "supple"),
        0,
        "without the table"
    );
}
