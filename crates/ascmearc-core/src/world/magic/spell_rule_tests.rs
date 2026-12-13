//! The spells of one small rule each (`world/magic/spell_rule.rs`): Leech's share, Blink's draw and what
//! it ends, Thunderclap on its caster, Benison on allies alone, Rebuke on the undead alone,
//! Bramble on living ground, Gale's order of pushes and the zones it clears, Cloudburst's hour,
//! Sense the quick's heartbeats.

use super::caster_tests::{kobold_at, sp};
use super::spell_type_tests::{cell, start, status};
use crate::action::{Action, Event};
use crate::content::ZoneKind;
use crate::noise::SoundKind;
use crate::stats::{PerStat, Stats};
use crate::test_support::{run, said};
use crate::world::*;

/// A lit hall: the player at (2, 3), a kobold (1, 1) in a room walled off to the north (cells 1 to
/// 3, y 1), a meadow at x 15 to 18, y 3 to 5, and a shut door at the east end of the player's row.
const HALL: &str = "name = \"Hall\"\nambient = [255, 255, 255, 0]\nmap = '''\n\
    ########################\n#K..#..................#\n#####..................#\n\
    #.@............gggg....D\n#..............gggg....#\n#..............gggg....#\n\
    ########################\n'''\n\
    [legend]\n\"@\" = { terrain = \"floor\", spawn = \"player\" }\n\
    \"g\" = { terrain = \"grass\" }\n\
    \"D\" = { terrain = \"door_closed\" }\n\
    \"K\" = { terrain = \"floor\", creature = \"kobold\" }\n";

/// A walled-in cell, every cell within reach of a blink solid: the map is all wall but the player's.
const CLOSET: &str = "name = \"Closet\"\nambient = [255, 255, 255, 0]\nmap = '''\n\
    #############\n#############\n#############\n#############\n#############\n#############\n\
    ######@######\n#############\n#############\n#############\n#############\n#############\n\
    ############K\n#############\n'''\n\
    [legend]\n\"@\" = { terrain = \"floor\", spawn = \"player\" }\n\
    \"K\" = { terrain = \"floor\", creature = \"kobold\" }\n";

fn world(seed: u64, level: &str) -> World {
    let mut files = super::caster_tests::files();
    files.insert("levels/hall.toml", level);
    files.insert(
        "scenarios/hall.toml",
        "name = \"Hall\"\nstart_level = \"hall\"\n",
    );
    let mut w = start(Arc::new(Content::load(&files).expect("content")), seed);
    for spell in [
        "shatter",
        "thunderclap",
        "leech",
        "bramble",
        "gale",
        "blink",
        "sense_the_quick",
        "benison",
        "rebuke",
        "fear",
    ] {
        w.player_mut()
            .spells
            .insert(sp(spell), crate::skills::Trained::at(10));
    }
    w.edit_player().mana_base = 400;
    w.player_mut().mana = 400;
    w.player_mut().weapon_skills = Default::default();
    w
}

fn hall(seed: u64) -> World {
    world(seed, HALL)
}

fn see(w: &mut World) {
    *w.perception = crate::perception::Perception::compute(&w.state, &w.content, &mut w.lights);
}

/// A sturdy creature of `creature` at `at` that will take no turn while the test looks.
fn stander(w: &mut World, at: Pos, creature: &str) -> ActorId {
    let content = w.content.clone();
    let here = w.player_pos();
    let id = kobold_at(w, (at.x - here.x, at.y - here.y), 1000);
    let creature = w.content().creature_id(creature).expect("a creature");
    let actor = w.state.actors.get_mut(&id).expect("there");
    actor.edit(&content).creature = creature;
    actor.energy = -1_000_000;
    actor.hp = 1000;
    id
}

fn hp(w: &World, id: ActorId) -> i32 {
    w.state.actors[&id].hp
}

fn pos(w: &World, id: ActorId) -> Pos {
    w.state.actors[&id].pos
}

/// Everyone a cast's events say it struck at.
fn struck(events: &[Event]) -> Vec<ActorId> {
    (events.iter())
        .filter_map(|e| match e {
            Event::Attacked { target, .. } => Some(*target),
            _ => None,
        })
        .collect()
}

