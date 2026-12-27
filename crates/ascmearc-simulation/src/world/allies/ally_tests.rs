//! Allies (`ally.rs`): the side, the mind, the three orders, following across
//! levels and the retinue, the clock, experience, Beast-bond, saves, and replays.

use crate::action::Command;
use crate::content::Stance;
use crate::noise::SoundKind;
use crate::test_support::{
    Scene, attacks, builtin, creature_at, draws, events, first_of, last as last_said, plain_marks,
    replays_and_saves, run, said, scene, take,
};
use crate::world::*;

const FACTIONS: &str = r##"
[[faction]]
id = "al_kobolds"
name = "kobolds"
hostile = ["player"]

[[faction]]
id = "al_wildlife"
name = "wildlife"
animal = true
"##;

/// A wolf that hits hard and surely, a kobold of one hit point, and a deer nobody fights.
const CREATURES: &str = r##"
[[creature]]
id = "al_kobold"
name = "kobold"
glyph = "k"
fg = "#c08040"
weight = 30000
faction = "al_kobolds"
stats = { strength = 3, dexterity = 3, toughness = 3 }
ears = -2
base_hp = 1
level = 2
xp = 20
attack = { damage = "1d2", name = "claw", verb = "claws" }

[[creature]]
id = "al_wolf"
name = "wolf"
plural = "wolves"
glyph = "d"
fg = "#a0a0a0"
weight = 40000
faction = "al_wildlife"
stats = { strength = 30, dexterity = 30 }
base_hp = 16
level = 4
xp = 30
speed = 1000
attack = { damage = "1d6", name = "bite", verb = "bites" }

[[creature]]
id = "al_deer"
name = "deer"
plural = "deer"
glyph = "q"
fg = "#c0a060"
weight = 60000
faction = "al_wildlife"
base_hp = 10
level = 1
xp = 15
"##;

/// A lit hall: the player at the west end, stairs down at its east end.
const HALL: &str = "
####################
#@.................#
#..................#
#..................#
#.................>#
####################";

/// The hall with a kobold and a deer a few cells east of the player.
const FOES: &str = "
####################
#@.....k...........#
#..................#
#......q...........#
#.................>#
####################";

/// The hall with a kobold three cells from the player, within a shout's reach: it hears.
const LISTENER: &str = "
####################
#@..k..............#
#..................#
#..................#
#.................>#
####################";

const ALLIES: &str = include_str!("../../../../../assets/data/allies.toml");

/// The hall on `map`, its stairs down to a lit floor below; `k` and `q` are `kobold` and
/// `deer`.
fn hall(map: &str, kobold: &str, deer: &str) -> Scene {
    let below = scene("##########\n#<.......#\n#........#\n#........#\n##########");
    (scene(map))
        .legend('k', &format!("creature = \"{kobold}\""))
        .legend('q', &format!("creature = \"{deer}\""))
        .legend('>', "terrain = \"stairs_down\", to = \"al_below\"")
        .also(
            "al_below",
            below.legend('<', "terrain = \"stairs_up\", to = \"scene\""),
        )
}

/// The hall on `map` with the fixtures above, under `allies.toml` `allies`; the
/// player strong and sure, with a hundred hit points.
fn world_of(map: &str, allies: &str) -> World {
    scene_of(map, allies).world()
}

fn scene_of(map: &str, allies: &str) -> Scene {
    (hall(map, "al_kobold", "al_deer").without_hunger())
        .without_noticing()
        .without_hearing_checks()
        .start("hp = 100")
        .start("stats = { strength = 30, dexterity = 30 }")
        .file("data/factions/zz_al.toml", FACTIONS)
        .file("data/creatures/zz_al.toml", CREATURES)
        .file("data/allies.toml", allies)
}

fn world() -> World {
    world_of(HALL, ALLIES)
}

fn allies(w: &World) -> Vec<&Actor> {
    (w.state.actors.values())
        .filter(|a| a.master() == Some(w.state.player))
        .collect()
}

/// The first ally of the player.
fn the_ally(w: &World) -> ActorId {
    allies(w).first().expect("an ally").id
}

