//! Carried lights: a lantern ready in the Tool slot, its modes,
//! what each costs and says, saves, and the content checks. The light it gives is tested with
//! the rest of the light (`light_tests.rs`).

use crate::object::LightMode;
use crate::test_support::{
    Scene, act, last as last_message, refused, refuses, replays_and_saves, scene,
};
use crate::world::*;

/// A dark hall, an unlit lantern ready in the player's Tool slot.
fn cellar() -> Scene {
    scene("#######\n#.....#\n#..@..#\n#.....#\n#######")
        .level("ambient = [0, 0, 0, 0]")
        .start("wield = [\"lantern\"]")
}

/// The mode of the light the player has ready, if any.
pub(in crate::world) fn light_mode(w: &World) -> Option<LightMode> {
    let item = w.perception().ready_light()?;
    Some(w.state().player().inventory[item].light_mode())
}

#[test]
fn using_the_tool_turns_a_lantern_lit_hooded_and_out() {
    use crate::content::ActionKind;
    let mut w = cellar().world();
    assert_eq!(light_mode(&w), Some(LightMode::Unlit), "as it is readied");
    assert_eq!(w.state().carried_light(w.content()), None);
    for (kind, mode, light, says) in [
        (
            ActionKind::Light,
            LightMode::Lit,
            Some("lantern"),
            "You light your lantern.",
        ),
        (
            ActionKind::Hood,
            LightMode::Hooded,
            Some("lantern_hooded"),
            "You lower the hood of your lantern.",
        ),
        (
            ActionKind::Light,
            LightMode::Unlit,
            None,
            "You douse your lantern.",
        ),
    ] {
        // At normal speed 1000 energy is a second.
        let seconds = w.price_of(w.player_id(), kind) / 1000;
        let took = act(&mut w, "use_tool").elapsed;
        assert_eq!(i64::try_from(took.as_seconds()), Ok(seconds), "{says}");
        assert_eq!(light_mode(&w), Some(mode));
        assert_eq!(last_message(&w), says);
        let light = light.map(|id| w.content().light_id(id).expect(id));
        assert_eq!(w.state().carried_light(w.content()), light, "{says}");
    }
}

#[test]
fn a_hooded_lantern_is_named_so() {
    let mut w = cellar().world();
    act(&mut w, "use_tool*2");
    let names = crate::test_support::pack_names(&w);
    assert_eq!(names, ["a lantern (hooded)"]);
}

#[test]
fn a_lantern_gives_light_only_ready_in_the_tool_slot() {
    let mut w = cellar().world();
    act(&mut w, "use_tool");
    let lit = w.state().carried_light(w.content());
    assert!(lit.is_some());
    act(&mut w, "remove:tool");
    assert_eq!(w.perception().ready_light(), None);
    assert_eq!(w.state().carried_light(w.content()), None);
    refuses(&mut w, "use_tool", "You have no light ready to use.");
    act(&mut w, "equip:tool:a");
    assert_eq!(w.state().carried_light(w.content()), lit, "as it was left");
}

#[test]
fn hooded_in_the_dark_the_player_gets_too_little_light_for_any_eyes() {
    // It lights the player's neighbours for their eyes, and leaves their own cell below every
    // eye's threshold (no light bounces off the ring).
    let mut w = cellar().world();
    act(&mut w, "use_tool*2");
    assert_eq!(light_mode(&w), Some(LightMode::Hooded));
    let view = w.perception();
    let me = view.viewer();
    let faintest = (w.content().vision_profiles().iter())
        .map(|v| v.threshold)
        .min()
        .expect("profiles");
    let own = view.light(me).expect("own cell").light();
    assert!(own.brightness() < faintest, "{own:?}");
    for d in [Dir::E, Dir::W, Dir::NE] {
        assert!(view.is_visible(me.step(d)), "{d:?}");
    }
}

#[test]
fn the_mode_replays_and_saves_with_the_item() {
    let (w, loaded) = replays_and_saves(cellar().world(), "use_tool*2");
    assert_eq!(light_mode(&loaded), Some(LightMode::Hooded));
    assert_eq!(loaded.perception, w.perception, "the same light, cold");
}

#[test]
fn a_lantern_without_a_hood_goes_from_lit_to_unlit() {
    let place = cellar().edit("lights", "hooded = \"lantern_hooded\"\n", "");
    let mut w = place.world();
    act(&mut w, "use_tool*2");
    assert_eq!(light_mode(&w), Some(LightMode::Unlit));
}

#[test]
fn a_hood_must_name_a_light_without_a_hood() {
    let shutter = "hooded = \"shutter\"";
    let hollow = "hollow = true\nhooded = \"lantern\"";
    refused(&[
        (
            "lights",
            "hooded = \"lantern_hooded\"",
            shutter,
            "unknown light `shutter`",
        ),
        ("lights", "hollow = true", hollow, "has a hood of its own"),
    ]);
}