/// The hit points a Leech took and gave, its attack rigged to hit, from `before` hit points.
fn leeched(before: i32) -> (i32, i32) {
    let mut w = hall(1);
    let far = stander(&mut w, cell(6, 3), "kobold");
    w.player_mut().hp = before;
    see(&mut w);
    let label = format!("cast/strike/player/{}", w.state.actors.key(far));
    let hit = crate::test_support::Rolled::Hit;
    crate::test_support::rig_each(&mut w, &[(&label, &|rng| hit.rolls(rng))]);
    w.apply(&Action::Cast("leech".into(), Some(cell(6, 3))));
    let taken = 1000 - hp(&w, far);
    assert!(taken > 0, "it hit");
    (taken, w.state.player().hp - before)
}

#[test]
fn a_leech_gives_back_half_of_what_it_took() {
    let (taken, back) = leeched(1);
    assert_eq!(back, taken / 2);
}

#[test]
fn a_leech_gives_back_nothing_past_the_maximum() {
    let w = hall(0);
    let most = w.state.player().max_hp();
    let (_, back) = leeched(most - 1);
    assert_eq!(back, 1, "held at the maximum");
    let (_, back) = leeched(most);
    assert_eq!(back, 0);
}

#[test]
fn a_leech_on_the_undead_gives_nothing() {
    for seed in 0..12 {
        let mut w = hall(seed);
        let dead = stander(&mut w, cell(6, 3), "zombie");
        w.player_mut().hp = 1;
        see(&mut w);
        w.apply(&Action::Cast("leech".into(), Some(cell(6, 3))));
        assert_eq!(hp(&w, dead), 1000, "immune");
        assert_eq!(w.state.player().hp, 1);
    }
}

#[test]
fn a_leech_says_its_share_in_the_roll_words() {
    let w = hall(0);
    let def = w.content().spell(sp("leech"));
    let roll = w
        .state
        .player()
        .spell_roll_words(w.content(), def, super::spell_rung::CastBy::Own);
    let text = crate::test_support::english_of(w.content(), &roll.expect("a roll").text);
    assert!(text.contains("necrotic"), "{text}");
    assert!(text.ends_with("half of it yours"), "{text}");
}

/// The hall with a crowd of still kobolds on (3..=6, 4), the player at (2, 3): the world and the
/// crowd.
fn crowded() -> (World, Vec<ActorId>) {
    let mut w = hall(1);
    let crowd: Vec<ActorId> = (3..=6)
        .map(|x| stander(&mut w, cell(x, 4), "kobold"))
        .collect();
    see(&mut w);
    (w, crowd)
}

fn blink(w: &mut World) -> Pos {
    w.apply(&Action::Cast("blink".into(), None));
    w.player_pos()
}

#[test]
fn a_blink_lands_on_a_free_cell_within_reach() {
    let (mut w, crowd) = crowded();
    let here = w.player_pos();
    let to = blink(&mut w);
    assert_ne!(to, here);
    assert!(to.dist2(here) <= crate::fov::radius2(5), "{to:?}");
    assert!(w.state.current().is_walkable(w.content(), to));
    for id in crowd {
        assert_ne!(pos(&w, id), to, "never onto a creature");
    }
}

#[test]
fn where_a_blink_lands_is_the_draws() {
    // Another draw, another cell: the first seed under which it lands elsewhere.
    let (mut w, _) = crowded();
    let first = blink(&mut w.clone());
    crate::test_support::rig_trial(&mut w, blink, |_, to| to != first);
    assert_ne!(blink(&mut w), first);
}