/// `victim` dies by `by`'s hand now (`World::dies`, the one way a kill is paid).
fn killed_by(w: &mut World, victim: ActorId, by: ActorId) {
    let now = w.time();
    w.dies(victim, Some(by), None, now, &mut Vec::new());
    assert!(!w.state.actors.contains_key(&victim));
}

#[test]
fn the_dev_action_makes_followers_on_the_players_side() {
    let mut w = world();
    let (turn, time) = (w.turn(), w.time());
    run(&mut w, "ally:al_wolf:2");
    let pack = allies(&w);
    assert_eq!(pack.len(), 2);
    let player = w.state.player;
    let me = w.state.player().pos;
    for a in &pack {
        let ally = a.rare().ally.as_ref().expect("an ally");
        assert_eq!(ally.master, player);
        assert_eq!(ally.order, Order::Follow);
        assert_eq!(ally.source, AllySource::Summoned { spell: None });
        assert!(!ally.retinue && ally.until.is_none());
        assert_eq!(
            a.faction(w.content()),
            w.state.player().faction(w.content())
        );
        assert!(a.pos.chebyshev(me) <= 2, "{:?} beside {me:?}", a.pos);
        assert!(a.inventory.is_empty(), "a beast carries nothing");
        // Its side is its master's: nobody is hostile to it, and it to nobody (the spawn cap,
        // the quick leave, and coarse turns all read this).
        assert_eq!(w.stance(player, a.id), Stance::Neutral);
    }
    assert_eq!((w.turn(), w.time()), (turn, time), "no time");
    assert_eq!(last_said(&w), "Two wolves come to your side.");
    let header = crate::dump::ascii(&w, &[]);
    assert!(header.contains(" allies 2 "), "{header}");
}

#[test]
fn the_dev_action_is_refused_where_it_cannot_make_one() {
    let mut w = world();
    run(&mut w, "ally:dragon");
    assert_eq!(last_said(&w), "There is no creature `dragon`.");
    run(&mut w, "ally:player");
    assert_eq!(last_said(&w), "There is no creature `player`.");
    // The cap: eight at most on one level (from the middle of the room, where there is room).
    run(&mut w, "move:E*8 move:S*2 ally:al_wolf:8 ally:al_wolf");
    assert_eq!(allies(&w).len(), 8);
    assert_eq!(last_said(&w), "You cannot lead more than this.");
}

#[test]
fn an_ally_follows_within_heel_of_its_master() {
    let mut w = world();
    run(&mut w, "ally:al_wolf move:E*12");
    let me = w.state.player().pos;
    let wolf = allies(&w)[0];
    assert!(
        wolf.pos.chebyshev(me) <= 2,
        "{:?} heels at {me:?}",
        wolf.pos
    );
    // Waiting beside its master, it stays put.
    let was = wolf.pos;
    run(&mut w, "wait*3");
    assert_eq!(allies(&w)[0].pos, was);
}

/// The hall with the kobold and the deer, a wolf of the player's put between the two.
fn wolf_between() -> (World, ActorId, ActorId, ActorId) {
    let mut w = world_of(FOES, ALLIES);
    run(&mut w, "ally:al_wolf");
    let (kobold, deer, wolf) = (
        first_of(&w, "al_kobold"),
        first_of(&w, "al_deer"),
        the_ally(&w),
    );
    w.state.actors.get_mut(&wolf).expect("there").pos = Pos::new(7, 2);
    (w, wolf, kobold, deer)
}

#[test]
fn an_ally_attacks_what_its_master_is_hostile_to() {
    let (mut w, wolf, kobold, _) = wolf_between();
    let events = events(&mut w, "wait");
    assert!(!attacks(&events, wolf, kobold).is_empty(), "{:?}", said(&w));
}

#[test]
fn an_ally_spares_what_its_master_is_not_hostile_to() {
    let (mut w, wolf, kobold, deer) = wolf_between();
    // Nothing else to fight: it would be the deer or no one.
    w.state.actors.remove(&kobold);
    let events = events(&mut w, "wait");
    assert_eq!(attacks(&events, wolf, deer), []);
}

