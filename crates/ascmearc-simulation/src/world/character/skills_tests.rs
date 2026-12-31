//! Skills in the world: what trained skills give (dodging, stealth, listen,
//! balance, survival), that untrained ones give nothing and are never perceived, training marks
//! on use, saves, and replays.

use crate::action::parse_actions;
use crate::content::ContentFiles;
use crate::noise::{self, Act, Noise, SoundKind};
use crate::object::Stack;
use crate::skills::{Effect, SkillId};
use crate::test_support::{
    CONTENT, Scene, draws, plain_marks, replays_and_saves, rig_trial, rigged_stream, scene,
    times_said, trained,
};
use crate::world::turn::scratch::Long;
use crate::world::*;

/// A lit yard: the player in a corner, a peaceful rat standing in the far one.
fn yard() -> Scene {
    let yard = scene(
        "
################
#@.............#
#..............#
#..............#
#.............r#
################",
    );
    yard.legend('r', "creature = \"rat\", faction = \"peaceful\"")
}

/// A lit pit: the player beside a hostile rat.
fn pit() -> Scene {
    scene("#####\n#@r.#\n#####").legend('r', "creature = \"rat\"")
}

/// A dark room: a peaceful rat paces near the player, who cannot see it.
fn dark() -> Scene {
    let room = scene("##########\n#@.......#\n#........#\n#...r....#\n##########");
    let rat = "creature = \"rat\", faction = \"peaceful\", route = \"E2 W2\"";
    room.level("ambient = [0, 0, 0, 0]").legend('r', rat)
}

/// A lit corridor: the player, a hidden arrow trap two cells east, and a peaceful rat standing on
/// another hidden one beyond.
fn snares() -> Scene {
    let snares = scene("#########\n#@.a..R.#\n#########").legend('a', "trap = \"arrow\"");
    snares.legend(
        'R',
        "creature = \"rat\", faction = \"peaceful\", trap = \"arrow\"",
    )
}

/// A corridor with a closed door east of the player and a floor beyond it.
fn doorway() -> Scene {
    scene("#######\n#@+...#\n#######").legend('+', "terrain = \"door_closed\"")
}

/// `scene` with every mark rule's chance 100 (the player of a test level has no character:
/// average stats, untrained in everything).
fn certain(scene: Scene) -> Scene {
    let skills = ContentFiles::builtin().table_text("skills");
    let skills = every_chance_certain(&skills);
    scene
        .without("data/skills/")
        .file("data/skills.toml", &skills)
}

/// `text` with every `chance = N` made `chance = 100`.
fn every_chance_certain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("chance = ") {
        let (before, after) = rest.split_at(at + "chance = ".len());
        out.push_str(before);
        out.push_str("100");
        rest = after.trim_start_matches(|c: char| c.is_ascii_digit());
    }
    out.push_str(rest);
    out
}

fn skill(w: &World, id: &str) -> SkillId {
    w.content().skill_id(id).expect("a skill")
}

/// The player trained in skill `id` at `value` (untrained with `None`).
fn set(w: &mut World, id: &str, value: Option<u8>) {
    trained(w, id, value);
}

/// What the player's skills give of `effect`.
fn gives(w: &World, effect: Effect) -> i32 {
    w.state.player().skill_effect(&w.content, effect)
}

fn value(w: &World, id: &str) -> Option<u16> {
    w.state.player().skills.value(skill(w, id))
}

/// The training marks the player's skill `id` has gathered; `None` if untrained.
fn marks(w: &World, id: &str) -> Option<u8> {
    (w.state.player().skills.get(skill(w, id))).map(|t| t.marks)
}

/// The training stream rigged so its next `chance` percent draw comes out `wins`.
fn rig_mark(w: &mut World, chance: u32, wins: bool) {
    w.state.training = rigged_stream("training", |r| r.chance(chance) == wins);
}

