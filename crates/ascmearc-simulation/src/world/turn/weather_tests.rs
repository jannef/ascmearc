//! Weather through the whole turn pipeline: known only under the open sky,
//! clouds dimming the sun, the sky, and the moon, rain shortening overworld sight, messages when
//! it changes, rests woken by rain, and the dev override in replays and saves.

use super::light_tests::check_invariants;
use crate::content::Climate;
use crate::fov::radius2;
use crate::light::Sun;
use crate::perception::Emitter;
use crate::test_support::{CONTENT, Scene, english_of, replays_and_saves, scene, texts, world};
use crate::weather::{Clouds, Weather, weather_at};
use crate::world::*;

/// From the showcase's level up to the courtyard: the player put (`goto:`, no walk) on the stairs
/// nook's `<`, and up it.
fn to_courtyard(world: &mut World) {
    let up = (world.state.current().stairs())
        .find(|s| s.to.as_deref() == Some("courtyard"))
        .expect("the way up to the courtyard")
        .pos;
    run(world, &format!("goto:{},{} ascend", up.x, up.y));
    assert_eq!(world.perception().level_id(), "courtyard");
}

fn run(world: &mut World, text: &str) {
    for word in text.split_whitespace() {
        let (action, times) = match word.split_once('*') {
            Some((a, n)) => (a, n.parse().expect("a count")),
            None => (word, 1),
        };
        let action: Action = action.parse().expect("an action");
        for _ in 0..times {
            world.apply(&action);
        }
    }
}

/// The built-in files with a climate that never snows: the tests of the rain's news run in the
/// courtyard, whose Darkening dawn is cold enough that its rain falls as snow (the snow's
/// news is `the_snow_is_news_as_the_rain_is`).
fn rainy_files(scene: Scene) -> crate::content::ContentFiles {
    let text = include_str!("../../../../../assets/data/weather.toml");
    let rain = &text[..text.find("\n[snow]\n").expect("a [snow] table")];
    let mut files = scene.files();
    files.insert("data/weather.toml", rain);
    files
}

static RAINY: std::sync::LazyLock<std::sync::Arc<Content>> = std::sync::LazyLock::new(|| {
    std::sync::Arc::new(Content::load(&rainy_files(scene(""))).expect("content"))
});

/// Scenario `scenario` on [`RAINY`].
fn rainy(scenario: &str) -> World {
    World::new(RAINY.clone(), scenario, None).expect("world")
}

fn climate() -> &'static Climate {
    CONTENT.climate()
}

/// The weather messages the player could get, in the order they were logged.
fn weather_messages(world: &World) -> Vec<String> {
    const NEWS: [&str; 8] = [
        "Clouds gather.",
        "The sky clears.",
        "It starts to rain.",
        "It starts to pour.",
        "The rain grows heavy.",
        "The rain eases.",
        "The rain stops.",
        "The rain stops and the sky clears.",
    ];
    texts(world)
        .into_iter()
        .filter(|t| NEWS.contains(&t.as_str()))
        .collect()
}

/// The first moment after `from` (in whole minutes) when the natural weather of `seed` turns
/// from not `is(w)` to `is(w)`.
fn first_change(seed: u64, from: GameTime, is: impl Fn(Weather) -> bool) -> GameTime {
    let at = |m: u64| from + Duration::minutes(m);
    (1..60 * 24 * 60)
        .map(at)
        .find(|t| {
            let before = GameTime::from_seconds(t.seconds() - 60);
            !is(weather_at(seed, before, climate(), None))
                && is(weather_at(seed, *t, climate(), None))
        })
        .map(|t| {
            // The change is within the last minute; find its second.
            (0..60)
                .map(|s| GameTime::from_seconds(t.seconds() - 60 + s))
                .find(|s| is(weather_at(seed, *s, climate(), None)))
                .expect("within the minute")
        })
        .expect("the weather changes within two months")
}

#[test]
fn a_change_seen_under_the_sky_is_news() {
    let mut w = rainy("courtyard");
    let start = w.perception().weather().expect("outdoors");
    assert_eq!(
        start,
        Weather::Clear,
        "the courtyard's first morning is clear"
    );
    for (set, news) in [
        (Weather::Overcast, "Clouds gather."),
        (Weather::Rain, "It starts to rain."),
        (Weather::HeavyRain, "The rain grows heavy."),
        (Weather::Rain, "The rain eases."),
        (Weather::Clear, "The rain stops and the sky clears."),
        (Weather::HeavyRain, "It starts to pour."),
        (Weather::Overcast, "The rain stops."),
        (Weather::Clear, "The sky clears."),
    ] {
        w.apply(&Action::SetWeather(set));
        assert_eq!(w.perception().weather(), Some(set));
        assert_eq!(texts(&w).last().map(String::as_str), Some(news));
    }
    // The same weather again is no news.
    let before = weather_messages(&w).len();
    w.apply(&Action::SetWeather(Weather::Clear));
    w.apply(&Action::Wait);
    assert_eq!(weather_messages(&w).len(), before);
}

