//! The hearing check (`world/turn/hearing.rs`) on the built-in content: the design's dice
//! exactly (§5.1), each term of the passive, the stages' cells and the pick, the player's
//! markers on the picked cell, the sleepers' loud wake, and saves and replays.

use crate::action::parse_actions;
use crate::check;
use crate::content::ContentFiles;
use crate::noise::{self, Noise, Reached, SoundKind, Volume};
use crate::replay::Replay;
use crate::skills::Trained;
use crate::stats::{AVERAGE, PerStat, Stat, Stats};
use crate::test_support::{draws, ungrade};
use crate::world::*;

/// A dark hall: the player at the west end, a goblin at `g` (8, 1); below a closed door, a
/// room.
const HALL: &str = "\
##############
#@......g....#
#............#
#####+########
#............#
##############
";

/// The built-in content with [`HALL`], every actor's scores average and no skill (even sides:
/// every modifier 0), the goblin's own ears kept.
fn world() -> World {
    fixture(true)
}

/// [`world`], its actors as the content made them unless `even`.
fn fixture(even: bool) -> World {
    let mut files = ContentFiles::builtin();
    files.insert(
        "levels/test_hearing.toml",
        &format!(
            "name = \"Test\"\nmap = '''\n{HALL}'''\n\
             [legend]\n\"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
             \"g\" = {{ terrain = \"floor\", creature = \"goblin\" }}\n\
             \"+\" = {{ terrain = \"door_closed\" }}\n"
        ),
    );
    files.insert(
        "scenarios/test_hearing.toml",
        "name = \"T\"\nstart_level = \"test_hearing\"\n",
    );
    let content = Arc::new(Content::load(&files).expect("fixture content is valid"));
    let mut w = World::new(content, "test_hearing", None).expect("world");
    if !even {
        return w;
    }
    ungrade(&mut w);
    for actor in w.state.actors.values_mut() {
        actor.stats = Stats::new(PerStat::splat(AVERAGE), PerStat::splat(AVERAGE));
        actor.skills = Default::default();
    }
    w
}

/// The player's perception, computed afresh.
fn look(w: &mut World) {
    *w.perception = crate::perception::Perception::compute(&w.state, &w.content, &mut w.lights);
}

fn goblin(w: &World) -> ActorId {
    (w.state.actors.values())
        .find(|a| a.kind == ActorKind::Creature)
        .expect("the goblin")
        .id
}

fn put(w: &mut World, id: ActorId, at: Pos) {
    w.state.actors.get_mut(&id).expect("actor").pos = at;
}

fn score(w: &mut World, id: ActorId, stat: Stat, value: u8) {
    let actor = w.state.actors.get_mut(&id).expect("actor");
    let mut scores = PerStat::splat(AVERAGE);
    for s in Stat::ALL {
        scores[s] = actor.stats.score(s);
    }
    scores[stat] = value;
    actor.stats = Stats::new(scores, scores);
}

fn train(w: &mut World, id: ActorId, skill: &str, value: u16) {
    let skill = w.content.skill_id(skill).expect("skill");
    let skills = &mut w.state.actors.get_mut(&id).expect("actor").skills;
    let mut all: Vec<_> = skills.iter().filter(|(s, _)| *s != skill).collect();
    all.push((skill, Trained { value, marks: 0 }));
    *skills = all.into_iter().collect();
}

/// A step of `loudness` by `maker` at `at`, and the goblin it reached where it stands.
fn step(w: &World, maker: Option<ActorId>, at: Pos, loudness: u16) -> (Noise, Reached) {
    let noise = Noise {
        kind: SoundKind::Footsteps,
        at,
        loudness,
        maker,
    };
    let reached = noise::hearers(&w.state, &w.content, noise);
    let r = *reached
        .iter()
        .find(|r| r.id == goblin(w))
        .expect("it reaches the goblin");
    (noise, r)
}

/// The goblin's modifier and the number it needs, for a step of the player's.
fn odds(w: &World, at: Pos, loudness: u16) -> (i32, i32) {
    let (noise, r) = step(w, Some(w.state.player), at, loudness);
    w.hearing_odds(r, noise).expect("the rules are on")
}