#[test]
fn a_blink_out_of_being_held_or_pinned_ends_each() {
    // Webbed denies gestures, and Blink is one (the spell components design §4): refused there
    // (`component_tests.rs`); a scroll's blink still ends a web.
    for name in ["held", "pinned"] {
        let mut w = hall(3);
        let player = w.state.player;
        let id = status(&w, name);
        let mut events = Vec::new();
        w.afflict(player, id, 2, None, &mut events);
        assert!(w.state.player().effects.get(id).is_some(), "{name}");
        let (here, mana) = (w.player_pos(), w.state.player().mana);
        see(&mut w);
        let out = w.apply(&Action::Cast("blink".into(), None));
        assert_ne!(w.player_pos(), here, "{name} blocks a step, not a cast");
        assert!(w.state.player().mana < mana);
        assert!(w.state.player().effects.get(id).is_none(), "{name}");
        assert!(
            (out.events.iter())
                .any(|e| matches!(e, Event::Status { status, began: false, .. } if *status == id)),
            "{name}'s end is told"
        );
    }
}

#[test]
fn a_blink_with_nowhere_to_go_is_refused_for_nothing() {
    let mut w = world(1, CLOSET);
    let (here, mana) = (w.player_pos(), w.state.player().mana);
    see(&mut w);
    w.apply(&Action::Cast("blink".into(), None));
    assert_eq!(w.player_pos(), here);
    assert_eq!(w.state.player().mana, mana);
    assert!(said(&w).iter().any(|m| m == "There is nowhere to go."));
}

#[test]
fn a_thunderclap_needs_no_aim_and_strikes_and_stuns_all_in_it_the_caster_too() {
    let mut w = hall(2);
    let content = w.content.clone();
    let def = w.content().spell(sp("thunderclap")).clone();
    assert!(!def.aimed());
    assert_eq!(def.base_range(), None);
    assert_eq!(
        crate::ability::Ability::Spell(sp("thunderclap")).aim(w.content()),
        crate::ability::Aim::Nothing
    );
    let player = w.state.player;
    let east = stander(&mut w, cell(3, 3), "kobold");
    let south = stander(&mut w, cell(2, 4), "kobold");
    let far = stander(&mut w, cell(5, 3), "kobold");
    // Hardy enough to live through their own thunder.
    let me = w.player_mut();
    (me.edit(&content).hp_base, me.hp) = (1000, 1000);
    let before = w.state.player().hp;
    see(&mut w);
    let stunned = status(&w, "stunned");
    let out = w.apply(&Action::Cast("thunderclap".into(), None));
    let hit = struck(&out.events);
    for id in [player, east, south] {
        assert!(hit.contains(&id), "{id:?} in it");
    }
    assert!(!hit.contains(&far));
    assert!(w.state.player().hp < before, "the caster takes it");
    assert_eq!(w.player_pos(), cell(2, 3), "no away from the centre");
    assert!(
        (out.events.iter()).any(|e| matches!(e, Event::Status { actor, status, began: true } if *actor == player && *status == stunned)),
        "the caster reels"
    );
    for id in [east, south] {
        assert!(w.state.actors[&id].effects.get(stunned).is_some());
    }
    assert!(
        (w.state.actors[&far].heard.iter()).any(|h| h.kind == SoundKind::Thunder),
        "heard outside it"
    );
}

#[test]
fn a_benison_heals_the_caster_and_allies_in_it_and_no_one_else() {
    let mut w = hall(4);
    run(&mut w, "ally:wolf");
    let player = w.state.player;
    let ally = (w.state.actors.values())
        .find(|a| a.rare().ally.as_ref().is_some_and(|x| x.master == player))
        .map(|a| a.id)
        .expect("the wolf");
    let foe = stander(&mut w, cell(3, 4), "kobold");
    w.state.actors.get_mut(&foe).expect("there").hp = 1;
    let most = w.state.actors[&ally].max_hp();
    let wolf = w.state.actors.get_mut(&ally).expect("the wolf");
    wolf.hp = 1;
    wolf.pos = cell(3, 3);
    wolf.energy = -1_000_000;
    w.player_mut().hp = 1;
    see(&mut w);
    let ticks = w.state.time;
    w.apply(&Action::Cast("benison".into(), None));
    let back = w.state.player().hp - 1;
    assert!(back >= 2, "2d6 back");
    assert_eq!(hp(&w, ally), (1 + back).min(most), "one roll for them all");
    assert_eq!(hp(&w, foe), 1, "nothing for a foe");
    assert!(w.state.time > ticks);
}