#[test]
fn a_following_ally_past_its_leash_breaks_off_and_heels() {
    // The leash is 8 cells; the foe stands beside the wolf either way.
    for (wolf_x, fights) in [(9, true), (10, false)] {
        let (mut w, wolf, kobold, _) = wolf_between();
        for (id, x) in [(wolf, wolf_x), (kobold, wolf_x + 1)] {
            w.state.actors.get_mut(&id).expect("there").pos = Pos::new(x, 1);
        }
        let events = events(&mut w, "wait");
        assert_eq!(!attacks(&events, wolf, kobold).is_empty(), fights);
        assert_eq!(w.state.actors[&wolf].pos.x < wolf_x, !fights);
    }
}

/// Drawn off by its leash an ally still paces its area spells; with nobody left it forgets.
#[test]
fn an_ally_on_its_leash_is_still_in_the_fight() {
    let (mut w, wolf, kobold, _) = wolf_between();
    let until = w.time() + crate::time::Duration::seconds(600);
    let ally = w.state.actors.get_mut(&wolf).expect("there");
    ally.pos = Pos::new(10, 1);
    ally.mind.no_area_until = Some(until);
    w.state.actors.get_mut(&kobold).expect("there").pos = Pos::new(11, 1);
    run(&mut w, "wait");
    assert_eq!(w.state.actors[&wolf].mind.no_area_until, Some(until));
    w.state.actors.remove(&kobold);
    run(&mut w, "wait*3");
    assert_eq!(w.state.actors[&wolf].mind.no_area_until, None);
}

#[test]
fn an_allys_kill_pays_its_share_and_tallies_in_full() {
    let quarter = ALLIES.replace("ally_percent = 50 ", "ally_percent = 25 ");
    assert_ne!(quarter, ALLIES);
    let paid = |by_ally: bool, talent: Option<&str>| {
        let mut w = world_of(FOES, &quarter);
        run(&mut w, "ally:al_wolf");
        talent.into_iter().for_each(|id| take(&mut w, id));
        let by = if by_ally {
            the_ally(&w)
        } else {
            w.state.player
        };
        let kobold = first_of(&w, "al_kobold");
        killed_by(&mut w, kobold, by);
        assert_eq!(w.state.quests.killed("al_kobold"), 1);
        w.state.experience
    };
    let own = paid(false, None);
    assert!(own >= 4, "{own}");
    assert_eq!(paid(true, None), own / 4);
    assert_eq!(paid(true, Some("wild_kinship")), own, "the full share");
}

#[test]
fn orders_take_no_time_make_a_voice_and_are_refused_without_allies() {
    let mut w = world_of(LISTENER, ALLIES);
    run(&mut w, "order:follow");
    assert_eq!(last_said(&w), "You have no one to call.");
    let kobold = first_of(&w, "al_kobold");
    assert!(w.state.actors[&kobold].heard.is_empty(), "no noise");
    run(&mut w, "ally:al_wolf:2");
    let (turn, time) = (w.turn(), w.time());
    run(&mut w, "order:stay");
    assert_eq!((w.turn(), w.time()), (turn, time), "an order takes no time");
    assert_eq!(last_said(&w), "Your wolves hold.");
    let me = w.state.player().pos;
    for a in allies(&w) {
        assert_eq!(
            a.rare().ally.as_ref().unwrap().order,
            Order::Stay { at: a.pos }
        );
    }
    let heard = &w.state.actors[&kobold].heard;
    assert!(
        heard
            .iter()
            .any(|h| h.kind == SoundKind::Voice && h.source == me),
        "the kobold hears the shout where the player stands: {heard:?}"
    );
    run(&mut w, "order:hunt:10,3");
    assert_eq!(last_said(&w), "You set your wolves on that spot.");
    for a in allies(&w) {
        assert_eq!(
            a.rare().ally.as_ref().unwrap().order,
            Order::Hunt {
                at: Pos::new(10, 3)
            }
        );
    }
    run(&mut w, "order:follow");
    assert_eq!(last_said(&w), "Your wolves come to heel.");
    assert!(
        allies(&w)
            .iter()
            .all(|a| a.rare().ally.as_ref().unwrap().order == Order::Follow)
    );
    // Set on wants a place the player sees.
    run(&mut w, "order:hunt:-5,-5");
    assert_eq!(last_said(&w), "You can set them on only a place you see.");
}