#[test]
fn the_dice_are_the_designs() {
    let mut w = world();
    let (player, g) = (w.state.player, goblin(&w));
    // The goblin: Willpower 8 (−1), ears 0.
    score(&mut w, g, Stat::Willpower, 8);
    // An untrained step of 60, 3 cells off: needed 5 against −1.
    put(&mut w, player, Pos::new(5, 1));
    let (modifier, needed) = odds(&w, Pos::new(5, 1), 60);
    assert_eq!((modifier, needed), (-1, 4));
    assert_eq!(check::ways(modifier, needed), 138, "heard 138 in 144");
    assert_eq!(
        check::ways(modifier, needed + 5),
        108,
        "clear on 10 or more"
    );
    assert_eq!(check::ways(modifier, needed + 10), 55, "loud on 15 or more");
    // A level-1 thief's step beside it: Dexterity +1, Quiet +12 at Stealth 17.
    score(&mut w, player, Stat::Dexterity, 12);
    train(&mut w, player, "stealth", 17);
    put(&mut w, player, Pos::new(7, 1));
    let (modifier, needed) = odds(&w, Pos::new(7, 1), 60);
    assert_eq!(needed - modifier, 14, "needed 14 on the dice");
    assert_eq!(check::ways(modifier, needed), 66, "heard 46 %");
    assert_eq!(check::ways(modifier, needed + 10), 1, "loud only on a 24");
}

#[test]
fn the_passive_counts_distance_and_dexterity_and_no_dexterity_for_a_trap() {
    let mut w = world();
    let player = w.state.player;
    score(&mut w, player, Stat::Dexterity, 14);
    put(&mut w, player, Pos::new(5, 1));
    // Distance: (cells − 3) × 2; beside it, −4.
    let (_, at_three) = odds(&w, Pos::new(5, 1), 60);
    let (_, beside) = odds(&w, Pos::new(7, 1), 60);
    assert_eq!(at_three - beside, 4, "−4 beside");
    // Dexterity counts for a step of the player's (+2), none for a trap's noise.
    let (made, r) = step(&w, Some(player), Pos::new(5, 1), 60);
    let (trap, _) = step(&w, None, Pos::new(5, 1), 60);
    let with = w.hearing_odds(r, made).expect("on").1;
    let without = w.hearing_odds(r, trap).expect("on").1;
    assert_eq!(with - without, 2);
    // Quiet counts on steps and doors only, never on a voice.
    train(&mut w, player, "stealth", 100);
    let voice = Noise {
        kind: SoundKind::Voice,
        ..made
    };
    let stepped = w.hearing_odds(r, made).expect("on").1;
    let spoke = w.hearing_odds(r, voice).expect("on").1;
    assert_eq!(stepped - spoke, 16, "Quiet +16 at Stealth 100");
}

#[test]
fn quiet_talents_count_on_steps_and_doors_as_the_design_s_table() {
    // §9.3: a level-1 thief's step beside a goblin, 14 needed on the dice (heard 46 %); Light
    // step +2 (31 %), Silent tread (burdened) +4 (19 %), both +6 (10 %); Heavy-footed −2.
    let mut w = world();
    let (player, g) = (w.state.player, goblin(&w));
    score(&mut w, g, Stat::Willpower, 8);
    score(&mut w, player, Stat::Dexterity, 12);
    train(&mut w, player, "stealth", 17);
    put(&mut w, player, Pos::new(7, 1));
    let dice = |w: &World, kind| {
        let (step, r) = step(w, Some(w.state.player), Pos::new(7, 1), 60);
        let noise = Noise { kind, ..step };
        let (modifier, needed) = w.hearing_odds(r, noise).expect("on");
        needed - modifier
    };
    let heard = |w: &World| check::ways(0, dice(w, SoundKind::Footsteps));
    assert_eq!(heard(&w), 66);
    let talents = |ids: &[&str]| {
        let mut w = w.clone();
        for id in ids {
            w.player_mut().talents.take(id, None);
        }
        w
    };
    let light = talents(&["light_step"]);
    assert_eq!(dice(&light, SoundKind::Footsteps), 16);
    assert_eq!(heard(&light), 45, "31 %");
    let tread = talents(&["silent_tread"]);
    assert_eq!(heard(&tread), 28, "19 %");
    let both = talents(&["light_step", "silent_tread"]);
    assert_eq!(heard(&both), 15, "10 %");
    let heavy = talents(&["heavy_footed"]);
    assert_eq!(dice(&heavy, SoundKind::Footsteps), 12);
    // Doors as steps; never another noise (an attack's, a voice).
    for kind in [SoundKind::DoorOpened, SoundKind::DoorClosed] {
        assert_eq!(dice(&both, kind), dice(&w, kind) + 6);
    }
    for kind in [SoundKind::Fighting, SoundKind::Voice] {
        assert_eq!(dice(&both, kind), dice(&w, kind));
    }
}