#[test]
fn a_benison_is_refused_when_no_one_is_hurt_and_an_ally_out_of_reach_gets_nothing() {
    let mut w = hall(4);
    run(&mut w, "ally:wolf");
    let player = w.state.player;
    let ally = (w.state.actors.values())
        .find(|a| a.rare().ally.as_ref().is_some_and(|x| x.master == player))
        .map(|a| a.id)
        .expect("the wolf");
    let most = w.state.player().max_hp();
    w.player_mut().hp = most;
    let wolf = w.state.actors.get_mut(&ally).expect("the wolf");
    wolf.hp = 1;
    wolf.pos = cell(8, 5);
    let mana = w.state.player().mana;
    see(&mut w);
    w.apply(&Action::Cast("benison".into(), None));
    assert_eq!(w.state.player().mana, mana, "no one in reach is hurt");
    assert!(said(&w).iter().any(|m| m == "No one here is hurt."));
    assert_eq!(hp(&w, ally), 1);
}

#[test]
fn a_rebuke_burns_an_undead_ally_and_foe_and_the_living_not_at_all() {
    let mut w = hall(5);
    let foe = stander(&mut w, cell(9, 3), "zombie");
    run(&mut w, "ally:zombie");
    let player = w.state.player;
    let friend = (w.state.actors.values())
        .find(|a| a.rare().ally.as_ref().is_some_and(|x| x.master == player))
        .map(|a| a.id)
        .expect("the zombie");
    let ally = w.state.actors.get_mut(&friend).expect("there");
    ally.pos = cell(10, 3);
    ally.hp = 1000;
    ally.energy = -1_000_000;
    let living = stander(&mut w, cell(9, 4), "kobold");
    see(&mut w);
    let out = w.apply(&Action::Cast("rebuke".into(), Some(cell(9, 3))));
    let hit = struck(&out.events);
    assert!(hit.contains(&foe) && hit.contains(&friend), "{hit:?}");
    assert!(!hit.contains(&living), "not even an event");
    assert_eq!(hp(&w, living), 1000);
    assert!(hp(&w, foe) < 1000 && hp(&w, friend) < 1000);
    let frightened = status(&w, "frightened");
    assert!(w.state.actors[&foe].effects.get(frightened).is_some());
    assert!(w.state.actors[&living].effects.get(frightened).is_none());
    assert!(
        w.state.current().fires.contains_key(&cell(9, 3)),
        "fire's rule: a fire on its centre"
    );
}

#[test]
fn rebuke_takes_a_mindless_dead_whatever_its_will() {
    let mut w = hall(5);
    let bones = stander(&mut w, cell(9, 3), "skeleton");
    w.edit_actor(bones).expect("there").stats = Stats::new(PerStat::splat(40), PerStat::splat(40));
    see(&mut w);
    w.apply(&Action::Cast("rebuke".into(), Some(cell(9, 3))));
    let frightened = status(&w, "frightened");
    assert!(w.state.actors[&bones].effects.get(frightened).is_some());
}

/// Fear by the fear rule (#2633): the mindless pay it no heed, and a will of 40 (+15, and 2 at
/// least on the dice) always holds against its 17; a feeble one (-5) mostly breaks.
#[test]
fn a_fear_spell_passes_the_mindless_by_and_a_firm_will_holds() {
    let mut w = hall(7);
    let bones = stander(&mut w, cell(9, 3), "skeleton");
    let steady = stander(&mut w, cell(9, 4), "kobold");
    let set_will = |w: &mut World, score: u8| {
        w.edit_actor(steady).expect("there").stats =
            Stats::new(PerStat::splat(score), PerStat::splat(score));
    };
    set_will(&mut w, 40);
    see(&mut w);
    w.apply(&Action::Cast("fear".into(), Some(cell(9, 3))));
    let frightened = status(&w, "frightened");
    assert!(w.state.actors[&bones].effects.get(frightened).is_none());
    assert!(w.state.actors[&steady].effects.get(frightened).is_none());
    let lines = said(&w);
    assert!(
        lines.contains(&"The kobold's will holds.".to_string()),
        "{lines:?}"
    );
    // A feeble will (-5) breaks but on a natural 22 or better (1 in 24): of three casts one
    // takes it, whatever the dice (1 in 13,824 not).
    set_will(&mut w, 1);
    for _ in 0..3 {
        if w.state.actors[&steady].effects.get(frightened).is_some() {
            break;
        }
        w.player_mut().mana = 400;
        see(&mut w);
        w.apply(&Action::Cast("fear".into(), Some(cell(9, 3))));
    }
    assert!(w.state.actors[&steady].effects.get(frightened).is_some());
    assert!(w.state.actors[&bones].effects.get(frightened).is_none());
}

