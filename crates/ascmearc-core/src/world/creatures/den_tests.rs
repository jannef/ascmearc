//! Teeming dens (`world/creatures/den.rs`, `mapgen/den.rs`): sleepers take no
//! turn and never wake by time, a den's sleeper wakes only on a loud hearing, a loud one wakes
//! the near ones and their cries the rest, a blow wakes, sneak attacks land on sleepers, Hush-foot, sleepers count
//! toward the spawn cap, and a generated den's sleepers and hoard.

use crate::content::{ContentFiles, CreatureSpawn, StatusId};
use crate::noise::{Noise, SoundKind};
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
/// the kobolds asleep.
fn world(header: &str) -> World {
    let mut files = ContentFiles::builtin();
    let legend: String = ["a", "b", "c", "d"]
        .map(|k| format!("\"{k}\" = {{ terrain = \"floor\", creature = \"kobold\" }}\n"))
        .concat();
    files.insert(
        "levels/test_den.toml",
        &format!(
            "name = \"Test\"\nambient = [120, 120, 120, 0]\n{header}map = '''\n{HALL}'''\n\
             [[room]]\neffect = \"teeming\"\narea = [4, 0, 24, 6]\n\
             [legend]\n\"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n{legend}"
        ),
    );
    files.insert(
        "scenarios/test_den.toml",
        "name = \"T\"\nstart_level = \"test_den\"\n",
    );
    let content = Arc::new(Content::load(&files).expect("fixture content is valid"));
    let mut w = World::new(content.clone(), "test_den", None).expect("world");
    crate::test_support::noticed(&mut w);
    let asleep = asleep(&w);
    let ids: Vec<ActorId> = (w.state.actors.values())
        .filter(|a| a.kind == ActorKind::Creature)
        .map(|a| a.id)
        .collect();
    for id in ids {
        let def = w.content.status(asleep).clone();
        let kobold = w.state.actors.get_mut(&id).expect("kobold");
        kobold.edit(&content).effects.add(asleep, &def, 1, None);
    }
    w
}