#[test]
fn a_holding_ally_holds_its_post() {
    let mut w = world();
    run(&mut w, "ally:al_wolf order:stay");
    let post = allies(&w)[0].pos;
    run(&mut w, "goto:9,1 wait*3");
    assert_eq!(allies(&w)[0].pos, post, "it holds its post");
}

/// A wolf set on the hall's far corner, twenty waits on.
fn set_on_the_far_corner() -> World {
    let mut w = world();
    run(&mut w, "ally:al_wolf order:hunt:17,4 wait*20");
    w
}

#[test]
fn a_set_on_ally_arrived_heels_and_looks_back() {
    let w = set_on_the_far_corner();
    let wolf = allies(&w)[0];
    assert_eq!(
        wolf.rare().ally.as_ref().unwrap().order,
        Order::Follow,
        "arrived, it heels"
    );
    assert!(
        said(&w).iter().any(|m| m == "Your wolf looks back at you."),
        "{:?}",
        said(&w)
    );
}

#[test]
fn a_set_on_ally_comes_back_to_heel() {
    let mut w = set_on_the_far_corner();
    let me = w.state.player().pos;
    run(&mut w, "wait*20");
    assert!(allies(&w)[0].pos.chebyshev(me) <= 2);
}

#[test]
fn a_set_on_ally_is_told_on_whom() {
    let mut w = world_of(FOES, ALLIES);
    let kobold = w.state.actors[&first_of(&w, "al_kobold")].pos;
    run(&mut w, "ally:al_wolf");
    w.apply(&Action::Order(Command::SetOn(kobold)));
    assert_eq!(last_said(&w), "You set your wolf on the kobold.");
}

#[test]
fn a_set_on_ally_fights_what_is_near_the_cell_it_was_sent_to() {
    // The going there is the subject; the fight is its first blow, landed or not.
    let mut w = world_of(FOES, ALLIES);
    let kobold = first_of(&w, "al_kobold");
    let at = w.state.actors[&kobold].pos;
    run(&mut w, "ally:al_wolf");
    let wolf = the_ally(&w);
    w.apply(&Action::Order(Command::SetOn(at)));
    let events = events(&mut w, "wait*12");
    assert!(!attacks(&events, wolf, kobold).is_empty(), "{:?}", said(&w));
}

/// The hall with a wolf holding at the west end and another beside the stairs, the player put
/// on the stairs and gone down: the world and the holder.
fn gone_down_with_one() -> (World, ActorId) {
    let mut w = world();
    run(&mut w, "ally:al_wolf order:stay ally:al_wolf goto:18,4");
    let held = (allies(&w).iter())
        .find(|a| matches!(a.rare().ally.as_ref().unwrap().order, Order::Stay { .. }))
        .map(|a| a.id)
        .expect("the holder");
    let follower = (allies(&w).iter())
        .find(|a| a.id != held)
        .map(|a| a.id)
        .expect("the follower");
    w.state.actors.get_mut(&follower).expect("there").pos = Pos::new(17, 4);
    run(&mut w, "descend");
    assert_eq!(w.state.current_level, "al_below");
    (w, held)
}

#[test]
fn an_ally_beside_the_player_comes_along() {
    let (w, _) = gone_down_with_one();
    let came: Vec<&Actor> = allies(&w)
        .into_iter()
        .filter(|a| a.level == "al_below")
        .collect();
    assert_eq!(came.len(), 1);
    let me = w.state.player().pos;
    assert!(came[0].pos.chebyshev(me) <= 1, "placed beside the arrival");
    assert_eq!(came[0].rare().ally.as_ref().unwrap().order, Order::Follow);
    assert!(said(&w).iter().any(|m| m == "Your wolf comes with you."));
}

#[test]
fn a_holding_ally_is_left_behind_and_said_to_be() {
    let (w, held) = gone_down_with_one();
    assert_eq!(w.state.actors[&held].level, "scene", "the holder stays");
    assert!(
        said(&w).iter().any(|m| m == "Your wolf is left behind."),
        "the holder was in view: {:?}",
        said(&w)
    );
}