#[test]
fn a_closed_door_s_muffle_counts_as_cells() {
    let mut w = world();
    let (player, g) = (w.state.player, goblin(&w));
    // The goblin above the door (5, 2), a step below it (5, 4): 2 cells and a door of 30.
    put(&mut w, g, Pos::new(5, 1));
    put(&mut w, player, Pos::new(5, 4));
    let (noise, r) = step(&w, Some(player), Pos::new(5, 4), 90);
    assert_eq!(r.loudness, 90 - 30 - 30, "three steps and the muffle");
    let needed = w.hearing_odds(r, noise).expect("on").1;
    let rules = w.content.surprise().and_then(|s| s.notice).expect("on");
    let heard = w.content.surprise().and_then(|s| s.heard).expect("on");
    // Six cells' worth: the most the distance gives.
    assert_eq!(
        needed,
        rules.base + rules.distance(6, false) + heard.loudness(90)
    );
}

#[test]
fn each_stage_picks_among_its_cells_never_a_wall_the_listener_or_one_it_sees() {
    let mut w = world();
    let (player, g) = (w.state.player, goblin(&w));
    // The goblin at (8, 1) hears something at (9, 1); the player stands out of the way.
    put(&mut w, player, Pos::new(12, 2));
    let at = Pos::new(9, 1);
    let mut picked = std::collections::BTreeMap::<Volume, std::collections::BTreeSet<Pos>>::new();
    for turn in 0..200 {
        w.state.turn = turn;
        for v in Volume::ALL {
            picked.entry(v).or_default().insert(w.guess(g, at, v));
        }
    }
    assert_eq!(picked[&Volume::Loud], [at].into());
    let clear = &picked[&Volume::Clear];
    assert!(
        clear.iter().all(|p| p.x == at.x || p.y == at.y),
        "{clear:?}"
    );
    assert!(!clear.contains(&Pos::new(8, 1)), "never its own cell");
    assert!(!clear.contains(&Pos::new(9, 0)), "never a wall");
    assert_eq!(clear.len(), 3, "the source, east, and south: {clear:?}");
    let faint = &picked[&Volume::Faint];
    assert!(
        faint.iter().all(|p| p.chebyshev(at) <= 1 && p.y >= 1),
        "{faint:?}"
    );
    assert_eq!(
        faint.len(),
        5,
        "the 3×3 but its cell and the walls: {faint:?}"
    );
    // An unseen character's cell is always among them; a seen one's never.
    put(&mut w, player, Pos::new(10, 2));
    let seen = w.sees_now(g, player);
    let cells: std::collections::BTreeSet<Pos> = (0..200)
        .map(|turn| {
            w.state.turn = turn;
            w.guess(g, at, Volume::Faint)
        })
        .collect();
    assert_eq!(cells.contains(&Pos::new(10, 2)), !seen, "seen: {seen}");
}