fn asleep(w: &World) -> StatusId {
    w.content.status_id("asleep").expect("asleep")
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
fn asleep_is_a_status_that_sleeps_and_a_den_is_data() {
    let w = world("");
    let def = w.content.status(asleep(&w));
    assert!(def.sleeps);
    assert_eq!(def.seen.as_deref(), Some("asleep"));
    assert_eq!(def.eases, None, "never by time");
    assert_eq!(w.content.sleep_status(), Some(asleep(&w)));
    let teeming = w.content.room_effects().id("teeming").expect("teeming");
    let def = w.content.room_effect(teeming);
    assert_eq!(def.min_cells, 16);
    let swarm = def.swarm.clone().expect("a swarm");
    assert_eq!((swarm.wake, swarm.cry), (crate::noise::Volume::Loud, 60));
    assert_eq!(swarm.sleepers(36), 9);
    assert_eq!(swarm.sleepers(10), 4, "at least four");
    assert_eq!(swarm.sleepers(200), 16, "at most sixteen");
    assert_eq!(swarm.per_sleepers, 4);
    assert_eq!(swarm.hoard(9), 2);
    assert_eq!(swarm.hoard(3), 1);
}

#[test]
fn bad_swarms_are_refused() {
    let shipped = ContentFiles::builtin().table_text("room_effects");
    let good = "swarm = { per_cells = 4, min = 4, max = 16, wake = \"loud\", cry = 60, loot_level = 1, per_sleepers = 4, \
                themes = { kind = 10, faction = 20 }, purse = { gems = { chance = 12 } } }";
    assert!(shipped.contains(good), "the shipped den");
    for bad in [
        "swarm = { per_cells = 0, min = 4, max = 16, wake = \"loud\", cry = 60, loot_level = 1, per_sleepers = 4 }",
        "swarm = { per_cells = 4, min = 8, max = 4, wake = \"loud\", cry = 60, loot_level = 1, per_sleepers = 4 }",
        "swarm = { per_cells = 4, min = 4, max = 16, wake = \"loud\", cry = 900, loot_level = 1, per_sleepers = 4 }",
        "swarm = { per_cells = 4, min = 4, max = 16, wake = \"loud\", cry = 60, loot_level = 1, per_sleepers = 0 }",
    ] {
        let mut files = ContentFiles::builtin();
        files.replace_table("room_effects", &shipped.replace(good, bad));
        assert!(Content::load(&files).is_err(), "{bad}");
    }
}

#[test]
fn sleepers_take_no_turn_and_never_wake_by_time() {
    let mut w = world("");
    let before: Vec<Pos> = [7, 10, 13, 20]
        .map(|x| w.state.actors[&at(&w, x)].pos)
        .into();
    for _ in 0..200 {
        w.apply(&Action::Wait);
    }
    assert_eq!(sleeping(&w), [true; 4]);
    let after: Vec<Pos> = [7, 10, 13, 20]
        .map(|x| w.state.actors[&at(&w, x)].pos)
        .into();
    assert_eq!(before, after, "nobody moved");
    // A rest of hours wakes no one either.
    w.apply(&Action::Rest(crate::action::Rest::For(
        crate::time::Duration::hours(3),
    )));
    assert_eq!(sleeping(&w), [true; 4]);
}

/// Every kobold sharp of ear (Willpower 40, Listen 200: +25 on its hearing checks), so whatever
/// reaches it near is heard loud on any roll.
fn keen(w: &mut World) {
    let content = w.content.clone();
    let listen = w.content.skill_id("listen").expect("listen");
    let player = w.state.player;
    for actor in w.state.actors.values_mut().filter(|a| a.id != player) {
        let mut scores = crate::stats::PerStat::splat(crate::stats::AVERAGE);
        for s in crate::stats::Stat::ALL {
            scores[s] = actor.stats.score(s);
        }
        scores[crate::stats::Stat::Willpower] = 40;
        actor.edit(&content).stats = crate::stats::Stats::new(scores, scores);
        let trained = crate::skills::Trained {
            value: 200,
            marks: 0,
        };
        actor.edit(&content).skills = [(listen, trained)].into_iter().collect();
    }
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
    let mut w = world("");
    keen(&mut w);
    // A voice of 40 beside `a`: heard loud, it wakes; its cry wakes `b`, whose cry wakes `c`;
    // `d` is too far for any.
    w.spread_noise(noise(&w, 6, 40));
    assert_eq!(sleeping(&w), [false, false, false, true]);
}

#[test]
fn a_door_kicked_beside_the_den_wakes_it() {
    let mut w = world("");
    keen(&mut w);
    // A kick's bang (100) two cells from `a`.
    let kick = Noise {
        kind: SoundKind::Banging,
        ..noise(&w, 5, crate::noise::KICK_NOISE)
    };
    w.spread_noise(kick);
    assert_eq!(
        sleeping(&w),
        [false, false, false, true],
        "the bang and the cries; `d` lies beyond both"
    );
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
    let mut w = world("");
    keen(&mut w);
    w.player_mut().pos = Pos::new(5, 2);
    w.apply(&Action::Move(Dir::E));
    assert_eq!(w.state.player().pos, Pos::new(6, 2));
    assert!(
        !sleeps(&w, 7),
        "footsteps of 60 beside a sharp ear: heard loud, awake"
    );
}

#[test]
fn sleepers_save_and_hash_alike() {
    let w = world("");
    let bytes = crate::save::encode(&w);
    let loaded = crate::save::decode(&bytes, w.content().clone()).expect("loads");
    assert_eq!(loaded.state_hash(), w.state_hash());
    assert!(loaded.state.actors[&at(&w, 7)].effects.has(asleep(&w)));
}

/// A rooms branch whose every special room is a teeming den where one fits.
const WARREN: &str = r#"
[[dungeon]]
id = "warren"
name = "Warren"
depth = 1
[dungeon.level]
generator = { kind = "rooms" }
size = [80, 21]
danger = 3
population = ["kobold", "kobold_archer", "kobold_shaman", "rat"]
room_effects = { chance = 100, per_level = 1, favoured = { teeming = 100 } }
"#;

/// A first floor of the warren, its run seed rigged ([`rig_level`]) to make a den (a teeming
/// room), and the content that made it.
struct Warren {
    content: Arc<Content>,
    seed: u64,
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
    let mut files = ContentFiles::builtin();
    let dungeons = format!(
        "{}{WARREN}",
        include_str!("../../../../../assets/data/dungeons.toml")
    );
    files.insert("data/dungeons.toml", &dungeons);
    let content = Arc::new(Content::load(&files).expect("content"));
    let teeming = content.room_effects().id("teeming").expect("teeming");
    let (seed, level) =
        crate::test_support::rig_level(&content, ("showcase", "warren:1"), None, |_, level| {
            level.rooms.iter().any(|r| r.effect == teeming)
        });
    Warren {
        content,
        seed,
        level,
    }
});

#[test]
fn a_dens_creatures_all_sleep() {
    let (inside, _) = WARREN_DEN.sleepers();
    assert!(!inside.is_empty() && inside.iter().all(|c| c.asleep));
}

#[test]
fn no_creature_outside_a_den_sleeps() {
    let (_, outside) = WARREN_DEN.sleepers();
    assert!(outside.iter().all(|c| !c.asleep));
}

#[test]
fn a_den_holds_no_more_sleepers_than_its_floor_allows() {
    let w = &*WARREN_DEN;
    let swarm = (w.content.room_effect(w.teeming()).swarm.clone()).expect("swarm");
    let floor = (w.den().cells().into_iter())
        .filter(|&p| w.content.terrain(w.level.terrain[p]).walkable)
        .count();
    let (inside, _) = w.sleepers();
    assert!(inside.len() <= swarm.sleepers(floor), "one per four cells");
}