/// The dark room, the player trained in Listen at 5, rigged so the pacing rat is heard in the
/// first turn of `action` (news then), and again, no news, in the second: the first turn taken.
fn overheard_next(action: &Action) -> World {
    let mut w = certain(dark()).world();
    set(&mut w, "listen", Some(5));
    rig_trial(
        &mut w,
        |c| {
            c.apply(action);
            let heard = !c.perception().sounds().is_empty();
            let lines = c.messages().len();
            c.apply(action);
            (heard, lines)
        },
        |c, (heard, lines)| {
            heard && !c.perception().sounds().is_empty() && c.messages().len() == lines
        },
    );
    w.apply(action);
    w
}

#[test]
fn the_player_perceives_their_own_trained_skills() {
    let mut w = yard().world();
    assert!(w.perception().own_skills().is_empty(), "untrained in all");
    set(&mut w, "stealth", Some(0));
    set(&mut w, "dodging", Some(42));
    let own: Vec<(String, u16)> = (w.perception().own_skills().iter())
        .map(|s| (w.content().skill(s.skill).id.clone(), s.value))
        .collect();
    // Trained at 0 is shown (it is not untrained); in skill order.
    assert_eq!(own, [("dodging".into(), 42), ("stealth".into(), 0)]);
}

#[test]
fn a_passive_skill_is_no_ability_and_one_used_as_an_action_is_that_ability() {
    use crate::ability::Ability;
    let mut w = yard().world();
    let own = |w: &World| -> Vec<Ability> {
        (w.perception().abilities().into_iter())
            .map(|a| a.ability)
            .collect()
    };
    let without = own(&w);
    set(&mut w, "knowledge", Some(18));
    assert_eq!(own(&w), without, "Knowledge is passive");
    set(&mut w, "open_lock", Some(18));
    let gained: Vec<Ability> = (own(&w).into_iter())
        .filter(|a| !without.contains(a))
        .collect();
    // No lock is beside them, so the menu leaves it out.
    assert_eq!(gained, []);
    assert!(Ability::PickLock.had_by(w.state.player(), w.content()));
}

#[test]
fn a_creatures_skills_are_never_perceived() {
    // The shaman has some, the player none of its.
    let mut w = (pit().legend('r', "creature = \"kobold+shaman\"")).world();
    let shaman = crate::test_support::actor_at(&w, 2, 1);
    assert!(!w.state.actors[&shaman].skills.is_empty());
    set(&mut w, "dodging", Some(42));
    let mine: Vec<SkillId> = (w.perception().own_skills().iter())
        .map(|s| s.skill)
        .collect();
    assert_eq!(mine, [skill(&w, "dodging")]);
}

#[test]
fn dodging_adds_its_dodge_to_defence() {
    let mut w = yard().world();
    let bare = w.perception().own_defence();
    set(&mut w, "dodging", Some(0));
    assert_eq!(w.perception().own_defence(), bare);
    set(&mut w, "dodging", Some(100));
    let dodge = gives(&w, Effect::Dodge);
    assert!(dodge > 0);
    assert_eq!(w.perception().own_defence(), bare + dodge);
    let defence = w.defence_of(w.state.player);
    assert_eq!(defence.bonus(crate::combat::Category::Dodge), dodge);
}

#[test]
fn stealth_is_quiet_on_the_hearing_check_and_no_part_of_a_noise() {
    // Its Quiet is a term of the listener's check (`world/turn/hearing.rs`).
    let mut w = doorway().world();
    let acts = [
        Act::Step(Pos::new(1, 1)),
        Act::Attack(crate::action::AttackKind::Melee),
        Act::OpenDoor(Pos::new(2, 1)),
    ];
    let loud = |w: &World| {
        acts.map(|act| {
            let (level, me) = (w.state.current(), w.state.player());
            let made = noise::noise(&w.content, level, me, Burden::Unburdened, act);
            made.expect("a noise").loudness
        })
    };
    let unskilled = loud(&w);
    assert_eq!(gives(&w, Effect::Quiet), 0);
    set(&mut w, "stealth", Some(200));
    assert!(gives(&w, Effect::Quiet) > 0);
    assert_eq!(loud(&w), unskilled);
}