#[test]
fn a_bramble_takes_those_on_living_ground_and_spares_stone() {
    let mut w = hall(6);
    w.player_mut().pos = cell(10, 4);
    let on_grass = stander(&mut w, cell(15, 4), "kobold");
    let on_stone = stander(&mut w, cell(14, 4), "kobold");
    see(&mut w);
    let mana = w.state.player().mana;
    w.apply(&Action::Cast("bramble".into(), Some(cell(14, 4))));
    assert!(w.state.player().mana < mana, "it goes off");
    let webbed = status(&w, "webbed");
    assert!(w.state.actors[&on_grass].effects.get(webbed).is_some());
    assert!(w.state.actors[&on_stone].effects.get(webbed).is_none());
}

#[test]
fn a_gale_drives_the_nearest_first_so_no_one_is_pushed_into_another() {
    let mut w = hall(7);
    let near = stander(&mut w, cell(4, 3), "kobold");
    let next = stander(&mut w, cell(5, 3), "kobold");
    let lone = stander(&mut w, cell(7, 3), "kobold");
    let by_door = w.content().light_id("arrow_fire").expect("a light");
    w.lay_fire(cell(6, 3), by_door, 60);
    w.lay_fire(cell(3, 4), by_door, 60);
    see(&mut w);
    w.apply(&Action::Cast("gale".into(), Some(cell(8, 3))));
    assert_eq!(pos(&w, near), cell(4, 3), "the next one in its way");
    assert_eq!(pos(&w, next), cell(6, 3));
    assert_eq!(pos(&w, lone), cell(8, 3));
    for id in [near, next, lone] {
        assert_eq!(hp(&w, id), 1000, "no harm");
    }
    let fires = &w.state.current().fires;
    assert!(!fires.contains_key(&cell(6, 3)), "blown out");
    assert!(fires.contains_key(&cell(3, 4)), "off the line");
}

#[test]
fn a_gale_leaves_the_held_where_they_are_and_a_shut_door_shut() {
    let mut w = hall(7);
    let held = stander(&mut w, cell(4, 3), "kobold");
    let webbed = status(&w, "webbed");
    let mut events = Vec::new();
    w.afflict(held, webbed, 3, None, &mut events);
    let at_door = stander(&mut w, cell(8, 3), "kobold");
    w.state.actors.get_mut(&at_door).expect("there").pos = cell(21, 3);
    w.player_mut().pos = cell(16, 3);
    w.state.actors.get_mut(&held).expect("there").pos = cell(18, 3);
    see(&mut w);
    let door = w.state.current().terrain.get(cell(23, 3)).copied();
    w.apply(&Action::Cast("gale".into(), Some(cell(22, 3))));
    assert_eq!(pos(&w, held), cell(18, 3));
    assert_eq!(pos(&w, at_door), cell(22, 3));
    assert_eq!(w.state.current().terrain.get(cell(23, 3)).copied(), door);
    // At the door it can go no farther.
    see(&mut w);
    w.player_mut().mana = 100;
    w.apply(&Action::Cast("gale".into(), Some(cell(22, 3))));
    assert_eq!(pos(&w, at_door), cell(22, 3));
}

