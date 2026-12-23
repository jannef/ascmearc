//! Teeming dens (`world/creatures/den.rs`, `mapgen/den.rs`): sleepers take no
//! turn and never wake by time, a den's sleeper wakes only on a loud hearing, a loud one wakes
//! the near ones and their cries the rest, a blow wakes, sneak attacks land on sleepers, Hush-foot, sleepers count
//! toward the spawn cap, and a generated den's sleepers and hoard.

use crate::content::{CreatureSpawn, StatusId};
use crate::noise::{Noise, SoundKind};
use crate::test_support::{
    Scene, afflict, all_of, noticing, refused, replays_and_saves, rig_level, scene, status,
    times_said, train,
};
use crate::time::Duration;
use crate::world::combat::fight::Harm;
use crate::world::*;

/// A hall, 25 wide: its east part (x 4 on, walls included) a teeming den. Hostile kobolds lie at
/// `a`, `b`, and `c`, three cells apart (a cry carries to the next), and at `d`, seven cells past
/// `c` (none reaches it).
const HALL: &str = "\
#########################
#.......................#
#.......................#
#@.....a..b..c......d...#
#.......................#
#.......................#
#########################
";

/// The built-in content with [`HALL`], its east part a teeming den, the level's header `header`;
/// the kobolds asleep, and everyone knowing of the others.
fn den_scene(header: &str) -> Scene {
    let kobold = "creature = \"kobold\", status = [\"asleep\"]";
    let hall = scene(HALL)
        .level(&format!("ambient = [120, 120, 120, 0]\n{header}"))
        .level("[[room]]\neffect = \"teeming\"\narea = [4, 0, 24, 6]");
    (['a', 'b', 'c', 'd'].into_iter()).fold(hall, |hall, glyph| hall.legend(glyph, kobold))
}

fn world(header: &str) -> World {
    noticing(den_scene(header).world())
}

/// [`world`] where every kobold is sharp of ear (+25 on its hearing checks), so whatever reaches
/// it near is heard loud on any roll.
fn keen() -> World {
    let mut w = world("");
    let content = w.content.clone();
    for id in all_of(&w, "kobold") {
        let mut scores = crate::stats::PerStat::splat(crate::stats::AVERAGE);
        scores[crate::stats::Stat::Willpower] = 40;
        let actor = w.state.actors.get_mut(&id).expect("a kobold");
        actor.edit(&content).stats = crate::stats::Stats::new(scores, scores);
        train(&mut w, id, "listen", Some(200));
    }
    w
}

fn asleep(w: &World) -> StatusId {
    status(w, "asleep")
}

/// The kobold lying in column `x`.
fn at(w: &World, x: i32) -> ActorId {
    (w.state.actors.values())
        .find(|a| a.kind == ActorKind::Creature && a.pos.x == x)
        .expect("a kobold")
        .id
}

fn sleeps(w: &World, x: i32) -> bool {
    w.state.actors[&at(w, x)].effects.has(asleep(w))
}

/// Which of the four kobolds (a, b, c, d) sleep.
fn sleeping(w: &World) -> [bool; 4] {
    [7, 10, 13, 20].map(|x| sleeps(w, x))
}

/// A voice of `loudness` made by the player at `(x, 3)`.
fn noise(w: &World, x: i32, loudness: u16) -> Noise {
    Noise {
        kind: SoundKind::Voice,
        at: Pos::new(x, 3),
        loudness,
        maker: Some(w.state.player),
    }
}

#[test]
fn bad_swarms_are_refused() {
    let good = "swarm = { per_cells = 4, min = 4, max = 16, wake = \"loud\", cry = 60, loot_level = 2, per_sleepers = 3,";
    let rows = [
        (
            "per_cells = 4",
            "per_cells = 0",
            "per_cells must be at least 1",
        ),
        ("min = 4", "min = 17", "min is at most max"),
        ("cry = 60", "cry = 900", "cry is at most"),
        (
            "per_sleepers = 3",
            "per_sleepers = 0",
            "per_sleepers must be at least 1",
        ),
    ];
    for (from, to, message) in rows {
        refused(&[("room_effects", good, &good.replace(from, to), message)]);
    }
}