#[test]
fn listen_adds_to_the_hearing_check_with_the_ears() {
    let mut w = yard().world();
    let listen = |w: &World| w.state.player().listen(&w.content).expect("ears");
    let ears = listen(&w);
    set(&mut w, "listen", Some(100));
    assert!(gives(&w, Effect::Listen) > 0);
    assert_eq!(listen(&w), ears + gives(&w, Effect::Listen));
    // A deer's own over its ears.
    let content = CONTENT.clone();
    let deer = content.creature_id("deer").expect("deer");
    let def = content.creature(deer);
    let skilled = def.skill_effect(&content, Effect::Listen);
    assert!(skilled > 0);
    let mut actor = w.state.player().clone();
    actor.edit(&content).creature = deer;
    actor.edit(&content).skills = def.skills.clone();
    let ears = def.ears.expect("a deer has ears");
    assert_eq!(actor.listen(&content), Some(ears + skilled));
}

#[test]
fn balance_eases_the_burdens_slowdown() {
    let mut w = yard().world();
    let player = w.state.player;
    let light = w.price_of(player, ActionKind::Wait);
    for (shirts, burden) in [
        (0, Burden::Unburdened),
        (2, Burden::Burdened),
        (4, Burden::Strained),
    ] {
        crate::test_support::outfit(&mut w, player, []);
        if shirts > 0 {
            crate::test_support::gives(&mut w, "chain_mail", shirts);
        }
        assert_eq!(w.load_of(player).burden(), burden);
        let [none, zero, half, full] = [None, Some(0), Some(50), Some(100)].map(|balance| {
            set(&mut w, "balance", balance);
            w.price_of(player, ActionKind::Wait)
        });
        assert_eq!(none, zero, "{burden:?}");
        if shirts == 0 {
            assert_eq!([none, half, full], [light; 3], "nothing to ease");
        } else {
            assert!(light < full && full < half && half < none, "{burden:?}");
        }
    }
}

#[test]
fn survival_shortens_journeys_on_the_overworld_only() {
    let prices = |w: &mut World, terrain: &str| {
        let onto = w.content.terrain_id(terrain).expect("terrain");
        let onto = w.content.terrain(onto).clone();
        [None, Some(50), Some(100)].map(|survival| {
            set(w, "survival", survival);
            w.step_price(w.state.player, &onto, false)
        })
    };
    let [none, half, full] = prices(&mut crate::test_support::world("world"), "road");
    assert!(full < half && half < none, "{full} {half} {none}");
    let [none, half, full] = prices(&mut yard().world(), "floor");
    assert_eq!((half, full), (none, none));
}

#[test]
fn an_untrained_skill_never_trains() {
    let mut w = certain(dark()).world();
    w.apply(&Action::Move(Dir::E));
    assert_eq!(value(&w, "stealth"), None);
}

#[test]
fn a_step_no_one_is_near_enough_to_hear_trains_no_stealth() {
    // The rat stands 12 cells off; a step carries 6.
    let mut w = certain(yard()).world();
    set(&mut w, "stealth", Some(0));
    w.apply(&Action::Move(Dir::E));
    assert_eq!(marks(&w, "stealth"), Some(0));
}

#[test]
fn a_step_that_goes_unheard_within_earshot_trains_stealth_in_silence() {
    // Within earshot of a rat that does not see the player (the dark room), a master of Stealth's
    // step it fails to hear: a mark, which raises nothing by itself and is not said.
    let mut w = certain(dark()).world();
    set(&mut w, "stealth", Some(200));
    let nimble = crate::stats::PerStat::splat(20);
    w.edit_player().stats = crate::stats::Stats::new(nimble, nimble);
    w.apply(&Action::Move(Dir::E));
    assert_eq!(marks(&w, "stealth"), Some(1));
    assert_eq!(value(&w, "stealth"), Some(200), "marks wait for a roll");
    assert_eq!(times_said(&w, "Your stealth improves."), 0);
    // Waiting is no sneaking.
    w.apply(&Action::Wait);
    assert_eq!(marks(&w, "stealth"), Some(1));
}

#[test]
fn hearing_something_new_trains_listen() {
    let w = heard_once();
    assert_eq!(marks(&w, "listen"), Some(1));
    assert_eq!(value(&w, "listen"), Some(5));
}