#[test]
fn a_gale_tears_clouds_fire_and_darkness_off_its_line_and_leaves_slick_ground() {
    let mut w = hall(7);
    run(
        &mut w,
        "zone:fouled@5,4,1 zone:dark@3,3,0 zone:fire@8,4,0 zone:fire@8,3,0 zone:slick@7,3,0",
    );
    let kind = |w: &World, x, y| {
        (w.state.current())
            .zone_at(cell(x, y), w.state.time)
            .map(|z| z.kind())
    };
    assert_eq!(kind(&w, 5, 3), Some(ZoneKind::Fouled));
    see(&mut w);
    w.apply(&Action::Cast("gale".into(), Some(cell(8, 3))));
    for x in [3, 4, 5, 6, 8] {
        assert_eq!(kind(&w, x, 3), None, "({x}, 3) is torn clear");
    }
    assert_eq!(kind(&w, 7, 3), Some(ZoneKind::Slick), "slick ground stays");
    assert_eq!(kind(&w, 5, 4), Some(ZoneKind::Fouled), "off the line");
    assert_eq!(kind(&w, 8, 4), Some(ZoneKind::Fire), "off the line");
}

#[test]
fn a_cloudburst_needs_the_open_sky_rains_for_an_hour_and_puts_out_what_burns() {
    let mut w = hall(8);
    w.player_mut()
        .spells
        .insert(sp("cloudburst"), crate::skills::Trained::at(10));
    let mana = w.state.player().mana;
    see(&mut w);
    w.apply(&Action::Cast("cloudburst".into(), None));
    assert_eq!(w.state.player().mana, mana, "a hall has no sky");
    assert!(w.state.weather_override.is_none());

    let content = Arc::new(super::caster_tests::quiet());
    let spec: crate::character::CharacterSpec = "human,female,wizard".parse().expect("a character");
    let spec = spec.with_talents(vec!["keen_ears".into(), "lean".into(), "pious".into()]);
    let mut w = World::start_run(content, "courtyard", Some(9), Some(&spec), None, true)
        .expect("the courtyard");
    w.edit_player().stats = Stats::new(PerStat::splat(14), PerStat::splat(40));
    w.player_mut()
        .spells
        .insert(sp("cloudburst"), crate::skills::Trained::at(10));
    w.edit_player().mana_base = 400;
    w.player_mut().mana = 400;
    // Its herbs (`material.rs`).
    run(&mut w, "wish:glowcap:5");
    let player = w.state.player;
    let burning = status(&w, "burning");
    let mut events = Vec::new();
    w.afflict(player, burning, 1, None, &mut events);
    let light = w.content().light_id("arrow_fire").expect("a light");
    let here = w.player_pos();
    let beside = crate::geom::Dir::ALL
        .into_iter()
        .map(|d| here.step(d))
        .find(|&p| w.state.current().is_walkable(w.content(), p))
        .expect("somewhere to lay it");
    w.lay_fire(beside, light, 600);
    assert!(w.state.current().fires.contains_key(&beside));
    let began = w.state.time;
    see(&mut w);
    w.apply(&Action::Cast("cloudburst".into(), None));
    let over = w.state.weather_override.as_ref().expect("the rain");
    assert_eq!(over.weather, crate::weather::Weather::Rain);
    assert_eq!(over.since, began);
    assert_eq!(over.until, began + crate::time::Duration::hours(1));
    assert!(!w.state.current().fires.contains_key(&beside));
    assert!(w.state.player().effects.get(burning).is_none());
}

/// The heartbeats the player perceives now.
fn beats(w: &World) -> Vec<Pos> {
    (w.perception().sounds().iter())
        .filter(|s| s.kind == SoundKind::Heartbeat)
        .map(|s| s.pos)
        .collect()
}

/// The hall with its walled-up kobold held still, Sense the quick cast: the world and the kobold.
fn sensing() -> (World, ActorId) {
    let mut w = hall(10);
    let walled = (w.state.actors.values())
        .find(|a| a.pos == cell(1, 1))
        .map(|a| a.id)
        .expect("the walled-up kobold");
    w.state.actors.get_mut(&walled).expect("there").energy = -1_000_000;
    assert_eq!(beats(&w), Vec::<Pos>::new());
    see(&mut w);
    w.apply(&Action::Cast("sense_the_quick".into(), None));
    (w, walled)
}