#[test]
fn back_up_the_follower_comes_again_and_the_holder_is_where_it_was() {
    let (mut w, held) = gone_down_with_one();
    let post = w.state.actors[&held].pos;
    run(&mut w, "ascend");
    assert_eq!(w.state.current_level, "scene");
    assert!(allies(&w).iter().all(|a| a.level == "scene"));
    assert_eq!(w.state.actors[&held].pos, post, "frozen meanwhile");
}

#[test]
fn a_summons_time_is_set_by_the_clock() {
    let mut w = world();
    run(&mut w, "ally:al_wolf:1:1m");
    let until = allies(&w)[0]
        .rare()
        .ally
        .as_ref()
        .unwrap()
        .until
        .expect("timed");
    assert_eq!(until, w.time() + Duration::minutes(1));
}

#[test]
fn a_summons_stays_until_its_time() {
    // The waiting is the subject.
    let mut w = world();
    run(&mut w, "ally:al_wolf:1:1m wait*5");
    assert_eq!(allies(&w).len(), 1, "half a minute in, it is still here");
}

#[test]
fn a_summons_fades_away_at_its_time_and_leaves_nothing() {
    let mut w = world();
    run(&mut w, "ally:al_wolf:1:1m wait*15");
    assert!(allies(&w).is_empty(), "a minute in, it is gone");
    assert_eq!(last_said(&w), "The wolf fades away.");
    assert!(w.state.current().objects_at(Pos::new(2, 1)).is_empty());
}

#[test]
fn a_summons_left_behind_keeps_its_time_and_goes_silently() {
    let mut w = world();
    run(&mut w, "ally:al_wolf:1:5m order:stay goto:18,4 descend");
    assert_eq!(allies(&w).len(), 1, "still there, frozen");
    run(&mut w, "wait*60 ascend");
    assert!(allies(&w).is_empty());
    assert!(!said(&w).iter().any(|m| m.contains("fades away")));
}

#[test]
fn allies_never_disturb_a_rest() {
    let mut w = world();
    run(&mut w, "ally:al_wolf:2");
    let time = w.time();
    w.rest_until(
        w.time() + crate::time::Duration::minutes(10),
        &mut Vec::new(),
    );
    assert_eq!(w.time(), time + Duration::minutes(10), "{:?}", said(&w));
}

#[test]
fn beast_bond_is_read_through_the_master_with_the_shipped_talent() {
    let content = builtin();
    let mut w = World::new(content.clone(), "glow", None).expect("world");
    run(&mut w, "ally:rat");
    let rat = allies(&w)[0].id;
    let plain = w.protection_of(rat).base;
    let profile = w.state.actors[&rat].melee(&content);
    assert_eq!(w.ally_blow(rat, profile.clone()).to_hit, profile.to_hit);
    let player = w.state.player;
    w.player_takes("beast_bond", None);
    assert_eq!(w.protection_of(rat).base, plain + 1);
    assert_eq!(w.ally_blow(rat, profile.clone()).to_hit, profile.to_hit + 1);
    // Nobody else's blows or hide change.
    let player_profile = w.state.player().melee(&content);
    assert_eq!(w.ally_blow(player, player_profile.clone()), player_profile);
}

/// A human druid (her marks counted once) in the showcase with a rat of hers.
fn druid_with_a_rat() -> World {
    let content = builtin();
    let spec: crate::character::CharacterSpec = "human,druid".parse().expect("a druid");
    let mut w =
        World::start_run(content, "showcase", Some(3), Some(&spec), None, false).expect("world");
    plain_marks(&mut w);
    run(&mut w, "ally:rat");
    w
}

fn handle_marks(w: &World) -> u8 {
    let skill = w.content().skill_id("handle_animal").expect("the skill");
    w.state.player().skills.get(skill).expect("trained").marks
}

#[test]
fn an_order_marks_handle_animal() {
    let mut w = druid_with_a_rat();
    assert_eq!(handle_marks(&w), 0);
    run(&mut w, "order:follow");
    assert_eq!(handle_marks(&w), 2);
}

#[test]
fn an_allys_kill_marks_handle_animal() {
    let mut w = druid_with_a_rat();
    let rat = the_ally(&w);
    let victim = (w.state.actors.values())
        .find(|a| a.id != w.state.player && a.id != rat && a.level == w.state.current_level)
        .map(|a| a.id)
        .expect("someone to kill");
    killed_by(&mut w, victim, rat);
    assert_eq!(handle_marks(&w), 2);
}