#[test]
fn sleepers_take_no_turn_and_never_wake_by_time() {
    // A few turns, then a rest of hours, saved and loaded on the way.
    let start = den_scene("").world();
    let began = start.time();
    let (w, _) = replays_and_saves(start, "wait*5 rest:3h");
    assert!(
        w.time().since(began) >= Duration::hours(3),
        "a rest cut short"
    );
    assert_eq!(sleeping(&w), [true; 4], "nobody moved or woke");
}

#[test]
fn a_den_sleeper_wakes_only_on_a_loud_hearing() {
    use crate::noise::Volume;
    let mut w = world("");
    let a = at(&w, 7);
    assert!(!w.wakes_to(a, Volume::Faint) && !w.wakes_to(a, Volume::Clear));
    assert!(w.wakes_to(a, Volume::Loud));
    // Outside a den any hearing wakes a sleeper.
    w.state.actors.get_mut(&a).expect("a").pos = Pos::new(2, 1);
    assert!(w.wakes_to(a, Volume::Faint));
}

#[test]
fn a_loud_noise_wakes_the_near_and_their_cries_the_rest() {
    let mut w = keen();
    // A voice of 40 beside `a`: heard loud, it wakes; its cry wakes `b`, whose cry wakes `c`;
    // `d` is too far for any.
    w.spread_noise(noise(&w, 6, 40));
    assert_eq!(sleeping(&w), [false, false, false, true]);
}

#[test]
fn a_blow_wakes_the_one_struck() {
    let mut w = world("");
    let id = at(&w, 20);
    let player = w.state.player;
    let mut events = Vec::new();
    w.hurt(id, 1, Harm::Actor(player), &mut events);
    assert!(!sleeps(&w, 20), "struck awake");
    // Its cry reaches no one (seven cells to `c`).
    assert_eq!(sleeping(&w), [true, true, true, false]);
}

#[test]
fn sleepers_are_unaware_so_sneak_attacks_land() {
    let mut w = world("");
    let id = at(&w, 7);
    let player = w.state.player;
    // Beside it, in a lit hall, it has seen no one.
    w.player_mut().pos = Pos::new(6, 3);
    assert!(w.unaware(id, player));
    w.player_takes("ambusher", None);
    assert!(w.sneaking(player, id, false));
    // Awake, it sees them.
    w.wake(id);
    assert!(!w.unaware(id, player));
}

#[test]
fn a_waking_sleeper_is_seen_waking() {
    let mut w = world("");
    w.apply(&Action::Wait);
    let id = at(&w, 20);
    w.wake(id);
    assert!(
        w.messages()
            .iter()
            .any(|m| m.text == "The kobold wakes up.")
    );
    // Look mode names the sleepers.
    let kobold = at(&w, 7);
    let seen: Vec<StatusId> = w.perception().effects_of(kobold).collect();
    assert_eq!(seen, [asleep(&w)], "seen asleep");
}

#[test]
fn sleepers_count_toward_the_spawn_cap() {
    let w = world("danger = 3\npopulation = [\"kobold\"]\n");
    let (_, hostiles, _, _) = w.spawn_status().expect("a danger");
    assert_eq!(hostiles, 4, "the four sleepers");
}

#[test]
fn a_plain_step_beside_a_sleeper_wakes_it() {
    let mut w = keen();
    w.player_mut().pos = Pos::new(5, 2);
    w.apply(&Action::Move(Dir::E));
    assert_eq!(w.state.player().pos, Pos::new(6, 2));
    assert!(
        !sleeps(&w, 7),
        "footsteps of 60 beside a sharp ear: heard loud, awake"
    );
}

/// A rooms branch whose every special room is a teeming den where one fits.
const WARREN: &str = r#"
[[dungeon]]
id = "warren"
name = "Warren"
depth = 1
[dungeon.level]
generator = { kind = "voronoi" }
size = [80, 21]
danger = 3
population = ["kobold", "kobold_archer", "kobold_shaman", "rat"]
room_effects = { chance = 100, per_level = 1, favoured = { teeming = 100 } }
"#;

