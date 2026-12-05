//! Allies (`ally.rs`): the side, the mind, the three orders, following across
//! levels and the retinue, the clock, experience, Beast-bond, saves, and replays.

use crate::action::{Command, parse_actions};
use crate::content::{ContentFiles, Stance};
use crate::noise::SoundKind;
use crate::replay::Replay;
use crate::test_support::{builtin, last as last_said, plain_marks, rigged_stream, run, said};
use crate::world::*;

const TERRAIN: &str = r##"
[[terrain]]
id = "floor"
name = "floor"
glyph = "."
fg = "#808080"

[[terrain]]
id = "wall"
name = "wall"
glyph = "#"
fg = "#a0a0a0"
walkable = false
transparent = false

[[terrain]]
id = "stairs_down"
name = "staircase down"
glyph = ">"
fg = "#ffffff"
stairs = "down"

[[terrain]]
id = "stairs_up"
name = "staircase up"
glyph = "<"
fg = "#ffffff"
stairs = "up"
"##;

const FACTIONS: &str = r##"
[[faction]]
id = "player"
name = "you"

[[faction]]
id = "kobolds"
name = "kobolds"
hostile = ["player"]

[[faction]]
id = "wildlife"
name = "wildlife"
animal = true
"##;

/// A wolf that hits hard and surely, a kobold of one hit point, and a deer nobody fights.
const CREATURES: &str = r##"
[[creature]]
id = "player"
name = "you"
glyph = "@"
fg = "#ffffff"
weight = 70000

[[creature]]
id = "kobold"
name = "kobold"
glyph = "k"
fg = "#c08040"
weight = 30000
faction = "kobolds"
stats = { strength = 3, dexterity = 3, toughness = 3 }
ears = -2
base_hp = 1
level = 2
xp = 20
attack = { damage = "1d2", name = "claw", verb = "claws" }

[[creature]]
id = "wolf"
name = "wolf"
plural = "wolves"
glyph = "d"
fg = "#a0a0a0"
weight = 40000
faction = "wildlife"
stats = { strength = 30, dexterity = 30 }
base_hp = 16
level = 4
xp = 30
speed = 1000
attack = { damage = "1d6", name = "bite", verb = "bites" }

[[creature]]
id = "deer"
name = "deer"
plural = "deer"
glyph = "q"
fg = "#c0a060"
weight = 60000
faction = "wildlife"
base_hp = 10
level = 1
xp = 15
"##;

/// A lit hall: the player at the west end, stairs down at its east end.
const HALL: &str = r##"
name = "Hall"
ambient = [255, 255, 255, 0]
map = '''
####################
#@.................#
#..................#
#..................#
#.................>#
####################
'''
[legend]
"@" = { terrain = "floor", spawn = "player" }
">" = { terrain = "stairs_down", to = "below" }
"##;

/// The hall with a kobold and a deer a few cells east of the player.
const FOES: &str = r##"
name = "Hall"
ambient = [255, 255, 255, 0]
map = '''
####################
#@.....k...........#
#..................#
#......q...........#
#.................>#
####################
'''
[legend]
"@" = { terrain = "floor", spawn = "player" }
"k" = { terrain = "floor", creature = "kobold" }
"q" = { terrain = "floor", creature = "deer" }
">" = { terrain = "stairs_down", to = "below" }
"##;

/// The hall with a kobold three cells from the player, within a shout's reach: it hears.
const LISTENER: &str = r##"
name = "Hall"
ambient = [255, 255, 255, 0]
map = '''
####################
#@..k..............#
#..................#
#..................#
#.................>#
####################
'''
[legend]
"@" = { terrain = "floor", spawn = "player" }
"k" = { terrain = "floor", creature = "kobold" }
">" = { terrain = "stairs_down", to = "below" }
"##;

const BELOW: &str = r##"
name = "Below"
ambient = [255, 255, 255, 0]
map = '''
##########
#<.......#
#........#
#........#
##########
'''
[legend]
"<" = { terrain = "stairs_up", to = "hall" }
"##;

const ALLIES: &str = include_str!("../../../../../assets/data/allies.toml");
const EXPERIENCE: &str = include_str!("../../../../../assets/data/experience.toml");