/// A human commoner (no companion in the retinue, `companion_tests.rs`) on the overworld with
/// the allies `allies` makes.
fn on_the_road_with(allies: &str) -> World {
    let content = builtin();
    let spec = crate::character::CharacterSpec {
        race: "human".into(),
        class: "commoner".into(),
        talents: Vec::new(),
    };
    let mut w = World::with_character(content, "world", None, Some(&spec)).expect("world");
    assert_eq!(w.state.current_level, "overworld");
    run(&mut w, allies);
    w
}

/// The Hall's cell on the overworld.
fn the_hall(w: &World) -> Pos {
    (w.state.current().stairs())
        .find(|s| s.to.as_deref() == Some("hub"))
        .expect("the Hall")
        .pos
}

/// Two rats of the retinue, the player put on the Hall's cell and gone in.
fn into_the_hall() -> World {
    let mut w = on_the_road_with("ally:rat:2");
    let hall = the_hall(&w);
    run(&mut w, &format!("goto:{},{} descend", hall.x, hall.y));
    assert_eq!(w.state.current_level, "hub");
    w
}

#[test]
fn allies_on_the_overworld_join_the_retinue_on_the_players_cell() {
    let w = on_the_road_with("ally:rat:2 ally:rat:1:1m");
    let pack = allies(&w);
    assert_eq!(pack.len(), 3);
    assert!(
        pack.iter()
            .all(|a| a.in_retinue() && a.level == "overworld")
    );
    let me = w.state.player().pos;
    assert!(pack.iter().all(|a| a.pos == me));
}

#[test]
fn the_retinue_is_never_drawn_and_never_in_the_way() {
    let w = on_the_road_with("ally:rat:2 ally:rat:1:1m");
    let me = w.state.player().pos;
    assert!(
        (w.perception().actors().iter()).all(|a| a.id == w.state.player),
        "the view shows none of them"
    );
    assert_eq!(w.perception().allies_with(), 3);
    assert!(
        w.state
            .actor_at("overworld", me)
            .is_some_and(|a| a.id == w.state.player)
    );
    let header = crate::dump::ascii(&w, &[]);
    assert!(header.contains(" allies 3 "), "{header}");
}

#[test]
fn the_retinue_steps_out_beside_the_player_at_the_next_level() {
    let w = into_the_hall();
    let pack = allies(&w);
    assert_eq!(pack.len(), 2);
    let me = w.state.player().pos;
    for a in &pack {
        assert!(!a.in_retinue() && a.level == "hub");
        assert!(a.pos.chebyshev(me) <= 2, "{:?} about {me:?}", a.pos);
    }
    assert!(
        said(&w)
            .iter()
            .any(|m| m == "Your giant rats follow you in.")
    );
}

#[test]
fn a_timed_ally_whose_time_the_road_spends_does_not_step_out() {
    let mut w = on_the_road_with("ally:rat:2 ally:rat:1:1m");
    // As three steps on the road leave it: its time is over, the player at the Hall.
    let (hall, now) = (the_hall(&w), w.time());
    let timed = (allies(&w).into_iter()).find(|a| a.rare().ally.as_ref().unwrap().until.is_some());
    let timed = timed.expect("the timed one").id;
    w.edit_actor(timed).unwrap().ally().unwrap().until = Some(now);
    run(&mut w, &format!("goto:{},{} descend", hall.x, hall.y));
    assert_eq!(w.state.current_level, "hub");
    assert_eq!(allies(&w).len(), 2, "the timed one did not step out");
}

#[test]
fn back_out_the_allies_join_the_retinue_again() {
    let mut w = into_the_hall();
    run(&mut w, "ascend");
    assert_eq!(w.state.current_level, "overworld");
    let pack = allies(&w);
    assert_eq!(pack.len(), 2);
    assert!(pack.iter().all(|a| a.in_retinue()));
    assert!(
        said(&w)
            .iter()
            .any(|m| m == "Your giant rats come with you.")
    );
}

/// The hall with a timed wolf and another, both told to hold.
fn two_holding() -> World {
    let mut w = world();
    run(&mut w, "ally:al_wolf:1:30m ally:al_wolf order:stay");
    w
}