/// A first floor of the warren, its run seed rigged ([`rig_level`]) to make a den (a teeming
/// room) with creatures outside it too, and the content that made it.
struct Warren {
    content: Arc<Content>,
    level: crate::content::LevelTemplate,
}

impl Warren {
    fn teeming(&self) -> crate::content::RoomEffectId {
        self.content.room_effects().id("teeming").expect("teeming")
    }

    fn den(&self) -> &crate::content::SpecialRoom {
        let teeming = self.teeming();
        (self.level.rooms.iter())
            .find(|r| r.effect == teeming)
            .expect("rigged to have one")
    }

    /// The creatures inside the den, and those outside it.
    fn sleepers(&self) -> (Vec<&CreatureSpawn>, Vec<&CreatureSpawn>) {
        let den = self.den();
        self.level
            .creatures
            .iter()
            .partition(|c| den.contains(c.pos))
    }
}

static WARREN_DEN: std::sync::LazyLock<Warren> = std::sync::LazyLock::new(|| {
    let content = (scene("").file("data/dungeons/zz_warren.toml", WARREN)).content();
    let teeming = content.room_effects().id("teeming").expect("teeming");
    let (_, level) = rig_level(&content, ("showcase", "warren:1"), None, |_, level| {
        let den = level.rooms.iter().find(|r| r.effect == teeming);
        den.is_some_and(|den| level.creatures.iter().any(|c| !den.contains(c.pos)))
    });
    Warren { content, level }
});

#[test]
fn a_den_is_full_of_sleepers_round_their_hoard() {
    let w = &*WARREN_DEN;
    let (content, den) = (&w.content, w.den());
    let player = content.creature_id("player").expect("player");
    let (inside, _) = w.sleepers();
    assert!(!inside.is_empty());
    for c in &inside {
        let name = &content.creature(c.creature).id;
        assert!(c.asleep, "{name}");
        assert_eq!(content.stance(c.creature, player), Stance::Hostile);
        assert!(!content.creature(c.creature).unique, "{name}");
        assert!(c.route.is_empty(), "{name}: no post to return to");
        assert!(!c.rolls_gear, "{name}: its gear is rolled with the rest");
    }
    let swarm = (content.room_effect(w.teeming()).swarm.clone()).expect("swarm");
    let floor = (den.cells().into_iter())
        .filter(|&p| content.terrain(w.level.terrain[p]).walkable)
        .count();
    assert!(
        inside.len() <= swarm.sleepers(floor),
        "one per so many cells"
    );
    assert!(w.level.objects.keys().any(|p| den.contains(*p)), "a hoard");
}

#[test]
fn no_creature_outside_a_den_sleeps() {
    let (_, outside) = WARREN_DEN.sleepers();
    assert!(!outside.is_empty() && outside.iter().all(|c| !c.asleep));
}

/// Seconds that `action` takes from the player's start in `w`, the rest of the turn included.
fn seconds_of(w: &mut World, action: &Action) -> u64 {
    let before = w.state.time;
    w.apply(action);
    w.state.time.since(before).as_seconds()
}