/// The player sensing the quick again, a turn waited.
fn sense_again(w: &mut World) {
    w.edit_player().effects = Default::default();
    let quick = status(w, "quick_sensed");
    let (mut events, player) = (Vec::new(), w.state.player);
    w.afflict(player, quick, 1, None, &mut events);
    run(w, "wait");
}

#[test]
fn a_heartbeat_is_felt_near_the_creature_in_its_room() {
    let (w, _) = sensing();
    let felt = beats(&w);
    assert_eq!(felt.len(), 1, "{felt:?}");
    assert!(felt[0].chebyshev(cell(1, 1)) <= 2, "{felt:?}");
    assert!(
        felt[0].y == 1,
        "only in its room, where the player does not see"
    );
}

#[test]
fn a_heartbeat_is_heard_and_told() {
    let (w, _) = sensing();
    assert!(w.state.player().heard.iter().all(|h| h.loudness > 0));
    assert!((said(&w).iter()).any(|m| m.contains("a heartbeat")));
}

#[test]
fn a_heartbeat_comes_at_a_rough_place_by_the_draw() {
    // Not the exact place every time: the first seed under which the next beat lies elsewhere.
    let (mut w, _) = sensing();
    let first = beats(&w);
    crate::test_support::rig_trial(
        &mut w,
        |w| {
            sense_again(w);
            beats(w)
        },
        |_, felt| felt.len() == 1 && felt != first,
    );
    sense_again(&mut w);
    assert_ne!(beats(&w), first);
}

#[test]
fn the_undead_give_no_heartbeat() {
    let (mut w, walled) = sensing();
    let undead = w.content().creature_id("zombie").expect("zombies");
    w.edit_actor(walled).expect("there").creature = undead;
    run(&mut w, "wait");
    assert_eq!(beats(&w), Vec::<Pos>::new());
}

#[test]
fn a_heartbeat_is_not_felt_past_its_reach_or_where_the_player_sees() {
    let mut w = hall(10);
    let walled = (w.state.actors.values())
        .find(|a| a.pos == cell(1, 1))
        .map(|a| a.id)
        .expect("the walled-up kobold");
    w.state.actors.get_mut(&walled).expect("there").energy = -1_000_000;
    w.player_mut().pos = cell(14, 3);
    stander(&mut w, cell(16, 3), "kobold");
    see(&mut w);
    w.apply(&Action::Cast("sense_the_quick".into(), None));
    assert_eq!(beats(&w), Vec::<Pos>::new());
}

#[test]
fn a_shatter_breaks_a_wall_and_a_door_where_it_lands() {
    let mut w = hall(11);
    w.player_mut().pos = cell(20, 3);
    see(&mut w);
    let out = w.apply(&Action::Cast("shatter".into(), Some(cell(22, 3))));
    assert!(
        (out.events.iter())
            .any(|e| matches!(e, Event::DoorBroken { pos, .. } if *pos == cell(23, 3))),
        "force's rule breaks the shut door in it"
    );
}

/// Phantasm (the bard design §4.2) is Fear's fright on a ray, the first hex ray with one: a
/// minded foe whose Willpower check against its difficulty fails, rigged one short of its edge,
/// is frightened, and so runs.
#[test]
fn phantasm_sends_a_minded_foe_running() {
    let mut w = hall(12);
    w.player_mut()
        .spells
        .insert(sp("phantasm"), crate::skills::Trained::at(10));
    let foe = stander(&mut w, cell(6, 3), "kobold");
    assert!(w.has_mind(foe));
    let def = w.content().spell(sp("phantasm"));
    let difficulty = def.effect.difficulty.expect("a fear's difficulty");
    let modifier =
        (w.state.actors[&foe]).check_modifier(w.content(), crate::stats::Stat::Willpower);
    let label = format!("fear/spell/{}", w.state.actors.key(foe));
    crate::test_support::rig_check(&mut w, &label, modifier, difficulty, false);
    see(&mut w);
    w.apply(&Action::Cast("phantasm".into(), Some(cell(6, 3))));
    let frightened = status(&w, "frightened");
    assert!(w.state.actors[&foe].effects.get(frightened).is_some());
}