/// The brightness of the player's cell, and the sun's light on it in percent of the sky's.
fn daylight(w: &World) -> (u16, u16) {
    let (view, here) = (w.perception(), w.player_pos());
    let sun = (view.light_sources().iter())
        .find(|s| matches!(s.emitter, Emitter::Sun(_)))
        .and_then(|s| s.contributions.iter().find(|(p, _)| *p == here))
        .map_or(0, |(_, l)| l.luma());
    let base = view.base_light(here).expect("own cell").luma();
    let light = view.light(here).expect("own cell").brightness();
    (light, sun * 100 / base.max(1))
}

#[test]
fn clouds_dim_the_sun_and_the_sky_and_soften_the_shadows() {
    // Noon in the courtyard, at the start (open ground in the sun).
    let mut w = world("courtyard");
    w.apply(&Action::SkipTime(Duration::minutes(330)));
    let mut last = (u16::MAX, u16::MAX);
    for weather in Weather::ALL {
        w.apply(&Action::SetWeather(weather));
        check_invariants(&w).expect("light invariants");
        let sky = w.perception().sky().expect("outdoors").clone();
        let clouds = Clouds::of(climate().def(weather));
        let clear = Sun::at(w.time(), w.content().sky());
        assert_eq!(sky.conditions.clouds, clouds);
        assert_eq!(sky.sun.light, clouds.direct(clear.light));
        assert_eq!(sky.sun.sky, clouds.sky(clear.sky, clear.light));
        assert!(sky.sun.is_up(), "the sun is up behind the clouds");
        // Darker, and the sun gives less of the light, the sky more.
        let now = daylight(&w);
        assert!(now.0 < last.0, "{weather}: light {now:?} after {last:?}");
        assert!(now.1 < last.1, "{weather}: shadows {now:?} after {last:?}");
        last = now;
    }
    assert!(
        last.0 >= 40,
        "heavy rain at noon is still daylight: {last:?}"
    );
}

#[test]
fn until_the_sun_is_down_normal_eyes_see_the_shade_in_any_weather() {
    let (sky, eye) = (CONTENT.sky(), CONTENT.vision("normal").expect("the eye"));
    let noon = GameTime::from_calendar(1444, 11, 11, 12, 0).expect("valid");
    let set = Sun::at(Sun::next_set(noon, sky).expect("it sets"), sky);
    for weather in Weather::ALL {
        let shade = Clouds::of(climate().def(weather)).sky(set.sky, set.light);
        assert!(eye.lit_enough(shade), "{weather}: {shade:?}");
    }
}

#[test]
fn clouds_dim_the_moonlight() {
    // The full moon at midnight.
    let mut w = world("courtyard");
    run(&mut w, "skip:113h skip:30m");
    let mut last = u16::MAX;
    for weather in Weather::ALL {
        w.apply(&Action::SetWeather(weather));
        check_invariants(&w).expect("light invariants");
        let sky = w.perception().sky().expect("outdoors").clone();
        assert!(sky.moons[0].shines(), "{weather}: the moon still shines");
        let moonlight = sky.moonlight().luma();
        assert!(moonlight < last, "{weather}: {moonlight} after {last}");
        last = moonlight;
    }
}

#[test]
fn rain_shortens_sight_on_the_overworld() {
    let mut w = world("world");
    w.apply(&Action::SkipTime(Duration::hours(4)));
    assert_eq!(w.time().hour(), 12);
    let reach = |w: &World| {
        let view = w.perception();
        (0..view.height())
            .flat_map(|y| (0..view.width()).map(move |x| Pos::new(x, y)))
            .filter(|p| view.is_visible(*p))
            .map(|p| p.dist2(view.viewer()))
            .max()
            .unwrap_or(0)
    };
    // Creatures see by the same daylight, moonlight, and rain.
    let creature = |w: &World| crate::sight::sight_radius(&w.state, w.content(), 40);
    for (weather, sight) in [
        (Weather::Clear, 9),
        (Weather::Overcast, 9),
        (
            Weather::Rain,
            9 - i32::from(climate().def(Weather::Rain).sight),
        ),
        (
            Weather::HeavyRain,
            9 - i32::from(climate().def(Weather::HeavyRain).sight),
        ),
    ] {
        w.apply(&Action::SetWeather(weather));
        let far = reach(&w);
        assert!(far <= radius2(sight), "{weather}: {far} beyond {sight}");
        assert!(far > radius2(sight - 1), "{weather}: sees {sight} cells");
        assert_eq!(creature(&w), sight, "{weather}: and so do creatures");
    }
    // At night, rain never takes sight below the darkest night's.
    w.apply(&Action::SkipTime(Duration::hours(12)));
    w.apply(&Action::SetWeather(Weather::HeavyRain));
    assert!(reach(&w) > radius2(1));
}

