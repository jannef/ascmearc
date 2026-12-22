//! Zones (`world/magic/zone.rs`): laid, saved, hashed, and dropped; what each kind does and when; who
//! it spares (no one); what the player knows of one.

use crate::action::Action;
use crate::content::ZoneKind;
use crate::light::Light;
use crate::stats::{PerStat, Stat, Stats};
use crate::test_support::{
    cast_untrained, draws, kobold_at, no_miscasts, pond_hall, run, scene, spell_id, status,
    wizard_in,
};
use crate::world::*;

fn hall(seed: u64) -> World {
    let mut w = wizard_in(pond_hall(), seed);
    for spell in ["balefire", "reek", "mirk", "slick", "frost"] {
        w.player_mut()
            .spells
            .insert(spell_id(spell), crate::skills::Trained::at(10));
    }
    w
}

/// The player clear of the pond, with dry floor on every side.
fn on_dry_floor(w: &mut World) -> Pos {
    w.player_mut().pos = Pos::new(9, 3);
    Pos::new(9, 3)
}

fn zone_kind(w: &World, p: Pos) -> Option<ZoneKind> {
    let level = w.state.current();
    level.zone_at(p, w.state.time).map(|z| z.kind())
}

/// A kobold `(dx, dy)` from the player, set to take it: it stands still, no hostile near.
fn dummy(w: &mut World, offset: (i32, i32)) -> ActorId {
    let content = w.content.clone();
    let id = kobold_at(w, offset, 10_000);
    let actor = w.state.actors.get_mut(&id).expect("there");
    actor.edit(&content).stats = Stats::new(PerStat::splat(10), PerStat::splat(40));
    id
}

fn severity(w: &World, id: ActorId, name: &str) -> u16 {
    let status = status(w, name);
    let actor = &w.state.actors[&id];
    actor.effects.get(status).map_or(0, |e| e.severity)
}

/// The hall with a dev fouled zone of radius 1 laid on (12, 3).
fn fouled() -> World {
    let mut w = hall(1);
    run(&mut w, "zone:fouled@12,3,1");
    w
}

#[test]
fn a_dev_zone_is_laid_on_its_cells_in_no_time() {
    let mut w = hall(1);
    let (turn, time) = (w.turn(), w.time());
    run(&mut w, "zone:fouled@12,3,1");
    assert_eq!((w.turn(), w.time()), (turn, time), "no time");
    assert_eq!(zone_kind(&w, Pos::new(12, 3)), Some(ZoneKind::Fouled));
    assert_eq!(zone_kind(&w, Pos::new(12, 2)), Some(ZoneKind::Fouled));
    assert_eq!(zone_kind(&w, Pos::new(15, 3)), None);
}

#[test]
fn a_zone_is_in_the_state_hash() {
    let w = hall(1);
    assert_ne!(fouled().state_hash(), w.state_hash());
}

#[test]
fn a_saved_zone_comes_back_the_same() {
    let w = fouled();
    let saved = serde_json::to_string(&w.state).expect("saves");
    assert!(saved.contains("zones"));
    let state: WorldState = serde_json::from_str(&saved).expect("loads");
    let again = World::from_state(w.content.clone(), state).expect("restores");
    assert_eq!(again.state_hash(), w.state_hash());
    assert_eq!(again.zones(), w.zones());
}

#[test]
fn a_zone_is_in_the_truth_layer() {
    let w = fouled();
    let truth = crate::dump::layer_rows(&w, crate::dump::Layer::Truth);
    assert!(truth.iter().any(|r| r.starts_with("zone fouled by #0")));
}

#[test]
fn a_zone_is_dropped_at_the_end_of_its_last_turn() {
    // The dev zone lies ten turns, a minute.
    let mut w = fouled();
    let end = w.zones()[0].until();
    while w.time() < end {
        assert_eq!(w.zones().len(), 1);
        run(&mut w, "wait");
    }
    assert!(w.zones().is_empty());
}