#[test]
fn a_rest_with_no_sound_trains_listen_nothing() {
    let mut quiet = certain(yard()).world();
    set(&mut quiet, "listen", Some(5));
    quiet.apply_halted(&Action::Rest, 1);
    assert_eq!(marks(&quiet, "listen"), Some(0));
}

/// The dark room with the pacing rat heard this turn, so heard again it is no news.
fn heard_once() -> World {
    let mut w = certain(dark()).world();
    set(&mut w, "listen", Some(5));
    rig_trial(
        &mut w,
        |c| c.apply(&Action::Wait),
        |c, _| !c.perception().sounds().is_empty(),
    );
    w.apply(&Action::Wait);
    w
}

#[test]
fn a_sound_that_is_no_news_marks_listen_while_waiting() {
    let mut w = heard_once();
    let before = marks(&w, "listen").expect("trained");
    w.action.long = Long::Search;
    w.hear();
    assert_eq!(marks(&w, "listen"), Some(before + 1));
}

#[test]
fn a_sound_that_is_no_news_marks_nothing_when_not_waiting() {
    let mut w = heard_once();
    let before = marks(&w, "listen").expect("trained");
    w.action.long = Long::None;
    w.hear();
    assert_eq!(marks(&w, "listen"), Some(before));
}

#[test]
fn untrained_ears_overhear_without_a_mark() {
    let mut untrained = certain(dark()).world();
    untrained.action.long = Long::Search;
    untrained.hear();
    assert_eq!(marks(&untrained, "listen"), None);
}

// Through `apply`: a wait and a search are one action, and a turn of it is waiting. A
// sound heard that is no news is not said: only Overhear marks Listen then.
#[test]
fn a_sound_heard_again_while_waiting_trains_listen() {
    let mut w = overheard_next(&Action::Wait);
    let before = marks(&w, "listen");
    w.apply(&Action::Wait);
    assert!(marks(&w, "listen") > before);
}

#[test]
fn a_sound_heard_again_while_searching_trains_listen() {
    let mut w = overheard_next(&Action::Search(1));
    let before = marks(&w, "listen");
    w.apply(&Action::Search(1));
    assert!(marks(&w, "listen") > before);
}

#[test]
fn a_hidden_trap_going_off_trains_detect_traps() {
    let mut w = certain(snares()).world();
    set(&mut w, "detect_traps", Some(0));
    crate::test_support::rig(&mut w, "search/passive/3,1", |rng| {
        crate::combat::roll_natural(rng) == 2
    });
    w.apply(&Action::Move(Dir::E));
    assert_eq!(marks(&w, "detect_traps"), Some(0));
    w.apply(&Action::Move(Dir::E));
    assert!(
        marks(&w, "detect_traps") >= Some(1),
        "the trap under the player"
    );
    // Untrained, nothing is marked.
    let mut w = certain(snares()).world();
    w.apply(&Action::Move(Dir::E));
    w.apply(&Action::Move(Dir::E));
    assert_eq!(marks(&w, "detect_traps"), None);
}

/// A turn passes without a search (a wait is one): a rest of one turn.
fn turn_of_rest(w: &mut World) {
    w.rest_until(w.time() + Duration::seconds(6), &mut Vec::new());
}

/// The snares with the rat in view, the training stream's next even draw rigged to `wins`:
/// what Detect traps holds once the hidden trap under the rat goes off.
fn sprung_under_the_rat(wins: bool) -> Option<u8> {
    let mut w = certain(snares()).world();
    set(&mut w, "detect_traps", Some(0));
    turn_of_rest(&mut w);
    rig_mark(&mut w, 50, wins);
    let rat = *(w.state.actors.keys())
        .find(|&&id| id != w.state.player)
        .expect("rat");
    let at = w.state.actors[&rat].pos;
    w.spring_trap(at, rat, &mut Vec::new());
    marks(&w, "detect_traps")
}

#[test]
fn a_hidden_trap_under_a_creature_the_player_sees_trains_detect_traps_when_its_draw_wins() {
    assert_eq!(sprung_under_the_rat(true), Some(1));
}