/// The rainy courtyard half an hour before `change`, rested there for an hour, and the messages.
fn rested_across(change: GameTime) -> (World, Vec<String>) {
    let mut w = rainy("courtyard");
    let before = GameTime::from_seconds(change.seconds() - 30 * 60);
    w.apply(&Action::SkipTime(before.since(w.time())));
    w.apply(&Action::Rest);
    let said = texts(&w);
    (w, said)
}

/// When the rain first starts in the courtyard, and when that rain stops.
fn first_rain() -> (GameTime, GameTime) {
    let w = rainy("courtyard");
    let rain = first_change(w.seed(), w.time(), Weather::is_rain);
    (rain, first_change(w.seed(), rain, |w| !w.is_rain()))
}

#[test]
fn rain_starting_stops_a_rest() {
    let (rain, _) = first_rain();
    let (w, said) = rested_across(rain);
    let late = w.time().since(rain);
    assert!(w.time() >= rain && late < Duration::seconds(7), "{late:?}");
    let [.., news, stop] = &said[..] else {
        panic!("{said:?}");
    };
    assert!(news.starts_with("It starts to"), "{said:?}");
    assert!(
        stop.starts_with("You stop resting after 30 minutes"),
        "{said:?}"
    );
}

#[test]
fn rain_stopping_is_said_once_and_does_not_stop_a_rest() {
    let (_, dry) = first_rain();
    let (w, said) = rested_across(dry);
    assert_eq!(w.time().since(dry), Duration::minutes(30));
    let [.., news, rested] = &said[..] else {
        panic!("{said:?}");
    };
    assert!(news.starts_with("The rain stops"), "{said:?}");
    assert_eq!(rested, "You rest for 1 hour.");
    let stopped = |t: &&String| t.starts_with("The rain stops");
    assert_eq!(said.iter().filter(stopped).count(), 1, "{said:?}");
}

/// The courtyard under `weather`, set by the dev action at 13:30.
fn overridden(weather: &str) -> World {
    let mut w = world("courtyard");
    run(&mut w, &format!("skip:330m weather:{weather}"));
    w
}

#[test]
fn the_override_lasts_three_hours() {
    let mut w = overridden("overcast");
    run(&mut w, "skip:2h wait");
    assert_eq!(w.perception().weather(), Some(Weather::Overcast));
    run(&mut w, "skip:1h wait");
    assert_eq!(w.state.weather_override, None, "it ran out and was dropped");
    let natural = weather_at(w.seed(), w.time(), climate(), None);
    assert_eq!(w.perception().weather(), Some(natural));
}

#[test]
fn the_override_replays_and_saves() {
    replays_and_saves(
        world("courtyard"),
        "skip:330m weather:heavy wait move:E rest weather:overcast wait skip:2h wait \
         skip:1h wait move:W",
    );
    // Still running, a save keeps it, and so the weather.
    let w = overridden("rain");
    let loaded = crate::save::decode(&crate::save::encode(&w), CONTENT.clone()).expect("loads");
    assert_eq!(loaded.state(), w.state());
    assert_eq!(loaded.perception().weather(), Some(Weather::Rain));
    assert_eq!(loaded.perception, w.perception);
}

/// The rain of a spell (or a dev action) that has run out left the ground damp, in a save too, and
/// changes nothing else: a twin that forgot it plays the same turns.
#[test]
fn rain_that_ran_out_leaves_damp_ground_and_nothing_else() {
    let mut w = rainy("courtyard");
    // Dry for hours before and after, but for what is set.
    let mut from = w.time();
    while (0..16)
        .any(|h| weather_at(w.seed(), from + Duration::hours(h), RAINY.climate(), None).is_rain())
    {
        from += Duration::hours(1);
    }
    w.apply(&Action::SkipTime(
        (from + Duration::hours(9)).since(w.time()),
    ));
    run(&mut w, "weather:heavy skip:3h wait");
    assert_eq!(w.state.weather_override, None, "it ran out");
    let here = w.player_pos();
    assert!(w.perception().damp(here) > 200);
    let loaded = crate::save::decode(&crate::save::encode(&w), RAINY.clone()).expect("loads");
    assert_eq!(loaded.perception, w.perception);

    let mut twin = loaded;
    twin.state.past_weather = None;
    for w in [&mut w, &mut twin] {
        run(w, "wait move:E move:W rest wait");
    }
    assert!(w.perception().damp(here) > 0);
    assert_eq!(twin.perception().damp(here), 0);
    assert_eq!(texts(&w), texts(&twin));
    w.state.past_weather = None;
    assert_eq!(w.state(), twin.state());
}