/// The player asleep (a hex turned back on its caster, a night hag's Slumber) is unaware for as
/// long as it lasts. The action they take asleep is followed by Asleep's `player_turns` (3) lost
/// turns, a wait each, slept through; then they wake. One given during their own action
/// lasts through that action's turn and is slept off after the next. The kobolds' sleep goes on
/// through every turn of theirs meanwhile.
#[test]
fn the_player_asleep_sleeps_on_then_wakes() {
    let mut w = world("");
    let player = w.state.player;
    let asleep = asleep(&w);
    assert_eq!(w.content.status(asleep).player_turns, 3);
    let wait = seconds_of(&mut world(""), &Action::Wait);
    assert!(wait > 0);
    // Fallen asleep during their own action: it outlasts that action.
    let mut events = Vec::new();
    w.acting = Some(player);
    w.afflict(player, asleep, 1, None, &mut events);
    assert!(w.state.player().effects.has(asleep));
    w.spend_actions(player, &mut events);
    w.acting = None;
    assert!(
        w.state.player().effects.has(asleep),
        "not ended by the action it came in"
    );
    assert!(w.asleep(player));
    // The next action: it and three more waits pass before they wake, and they are told.
    assert_eq!(
        seconds_of(&mut w, &Action::Wait),
        4 * wait,
        "three turns lost"
    );
    assert!(!w.state.player().effects.has(asleep));
    assert!(times_said(&w, "You wake up.") > 0);
    assert_eq!(sleeping(&w), [true; 4], "the kobolds sleep on");
    // Awake, a wait is a wait again.
    assert_eq!(seconds_of(&mut w, &Action::Wait), wait);
}

/// The lost turns are slept through: a blow during them wakes the player at once and gives back
/// the turns not yet slept, so they act as soon as their action is paid for, never past ready.
#[test]
fn the_lost_turns_given_back_never_make_the_player_more_than_ready() {
    for (energy, back, left) in [(-4, 3, -1), (-1, 3, 0), (0, 3, 0), (5, 3, 5), (-4, 0, -4)] {
        assert_eq!(
            super::den::given_back(energy, back),
            left,
            "{energy} {back}"
        );
    }
}

#[test]
fn a_blow_cuts_the_players_sleep_short() {
    let mut w = world("");
    let player = w.state.player;
    afflict(&mut w, player, "asleep", 1);
    let wait = w.price_of(player, crate::content::ActionKind::Wait);
    // Not of the action just taken, in which a sleep is fresh.
    w.fresh.clear();
    assert_eq!(w.doze(), 3 * wait, "three waits lost");
    assert_eq!(w.roused(-4 * wait), -4 * wait, "asleep: nothing given back");
    let kobold = at(&w, 7);
    w.hurt(player, 1, Harm::Actor(kobold), &mut Vec::new());
    assert!(!w.asleep(player));
    assert_eq!(w.roused(-4 * wait), -wait, "the action is still to pay");
    assert_eq!(w.roused(-4 * wait), -4 * wait, "given back once");
}

/// In play: an awake kobold beside the sleeping player strikes them during their lost turns; the
/// blow wakes them and they act again sooner than a full doze would let them.
#[test]
fn a_kobolds_blow_wakes_the_player_mid_doze() {
    let content = crate::test_support::builtin();
    let wait = seconds_of(&mut world(""), &Action::Wait);
    let mut w = world("");
    let player = w.state.player;
    let asleep = asleep(&w);
    let kobold = at(&w, 7);
    let beside = Pos::new(2, 3);
    let k = w.state.actors.get_mut(&kobold).expect("kobold");
    k.edit(&content).effects.remove(asleep);
    k.pos = beside;
    let hp = w.state.player().hp;
    let def = w.content.status(asleep).clone();
    w.edit_player().effects.add(asleep, &def, 1, None);
    let took = seconds_of(&mut w, &Action::Wait);
    assert!(w.state.player().hp < hp, "the kobold struck");
    assert!(!w.asleep(player));
    assert!(times_said(&w, "You wake up.") > 0);
    assert!(
        took < 4 * wait,
        "woken before the doze ran out: {took} of {}",
        4 * wait
    );
}

#[test]
fn a_sleeper_still_wakes_to_a_fellow_s_loud_step() {
    // Creatures pay no heed to the calm sounds of their own side, but a sleeper listens to all:
    // `b`'s step of 40 beside `a`, heard loud, wakes `a`.
    let mut w = keen();
    let b = at(&w, 10);
    w.state.actors.get_mut(&b).expect("b").pos = Pos::new(8, 3);
    w.spread_noise(Noise {
        kind: SoundKind::Footsteps,
        maker: Some(b),
        ..noise(&w, 8, 40)
    });
    assert!(!sleeps(&w, 7), "a woke");
}