#[test]
fn a_hidden_trap_under_a_creature_the_player_sees_trains_nothing_when_its_draw_loses() {
    assert_eq!(sprung_under_the_rat(false), Some(0));
}

#[test]
fn searching_trains_detect_traps_and_spot() {
    let mut w = certain(snares()).world();
    set(&mut w, "detect_traps", Some(0));
    set(&mut w, "spot", Some(0));
    w.apply(&Action::Search(1));
    assert!(marks(&w, "detect_traps") >= Some(1));
    assert!(marks(&w, "spot") >= Some(1));
}

/// The bites of the giant rat at the player in `out`: what each came to.
fn bites(w: &World, out: &crate::world::Outcome) -> Vec<crate::combat::Strike> {
    (out.events.iter())
        .filter_map(|e| match e {
            Event::Attacked {
                target,
                strike: Some(s),
                ..
            } if *target == w.state.player => Some(*s),
            _ => None,
        })
        .collect()
}

/// The pit with the player at Dodging `dodging` (no armour, average stats) and 1000 hit
/// points, noticed by the rat, rigged so every bite of the next wait comes to `came`: then the
/// wait, and how many bites there were.
fn bitten_at(dodging: u8, came: crate::combat::Strike) -> (World, usize) {
    let mut w = certain(pit()).world();
    set(&mut w, "dodging", Some(dodging));
    w.player_mut().hp = 1000;
    crate::test_support::noticed(&mut w);
    let every = |c: &World, out: &crate::world::Outcome| {
        let bites = bites(c, out);
        !bites.is_empty() && bites.iter().all(|&b| b == came)
    };
    rig_trial(&mut w, |c| c.apply(&Action::Wait), |c, out| every(c, &out));
    let out = w.apply(&Action::Wait);
    assert!(every(&w, &out));
    let n = bites(&w, &out).len();
    (w, n)
}

const DODGED: crate::combat::Strike = crate::combat::Strike::Missed {
    by: Some(crate::combat::Category::Dodge),
};
const MISSED: crate::combat::Strike = crate::combat::Strike::Missed { by: None };

#[test]
fn a_dodged_attack_trains_dodging() {
    // Defence 31 against a giant rat: the misses that would have hit an unarmoured, motionless
    // target are dodges.
    let (w, dodged) = bitten_at(u8::MAX, DODGED);
    assert_eq!(marks(&w, "dodging"), Some(dodged as u8), "a mark a dodge");
}

#[test]
fn acting_under_a_load_trains_balance() {
    let mut w = certain(yard()).world();
    set(&mut w, "balance", Some(0));
    let mail = w.content.object_id("chain_mail").expect("chain mail");
    let pack = vec![Stack::one(mail); 2];
    let c = w.content.clone();
    (w.edit_player().inventory).set_stacks(pack.clone(), &c);
    w.apply(&Action::Wait);
    assert_eq!(marks(&w, "balance"), Some(0), "waiting trains nothing");
    w.apply(&Action::Move(Dir::E));
    assert_eq!(marks(&w, "balance"), Some(1));
    // Unburdened, steps train nothing.
    let c = w.content.clone();
    (w.edit_player().inventory).set_stacks(Vec::new(), &c);
    w.apply(&Action::Move(Dir::E));
    assert_eq!(marks(&w, "balance"), Some(1));
    // A dwarf's Burdened costs nothing, so it trains nothing either.
    let mut dwarf = certain(yard()).character("dwarf,ascetic").world();
    assert!(value(&dwarf, "balance").is_some(), "ascetics know balance");
    let player = dwarf.state.player;
    let c = dwarf.content.clone();
    (dwarf.edit_actor(player).expect("player").inventory).set_stacks(pack, &c);
    assert_eq!(dwarf.load_of(player).burden(), Burden::Burdened);
    dwarf.apply(&Action::Move(Dir::E));
    assert_eq!(marks(&dwarf, "balance"), Some(0));
}