fn files(hall: &str, allies: Option<&str>) -> ContentFiles {
    let mut files = ContentFiles::default();
    files.insert(
        "data/item_classes.toml",
        crate::content::BUILTIN_ITEM_CLASSES,
    );
    for (path, text) in [
        ("data/terrain.toml", TERRAIN),
        ("data/factions.toml", FACTIONS),
        ("data/creatures.toml", CREATURES),
        ("data/experience.toml", EXPERIENCE),
        (
            "data/legend.toml",
            "[legend]\n\".\" = \"floor\"\n\"#\" = \"wall\"\n",
        ),
        ("levels/hall.toml", hall),
        ("levels/below.toml", BELOW),
        (
            "scenarios/hall.toml",
            "name = \"Hall\"\nstart_level = \"hall\"\nhp = 100\nstats = { strength = 30, dexterity = 30 }\n",
        ),
    ] {
        files.insert(path, text);
    }
    if let Some(allies) = allies {
        files.insert("data/allies.toml", allies);
    }
    files
}

fn world_of(hall: &str, allies: Option<&str>) -> World {
    let content = Arc::new(Content::load(&files(hall, allies)).expect("valid content"));
    World::new(content, "hall", None).expect("world")
}

fn world() -> World {
    world_of(HALL, Some(ALLIES))
}

fn allies(w: &World) -> Vec<&Actor> {
    (w.state.actors.values())
        .filter(|a| a.master() == Some(w.state.player))
        .collect()
}

fn first_of<'w>(w: &'w World, kind: &str) -> Option<&'w Actor> {
    let id = w.content().creature_id(kind).expect("a type");
    (w.state.actors.values()).find(|a| a.creature == id && a.ally.is_none())
}