/// The Allies group's rows in the abilities menu.
fn order_rows(w: &World) -> Vec<crate::ability::OwnAbility> {
    (w.perception().abilities().into_iter())
        .filter(|a| a.ability.source() == crate::ability::Source::Ally)
        .collect()
}

#[test]
fn the_actors_dump_tells_the_allies() {
    let w = two_holding();
    let layers = crate::dump::parse_layers("actors").expect("layers");
    let text = crate::dump::ascii(&w, &layers);
    assert!(
        text.contains("ally of #0 (summoned, 30 min; stay at ("),
        "{text}"
    );
    assert!(text.contains("ally of #0 (summoned; stay at ("), "{text}");
}

#[test]
fn the_json_dump_tells_the_allies() {
    let w = two_holding();
    let json = crate::dump::json(&w, &[], false);
    let listed = json["allies"].as_array().expect("allies");
    assert_eq!(listed.len(), 2);
    assert_eq!(listed[0]["creature"], "al_wolf");
    assert_eq!(listed[0]["order"], "stay");
    assert_eq!(listed[0]["lasts"], 30);
    assert_eq!(listed[0]["here"], true);
    assert_eq!(listed[1]["lasts"], serde_json::Value::Null);
    let actors = json["seen_actors"].as_array().expect("actors");
    assert!(
        actors.iter().filter(|a| a["ally"] == true).count() == 2,
        "{actors:?}"
    );
}

#[test]
fn the_orders_are_abilities_while_an_ally_is_on_the_level() {
    let rows = order_rows(&two_holding());
    assert_eq!(rows.len(), 3);
    assert!(rows.iter().all(|a| a.unavailable.is_none()));
}

#[test]
fn with_no_ally_on_the_level_the_orders_are_listed_unusable() {
    let mut w = two_holding();
    run(&mut w, "goto:18,4 descend");
    let rows = order_rows(&w);
    assert_eq!(rows.len(), 3);
    assert!(
        rows.iter()
            .all(|a| a.unavailable == Some(crate::ability::Unavailable::NoAllies))
    );
}

#[test]
fn with_no_ally_at_all_the_orders_are_absent() {
    assert!(order_rows(&world()).is_empty());
}

#[test]
fn allies_keep_through_a_save_and_a_replay() {
    let actions = "ally:al_wolf:2:5m order:stay wait*3 order:hunt:7,1 wait*8 order:follow \
                   move:E*17 move:S*3 descend wait*3 ascend ally:al_wolf order:stay";
    let (w, loaded) = replays_and_saves(world_of(FOES, ALLIES), actions);
    let kept = |w: &World| -> Vec<_> { allies(w).iter().map(|a| a.rare().ally.clone()).collect() };
    assert!(!kept(&w).is_empty());
    assert_eq!(kept(&loaded), kept(&w));
}

/// Someone who gives a quest, and the quest.
const WARDEN: &str = r##"
[[dialogue]]
npc = "al_warden"
name = "Wynn"
lines = ["Mind the kobolds."]
"##;
const QUEST: &str = r##"
[[quest]]
id = "al_cull"
name = "The cull"
giver = "al_warden"
type = "kill"
target = "al_kobold"
count = 1
reward = { gold = 1 }
offer = "Kill one."
reminder = "Is it dead?"
done = "Good."
"##;

/// What hunts the deer, and minds no one else.
const HUNTER: &str = r##"
[[creature]]
id = "al_hunter"
name = "hunter"
glyph = "h"
fg = "#c08040"
weight = 30000
faction = "al_hunters"
"##;
const HUNTERS: &str = r##"
[[faction]]
id = "al_hunters"
name = "hunters"
hostile = ["al_wildlife"]
"##;