#[test]
fn a_dens_sleepers_are_hostile_to_the_player() {
    let content = &WARREN_DEN.content;
    let player = content.creature_id("player").expect("player");
    for c in WARREN_DEN.sleepers().0 {
        let stance = content.stance(c.creature, player);
        assert_eq!(stance, crate::content::Stance::Hostile);
    }
}

#[test]
fn a_dens_sleepers_are_never_unique() {
    let content = &WARREN_DEN.content;
    let (inside, _) = WARREN_DEN.sleepers();
    assert!(inside.iter().all(|c| !content.creature(c.creature).unique));
}

#[test]
fn a_dens_sleepers_have_no_post_to_return_to() {
    let (inside, _) = WARREN_DEN.sleepers();
    assert!(inside.iter().all(|c| c.route.is_empty()));
}

#[test]
fn a_dens_sleepers_roll_their_gear_with_the_rest() {
    let (inside, _) = WARREN_DEN.sleepers();
    assert!(inside.iter().all(|c| !c.rolls_gear));
}

#[test]
fn a_den_holds_a_hoard() {
    let w = &*WARREN_DEN;
    let den = w.den();
    assert!(w.level.objects.keys().any(|p| den.contains(*p)));
}

#[test]
fn the_same_seed_makes_the_same_den() {
    let w = &*WARREN_DEN;
    let again = crate::mapgen::generate(&w.content, ("showcase", w.seed), "warren:1", None);
    assert_eq!(again.expect("warren:1"), w.level);
}

/// Seconds that `action` takes from the player's start in `w`, the rest of the turn included.
fn seconds_of(w: &mut World, action: &Action) -> u64 {
    let before = w.state.time;
    w.apply(action);
    w.state.time.since(before).as_seconds()
}

/// The player asleep (a hex turned back on its caster, a night hag's Slumber) is unaware for as
/// long as it lasts. The action they take asleep is followed by Asleep's `player_turns` (3) lost
/// turns, a wait each, slept through; then they wake (#2674). One given during their own action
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
    assert!(crate::test_support::said_text(&w, "You wake up."));
    assert_eq!(sleeping(&w), [true; 4], "the kobolds sleep on");
    // Awake, a wait is a wait again.
    assert_eq!(seconds_of(&mut w, &Action::Wait), wait);
}

/// The lost turns are slept through: a blow during them wakes the player at once and gives back
/// the turns not yet slept (`World::roused`), so they act as soon as their action is paid for.
#[test]
fn a_blow_cuts_the_players_sleep_short() {
    let mut w = world("");
    let player = w.state.player;
    let asleep = asleep(&w);
    let def = w.content.status(asleep).clone();
    w.edit_player().effects.add(asleep, &def, 1, None);
    let wait = w.price_of(player, crate::content::ActionKind::Wait);
    let dozing = w.doze();
    assert_eq!(dozing, 3 * wait, "three waits lost");
    // Still asleep: nothing given back.
    assert_eq!(w.roused(-4 * wait), -4 * wait);
    // A blow wakes them: what is left of the lost turns comes back, never past ready.
    let kobold = at(&w, 7);
    w.hurt(player, 1, Harm::Actor(kobold), &mut Vec::new());
    assert!(!w.asleep(player));
    assert_eq!(
        w.roused(-4 * wait),
        -wait,
        "the action itself is still to pay"
    );
    assert_eq!(w.roused(-4 * wait), -4 * wait, "given back once");
    w.edit_player().effects.add(asleep, &def, 1, None);
    w.doze();
    w.edit_player().effects.remove(asleep);
    assert_eq!(w.roused(-wait), 0, "the action paid: ready at once");
    // The doze's end wakes no one twice.
    w.doze_ends();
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
    assert!(crate::test_support::said_text(&w, "You wake up."));
    assert!(
        took < 4 * wait,
        "woken before the doze ran out: {took} of {}",
        4 * wait
    );
}

/// A blow wakes the player before their next action would, and says so.
#[test]
fn a_blow_wakes_the_player() {
    let mut w = world("");
    let player = w.state.player;
    let asleep = asleep(&w);
    let def = w.content.status(asleep).clone();
    w.edit_player().effects.add(asleep, &def, 1, None);
    let kobold = at(&w, 7);
    w.hurt(player, 1, Harm::Actor(kobold), &mut Vec::new());
    assert!(!w.state.player().effects.has(asleep));
    assert!(crate::test_support::said_text(&w, "You wake up."));
}

#[test]
fn a_sleeper_still_wakes_to_a_fellow_s_loud_step() {
    // Creatures pay no heed to the calm sounds of their own side, but a sleeper listens to all:
    // `b`'s step of 40 beside `a`, heard loud, wakes `a`.
    let mut w = world("");
    keen(&mut w);
    let b = at(&w, 10);
    w.state.actors.get_mut(&b).expect("b").pos = Pos::new(8, 3);
    w.spread_noise(Noise {
        kind: SoundKind::Footsteps,
        maker: Some(b),
        ..noise(&w, 8, 40)
    });
    assert!(!sleeps(&w, 7), "a woke");
}