#[test]
fn journeys_train_survival() {
    let mut w = certain(scene("")).world_of("world");
    plain_marks(&mut w);
    assert!(value(&w, "survival").is_some(), "the ranger knows survival");
    // Along the road and back.
    let mut moved = 0;
    for dir in [Dir::E, Dir::W, Dir::N, Dir::S] {
        let before = w.player_pos();
        w.apply(&Action::Move(dir));
        moved += usize::from(w.player_pos() != before);
    }
    assert!(moved > 0);
    assert_eq!(marks(&w, "survival"), Some(moved as u8));
}

#[test]
fn a_skill_use_draws_from_the_training_stream_and_never_from_gameplay() {
    let mut w = yard().world();
    set(&mut w, "stealth", Some(0));
    let (gameplay, training) = (draws(&w), w.state.training.clone());
    w.train(crate::skills::Use::Sneak);
    assert_eq!(draws(&w), gameplay, "the gameplay stream is untouched");
    assert_ne!(w.state.training, training);
}

#[test]
fn a_mark_gathers_for_the_next_roll_and_raises_nothing() {
    // The built-in chance: stealth gets a mark 15 % of the time; this draw wins.
    let mut w = yard().world();
    set(&mut w, "stealth", Some(0));
    rig_mark(&mut w, 15, true);
    w.train(crate::skills::Use::Sneak);
    let trained = (w.state.player().skills.get(skill(&w, "stealth"))).expect("trained");
    assert_eq!((trained.marks, trained.value), (1, 0));
}

#[test]
fn a_skill_use_whose_draw_loses_marks_nothing() {
    let mut w = yard().world();
    set(&mut w, "stealth", Some(0));
    rig_mark(&mut w, 15, false);
    w.train(crate::skills::Use::Sneak);
    assert_eq!(marks(&w, "stealth"), Some(0));
}

#[test]
fn a_use_no_skill_trains_on_changes_nothing() {
    let mut w = yard().world();
    set(&mut w, "stealth", Some(0));
    let before = w.state.clone();
    w.train(crate::skills::Use::Hear);
    assert_eq!(w.state, before);
}

#[test]
fn training_replays_and_saves() {
    // A thief who knows her race's and class's skills, near the pacing rat that cannot see her.
    let thief = certain(dark()).character("halfling,thief").world();
    let actions = "move:E*3 move:S move:E*2 wait move:W move:E move:W";
    let (w, loaded) = replays_and_saves(thief, actions);
    assert!(
        marks(&w, "stealth") > Some(0),
        "steps the rat fails to hear"
    );
    assert_eq!(marks(&loaded, "stealth"), marks(&w, "stealth"));
    assert_eq!(
        loaded.perception().own_skills(),
        w.perception().own_skills()
    );
}

#[test]
fn a_state_naming_a_skill_the_content_lacks_is_refused() {
    let w = certain(yard()).world();
    let content = w.content().clone();
    let mut odd = w.state().clone();
    let player = odd.player;
    let unknown = SkillId(content.skills().len() as u8);
    (odd.actors
        .get_mut(&player)
        .expect("player")
        .inputs_unmade()
        .skills)
        .add(unknown, 5, content.skill_rolls());
    let err = World::from_state(content, odd).unwrap_err();
    assert!(err.to_string().contains("knows skills"), "{err}");
}

/// The player's speed (hidden in the game).
fn speed(w: &World) -> u32 {
    w.state.player().speed()
}

#[test]
fn athletics_makes_the_player_quicker() {
    let mut w = yard().world();
    crate::test_support::ungrade(&mut w);
    let plain = speed(&w);
    set(&mut w, "athletics", Some(0));
    assert_eq!(speed(&w), plain);
    set(&mut w, "athletics", Some(100));
    let percent = gives(&w, Effect::Speed);
    assert!(percent > 0);
    assert_eq!(
        i64::from(speed(&w)),
        i64::from(plain) * i64::from(100 + percent) / 100
    );
}