#[test]
fn a_new_zone_replaces_an_old_on_the_shared_cells_and_one_with_none_left_is_gone() {
    let mut w = hall(1);
    run(&mut w, "zone:fouled@12,3,1 zone:slick@13,3,0");
    assert_eq!(zone_kind(&w, Pos::new(13, 3)), Some(ZoneKind::Slick));
    assert_eq!(zone_kind(&w, Pos::new(12, 3)), Some(ZoneKind::Fouled));
    run(&mut w, "zone:dark@12,3,3");
    assert_eq!(w.zones().len(), 1, "both swallowed");
    assert_eq!(zone_kind(&w, Pos::new(13, 3)), Some(ZoneKind::Dark));
}

/// A still kobold six cells east with a dev fire on its cell: the world, it, and its cell.
fn kobold_on_fire() -> (World, ActorId, Pos) {
    let mut w = hall(1);
    let id = dummy(&mut w, (6, 0));
    let at = w.state.actors[&id].pos;
    run(&mut w, &format!("zone:fire@{},{},0", at.x, at.y));
    (w, id, at)
}

#[test]
fn a_creature_on_fire_burns_at_its_turns_start() {
    let (mut w, id, _) = kobold_on_fire();
    let hp = w.state.actors[&id].hp;
    run(&mut w, "wait*2");
    let lost = hp - w.state.actors[&id].hp;
    assert!(lost >= 4, "burnt at least once: {lost}");
}

#[test]
fn a_creature_burnt_to_death_is_the_casters_kill() {
    // Experience and all (it walks off: back it goes; a kobold is slower than the player, so
    // not every wait is a turn of its).
    let (mut w, id, at) = kobold_on_fire();
    let xp = w.perception().own_experience().xp;
    w.state.actors.get_mut(&id).expect("there").hp = 1;
    for _ in 0..3 {
        if let Some(kobold) = w.state.actors.get_mut(&id) {
            kobold.pos = at;
        }
        run(&mut w, "wait");
    }
    assert!(!w.state.actors.contains_key(&id), "it burnt to death");
    assert!(w.perception().own_experience().xp > xp);
}

#[test]
fn a_step_onto_fire_burns_the_caster_like_anyone_and_a_turn_on_it_again() {
    let mut w = hall(1);
    let here = w.player_pos();
    let east = Pos::new(here.x + 1, here.y);
    run(&mut w, &format!("zone:fire@{},{},0", east.x, east.y));
    let hp = w.state.player().hp;
    run(&mut w, "move:E");
    assert_eq!(w.player_pos(), east);
    // The step's burn, then the turn's that starts there.
    assert_eq!(hp - w.state.player().hp, 8);
    let hp = w.state.player().hp;
    run(&mut w, "move:W");
    assert_eq!(w.state.player().hp, hp, "off it, nothing");
}

#[test]
fn the_caster_killed_by_their_own_fire_is_told_so() {
    let mut w = hall(1);
    let here = on_dry_floor(&mut w);
    let burn = Pos::new(here.x + 3, here.y);
    cast_untrained(&mut w, "balefire", burn, None);
    assert_eq!(zone_kind(&w, burn), Some(ZoneKind::Fire));
    w.player_mut().hp = 1;
    run(&mut w, "move:E");
    let death = w.state.death.as_ref().expect("dead");
    assert!(matches!(death.cause, Some(Cause::Spell(_))), "{death:?}");
}

/// Balefire cast in the dark at a still kobold two cells east of the player on dry floor: the
/// world, the kobold, its strikes, the six cells east of the player, the cast's moment, and the
/// light on the third cell before it.
struct Balefire {
    w: World,
    kobold: ActorId,
    struck: Vec<crate::combat::Strike>,
    line: Vec<Pos>,
    began: crate::time::GameTime,
    before: u32,
}