/// A passage one cell wide: a wolf that follows the player, a deer beside it, and the player well
/// down it. The wolf, the deer, and where they stand.
fn passage(map: &str) -> (World, [ActorId; 2], [Pos; 2]) {
    let mut w = (scene_of(map, ALLIES))
        .legend('w', "creature = \"al_deer\", npc = \"al_warden\"")
        .file("data/dialogue/zz_al.toml", WARDEN)
        .file("data/quests/zz_al.toml", QUEST)
        .file("data/creatures/zz_al_hunter.toml", HUNTER)
        .file("data/factions/zz_al_hunter.toml", HUNTERS)
        .world();
    run(&mut w, "ally:al_wolf");
    let (wolf, deer) = (the_ally(&w), first_of(&w, "al_deer"));
    let at = w.state.actors[&deer].pos;
    let behind = Pos::new(at.x - 1, at.y);
    w.state.actors.set_pos(wolf, behind);
    (w, [wolf, deer], [behind, at])
}

const PASSAGE: &str = "
##############
#..q.......@.#
##############";

fn pos_of(w: &World, id: ActorId) -> Pos {
    w.state.actors[&id].pos
}

#[test]
fn a_follower_swaps_places_with_a_peaceful_creature_in_its_way() {
    let (mut w, [wolf, deer], [_, at]) = passage(PASSAGE);
    let start = draws(&w);
    run(&mut w, "wait*9");
    let heel = w.content.allies().heel;
    assert_eq!(pos_of(&w, wolf).chebyshev(w.player_pos()), heel);
    assert_eq!(pos_of(&w, deer), at, "the deer has gone back to its place");
    assert_eq!(draws(&w), start, "nothing is drawn for it");
    assert!(
        !said(&w).iter().any(|m| m.contains("swap")),
        "{:?}",
        said(&w)
    );
}

#[test]
fn a_follower_takes_a_short_way_round() {
    let (mut w, [wolf, deer], [_, at]) = passage(
        "
##############
#..q.......@.#
#............#
##############",
    );
    for _ in 0..6 {
        run(&mut w, "wait");
        assert_eq!(pos_of(&w, deer), at);
    }
    assert!(pos_of(&w, wolf).x > at.x);
}

/// Makes creature `id` one more ally, as the wolf is.
fn also_an_ally(w: &mut World, id: ActorId) {
    let like = w.state.actors[&the_ally(w)].rare().ally.clone();
    let content = w.content.clone();
    w.state.actors.set_ally(&content, id, like);
}

#[test]
fn followers_at_heel_never_swap_with_each_other() {
    let (mut w, [wolf, deer], _) = passage(PASSAGE);
    also_an_ally(&mut w, deer);
    run(&mut w, "wait*9");
    let (first, second) = (pos_of(&w, deer), pos_of(&w, wolf));
    assert_eq!(first.x, second.x + 1, "one behind the other");
    for _ in 0..6 {
        run(&mut w, "wait");
        assert_eq!((pos_of(&w, deer), pos_of(&w, wolf)), (first, second));
    }
}

#[test]
fn a_follower_waits_behind_who_keeps_their_place() {
    type Rig = fn(&mut World, ActorId, Pos);
    let rows: [(&str, Rig); 5] = [
        ("asleep", |w, deer, _| {
            let sleep = w.content.status_id("asleep").expect("asleep");
            w.afflict(deer, sleep, 1, None, &mut Vec::new());
        }),
        ("an ally told to stay", |w, deer, at| {
            also_an_ally(w, deer);
            w.set_order(deer, Order::Stay { at });
        }),
        ("one hostile to it behind", |w, _, at| {
            let hunter = creature_at(w, "al_hunter", Pos::new(at.x - 2, at.y), Vec::new());
            assert_eq!(w.stance(hunter, w.state.player), Stance::Neutral);
        }),
        ("a zone behind", |w, _, at| {
            run(w, &format!("zone:slick@{},{},0", at.x - 1, at.y));
        }),
        ("water behind", |w, _, at| {
            crate::test_support::lay_terrain(w, Pos::new(at.x - 1, at.y), "deep_water");
        }),
    ];
    let rows = (rows.into_iter())
        .map(|(what, rig)| (what, PASSAGE.to_string(), rig))
        .chain([(
            "a quest giver",
            PASSAGE.replace('q', "w"),
            (|_, _, _| {}) as Rig,
        )]);
    for (what, map, rig) in rows {
        let (mut w, [_, deer], [_, at]) = passage(&map);
        rig(&mut w, deer, at);
        for _ in 0..6 {
            run(&mut w, "wait");
            assert_eq!(pos_of(&w, deer), at, "{what}");
        }
    }
}
