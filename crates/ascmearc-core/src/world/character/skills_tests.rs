//! Skills in the world: what trained skills give (dodging, stealth, listen,
//! balance, survival), that untrained ones give nothing and are never perceived, training marks
//! on use, saves, and replays.

use crate::action::parse_actions;
use crate::content::ContentFiles;
use crate::noise::{self, Act, Noise, SoundKind};
use crate::object::Stack;
use crate::replay::Replay;
use crate::skills::{MAX_VALUE, SkillId, Trained};
use crate::test_support::draws;
use crate::test_support::plain_marks;
use crate::test_support::said_text as said;
use crate::test_support::{rig_trial, rigged_stream};
use crate::world::*;

/// A lit yard: the player in a corner, a peaceful rat standing in the far one.
const YARD: &str = r##"
name = "Yard"
ambient = [255, 255, 255, 0]
map = '''
################
#@.............#
#..............#
#..............#
#.............r#
################
'''
[legend]
"@" = { terrain = "floor", spawn = "player" }
"r" = { terrain = "floor", creature = "rat", faction = "peaceful" }
"##;

/// A lit pit: the player beside a hostile rat.
const PIT: &str = r##"
name = "Pit"
ambient = [255, 255, 255, 0]
map = '''
#####
#@r.#
#####
'''
[legend]
"@" = { terrain = "floor", spawn = "player" }
"r" = { terrain = "floor", creature = "rat" }
"##;

/// A dark room: a peaceful rat paces near the player, who cannot see it.
const DARK: &str = r##"
name = "Dark"
map = '''
##########
#@.......#
#........#
#...r....#
##########
'''
[legend]
"@" = { terrain = "floor", spawn = "player" }
"r" = { terrain = "floor", creature = "rat", faction = "peaceful", route = "E2 W2" }
"##;

/// A lit corridor: the player, a hidden arrow trap two cells east, and a peaceful rat standing on
/// another hidden one beyond.
const SNARES: &str = r##"
name = "Snares"
ambient = [255, 255, 255, 0]
map = '''
#########
#@.a..R.#
#########
'''
[legend]
"@" = { terrain = "floor", spawn = "player" }
"a" = { terrain = "floor", trap = "arrow" }
"R" = { terrain = "floor", creature = "rat", faction = "peaceful", trap = "arrow" }
"##;

/// A corridor with a closed door east of the player and a floor beyond it.
const DOORWAY: &str = r##"
name = "Doorway"
ambient = [255, 255, 255, 0]
map = '''
#######
#@+...#
#######
'''
[legend]
"@" = { terrain = "floor", spawn = "player" }
"+" = { terrain = "door_closed" }
"##;