fn balefire() -> Balefire {
    let mut w = hall(1);
    let here = on_dry_floor(&mut w);
    let kobold = dummy(&mut w, (2, 0));
    w.state.current_mut().record.ambient = Light::DARK;
    *w.perception = w.computed_perception();
    let line: Vec<Pos> = (1..=6).map(|dx| Pos::new(here.x + dx, here.y)).collect();
    let before = bright(&w, line[2]);
    let began = w.time();
    let struck = cast_untrained(
        &mut w,
        "balefire",
        Pos::new(here.x + 2, here.y),
        Some(kobold),
    );
    Balefire {
        w,
        kobold,
        struck,
        line,
        began,
        before,
    }
}

fn bright(w: &World, p: Pos) -> u32 {
    w.perception()
        .light(p)
        .map_or(0, |l| u32::from(l.brightness()))
}

#[test]
fn balefire_strikes_at_the_cast() {
    assert!(!balefire().struck.is_empty());
}

#[test]
fn balefire_lies_on_its_line_from_the_cell_before_the_caster() {
    // Willpower 14: length 6.
    let b = balefire();
    assert_eq!(b.w.zones().len(), 1);
    let zone = &b.w.zones()[0];
    assert_eq!(zone.kind(), ZoneKind::Fire);
    assert_eq!(zone.cells().collect::<Vec<_>>(), b.line);
}

#[test]
fn balefires_fire_harms_by_its_roll() {
    let b = balefire();
    let harm = b.w.zones()[0].harm();
    assert!(harm >= 3, "3d6 at intelligence 14: {harm}");
}

#[test]
fn balefire_lies_ten_turns() {
    let b = balefire();
    assert_eq!(b.w.zones()[0].until().since(b.began).as_seconds(), 60);
}

#[test]
fn balefire_sheds_a_fires_light() {
    // In a hall with none of its own.
    let b = balefire();
    assert!(bright(&b.w, b.line[2]) > b.before);
}

#[test]
fn balefires_light_goes_with_it() {
    // With nothing left of the burnt kobold's own burning.
    let mut b = balefire();
    let lit = bright(&b.w, b.line[2]);
    b.w.state.actors.remove(&b.kobold);
    run(&mut b.w, "wait*12");
    assert!(b.w.zones().is_empty());
    assert!(bright(&b.w, b.line[2]) < lit);
}

#[test]
fn a_fire_zone_is_put_out_by_frost_cell_by_cell() {
    let mut w = hall(1);
    run(&mut w, "zone:fire@12,3,2");
    let all = w.zones()[0].cells().count();
    assert_eq!(
        cast_untrained(&mut w, "frost", Pos::new(12, 3), None).len(),
        0
    );
    let left = w.zones().iter().map(|z| z.cells().count()).sum::<usize>();
    assert!(left < all, "{left} of {all}");
    assert_eq!(zone_kind(&w, Pos::new(12, 3)), None);
}

#[test]
fn a_fire_lies_on_dry_ground_but_a_cloud_hangs_over_the_pond() {
    let mut w = hall(1);
    run(&mut w, "zone:fire@6,3,1");
    assert!(w.zones().is_empty(), "all water");
    run(&mut w, "zone:fouled@6,3,1");
    assert_eq!(zone_kind(&w, Pos::new(6, 3)), Some(ZoneKind::Fouled));
}

#[test]
fn the_reek_poisons_per_turn_and_the_immune_walk_through() {
    let mut w = hall(1);
    let id = dummy(&mut w, (6, 0));
    let zombie = dummy(&mut w, (7, 0));
    let creature = w.content.creature_id("zombie").expect("a zombie");
    w.edit_actor(zombie).expect("there").creature = creature;
    run(&mut w, "zone:fouled@8,3,1");
    for _ in 0..6 {
        // Back they go, as they walk off to fight.
        w.state.actors.get_mut(&id).expect("there").pos = Pos::new(8, 3);
        w.state.actors.get_mut(&zombie).expect("there").pos = Pos::new(9, 3);
        run(&mut w, "wait");
    }
    let poisoned = severity(&w, id, "poisoned");
    assert!(poisoned >= 3, "a degree a turn: {poisoned}");
    assert_eq!(severity(&w, zombie, "poisoned"), 0);
    // It does not block sight: the player sees through it.
    assert!(w.perception().is_visible(Pos::new(8, 3)));
    assert!(w.perception().is_visible(Pos::new(10, 3)));
}