#[test]
fn the_dev_action_takes_no_time() {
    let mut w = rainy("courtyard");
    let (turn, time) = (w.turn(), w.time());
    let outcome = w.apply(&Action::SetWeather(Weather::Rain));
    assert!(!outcome.took_turn);
    assert_eq!((w.turn(), w.time()), (turn, time));
    let texts = texts(&w);
    assert_eq!(texts[texts.len() - 2], "Weather: rain for 3 hours (dev).");
    assert_eq!(texts[texts.len() - 1], "It starts to rain.");
}

#[test]
fn underground_there_is_no_weather_nor_sky() {
    let w = world("showcase");
    assert_eq!(w.perception().weather(), None);
    assert!(w.perception().sky().is_none());
    assert!(!crate::dump::ascii(&w, &[]).contains("weather"));
}

#[test]
fn weather_set_underground_is_neither_known_nor_said() {
    let mut w = world("showcase");
    w.apply(&Action::SetWeather(Weather::Rain));
    assert_eq!(w.perception().weather(), None);
    assert!(weather_messages(&w).is_empty());
}

/// The showcase under rain set underground, then up into the courtyard.
fn up_into_the_rain() -> World {
    let mut w = world("showcase");
    w.apply(&Action::SetWeather(Weather::Rain));
    to_courtyard(&mut w);
    w
}

#[test]
fn arriving_under_the_sky_the_weather_is_known_and_no_news() {
    let w = up_into_the_rain();
    assert_eq!(w.perception().weather(), Some(Weather::Rain));
    assert!(weather_messages(&w).is_empty(), "{:?}", texts(&w));
}

#[test]
fn under_the_sky_the_dump_says_the_weather() {
    let w = up_into_the_rain();
    assert!(crate::dump::ascii(&w, &[]).contains(" weather rain "));
}

#[test]
fn the_skys_weather_is_the_worlds() {
    let w = up_into_the_rain();
    let sky = w.perception().sky().expect("under the sky");
    assert_eq!(sky.conditions.weather, Weather::Rain);
}

#[test]
fn a_change_made_while_underground_is_no_news_on_coming_back_up() {
    let mut w = up_into_the_rain();
    w.apply(&Action::Descend);
    assert_eq!(w.perception().weather(), None);
    w.apply(&Action::SetWeather(Weather::Clear));
    w.apply(&Action::Ascend);
    assert_eq!(w.perception().weather(), Some(Weather::Clear));
    assert!(weather_messages(&w).is_empty(), "{:?}", texts(&w));
}

/// Snow's news, compared as the rain's is: snow starting or growing
/// heavier is said (it stops a rest), the rest only noted.
#[test]
fn the_snow_is_news_as_the_rain_is() {
    use Weather::{Clear, HeavyRain, Overcast, Rain};
    for (from, to, text, said) in [
        ((Overcast, false), (Rain, true), "It starts to snow.", true),
        (
            (Clear, false),
            (HeavyRain, true),
            "It starts to snow.",
            true,
        ),
        (
            (Rain, true),
            (HeavyRain, true),
            "The snow grows heavy.",
            true,
        ),
        ((HeavyRain, true), (Rain, true), "The snow eases.", false),
        ((Rain, true), (Overcast, false), "The snow stops.", false),
        (
            (HeavyRain, true),
            (Clear, false),
            "The snow stops and the sky clears.",
            false,
        ),
        (
            (Rain, false),
            (Rain, true),
            "The rain turns to snow.",
            false,
        ),
        (
            (HeavyRain, true),
            (HeavyRain, false),
            "The snow turns to rain.",
            false,
        ),
        (
            (Rain, false),
            (HeavyRain, false),
            "The rain grows heavy.",
            true,
        ),
    ] {
        let (line, stops_rest) = super::perceive::weather_line(from, to).expect("news");
        let line = english_of(&CONTENT, &line.into());
        assert_eq!(
            (line.as_str(), stops_rest),
            (text, said),
            "{from:?} to {to:?}"
        );
    }
}