#[test]
fn athletics_adds_to_talents_and_leaves_prices_to_burden_and_haste() {
    let mut w = yard().world();
    let content = w.content.clone();
    let player = w.state.player;
    set(&mut w, "athletics", Some(100));
    // Speed only: an action costs the same energy, gained quicker.
    assert_eq!(w.price_of(player, ActionKind::Wait), 6000);
    // Brisk's +5 % and athletics' +5 % add up; Ponderous's −5 % takes it back.
    w.player_takes("fleet_footed", None);
    assert_eq!(speed(&w), 1100);
    w.player_takes("ponderous", None);
    assert_eq!(speed(&w), 1050);
    // Hasted makes prices cheaper, athletics or not, and leaves the speed alone.
    let hasted = w.content.status_id("hasted").expect("hasted");
    let plain = w.price_of(player, ActionKind::Wait);
    w.afflict(player, hasted, 1, None, &mut Vec::new());
    assert_eq!(speed(&w), 1050);
    let quickened = w.price_of(player, ActionKind::Wait);
    assert!(quickened < plain, "{quickened} < {plain}");
    set(&mut w, "athletics", None);
    assert_eq!(w.price_of(player, ActionKind::Wait), quickened);
    // The burden slows prices on its own, athletics or not.
    let mut w = yard().world();
    let mail = w.content.object_id("chain_mail").expect("chain mail");
    w.edit_player()
        .inventory
        .set_stacks(vec![Stack::one(mail); 2], &content);
    assert_eq!(w.load_of(player).burden(), Burden::Burdened);
    for athletics in [None, Some(200)] {
        set(&mut w, "athletics", athletics);
        assert_eq!(w.price_of(player, ActionKind::Wait), 7500);
    }
    assert_eq!(speed(&w), 1100);
}

#[test]
fn athletics_never_takes_speed_past_the_cap() {
    let yard = yard().edit(
        "skills",
        "{ effect = \"speed\", curve = [[0, 0], [100, 5], [200, 10]] }",
        "{ effect = \"speed\", curve = [[0, 0], [100, 50]] }",
    );
    let mut w = yard.world();
    set(&mut w, "athletics", Some(100));
    assert_eq!(speed(&w), 1500);
    // Brisk's +5 % would take it to 55 %: the cap, 50 %, holds.
    w.player_takes("fleet_footed", None);
    assert_eq!(
        i64::from(speed(&w)),
        1000 + 10 * i64::from(crate::content::MAX_SPEED)
    );
    // Below the cap with Ponderous: 50 − 5.
    let mut w = yard.world();
    set(&mut w, "athletics", Some(100));
    w.player_takes("ponderous", None);
    assert_eq!(speed(&w), 1450);
}

#[test]
fn the_same_walk_takes_less_time_with_athletics() {
    let walk = |athletics: Option<u8>| {
        let mut w = yard().world();
        set(&mut w, "athletics", athletics);
        let start = w.state.time;
        for _ in 0..12 {
            w.apply(&Action::Move(Dir::E));
        }
        assert_eq!(w.player_pos().x, 13, "the walk is done");
        w.state.time.since(start).as_seconds()
    };
    // Twelve steps of 6 s; at speed 1100, 12 × 6000 / 1100 = 65.5 s, up to the next second.
    assert_eq!(walk(None), 72);
    assert_eq!(walk(Some(200)), 66);
}

#[test]
fn burdened_acts_and_journeys_train_athletics() {
    let mut w = certain(yard()).world();
    plain_marks(&mut w);
    set(&mut w, "athletics", Some(0));
    let mail = w.content.object_id("chain_mail").expect("chain mail");
    w.edit_player()
        .inventory
        .set_stacks(vec![Stack::one(mail); 2], &crate::test_support::CONTENT);
    w.apply(&Action::Move(Dir::E));
    assert_eq!(marks(&w, "athletics"), Some(1));
    let c = w.content.clone();
    (w.edit_player().inventory).set_stacks(Vec::new(), &c);
    w.apply(&Action::Move(Dir::E));
    assert_eq!(
        marks(&w, "athletics"),
        Some(1),
        "an easy step trains nothing"
    );
    let mut w = certain(scene("")).world_of("world");
    plain_marks(&mut w);
    set(&mut w, "athletics", Some(0));
    let mut moved = 0;
    for dir in [Dir::E, Dir::W, Dir::N, Dir::S] {
        let before = w.player_pos();
        w.apply(&Action::Move(dir));
        moved += u8::from(w.player_pos() != before);
    }
    assert!(moved > 0);
    assert_eq!(marks(&w, "athletics"), Some(moved));
}