#[test]
fn reek_harms_at_the_cast_and_lies_where_it_went_off() {
    let mut w = hall(1);
    let id = dummy(&mut w, (6, 0));
    let at = w.state.actors[&id].pos;
    assert_eq!(cast_untrained(&mut w, "reek", at, Some(id)).len(), 1);
    assert_eq!(zone_kind(&w, at), Some(ZoneKind::Fouled));
    assert_eq!(w.zones()[0].harm(), 0, "the cast's roll is all its harm");
    assert!(severity(&w, id, "poisoned") >= 1);
}

#[test]
fn no_light_reaches_the_mirk_and_a_source_inside_sheds_none() {
    let mut w = hall(1);
    run(&mut w, "zone:fouled@40,40,0");
    let dark_cell = Pos::new(10, 3);
    assert!(w.perception().is_visible(dark_cell), "lit, before");
    run(&mut w, "zone:dark@10,3,1 wait");
    assert!(!w.perception().is_visible(dark_cell), "ambient light gone");
    assert_eq!(w.perception().zone_at(dark_cell), None, "dark by the dark");
    assert!(
        w.perception().is_visible(Pos::new(13, 3)),
        "the rest still lit"
    );

    // A fire inside lights nothing outside it; the same fire outside does.
    let mut w = hall(1);
    w.state.current_mut().record.ambient = Light::DARK;
    let light = w.content.light_id("arrow_fire").expect("a light");
    let until = w.state.time + Duration::hours(1);
    w.state
        .current_mut()
        .fires
        .insert(Pos::new(10, 3), Fire { light, until });
    run(&mut w, "wait");
    assert!(
        w.perception().is_visible(Pos::new(12, 3)),
        "the fire lights it"
    );
    run(&mut w, "zone:dark@10,3,0 wait");
    assert!(
        !w.perception().is_visible(Pos::new(12, 3)),
        "inside: no light"
    );
}

#[test]
fn eyes_that_need_light_lose_sight_of_who_stands_in_the_mirk_and_darkvision_does_not() {
    let mut w = hall(1);
    let far = dummy(&mut w, (8, 0));
    let near = dummy(&mut w, (4, 0));
    let sees = |w: &mut World, id: ActorId| w.nearest_hostile_in_sight(id).is_some();
    // Kobolds see by light, and within darkvision's 5 cells without it.
    w.state.actors.get_mut(&near).expect("there").pos = Pos::new(6, 1);
    assert!(sees(&mut w, far), "a lit hall");
    let me = w.player_pos();
    run(&mut w, &format!("zone:dark@{},{},0", me.x, me.y));
    assert!(!sees(&mut w, far), "blind to one in the dark");
    // Noticed already: seen within its darkvision whatever the dark (`notice.rs`).
    let player = w.state.actors[&w.state.player].key;
    let turn = w.state.turn;
    w.state
        .actors
        .get_mut(&near)
        .expect("there")
        .noticed
        .insert(player, turn);
    assert!(sees(&mut w, near), "within its darkvision");
}

/// What a step onto slick ground came to, Staggered or not, at a Dexterity score, the trip's
/// check rigged to the natural roll `natural`.
fn slips(dexterity: u8, natural: i32) -> bool {
    let mut w = hall(1);
    let mut scores = PerStat::splat(14);
    scores[Stat::Dexterity] = dexterity;
    w.edit_player().stats = Stats::new(scores, PerStat::splat(40));
    let here = w.player_pos();
    run(&mut w, &format!("zone:slick@{},{},0", here.x + 1, here.y));
    crate::test_support::rig(&mut w, "zone/trip/player", |rng| {
        crate::combat::roll_natural(rng) == natural
    });
    run(&mut w, "move:E");
    assert_eq!(
        w.player_pos(),
        Pos::new(here.x + 1, here.y),
        "it still moved"
    );
    let player = w.state.player;
    severity(&w, player, "staggered") > 0
}