/// Whether `outs` hold an attack of `attacker` at `target`.
fn attacked(outs: &[crate::world::Outcome], attacker: ActorId, target: ActorId) -> bool {
    (outs.iter().flat_map(|o| o.events.iter())).any(|e| {
        matches!(e, Event::Attacked { attacker: a, target: t, .. } if *a == attacker && *t == target)
    })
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
    run(&mut w, "ally:wolf:2");
    let pack = allies(&w);
    assert_eq!(pack.len(), 2);
    let player = w.state.player;
    let me = w.state.player().pos;
    for a in &pack {
        let ally = a.ally.as_ref().expect("an ally");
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
    let mut w = world_of(HALL, None);
    run(&mut w, "ally:wolf");
    assert!(allies(&w).is_empty());
    assert_eq!(last_said(&w), "This world knows no allies.");
    let mut w = world();
    run(&mut w, "ally:dragon");
    assert_eq!(last_said(&w), "There is no creature `dragon`.");
    run(&mut w, "ally:player");
    assert_eq!(last_said(&w), "There is no creature `player`.");
    // The cap: eight at most on one level (from the middle of the room, where there is room).
    run(&mut w, "move:E*8 move:S*2 ally:wolf:8 ally:wolf");
    assert_eq!(allies(&w).len(), 8);
    assert_eq!(last_said(&w), "You cannot lead more than this.");
}

#[test]
fn an_ally_follows_within_heel_of_its_master() {
    let mut w = world();
    run(&mut w, "ally:wolf move:E*12");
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
    let mut w = world_of(FOES, Some(ALLIES));
    run(&mut w, "ally:wolf");
    let (kobold, deer) = (
        first_of(&w, "kobold").expect("a kobold").id,
        first_of(&w, "deer").expect("a deer").id,
    );
    let wolf = the_ally(&w);
    w.state.actors.get_mut(&wolf).expect("there").pos = Pos::new(7, 2);
    (w, wolf, kobold, deer)
}

#[test]
fn an_ally_attacks_what_its_master_is_hostile_to() {
    let (mut w, wolf, kobold, _) = wolf_between();
    let outs = run(&mut w, "wait");
    assert!(attacked(&outs, wolf, kobold), "{:?}", said(&w));
}

#[test]
fn an_ally_spares_what_its_master_is_not_hostile_to() {
    let (mut w, wolf, _, deer) = wolf_between();
    let hp = w.state.actors[&deer].hp;
    let outs = run(&mut w, "wait");
    assert!(!attacked(&outs, wolf, deer));
    assert_eq!(w.state.actors[&deer].hp, hp, "the deer is untouched");
}

/// The experience and the quest log's kobold tally after the hall's kobold dies by the
/// player's own hand (`by_ally` false) or a wolf's of theirs, under `allies.toml` `allies`.
fn paid_for_the_kobold(allies: &str, by_ally: bool) -> (i64, u32) {
    let mut w = world_of(FOES, Some(allies));
    run(&mut w, "ally:wolf");
    let kobold = first_of(&w, "kobold").expect("a kobold").id;
    let by = if by_ally {
        the_ally(&w)
    } else {
        w.state.player
    };
    killed_by(&mut w, kobold, by);
    (
        i64::from(w.state.experience),
        w.state.quests.killed("kobold"),
    )
}

#[test]
fn an_allys_kill_at_full_pay_pays_as_the_masters_own() {
    let full = ALLIES.replace("ally_percent = 50 ", "ally_percent = 100 ");
    assert_ne!(full, ALLIES, "the shipped share is half");
    let (own, _) = paid_for_the_kobold(ALLIES, false);
    assert!(own > 0);
    assert_eq!(paid_for_the_kobold(&full, true).0, own);
}

#[test]
fn an_allys_kill_at_the_shipped_share_pays_half() {
    // A run without a class.
    let (own, _) = paid_for_the_kobold(ALLIES, false);
    assert_eq!(paid_for_the_kobold(ALLIES, true).0, own / 2);
}

#[test]
fn an_allys_kill_tallies_the_quest_log_in_full() {
    assert_eq!(paid_for_the_kobold(ALLIES, true).1, 1);
    assert_eq!(paid_for_the_kobold(ALLIES, false).1, 1);
}

/// A run of the built-in content in the hall with the kobold and the deer, as `character`.
fn built_in_as(character: &str) -> World {
    let mut files = ContentFiles::builtin();
    files.insert("levels/hall.toml", FOES);
    files.insert("levels/below.toml", BELOW);
    files.insert(
        "scenarios/hall.toml",
        "name = \"Hall\"\nstart_level = \"hall\"\nhp = 1000\n",
    );
    let content = Arc::new(Content::load(&files).expect("valid content"));
    let spec = character.parse().expect("a character");
    World::with_character(content, "hall", None, Some(&spec)).expect("world")
}

#[test]
fn the_pet_classes_take_an_allys_kill_in_full_and_everyone_else_half() {
    // The share (design ranger-companion.md §9): the ranger's and the druid's 100 (their Wild
    // kinship, a talent since #2793), everyone else's `[xp] ally_percent`, 50.
    for (character, share) in [
        ("human,female,druid", 100),
        ("human,female,ranger", 100),
        ("human,female,commoner", 50),
        ("human,female,wizard", 50),
    ] {
        assert_eq!(built_in_as(character).ally_share(), share, "{character}");
    }
}

/// The experience `character` earns when the hall's kobold dies by their own hand, and by a
/// wolf of theirs, and the quest log's kobold tally after the wolf's.
fn shares_of(character: &str) -> (i64, i64, u32) {
    let paid = |by_ally: bool| {
        let mut w = built_in_as(character);
        run(&mut w, "ally:wolf");
        let kobold = first_of(&w, "kobold").expect("a kobold").id;
        let by = if by_ally {
            the_ally(&w)
        } else {
            w.state.player
        };
        killed_by(&mut w, kobold, by);
        (
            i64::from(w.state.experience),
            w.state.quests.killed("kobold"),
        )
    };
    let ((own, _), (ally, tally)) = (paid(false), paid(true));
    (own, ally, tally)
}

#[test]
fn a_druid_is_paid_a_wolfs_kill_in_full() {
    let (own, ally, tally) = shares_of("human,female,druid");
    assert!(own > 0);
    assert_eq!((ally, tally), (own, 1));
}

#[test]
fn a_commoner_is_paid_half_a_wolfs_kill_and_tallies_it_in_full() {
    // The kill's worth (the first-kill bonus too) at the share, rounded down, then what the
    // talents add to experience (`grant_xp`), as for the player's own kill at the full worth.
    let w = built_in_as("human,female,commoner");
    let content = w.content().clone();
    let kobold = content.creature(first_of(&w, "kobold").expect("a kobold").creature);
    let rules = content.experience();
    let worth = rules.kill_xp(kobold.kill_xp(), kobold.level, w.player_level())
        + rules.first_kill_xp(kobold.kill_xp());
    let talents = w.state.player().talent_mods(&content).growth.xp_percent;
    let paid = |xp: u32| {
        i64::try_from(crate::talent::TalentMods::scaled(u64::from(xp), talents).max(1))
            .expect("fits")
    };
    assert_eq!(w.ally_share(), 50);
    let (own, ally, tally) = shares_of("human,female,commoner");
    assert_eq!(own, paid(worth));
    assert_eq!(ally, paid(worth * 50 / 100));
    assert_eq!(tally, 1);
}

#[test]
fn orders_take_no_time_make_a_voice_and_are_refused_without_allies() {
    let mut w = world_of(LISTENER, Some(ALLIES));
    run(&mut w, "order:follow");
    assert_eq!(last_said(&w), "You have no one to call.");
    let kobold = first_of(&w, "kobold").expect("a kobold").id;
    assert!(w.state.actors[&kobold].heard.is_empty(), "no noise");
    run(&mut w, "ally:wolf:2");
    let (turn, time) = (w.turn(), w.time());
    run(&mut w, "order:stay");
    assert_eq!((w.turn(), w.time()), (turn, time), "an order takes no time");
    assert_eq!(last_said(&w), "Your wolves hold.");
    let me = w.state.player().pos;
    for a in allies(&w) {
        assert_eq!(a.ally.as_ref().unwrap().order, Order::Stay { at: a.pos });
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
            a.ally.as_ref().unwrap().order,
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
            .all(|a| a.ally.as_ref().unwrap().order == Order::Follow)
    );
    // Set on wants a place the player sees.
    run(&mut w, "order:hunt:-5,-5");
    assert_eq!(last_said(&w), "You can set them on only a place you see.");
}

#[test]
fn a_holding_ally_holds_its_post() {
    let mut w = world();
    run(&mut w, "ally:wolf order:stay");
    let post = allies(&w)[0].pos;
    run(&mut w, "goto:9,1 wait*3");
    assert_eq!(allies(&w)[0].pos, post, "it holds its post");
}

/// A wolf set on the hall's far corner, twenty waits on.
fn set_on_the_far_corner() -> World {
    let mut w = world();
    run(&mut w, "ally:wolf order:hunt:17,4 wait*20");
    w
}

#[test]
fn a_set_on_ally_arrived_heels_and_looks_back() {
    let w = set_on_the_far_corner();
    let wolf = allies(&w)[0];
    assert_eq!(
        wolf.ally.as_ref().unwrap().order,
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
    let mut w = world_of(FOES, Some(ALLIES));
    let kobold = first_of(&w, "kobold").expect("a kobold").pos;
    run(&mut w, "ally:wolf");
    w.apply(&Action::Order(Command::SetOn(kobold)));
    assert_eq!(last_said(&w), "You set your wolf on the kobold.");
}

#[test]
fn a_set_on_ally_fights_what_is_near_the_cell_it_was_sent_to() {
    // The going there is the subject; the fight is its first blow, landed or not.
    let mut w = world_of(FOES, Some(ALLIES));
    let kobold = first_of(&w, "kobold").expect("a kobold");
    let (id, at) = (kobold.id, kobold.pos);
    run(&mut w, "ally:wolf");
    let wolf = the_ally(&w);
    w.apply(&Action::Order(Command::SetOn(at)));
    let outs = run(&mut w, "wait*12");
    assert!(attacked(&outs, wolf, id), "{:?}", said(&w));
}

/// The hall with a wolf holding at the west end and another beside the stairs, the player put
/// on the stairs and gone down: the world and the holder.
fn gone_down_with_one() -> (World, ActorId) {
    let mut w = world();
    run(&mut w, "ally:wolf order:stay ally:wolf goto:18,4");
    let held = (allies(&w).iter())
        .find(|a| matches!(a.ally.as_ref().unwrap().order, Order::Stay { .. }))
        .map(|a| a.id)
        .expect("the holder");
    let follower = (allies(&w).iter())
        .find(|a| a.id != held)
        .map(|a| a.id)
        .expect("the follower");
    w.state.actors.get_mut(&follower).expect("there").pos = Pos::new(17, 4);
    run(&mut w, "descend");
    assert_eq!(w.state.current_level, "below");
    (w, held)
}

#[test]
fn an_ally_beside_the_player_comes_along() {
    let (w, _) = gone_down_with_one();
    let came: Vec<&Actor> = allies(&w)
        .into_iter()
        .filter(|a| a.level == "below")
        .collect();
    assert_eq!(came.len(), 1);
    let me = w.state.player().pos;
    assert!(came[0].pos.chebyshev(me) <= 1, "placed beside the arrival");
    assert_eq!(came[0].ally.as_ref().unwrap().order, Order::Follow);
    assert!(said(&w).iter().any(|m| m == "Your wolf comes with you."));
}

#[test]
fn a_holding_ally_is_left_behind_and_said_to_be() {
    let (w, held) = gone_down_with_one();
    assert_eq!(w.state.actors[&held].level, "hall", "the holder stays");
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
    assert_eq!(w.state.current_level, "hall");
    assert!(allies(&w).iter().all(|a| a.level == "hall"));
    assert_eq!(w.state.actors[&held].pos, post, "frozen meanwhile");
}

#[test]
fn a_summons_time_is_set_by_the_clock() {
    let mut w = world();
    run(&mut w, "ally:wolf:1:1m");
    let until = allies(&w)[0].ally.as_ref().unwrap().until.expect("timed");
    assert_eq!(until, w.time() + Duration::minutes(1));
}

#[test]
fn a_summons_stays_until_its_time() {
    // The waiting is the subject.
    let mut w = world();
    run(&mut w, "ally:wolf:1:1m wait*5");
    assert_eq!(allies(&w).len(), 1, "half a minute in, it is still here");
}

#[test]
fn a_summons_fades_away_at_its_time_and_leaves_nothing() {
    let mut w = world();
    run(&mut w, "ally:wolf:1:1m wait*15");
    assert!(allies(&w).is_empty(), "a minute in, it is gone");
    assert_eq!(last_said(&w), "The wolf fades away.");
    assert!(w.state.current().objects_at(Pos::new(2, 1)).is_empty());
}

#[test]
fn a_summons_left_behind_keeps_its_time_and_goes_silently() {
    let mut w = world();
    run(&mut w, "ally:wolf:1:5m order:stay goto:18,4 descend");
    assert_eq!(allies(&w).len(), 1, "still there, frozen");
    run(&mut w, "wait*60 ascend");
    assert!(allies(&w).is_empty());
    assert!(!said(&w).iter().any(|m| m.contains("fades away")));
}

#[test]
fn allies_never_disturb_a_rest() {
    let mut w = world();
    run(&mut w, "ally:wolf:2");
    let time = w.time();
    run(&mut w, "rest:10m");
    assert_eq!(w.time(), time + Duration::minutes(10), "{:?}", said(&w));
}

#[test]
fn an_ally_survives_a_save_as_it_was() {
    let mut w = world();
    run(&mut w, "ally:wolf:1:30m ally:wolf order:stay");
    let bytes = crate::save::encode(&w);
    let loaded = crate::save::decode(&bytes, w.content().clone()).expect("loads");
    assert_eq!(loaded.state_hash(), w.state_hash());
    for (a, b) in allies(&w).into_iter().zip(allies(&loaded)) {
        assert_eq!(a.ally, b.ally);
    }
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
    (w.state.actors.get_mut(&player).unwrap().talents).take("beast_bond", None);
    assert_eq!(w.protection_of(rat).base, plain + 1);
    assert_eq!(w.ally_blow(rat, profile.clone()).to_hit, profile.to_hit + 1);
    // Nobody else's blows or hide change.
    let player_profile = w.state.player().melee(&content);
    assert_eq!(w.ally_blow(player, player_profile.clone()), player_profile);
    let book = content.talents();
    let def = book.get(book.id("beast_bond").expect("shipped"));
    let allies = book.system_id("allies").expect("the allies system");
    assert!(def.systems.contains(&allies));
}

/// A human druid (her marks counted once) in the showcase with a rat of hers, the training
/// stream's next even draw (Handle animal's) rigged to `wins`.
fn druid_with_a_rat(wins: bool) -> World {
    let content = builtin();
    let spec: crate::character::CharacterSpec = "human,male,druid".parse().expect("a druid");
    let mut w =
        World::start_run(content, "showcase", Some(3), Some(&spec), None, false).expect("world");
    plain_marks(&mut w);
    run(&mut w, "ally:rat");
    w.state.training = rigged_stream("training", |r| r.chance(50) == wins);
    w
}

fn handle_marks(w: &World) -> u32 {
    let skill = w.content().skill_id("handle_animal").expect("the skill");
    w.state.player().skills.get(skill).expect("trained").marks
}

#[test]
fn an_order_marks_handle_animal_when_its_draw_wins() {
    let mut w = druid_with_a_rat(true);
    assert_eq!(handle_marks(&w), 0);
    run(&mut w, "order:follow");
    assert_eq!(handle_marks(&w), 1);
}

#[test]
fn an_order_marks_nothing_when_its_draw_loses() {
    let mut w = druid_with_a_rat(false);
    run(&mut w, "order:follow");
    assert_eq!(handle_marks(&w), 0);
}

#[test]
fn an_allys_kill_marks_handle_animal() {
    let mut w = druid_with_a_rat(true);
    let rat = the_ally(&w);
    let victim = (w.state.actors.values())
        .find(|a| a.id != w.state.player && a.id != rat && a.level == w.state.current_level)
        .map(|a| a.id)
        .expect("someone to kill");
    killed_by(&mut w, victim, rat);
    assert_eq!(handle_marks(&w), 1);
}

/// A human commoner (no companion in the retinue, `companion_tests.rs`) on the overworld with
/// the allies `allies` makes.
fn on_the_road_with(allies: &str) -> World {
    let content = builtin();
    let spec = crate::character::CharacterSpec {
        race: "human".into(),
        gender: crate::character::Gender::Male,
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
    (w.state.current().stairs.iter())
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
    // The road's minutes are the subject: three steps toward the Hall, then in.
    let mut w = on_the_road_with("ally:rat:2 ally:rat:1:1m");
    let hall = the_hall(&w);
    let before = w.time();
    for _ in 0..3 {
        let me = w.state.player().pos;
        if me == hall {
            break;
        }
        let dir = Dir::from_delta((hall.x - me.x).signum(), (hall.y - me.y).signum());
        w.apply(&Action::Move(dir.expect("a way")));
    }
    assert_eq!(w.state.player().pos, hall, "{:?}", said(&w));
    assert!(
        w.time() >= before + Duration::minutes(1),
        "a step on the overworld takes minutes"
    );
    run(&mut w, "descend");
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

#[test]
fn the_retinue_survives_a_save() {
    let mut w = into_the_hall();
    run(&mut w, "ascend");
    let bytes = crate::save::encode(&w);
    let loaded = crate::save::decode(&bytes, w.content().clone()).expect("loads");
    assert_eq!(loaded.state_hash(), w.state_hash());
    assert_eq!(allies(&loaded).len(), 2);
}

/// The hall with a timed wolf and another, both told to hold.
fn two_holding() -> World {
    let mut w = world();
    run(&mut w, "ally:wolf:1:30m ally:wolf order:stay");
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
    assert_eq!(listed[0]["creature"], "wolf");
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
fn a_run_with_allies_replays_without_divergence() {
    let mut w = world_of(FOES, Some(ALLIES));
    let mut replay = Replay::new(&w);
    let actions = "ally:wolf:2:5m order:stay wait*3 order:hunt:7,1 wait*8 order:follow \
                   move:E*17 move:S*3 descend wait*3 ascend wait*40";
    for action in parse_actions(actions).expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    let text = replay.to_json();
    let replay = Replay::from_json(&text).expect("parses");
    let (again, divergence) = replay.play(w.content().clone()).expect("plays");
    assert!(divergence.is_none(), "{divergence:?}");
    assert_eq!(again.state_hash(), w.state_hash());
}