#[test]
fn a_miss_dodge_had_no_part_in_is_never_said_as_a_dodge() {
    // Average stats, Dodging 0, no armour: the player's Defence has no Dexterity or Dodge in it,
    // so every miss is a plain one, never said as a dodge nor trained as one.
    let (w, _) = bitten_at(0, MISSED);
    assert_eq!(w.perception().own_defence(), 10);
    assert!(times_said(&w, "You dodge the giant rat's bite.") == 0);
}

#[test]
fn a_miss_dodge_had_no_part_in_trains_no_dodging() {
    let (w, _) = bitten_at(0, MISSED);
    assert_eq!(marks(&w, "dodging"), Some(0));
}

/// The showcase's player, marks counting once, Spellcraft at `value` (untrained with `None`),
/// after spending a point of mana, Spellcraft's 60 % draw rigged to `wins`: the training
/// stream's second draw, after Willpower's 30 % for the `cast` use.
fn spent_mana(value: Option<u8>, wins: bool) -> Option<u8> {
    let mut w = crate::test_support::world("showcase");
    plain_marks(&mut w);
    set(&mut w, "spellcraft", value);
    w.state.training = rigged_stream("training", |r| {
        r.chance(30);
        r.chance(60) == wins
    });
    w.player_mut().mana = 50;
    assert!(w.spend_mana(w.player_id(), 1));
    marks(&w, "spellcraft")
}

#[test]
fn spending_mana_marks_spellcraft_when_its_draw_wins() {
    assert_eq!(spent_mana(Some(20), true), Some(1));
}

#[test]
fn spending_mana_marks_nothing_when_its_draw_loses() {
    assert_eq!(spent_mana(Some(20), false), Some(0));
}

#[test]
fn spending_mana_marks_no_untrained_spellcraft() {
    assert_eq!(spent_mana(None, true), None);
}

/// Whether a sound made at `at` (nobody's, 62 loud) reaches the player by the door they listen
/// at.
fn by_door(w: &World, at: Pos) -> bool {
    let made = Noise {
        kind: SoundKind::Footsteps,
        at,
        loudness: 62,
        maker: None,
    };
    let reached = noise::hearers(&w.state, &w.content, made);
    reached.iter().any(|r| r.id == w.state.player && r.by_door)
}

#[test]
fn listening_at_a_door_helps_the_check_for_what_comes_by_it() {
    let mut w = doorway().world();
    let beyond = Pos::new(4, 1);
    assert!(!by_door(&w, beyond), "not listening");
    w.state.listening = Some(crate::noise::Listening {
        at: Pos::new(2, 1),
        keener: i32::from(w.content().tuning().listen.keener),
    });
    assert!(by_door(&w, beyond), "ears to the door");
    // Only what comes by the door is helped: a sound made on the player's side is not.
    assert!(!by_door(&w, Pos::new(1, 1)));
}

#[test]
fn a_listen_is_a_turn_that_marks_listen_and_leaves_the_ears_as_they_were() {
    let mut w = certain(doorway()).world();
    set(&mut w, "listen", Some(5));
    let out = w.apply(&parse_actions("listen:E").expect("parses")[0]);
    assert!(out.took_turn);
    assert!(times_said(&w, "You hear nothing beyond the door.") > 0);
    assert_eq!(marks(&w, "listen"), Some(1), "a mark for the listen");
    assert!(w.state.listening.is_none(), "back to plain ears");
    // No door that way, or no skill: refused, no time.
    for (skilled, dir) in [(true, "listen:N"), (false, "listen:E")] {
        let mut w = certain(doorway()).world();
        set(&mut w, "listen", skilled.then_some(5));
        let out = w.apply(&parse_actions(dir).expect("parses")[0]);
        assert!(!out.took_turn, "{dir} skilled {skilled}");
    }
}