/// The natural roll that just makes slick's check at Dexterity `dexterity`.
fn just_made_at(dexterity: u8) -> i32 {
    let w = hall(1);
    let content = w.content.clone();
    let mut scores = PerStat::splat(14);
    scores[Stat::Dexterity] = dexterity;
    let mut me = w.state.player().clone();
    me.edit(&content).stats = Stats::new(scores, PerStat::splat(40));
    let modifier = me.check_modifier(&w.content, Stat::Dexterity);
    w.content.tuning().slick.difficulty - modifier
}

#[test]
fn slicks_check_is_made_at_its_difficulty() {
    let natural = just_made_at(14);
    assert!(!slips(14, natural));
    assert!(slips(14, natural - 1));
}

#[test]
fn slicks_check_falls_by_dexterity() {
    // The roll that just makes it at Dexterity 14 fails the clumsy.
    assert!(slips(3, just_made_at(14)));
}

#[test]
fn at_dexterity_30_slick_ground_never_trips() {
    // Its modifier reaches the difficulty on the lowest roll.
    assert!(just_made_at(30) <= crate::combat::FUMBLE);
    assert!(!slips(30, crate::combat::FUMBLE));
}

#[test]
fn laying_a_zone_draws_nothing() {
    let mut w = hall(5);
    let plain = draws(&w);
    run(&mut w, "zone:slick@15,3,0");
    assert_eq!(draws(&w), plain);
}

#[test]
fn a_step_off_slick_ground_may_trip_too() {
    let mut w = hall(1);
    let here = w.player_pos();
    run(&mut w, &format!("zone:slick@{},{},0", here.x, here.y));
    crate::test_support::rig(&mut w, "zone/trip/player", |rng| {
        crate::combat::roll_natural(rng) == crate::combat::FUMBLE
    });
    run(&mut w, "move:E");
    let player = w.state.player;
    assert!(severity(&w, player, "staggered") > 0);
}

#[test]
fn hexes_of_mirk_and_slick_lay_their_zones() {
    let mut w = hall(3);
    let at = Pos::new(on_dry_floor(&mut w).x + 4, 3);
    cast_untrained(&mut w, "mirk", at, None);
    assert_eq!(w.zones().len(), 1);
    let dark = w.zones()[0].cells().count();
    assert!(dark >= 13, "radius 2: {dark}");
    assert_eq!(w.zones()[0].kind(), ZoneKind::Dark);
    let mut w = hall(3);
    on_dry_floor(&mut w);
    cast_untrained(&mut w, "slick", at, None);
    assert_eq!(w.zones()[0].kind(), ZoneKind::Slick);
    assert!(w.zones()[0].cells().count() >= 9, "radius 1");
}

#[test]
fn a_scroll_lays_it_too_and_the_overworld_takes_none() {
    let mut w = hall(1);
    let content = w.content.clone();
    let scroll = w.content.object_id("scroll_of_slick").expect("a scroll");
    w.edit_player()
        .inventory
        .push(crate::object::Stack::new(scroll, 1), &content);
    let item = w.state.player().inventory.len() - 1;
    let at = Pos::new(on_dry_floor(&mut w).x + 3, 3);
    let action: Action = format!("read:{item}:{},{}", at.x, at.y)
        .parse()
        .expect("parses");
    let out = w.apply(&action);
    assert!(out.took_turn);
    assert_eq!(zone_kind(&w, at), Some(ZoneKind::Slick));

    let content = no_miscasts();
    let mut world = World::new(content, "world", None).expect("the overworld");
    run(&mut world, "zone:fire@45,23,1");
    assert!(world.zones().is_empty());
}