#[test]
fn the_player_hears_a_creature_on_the_picked_cell_and_a_save_shows_the_same() {
    let mut w = world();
    let (player, g) = (w.state.player, goblin(&w));
    // The goblin beyond the door, the player above it: they do not see each other.
    put(&mut w, g, Pos::new(5, 4));
    put(&mut w, player, Pos::new(5, 1));
    look(&mut w);
    assert!(!w.perception.shows(g), "unseen");
    let mut heard = None;
    for x in [6, 7, 8, 9, 10, 9, 8, 7, 6, 5, 4, 3, 2] {
        w.player_mut().heard.clear();
        put(&mut w, g, Pos::new(x, 4));
        w.make_step_noise(g, Pos::new(x, 4), false);
        if let Some(h) = w.state.player().heard.first().copied() {
            heard = Some(h);
            break;
        }
    }
    let h = heard.expect("the player hears the goblin");
    assert_eq!(h.source.y, 4);
    assert!(!h.seen);
    assert!(noise::guess_cells(w.state.current(), &w.content, h.source, h.volume).contains(&h.at));
    look(&mut w);
    let sounds = w.perception().sounds().to_vec();
    assert_eq!(sounds.len(), 1, "{sounds:?}");
    assert_eq!((sounds[0].pos, sounds[0].volume), (h.at, h.volume));
    // Recomputed from a save: the same markers, and no draw.
    let before = draws(&w);
    let b = World::from_state(w.content.clone(), w.state().clone()).expect("restores");
    assert_eq!(b.perception().sounds(), sounds.as_slice());
    assert_eq!(draws(&b), before);
}

#[test]
fn a_den_sleeper_wakes_only_on_a_loud_hearing() {
    let w = world();
    let g = goblin(&w);
    // Outside a den: any stage wakes a sleeper (it is not asleep here: nothing wakes).
    assert!(!w.wakes_to(g, Volume::Loud), "awake already");
    let teeming = w.content.room_effects().id("teeming").expect("teeming");
    let swarm = (w.content.room_effect(teeming).swarm.clone()).expect("a swarm");
    assert_eq!(swarm.wake, Volume::Loud);
    assert!(Volume::Clear < swarm.wake && Volume::Loud >= swarm.wake);
}

#[test]
fn the_ears_are_the_types_old_thresholds_turned() {
    let content = crate::test_support::builtin();
    let ears = |id: &str| content.creature(content.creature_id(id).expect(id)).ears;
    // (12 − hearing) ÷ 2, rounded down: the player's 10, a goblin's 12, a kobold's 15, a cat's 6.
    assert_eq!(ears("player"), Some(1));
    assert_eq!(ears("goblin"), Some(0));
    assert_eq!(ears("kobold"), Some(-2));
    assert_eq!(ears("cat"), Some(3));
}

#[test]
fn hearing_replays_and_restores() {
    let actions = "move:E move:E move:E wait wait move:W move:W wait wait wait";
    let mut a = fixture(false);
    let mut replay = Replay::new(&a);
    for action in parse_actions(actions).expect("actions") {
        a.apply(&action);
        replay.push(&action, &a);
    }
    let played = replay.run(a.content.clone()).expect("replay verifies");
    assert_eq!(played.state(), a.state());
    let mut b = World::from_state(a.content.clone(), a.state().clone()).expect("restores");
    assert_eq!(b.perception().sounds(), a.perception().sounds());
    for _ in 0..10 {
        a.apply(&Action::Wait);
        b.apply(&Action::Wait);
    }
    assert_eq!(a.state(), b.state());
}

#[test]
fn each_step_a_goblin_misses_trains_stealth() {
    let mut w = world();
    let (player, g) = (w.state.player, goblin(&w));
    // A level-1 thief beside it: heard about half the time.
    score(&mut w, player, Stat::Dexterity, 12);
    train(&mut w, player, "stealth", 17);
    put(&mut w, player, Pos::new(7, 1));
    let stealth = w.content.skill_id("stealth").expect("stealth");
    let marks = |w: &World| w.state.player().skills.get(stealth).map_or(0, |t| t.marks);
    let (mut heard, mut missed) = (0, 0);
    for turn in 0..200 {
        w.state.turn = turn;
        w.state.actors.get_mut(&g).expect("goblin").heard.clear();
        w.make_step_noise(player, Pos::new(7, 1), false);
        if w.state.actors[&g].heard.is_empty() {
            missed += 1;
        } else {
            heard += 1;
        }
    }
    assert!(heard > 0 && missed > 0, "{heard} heard, {missed} missed");
    assert!(marks(&w) > 0, "missed steps train Stealth");
}