/// The built-in content plus the test levels, each with a scenario of its name whose player has
/// no character (average stats, untrained in everything); with `eager`, every mark rule's chance
/// is 100.
fn files(eager: bool) -> ContentFiles {
    let mut files = ContentFiles::builtin();
    for (name, level) in [
        ("yard", YARD),
        ("pit", PIT),
        ("dark", DARK),
        ("snares", SNARES),
        ("doorway", DOORWAY),
    ] {
        files.insert(&format!("levels/{name}.toml"), level);
        files.insert(
            &format!("scenarios/{name}.toml"),
            &format!("name = \"{name}\"\nstart_level = \"{name}\"\n"),
        );
    }
    if eager {
        files.flatten_table("skills");
        files.edit_table("skills", every_chance_certain);
    }
    files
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

fn content(eager: bool) -> Arc<Content> {
    Arc::new(Content::load(&files(eager)).expect("test content is valid"))
}

fn world(scenario: &str) -> World {
    World::new(content(false), scenario, None).expect("world")
}

fn eager(scenario: &str) -> World {
    World::new(content(true), scenario, None).expect("world")
}

fn skill(w: &World, id: &str) -> SkillId {
    w.content().skill_id(id).expect("a skill")
}

/// The player trained in skill `id` at `value` (untrained with `None`).
fn set(w: &mut World, id: &str, value: Option<u16>) {
    let id = skill(w, id);
    let player = w.state.player;
    let skills = &mut w.state.actors.get_mut(&player).expect("player").skills;
    let mut all: Vec<(SkillId, Trained)> = skills.iter().filter(|(s, _)| *s != id).collect();
    if let Some(value) = value {
        all.push((
            id,
            Trained {
                value: u8::try_from(value).unwrap_or(u8::MAX),
                marks: 0,
            },
        ));
    }
    *skills = all.into_iter().collect();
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
    let mut w = eager("dark");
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
fn the_player_perceives_only_their_own_trained_skills() {
    let mut w = world("yard");
    assert!(
        w.perception().own_skills().is_empty(),
        "untrained in everything"
    );
    set(&mut w, "stealth", Some(0));
    set(&mut w, "dodging", Some(42));
    let own: Vec<(String, u16)> = (w.perception().own_skills().iter())
        .map(|s| (w.content().skill(s.skill).id.clone(), s.value))
        .collect();
    // Trained at 0 is shown (it is not untrained); in skill order.
    assert_eq!(own, [("dodging".into(), 42), ("stealth".into(), 0)]);
    // For the abilities menu: passive skills have no active use (Knowledge among them, #1698);
    // a skill used as an action whose use exists is that ability (Open lock: Pick lock).
    use crate::ability::{Ability, OwnAbility};
    let skill_abilities = |w: &World| -> Vec<OwnAbility> {
        (w.perception().abilities().into_iter())
            .filter(|a| matches!(a.ability, Ability::Skill(_)))
            .collect()
    };
    assert!(skill_abilities(&w).is_empty());
    set(&mut w, "knowledge", Some(18));
    assert!(skill_abilities(&w).is_empty(), "Knowledge is passive");
    set(&mut w, "open_lock", Some(18));
    assert!(
        skill_abilities(&w).is_empty(),
        "Open lock is no skill ability"
    );
    let own: Vec<Ability> = (w.perception().abilities().into_iter())
        .map(|a| a.ability)
        .collect();
    assert_eq!(
        own,
        [
            Ability::Pray,
            Ability::PickLock,
            Ability::Salvage,
            Ability::ShieldBash
        ]
    );
    // A creature's skills are never perceived: the arena's shaman has some, the player none of
    // its.
    let arena = World::new(content(false), "arena", None).expect("world");
    let shaman = (arena.state.actors.values())
        .find(|a| arena.content().creature(a.creature).id == "kobold_shaman")
        .expect("a shaman");
    assert!(!shaman.skills.is_empty());
    let mine: Vec<SkillId> = (arena.perception().own_skills().iter())
        .map(|s| s.skill)
        .collect();
    let thief: Vec<SkillId> = arena
        .state
        .player()
        .skills
        .iter()
        .map(|(id, _)| id)
        .collect();
    assert_eq!(
        mine, thief,
        "the arena's halfling thief's own, nothing else"
    );
}

#[test]
fn dodging_adds_dodge_to_defence() {
    let mut w = world("yard");
    assert_eq!(
        w.perception().own_defence(),
        10,
        "average Dexterity, nothing worn"
    );
    for (dodging, defence) in [
        (None, 10),
        (Some(0), 10),
        (Some(19), 10),
        (Some(20), 11),
        (Some(60), 13),
        (Some(100), 15),
        (Some(125), 16),
        (Some(150), 17),
    ] {
        set(&mut w, "dodging", dodging);
        assert_eq!(w.perception().own_defence(), defence, "dodging {dodging:?}");
    }
    let defence = w.defence_of(w.state.player);
    assert_eq!(defence.bonus(crate::combat::Category::Dodge), 7);
}

#[test]
fn stealth_is_quiet_on_the_hearing_check_and_no_part_of_a_noise() {
    let mut w = world("yard");
    let loud = |w: &World, act| {
        let state = &w.state;
        noise::noise(
            &w.content,
            state.current(),
            state.player(),
            Burden::Unburdened,
            act,
        )
        .map_or(0, |n| n.loudness)
    };
    let quiet =
        |w: &World| (w.state.player()).skill_effect(&w.content, crate::skills::Effect::Quiet);
    let step = Act::Step(Pos::new(2, 1));
    let fight = Act::Attack(crate::action::AttackKind::Melee);
    // The player's footsteps are 60 on stone floor, whatever their Stealth: its Quiet is a term
    // of the listener's check (`world/turn/hearing.rs`), on the `hide` curve.
    for (stealth, points) in [
        (None, 0),
        (Some(0), 0),
        (Some(5), 4),
        (Some(15), 12),
        (Some(100), 16),
        (Some(200), 20),
    ] {
        set(&mut w, "stealth", stealth);
        assert_eq!(loud(&w, step), 60, "stealth {stealth:?}");
        assert_eq!(loud(&w, fight), 60, "attacks are as loud as ever");
        assert_eq!(quiet(&w), points, "stealth {stealth:?}");
    }
    // A door: the hub's closed doors open with 60, Stealth or not.
    let mut hub = World::new(content(false), "showcase", None).expect("world");
    let player = hub.state.player;
    hub.state.actors.get_mut(&player).expect("player").skills = Default::default();
    let closed = (0..hub.state.current().height())
        .flat_map(|y| (0..hub.state.current().width()).map(move |x| Pos::new(x, y)))
        .find(|&p| {
            let t = hub.state.current().terrain[p];
            hub.content.terrain(t).is_closed_door()
        })
        .expect("a closed door");
    assert_eq!(loud(&hub, Act::OpenDoor(closed)), 60);
    set(&mut hub, "stealth", Some(100));
    assert_eq!(loud(&hub, Act::OpenDoor(closed)), 60);
}

#[test]
fn listen_adds_to_the_hearing_check_with_the_ears() {
    let mut w = world("yard");
    let listen = |w: &World| w.state.player().listen(&w.content);
    // The player's ears are +1; Listen's `listen` is +8 at 100 and +12 at 200.
    for (skill, points) in [
        (None, 1),
        (Some(50), 5),
        (Some(100), 9),
        (Some(200), 13),
        (Some(MAX_VALUE), 13),
    ] {
        set(&mut w, "listen", skill);
        assert_eq!(listen(&w), Some(points), "listen {skill:?}");
    }
    // The deer lists listen 30 (+2) over its ears of +3.
    let content = content(false);
    let deer = content.creature_id("deer").expect("deer");
    assert_eq!(content.creature(deer).ears, Some(3));
    let mut actor = w.state.player().clone();
    actor.creature = deer;
    actor.skills = content.creature(deer).skills.clone();
    assert_eq!(actor.listen(&content), Some(5));
}

#[test]
fn balance_eases_the_burdens_slowdown() {
    let mut w = world("yard");
    let player = w.state.player;
    let mail = w.content.object_id("chain_mail").expect("chain mail");
    // Two chain mail shirts: 22 kg on St 10 To 10, Burdened (over 15 kg).
    w.state
        .actors
        .get_mut(&player)
        .expect("player")
        .inventory
        .set_stacks(vec![Stack::one(mail); 2], &crate::test_support::CONTENT);
    assert_eq!(w.load_of(player).burden(), Burden::Burdened);
    for (balance, price) in [
        (None, 7500),
        (Some(0), 7500),
        (Some(50), 7050),
        (Some(100), 6600),
    ] {
        set(&mut w, "balance", balance);
        assert_eq!(
            w.price_of(player, ActionKind::Wait),
            price,
            "balance {balance:?}"
        );
    }
    // Strained (a third shirt and a fourth: 44 kg): ×1.5, and ×1.2 at balance 100.
    w.state
        .actors
        .get_mut(&player)
        .expect("player")
        .inventory
        .set_stacks(vec![Stack::one(mail); 4], &crate::test_support::CONTENT);
    assert_eq!(w.load_of(player).burden(), Burden::Strained);
    set(&mut w, "balance", None);
    assert_eq!(w.price_of(player, ActionKind::Wait), 9000);
    set(&mut w, "balance", Some(100));
    assert_eq!(w.price_of(player, ActionKind::Wait), 7200);
    // Unburdened, balance changes nothing.
    w.state
        .actors
        .get_mut(&player)
        .expect("player")
        .inventory
        .set_stacks(Vec::new(), &crate::test_support::CONTENT);
    assert_eq!(w.price_of(player, ActionKind::Wait), 6000);
}

#[test]
fn survival_shortens_journeys_on_the_overworld_only() {
    let mut w = World::new(content(false), "world", None).expect("world");
    assert!(
        value(&w, "survival").is_some(),
        "the world's ranger knows survival"
    );
    let player = w.state.player;
    let road = w.content.terrain_id("road").expect("road");
    let road = w.content.terrain(road).clone();
    for (survival, minutes) in [(None, 20 * 60), (Some(50), 18 * 60), (Some(100), 16 * 60)] {
        set(&mut w, "survival", survival);
        let price = w.step_price(player, &road, false);
        assert_eq!(price, i64::from(minutes) * 1000, "survival {survival:?}");
    }
    // Nothing off the overworld.
    let mut yard = world("yard");
    set(&mut yard, "survival", Some(100));
    let floor = yard.content.terrain_id("floor").expect("floor");
    let floor = yard.content.terrain(floor).clone();
    assert_eq!(yard.step_price(yard.state.player, &floor, false), 6000);
}

#[test]
fn sneaking_within_earshot_trains_stealth_and_untrained_skills_never_train() {
    let mut w = eager("yard");
    // Untrained: no marks, ever.
    w.state.actors.get_mut(&w.state.player).expect("player").pos = Pos::new(11, 4);
    w.apply(&Action::Move(Dir::E));
    assert_eq!(value(&w, "stealth"), None);
    // Trained, far from the rat (12 cells; a step carries 6): nothing to sneak past.
    let mut w = eager("yard");
    set(&mut w, "stealth", Some(0));
    w.apply(&Action::Move(Dir::E));
    assert_eq!(marks(&w, "stealth"), Some(0));
    // Within earshot of a rat that does not see the player (the dark room), a master of Stealth's
    // step it fails to hear: a mark, which raises nothing by itself and is not said.
    let mut w = eager("dark");
    set(&mut w, "stealth", Some(200));
    let nimble = crate::stats::PerStat::splat(20);
    w.player_mut().stats = crate::stats::Stats::new(nimble, nimble);
    w.apply(&Action::Move(Dir::E));
    assert_eq!(marks(&w, "stealth"), Some(1));
    assert_eq!(
        value(&w, "stealth"),
        Some(200),
        "marks wait for a level-up roll"
    );
    assert!(!said(&w, "Your stealth improves."));
    // Waiting is no sneaking.
    w.apply(&Action::Wait);
    assert_eq!(marks(&w, "stealth"), Some(1));
}

#[test]
fn hearing_something_new_trains_listen() {
    let mut w = eager("dark");
    set(&mut w, "listen", Some(5));
    let mut heard = 0;
    for _ in 0..6 {
        w.apply(&Action::Wait);
        heard += usize::from(!w.perception().sounds().is_empty());
    }
    assert!(heard > 0, "the pacing rat is heard");
    assert!(marks(&w, "listen") > Some(0), "{:?}", marks(&w, "listen"));
    assert_eq!(value(&w, "listen"), Some(5));
}

#[test]
fn a_rest_with_no_sound_trains_listen_nothing() {
    let mut quiet = eager("yard");
    set(&mut quiet, "listen", Some(5));
    quiet.apply(&Action::Rest(crate::action::Rest::For(Duration::minutes(
        5,
    ))));
    assert_eq!(marks(&quiet, "listen"), Some(0));
}

/// The dark room with the pacing rat heard this turn, so heard again it is no news.
fn heard_once() -> World {
    let mut w = eager("dark");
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
    w.waiting = true;
    w.hear();
    assert_eq!(marks(&w, "listen"), Some(before + 1));
}

#[test]
fn a_sound_that_is_no_news_marks_nothing_when_not_waiting() {
    let mut w = heard_once();
    let before = marks(&w, "listen").expect("trained");
    w.waiting = false;
    w.hear();
    assert_eq!(marks(&w, "listen"), Some(before));
}

#[test]
fn untrained_ears_overhear_without_a_mark() {
    let mut untrained = eager("dark");
    untrained.waiting = true;
    untrained.hear();
    assert_eq!(marks(&untrained, "listen"), None);
}

// Through `apply` (#1326): a wait and a search are one action, and a turn of it is waiting. A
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
    let mut w = eager("snares");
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
    let mut w = eager("snares");
    w.apply(&Action::Move(Dir::E));
    w.apply(&Action::Move(Dir::E));
    assert_eq!(marks(&w, "detect_traps"), None);
}

/// A turn passing without a search (a wait is one, #1326): a rest of one turn.
fn turn_of_rest() -> Action {
    Action::Rest(crate::action::Rest::For(Duration::seconds(6)))
}

/// The snares with the rat in view, the training stream's next even draw rigged to `wins`:
/// what Detect traps holds once the hidden trap under the rat goes off.
fn sprung_under_the_rat(wins: bool) -> Option<u8> {
    let mut w = eager("snares");
    set(&mut w, "detect_traps", Some(0));
    w.apply(&turn_of_rest());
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
fn disarming_and_searching_train_detect_traps_and_searching_trains_spot() {
    let mut w = eager("snares");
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
fn bitten_at(dodging: u16, came: crate::combat::Strike) -> (World, usize) {
    let mut w = eager("pit");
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
    let (w, dodged) = bitten_at(500, DODGED);
    assert_eq!(marks(&w, "dodging"), Some(dodged as u8), "a mark a dodge");
}

#[test]
fn acting_under_a_load_trains_balance() {
    let mut w = eager("yard");
    set(&mut w, "balance", Some(0));
    let player = w.state.player;
    let mail = w.content.object_id("chain_mail").expect("chain mail");
    let pack = vec![Stack::one(mail); 2];
    w.state
        .actors
        .get_mut(&player)
        .expect("player")
        .inventory
        .set_stacks(pack.clone(), &crate::test_support::CONTENT);
    w.apply(&Action::Wait);
    assert_eq!(marks(&w, "balance"), Some(0), "waiting trains nothing");
    w.apply(&Action::Move(Dir::E));
    assert_eq!(marks(&w, "balance"), Some(1));
    // Unburdened, steps train nothing.
    w.state
        .actors
        .get_mut(&player)
        .expect("player")
        .inventory
        .set_stacks(Vec::new(), &crate::test_support::CONTENT);
    w.apply(&Action::Move(Dir::E));
    assert_eq!(marks(&w, "balance"), Some(1));
    // A dwarf's Burdened costs nothing, so it trains nothing either.
    let spec: CharacterSpec = "dwarf,male,ascetic".parse().expect("a character");
    let mut dwarf = World::with_character(content(true), "yard", None, Some(&spec)).expect("world");
    assert!(value(&dwarf, "balance").is_some(), "ascetics know balance");
    let player = dwarf.state.player;
    dwarf
        .state
        .actors
        .get_mut(&player)
        .expect("player")
        .inventory
        .set_stacks(pack, &crate::test_support::CONTENT);
    assert_eq!(dwarf.load_of(player).burden(), Burden::Burdened);
    dwarf.apply(&Action::Move(Dir::E));
    assert_eq!(marks(&dwarf, "balance"), Some(0));
}

#[test]
fn journeys_train_survival() {
    let mut w = World::new(content(true), "world", None).expect("world");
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
    let mut w = world("yard");
    set(&mut w, "stealth", Some(0));
    let (gameplay, training) = (draws(&w), w.state.training.clone());
    w.train(crate::skills::Use::Sneak);
    assert_eq!(draws(&w), gameplay, "the gameplay stream is untouched");
    assert_ne!(w.state.training, training);
}

#[test]
fn a_mark_gathers_for_the_next_roll_and_raises_nothing() {
    // The built-in chance: stealth gets a mark 15 % of the time; this draw wins.
    let mut w = world("yard");
    set(&mut w, "stealth", Some(0));
    rig_mark(&mut w, 15, true);
    w.train(crate::skills::Use::Sneak);
    let trained = (w.state.player().skills.get(skill(&w, "stealth"))).expect("trained");
    assert_eq!((trained.marks, trained.value), (1, 0));
}

#[test]
fn a_skill_use_whose_draw_loses_marks_nothing() {
    let mut w = world("yard");
    set(&mut w, "stealth", Some(0));
    rig_mark(&mut w, 15, false);
    w.train(crate::skills::Use::Sneak);
    assert_eq!(marks(&w, "stealth"), Some(0));
}

#[test]
fn a_use_no_skill_trains_on_changes_nothing() {
    let mut w = world("yard");
    set(&mut w, "stealth", Some(0));
    let before = w.state.clone();
    w.train(crate::skills::Use::Hear);
    assert_eq!(w.state, before);
}

#[test]
fn a_scenarios_player_knows_no_skills() {
    let plain = World::new(content(true), "yard", None).expect("world");
    assert!(plain.state.player().skills.is_empty());
}

/// A halfling thief who knows her race's and class's skills, in the dark room near the pacing
/// rat that cannot see her, after steps it fails to hear; and the replay of them.
fn sneaking_thief() -> (World, Replay) {
    let spec: CharacterSpec = "halfling,female,thief".parse().expect("a character");
    let mut a = World::with_character(content(true), "dark", None, Some(&spec)).expect("world");
    let mut replay = Replay::new(&a);
    let actions = "move:E*3 move:S move:E*2 wait move:W move:E move:W";
    for action in parse_actions(actions).expect("actions") {
        a.apply(&action);
        replay.push(&action, &a);
    }
    assert!(marks(&a, "stealth").expect("a thief knows stealth") > 0);
    (a, replay)
}

#[test]
fn replays_reproduce_training() {
    let (a, replay) = sneaking_thief();
    let played = replay
        .run(a.content().clone())
        .expect("the replay verifies");
    assert_eq!(played.state(), a.state());
}

#[test]
fn skills_and_marks_survive_a_save() {
    let (a, _) = sneaking_thief();
    let bytes = crate::save::encode(&a);
    let b = crate::save::decode(&bytes, a.content().clone()).expect("loads");
    assert_eq!(b.state(), a.state());
    assert_eq!(b.state_hash(), a.state_hash());
    assert_eq!(b.perception().own_skills(), a.perception().own_skills());
}

#[test]
fn a_state_naming_a_skill_the_content_lacks_is_refused() {
    let w = World::new(content(true), "yard", None).expect("world");
    let content = w.content().clone();
    let mut odd = w.state().clone();
    let player = odd.player;
    let unknown = SkillId(content.skills().len() as u8);
    (odd.actors.get_mut(&player).expect("player").skills).add(unknown, 5);
    let err = World::from_state(content, odd).unwrap_err();
    assert!(err.to_string().contains("knows skills"), "{err}");
}

/// The player's speed (hidden in the game).
fn speed(w: &World) -> u32 {
    w.state.player().speed(&w.content)
}

#[test]
fn athletics_makes_the_player_quicker_by_its_curve() {
    let mut w = world("yard");
    crate::test_support::ungrade(&mut w);
    // +5 % at 100, +10 % at 200, straight between, rounded down, level after.
    for (athletics, quick) in [
        (None, 1000),
        (Some(0), 1000),
        (Some(50), 1020),
        (Some(100), 1050),
        (Some(150), 1070),
        (Some(200), 1100),
        (Some(MAX_VALUE), 1100),
    ] {
        set(&mut w, "athletics", athletics);
        assert_eq!(speed(&w), quick, "athletics {athletics:?}");
    }
    // Creatures train no athletics: the rat keeps its type's speed.
    let rat = (w.state.actors.iter())
        .find(|(id, _)| **id != w.state.player)
        .map(|(_, a)| a.clone())
        .expect("the rat");
    assert_eq!(
        rat.speed(&w.content),
        w.content.creature(rat.creature).speed
    );
}

#[test]
fn athletics_adds_to_talents_and_leaves_prices_to_burden_and_haste() {
    let mut w = world("yard");
    let player = w.state.player;
    set(&mut w, "athletics", Some(100));
    // Speed only: an action costs the same energy, gained quicker.
    assert_eq!(w.price_of(player, ActionKind::Wait), 6000);
    // Brisk's +5 % and athletics' +5 % add up; Ponderous's −5 % takes it back.
    w.player_mut().rare_mut().talents.take("fleet_footed", None);
    assert_eq!(speed(&w), 1100);
    w.player_mut().rare_mut().talents.take("ponderous", None);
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
    let mut w = world("yard");
    let mail = w.content.object_id("chain_mail").expect("chain mail");
    w.player_mut()
        .inventory
        .set_stacks(vec![Stack::one(mail); 2], &crate::test_support::CONTENT);
    assert_eq!(w.load_of(player).burden(), Burden::Burdened);
    for athletics in [None, Some(200)] {
        set(&mut w, "athletics", athletics);
        assert_eq!(w.price_of(player, ActionKind::Wait), 7500);
    }
    assert_eq!(speed(&w), 1100);
}

#[test]
fn athletics_never_takes_speed_past_the_cap() {
    let mut files = files(false);
    files.replace_in_table(
        "skills",
        "{ effect = \"speed\", curve = [[0, 0], [100, 5], [200, 10]] }",
        "{ effect = \"speed\", curve = [[0, 0], [100, 50]] }",
    );
    let content = Arc::new(Content::load(&files).expect("test content is valid"));
    let mut w = World::new(content.clone(), "yard", None).expect("world");
    set(&mut w, "athletics", Some(100));
    assert_eq!(speed(&w), 1500);
    // Brisk's +5 % would take it to 55 %: the cap, 50 %, holds.
    w.player_mut().rare_mut().talents.take("fleet_footed", None);
    assert_eq!(
        i64::from(speed(&w)),
        1000 + 10 * i64::from(crate::content::MAX_SPEED)
    );
    // Below the cap with Ponderous: 50 − 5.
    let mut w = World::new(content, "yard", None).expect("world");
    set(&mut w, "athletics", Some(100));
    w.player_mut().rare_mut().talents.take("ponderous", None);
    assert_eq!(speed(&w), 1450);
}

#[test]
fn the_same_walk_takes_less_time_with_athletics() {
    let walk = |athletics: Option<u16>| {
        let mut w = world("yard");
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
    let mut w = eager("yard");
    plain_marks(&mut w);
    set(&mut w, "athletics", Some(0));
    let mail = w.content.object_id("chain_mail").expect("chain mail");
    w.player_mut()
        .inventory
        .set_stacks(vec![Stack::one(mail); 2], &crate::test_support::CONTENT);
    w.apply(&Action::Move(Dir::E));
    assert_eq!(marks(&w, "athletics"), Some(1));
    w.player_mut()
        .inventory
        .set_stacks(Vec::new(), &crate::test_support::CONTENT);
    w.apply(&Action::Move(Dir::E));
    assert_eq!(
        marks(&w, "athletics"),
        Some(1),
        "an easy step trains nothing"
    );
    let mut w = World::new(content(true), "world", None).expect("world");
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
    // so every miss is a plain one, never said as a dodge nor trained as one (#2575).
    let (w, _) = bitten_at(0, MISSED);
    assert_eq!(w.perception().own_defence(), 10);
    assert!(!said(&w, "You dodge the giant rat's bite."));
}

#[test]
fn a_miss_dodge_had_no_part_in_trains_no_dodging() {
    let (w, _) = bitten_at(0, MISSED);
    assert_eq!(marks(&w, "dodging"), Some(0));
}

/// The showcase's player, marks counting once, Spellcraft at `value` (untrained with `None`),
/// after spending a point of mana, Spellcraft's 25 % draw rigged to `wins`: the training
/// stream's second draw, after Willpower's 30 % for the `cast` use.
fn spent_mana(value: Option<u16>, wins: bool) -> Option<u8> {
    let mut w = world("showcase");
    plain_marks(&mut w);
    set(&mut w, "spellcraft", value);
    w.state.training = rigged_stream("training", |r| {
        r.chance(30);
        r.chance(25) == wins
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
    let mut w = world("doorway");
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
    let mut w = eager("doorway");
    set(&mut w, "listen", Some(5));
    let out = w.apply(&parse_actions("listen:E").expect("parses")[0]);
    assert!(out.took_turn);
    assert!(said(&w, "You hear nothing beyond the door."));
    assert_eq!(marks(&w, "listen"), Some(1), "a mark for the listen");
    assert!(w.state.listening.is_none(), "back to plain ears");
    // No door that way, or no skill: refused, no time.
    for (skilled, dir) in [(true, "listen:N"), (false, "listen:E")] {
        let mut w = eager("doorway");
        set(&mut w, "listen", skilled.then_some(5));
        let out = w.apply(&parse_actions(dir).expect("parses")[0]);
        assert!(!out.took_turn, "{dir} skilled {skilled}");
    }
}