#[test]
fn hidden_cells_show_nothing_and_seen_ones_are_remembered_until_seen_clear() {
    let mut w = hall(1);
    // The walled closet: in no one's sight.
    run(&mut w, "zone:fouled@20,1,0");
    assert_eq!(w.zones().len(), 1);
    assert_eq!(w.perception().zone_at(Pos::new(20, 1)), None);

    run(&mut w, "zone:fouled@12,3,0");
    assert_eq!(
        w.perception().zone_at(Pos::new(12, 3)),
        Some(ZoneKind::Fouled)
    );

    // Out of sight it is remembered, past its end too, as terrain is.
    w.player_mut().pos = Pos::new(20, 1);
    w.state.time += Duration::minutes(10);
    run(&mut w, "wait");
    assert!(
        w.zones()
            .iter()
            .all(|z| z.cells().all(|p| p != Pos::new(12, 3)))
    );
    assert_eq!(
        w.perception().zone_at(Pos::new(12, 3)),
        Some(ZoneKind::Fouled)
    );
    // Seen again, clear: forgotten.
    w.player_mut().pos = Pos::new(2, 3);
    run(&mut w, "wait");
    assert_eq!(w.perception().zone_at(Pos::new(12, 3)), None);
}

#[test]
fn a_spells_zone_is_checked_as_it_loads() {
    let load = |effect: &str, rest: &str| {
        let text = format!(
            "[[spell]]\ncomponents = [\"verbal\", \"somatic\"]\nid = \"test_zone\"\nname = \"Test\"\ndescription = \"T.\"\ndifficulty = 13\n\
             school = \"evocation\"\n{rest}\neffect = {{ zone = {effect} }}\n"
        );
        (scene("").without_miscasts())
            .file("data/spells/test_zone.toml", &text)
            .load()
            .map(|_| ())
            .expect_err("refused")
            .message
    };
    let ray = "kind = \"hex\"\nshape = \"ray\"\nresolution = \"auto\"\nrange = 5";
    let buff = "kind = \"buff\"\nshape = \"self\"\nresolution = \"auto\"";
    let dark = "{ kind = \"dark\", turns = 5 }";
    assert!(load(dark, ray).contains("`burst`'s or a `line`'s"));
    assert!(load(dark, buff).contains("has no `zone`"));
}

#[test]
fn the_dev_action_round_trips_and_refuses_what_is_no_zone() {
    let action: Action = "zone:fire@12,5,3".parse().expect("parses");
    assert_eq!(action.to_string(), "zone:fire@12,5,3");
    for bad in [
        "zone",
        "zone:fire",
        "zone:mud@1,2,3",
        "zone:fire@1,2",
        "zone:fire@1,2,99",
    ] {
        assert!(bad.parse::<Action>().is_err(), "{bad}");
    }
}

#[test]
fn a_run_with_zones_replays_the_same() {
    let actions = "zone:slick@3,3,0 zone:fire@5,1,1 move:E wait*3 move:NE move:E wait*12";
    let play = || {
        let mut w = wizard_in(pond_hall(), 9);
        run(&mut w, actions);
        w.state_hash()
    };
    assert_eq!(play(), play());
}

#[test]
fn one_killed_by_the_fire_they_step_into_does_not_slip() {
    let mut w = hall(1);
    let here = w.player_pos();
    let east = Pos::new(here.x + 1, here.y);
    run(&mut w, &format!("zone:slick@{},{},0", here.x, here.y));
    run(&mut w, &format!("zone:fire@{},{},0", east.x, east.y));
    crate::test_support::rig(&mut w, "zone/trip/player", |rng| {
        crate::combat::roll_natural(rng) == crate::combat::FUMBLE
    });
    w.player_mut().hp = 1;
    run(&mut w, "move:E");
    assert!(w.death().is_some());
    let player = w.state.player;
    assert_eq!(severity(&w, player, "staggered"), 0);
}
