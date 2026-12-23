//! Status effects and healing in the world: wounds bleed,
//! bites poison, effects tick and ease by game time however it is cut up, slow healing, lower
//! stats, kill, and are said, saved, and replayed.

use crate::action::{AttackKind, parse_actions};
use crate::combat::{Blow, Strike};
use crate::content::StatusId;
use crate::replay::Replay;
use crate::stats::Stat;
use crate::status::Effect;
use crate::test_support::{Scene, draws, run, said as messages, scene, status, times_said_part};
use crate::world::*;

// The kobolds fight the vermin too.
const FACTIONS: &str = r##"
[[faction]]
id = "status_vermin"
name = "vermin"
hostile = ["player"]

[[faction]]
id = "status_kobolds"
name = "kobolds"
hostile = ["player", "status_vermin"]
"##;

// The rat is frail; the brute hits hard (every blow a big hit on a small target); the biter's
// bite always poisons, the nipper's half the time.
const CREATURES: &str = r##"
[[creature]]
id = "status_rat"
name = "giant rat"
glyph = "r"
fg = "#806040"
weight = 4000
faction = "status_vermin"
stats = { toughness = 4 }
attack = { damage = "1d2", name = "bite", verb = "bites" }
level = 1
xp = 5

[[creature]]
id = "status_brute"
name = "kobold brute"
glyph = "k"
fg = "#60a040"
weight = 30000
faction = "status_kobolds"
stats = { strength = 30, toughness = 20 }
base_hp = 20

[[creature]]
id = "status_biter"
name = "biter"
glyph = "b"
fg = "#60a040"
weight = 3000
faction = "status_vermin"
stats = { strength = 1, dexterity = 30 }
attack = { damage = "1d2", name = "bite", verb = "bites", on_hit = [{ status = "poisoned", chance = 100, severity = 4 }] }

[[creature]]
id = "status_nipper"
name = "nipper"
glyph = "n"
fg = "#60a040"
weight = 3000
faction = "status_vermin"
stats = { strength = 1, dexterity = 30 }
attack = { damage = "1d2", name = "bite", verb = "bites", on_hit = [{ status = "poisoned", chance = 50, severity = 1 }] }
"##;

// Round numbers: bleeding costs a hit point every 10 s per degree and eases a degree every 30 s;
// poison a hit point every 60 s per degree, easing every 60 s, and weakens from 4 degrees on.
// Weariness only halves healing, until cured.
const BLEEDING: &str = r##"
[[status]]
id = "bleeding"
name = "Bleeding"
seen = "bleeding"
max = 5
tick = 10
damage = 1
eases = 30
regen = 0
wound = { big_hit = 1, critical = 2 }
cured_by = ["clear_head"]
start = "You are bleeding."
end = "The bleeding stops."
dies = "bleeds to death"
death = "Bled to death"
"##;

const POISONED: &str = r##"
[[status]]
id = "poisoned"
name = "Poisoned"
max = 10
tick = 60
damage = 1
eases = 60
regen = 50
penalty = { from = 4, strength = -1, dexterity = -1 }
start = "You feel sick."
end = "The poison wears off."
"##;

const WEARY: &str = r##"
[[status]]
id = "status_weary"
name = "Weary"
max = 1
regen = 50
"##;

/// A lit level of `map` (`r` a rat, `k` a brute, `b` a biter, `n` a nipper, `>` the stairs down
/// to a room) and the player with `scenario`'s lines.
fn pit(map: &str, scenario: &str) -> Scene {
    (scene(map.trim_end()).without_hunger().start(scenario))
        .legend('>', "terrain = \"stairs_down\", to = \"status_below\"")
        .legend('r', "creature = \"status_rat\"")
        .legend('k', "creature = \"status_brute\"")
        .legend('b', "creature = \"status_biter\"")
        .legend('n', "creature = \"status_nipper\"")
        .file("data/factions/zz_status.toml", FACTIONS)
        .file("data/creatures/zz_status.toml", CREATURES)
        .file("data/status/010-bleeding.toml", BLEEDING)
        .file("data/status/040-poisoned.toml", POISONED)
        .file("data/status/zz_weary.toml", WEARY)
        .also(
            "status_below",
            scene("####\n#<.#\n####").legend('<', "terrain = \"stairs_up\", to = \"scene\""),
        )
}

fn world_on(map: &str, scenario: &str) -> World {
    pit(map, scenario).world()
}

/// A room to oneself.
const ALONE: &str = "#####\n#@..#\n#####\n";

fn effect(w: &World, actor: ActorId, id: &str) -> Option<Effect> {
    let status = status(w, id);
    (w.state.actors.get(&actor)).and_then(|a| a.effects.get(status).copied())
}

fn afflict(w: &mut World, actor: ActorId, id: &str, severity: u16, by: Option<ActorId>) {
    let status = status(w, id);
    w.afflict(actor, status, severity, by, &mut Vec::new());
}

fn hp(w: &World) -> i32 {
    w.state().player().hp
}

fn set_hp(w: &mut World, hp: i32) {
    let player = w.state.player;
    w.state.actors.get_mut(&player).expect("player").hp = hp;
}

#[test]
fn bleeding_costs_hit_points_by_game_time_and_eases_away() {
    // Toughness 10 and 30 more: 40 hit points.
    let mut w = world_on(ALONE, "hp = 30");
    let player = w.player_id();
    afflict(&mut w, player, "bleeding", 2, None);
    assert_eq!(effect(&w, player, "bleeding").map(|e| e.severity), Some(2));
    // Two degrees for 30 s (a hit point every 5 s: 6), then one for 30 s (every 10 s: 3).
    run(&mut w, "wait*5");
    assert_eq!(hp(&w), 34, "30 s at two degrees");
    assert_eq!(effect(&w, player, "bleeding").map(|e| e.severity), Some(1));
    run(&mut w, "wait*4");
    assert_eq!(hp(&w), 32);
    assert!(effect(&w, player, "bleeding").is_some());
    let outs = run(&mut w, "wait");
    assert_eq!(hp(&w), 31, "nine in all");
    assert_eq!(effect(&w, player, "bleeding"), None, "it stopped");
    assert_eq!(times_said_part(&w, "The bleeding stops."), 1);
    let ended = Event::Status {
        actor: player,
        status: status(&w, "bleeding"),
        began: false,
    };
    assert!(outs[0].events.contains(&ended));
    // No hit point came back while it bled; now they come back again from scratch.
    assert_eq!(w.state().player().regen, 0);
    run(&mut w, "wait*40");
    assert_eq!(hp(&w), 32, "240 s later, one back");
}

#[test]
fn time_cut_up_differently_ends_the_same() {
    // Waits of 6 s against waits of a minute (cost 10000): two minutes of bleeding and poison
    // in a hurt body, healing as the bleeding stops and the poison lets it.
    let mut quick = world_on(ALONE, "hp = 30");
    let mut slow = (pit(ALONE, "hp = 30"))
        .edit("actions", "wait = 1000", "wait = 10000")
        .edit("actions", "search = 1000", "search = 10000")
        .world();
    for w in [&mut quick, &mut slow] {
        let player = w.player_id();
        set_hp(w, 30);
        afflict(w, player, "bleeding", 3, None);
        afflict(w, player, "poisoned", 2, None);
    }
    run(&mut quick, "wait*30");
    run(&mut slow, "wait*3");
    assert_eq!(quick.time(), slow.time(), "three minutes each");
    let (a, b) = (quick.state().player(), slow.state().player());
    assert_eq!((a.hp, a.regen, &a.effects), (b.hp, b.regen, &b.effects));
    assert!(a.hp < 30, "they cost hit points");
    // A long journey through it in one action too: an hour's rest at once against waits.
    let mut rested = world_on(ALONE, "hp = 30");
    let player = rested.player_id();
    afflict(&mut rested, player, "poisoned", 3, None);
    set_hp(&mut rested, 20);
    rested.apply(&Action::Rest(Rest::For(Duration::minutes(2))));
    let mut waited = world_on(ALONE, "hp = 30");
    afflict(&mut waited, player, "poisoned", 3, None);
    set_hp(&mut waited, 20);
    run(&mut waited, "wait*20");
    let (a, b) = (rested.state().player(), waited.state().player());
    assert_eq!(
        (a.effects.clone(), rested.time()),
        (b.effects.clone(), waited.time())
    );
    assert!(a.hp >= b.hp, "resting heals at least as fast");
}

/// The pit's player beside the kobold brute (every blow of its a big hit on 20 hit points), its
/// blow rigged to land once, no critical, in the turn a wait passes (the premise), and that wait.
fn struck_by_the_brute() -> World {
    let mut w = world_on("#####\n#@k.#\n#####\n", "hp = 20");
    let (player, brute) = (w.player_id(), ActorId(1));
    let wait = |w: &mut World| w.apply(&Action::Wait).events;
    crate::test_support::rig_trial(&mut w, wait, |_, events| {
        let hits: Vec<_> = (events.iter())
            .filter_map(|e| match e {
                Event::Attacked {
                    attacker,
                    target,
                    strike: Some(hit @ Strike::Hit { .. }),
                    ..
                } if *attacker == brute && *target == player => Some(*hit),
                _ => None,
            })
            .collect();
        hits == [Strike::Hit { critical: false }]
    });
    w.apply(&Action::Wait);
    w
}

#[test]
fn a_big_hit_makes_the_player_bleed_a_degree_by_the_striker() {
    let w = struck_by_the_brute();
    let e = effect(&w, w.player_id(), "bleeding").expect("bleeding");
    assert_eq!((e.severity, e.by), (1, Some(ActorId(1))));
}

#[test]
fn the_bleeding_is_said_after_the_blow() {
    let w = struck_by_the_brute();
    let shown = messages(&w);
    let i = shown.iter().position(|m| m == "You are bleeding.");
    let i = i.expect("the player is told");
    assert!(
        shown[i - 1].starts_with("The kobold brute hits you"),
        "{shown:?}"
    );
}

/// A big hit takes at least a third of the most hit points.
#[test]
fn a_big_hit_takes_at_least_a_third() {
    assert!(crate::combat::big_hit(10, 30) && !crate::combat::big_hit(9, 30));
    assert!(crate::combat::big_hit(1, 1) && !crate::combat::big_hit(0, 1));
}

/// The player's blow of `damage`, a critical if `critical`, on the frail rat (the rat at hand).
fn blow(w: &mut World, critical: bool, damage: i32) {
    let (player, rat) = (w.player_id(), ActorId(1));
    let blow = Blow {
        strike: Strike::Hit { critical },
        damage,
        kind: None,
    };
    w.after_blow(
        player,
        rat,
        AttackKind::Melee,
        (&blow, &[]),
        &mut Vec::new(),
    );
}

fn rat_world() -> World {
    world_on("#####\n#@r.#\n#####\n", "hp = 1000")
}

#[test]
fn a_wound_has_the_degrees_of_its_hit_and_the_blood_it_draws() {
    use super::status::wound_degrees;
    let wound = crate::content::Wound {
        big_hit: 1,
        critical: 2,
        kinds: Vec::new(),
    };
    let (plain, big, critical, both) = ((false, false), (false, true), (true, false), (true, true));
    for (hit, clots, thin, degrees) in [
        (plain, false, 0, 0),
        (big, false, 0, 1),
        (critical, false, 0, 2),
        (both, false, 0, 2),
        // Clotting: nothing of a big hit, a critical a degree less.
        (big, true, 0, 0),
        (critical, true, 0, 1),
        // Thin-skinned: more of a big hit that wounds, and of nothing else.
        (big, false, 1, 2),
        (critical, false, 1, 2),
        (both, true, 1, 2),
        (big, true, 1, 0),
        (plain, false, 1, 0),
    ] {
        let came = wound_degrees(&wound, hit, clots, thin);
        assert_eq!(came, degrees, "{hit:?} clots {clots} thin {thin}");
    }
}

#[test]
fn a_critical_bleeds_two_degrees_more_by_the_striker() {
    let mut w = rat_world();
    blow(&mut w, false, 2);
    blow(&mut w, true, 1);
    let e = effect(&w, ActorId(1), "bleeding").expect("worse");
    assert_eq!((e.severity, e.by), (3, Some(w.player_id())));
}

#[test]
fn bleeding_stacks_to_the_most_there_is() {
    let mut w = rat_world();
    for _ in 0..3 {
        blow(&mut w, true, 3);
    }
    assert_eq!(
        effect(&w, ActorId(1), "bleeding").map(|e| e.severity),
        Some(5)
    );
}

/// A creature's bleeding shows; the player sees it in look mode (after a turn: perception).
#[test]
fn a_creatures_bleeding_shows_in_look_mode() {
    let mut w = rat_world();
    afflict(&mut w, ActorId(1), "bleeding", 5, None);
    w.apply(&Action::Wait);
    assert!(w.state.actors.contains_key(&ActorId(1)), "still alive");
    let shows: Vec<StatusId> = w.perception().effects_of(ActorId(1)).collect();
    assert_eq!(shows, [status(&w, "bleeding")]);
}

/// A plain hit of one point, as a bite lands.
const NIP: Blow = Blow {
    strike: Strike::Hit { critical: false },
    damage: 1,
    kind: None,
};

/// Actor 1 of `w` lands a bite of `kind` on the player, its own `on_hit` carried by a bite.
fn bitten_by_one(w: &mut World, kind: AttackKind) {
    let (player, biter) = (w.player_id(), ActorId(1));
    let on_hit = match kind {
        AttackKind::Melee => w.state.actors[&biter].melee(&w.content).on_hit.clone(),
        _ => Vec::new(),
    };
    w.after_blow(biter, player, kind, (&NIP, &on_hit), &mut Vec::new());
}

#[test]
fn a_sure_bite_poisons_and_draws_nothing() {
    let mut w = world_on("#####\n#@b.#\n#####\n", "hp = 1000");
    let player = w.player_id();
    let rng = draws(&w);
    bitten_by_one(&mut w, AttackKind::Melee);
    assert_eq!(draws(&w), rng, "nothing drawn at 100 %");
    assert_eq!(effect(&w, player, "poisoned").map(|e| e.severity), Some(4));
}

/// Only its bite: a shot by it carries nothing.
#[test]
fn only_a_bite_carries_the_poison() {
    let mut w = world_on("#####\n#@b.#\n#####\n", "hp = 1000");
    let player = w.player_id();
    bitten_by_one(&mut w, AttackKind::Ranged);
    assert_eq!(effect(&w, player, "poisoned"), None);
}

/// The nipper beside the player, whose bite poisons half the time, its rider's draw
/// (`status/rider/<nipper>/player`) rigged to `draw` of 100: whether a bite poisoned, and the
/// draws it made.
fn nipped(draw: u32) -> (bool, u64) {
    let mut w = world_on("#####\n#@n.#\n#####\n", "hp = 1000");
    let label = format!("status/rider/{}/player", w.state.actors.key(ActorId(1)));
    crate::test_support::rig(&mut w, &label, |r| r.below(100) == draw);
    let before = draws(&w);
    bitten_by_one(&mut w, AttackKind::Melee);
    let player = w.player_id();
    (effect(&w, player, "poisoned").is_some(), draws(&w) - before)
}

#[test]
fn a_half_chance_bite_poisons_when_its_draw_falls_under_it() {
    assert!(nipped(49).0);
}

#[test]
fn a_half_chance_bite_does_not_poison_when_its_draw_falls_on_it() {
    assert!(!nipped(50).0);
}

#[test]
fn a_bite_below_a_sure_thing_draws_once() {
    assert_eq!(nipped(49).1, 1);
}

/// The biter beside the player, its bite rigged to land in the turn a wait passes (the
/// premise), and that wait.
fn bitten_in_a_turn() -> World {
    let mut w = world_on("#####\n#@b.#\n#####\n", "hp = 1000");
    let (player, biter) = (w.player_id(), ActorId(1));
    let wait = |w: &mut World| w.apply(&Action::Wait).events;
    crate::test_support::rig_trial(&mut w, wait, |_, events| {
        (events.iter()).any(|e| {
            matches!(
                e,
                Event::Attacked { attacker, target, strike: Some(s), .. }
                    if *attacker == biter && *target == player && s.is_hit()
            )
        })
    });
    w.apply(&Action::Wait);
    w
}

#[test]
fn a_poisonous_bite_is_said_after_the_bite() {
    let w = bitten_in_a_turn();
    let shown = messages(&w);
    let i = shown.iter().position(|m| m == "You feel sick.");
    let i = i.expect("the player is told");
    assert!(shown[i - 1].starts_with("The biter bites you"), "{shown:?}");
    assert_eq!(times_said_part(&w, "You feel sick."), 1);
}

/// The room's player before and after four degrees of poison.
fn poisoned_four() -> (World, World) {
    let before = world_on(ALONE, "hp = 1000");
    let mut w = before.clone();
    let player = w.player_id();
    afflict(&mut w, player, "poisoned", 4, None);
    w.perceive(&mut Vec::new());
    (before, w)
}

/// Four degrees: Strength and Dexterity are a point lower to every rule.
#[test]
fn four_degrees_of_poison_lower_strength_and_dexterity_to_every_rule() {
    let (before, w) = poisoned_four();
    let (was, now) = (before.perception(), w.perception());
    for stat in Stat::ALL {
        let lower = matches!(stat, Stat::Strength | Stat::Dexterity);
        assert_eq!(
            now.own_scores()[stat],
            was.own_scores()[stat] - u8::from(lower),
            "{stat:?}"
        );
    }
    assert_eq!(now.own_defence(), was.own_defence() - 1, "Dexterity 9");
    assert!(
        now.own_load().limit < was.own_load().limit,
        "Strength 9 carries less"
    );
    assert_eq!(
        w.state().player().melee(w.content()).to_hit,
        -1,
        "Strength 9 to hit"
    );
}

#[test]
fn poison_leaves_the_scores_themselves() {
    let (before, w) = poisoned_four();
    assert_eq!(
        w.perception().own_base_scores(),
        before.perception().own_scores()
    );
    assert_eq!(w.state().player().stats.score(Stat::Strength), 10);
}

#[test]
fn poison_wears_off_and_its_weakness_with_it() {
    let mut w = world_on(ALONE, "hp = 1000");
    let player = w.player_id();
    afflict(&mut w, player, "poisoned", 3, None);
    assert_eq!(
        w.perception().own_scores()[Stat::Strength],
        10,
        "weak poison"
    );
    afflict(&mut w, player, "poisoned", 2, None);
    assert_eq!(effect(&w, player, "poisoned").map(|e| e.severity), Some(5));
    assert_eq!(w.perception().own_scores()[Stat::Strength], 9);
    // A degree a minute: strong for two more minutes, gone after five.
    run(&mut w, "wait*20");
    assert_eq!(effect(&w, player, "poisoned").map(|e| e.severity), Some(3));
    assert_eq!(w.perception().own_scores()[Stat::Strength], 10);
    run(&mut w, "wait*30");
    assert_eq!(effect(&w, player, "poisoned"), None);
    assert_eq!(times_said_part(&w, "The poison wears off."), 1);
    // A hit point a minute per degree: 5 + 4 + 3 + 2 + 1.
    assert_eq!(hp(&w), w.perception().own_hp().1 - 15);
}

#[test]
fn healing_is_twice_as_fast_resting_and_slower_or_none_with_statuses() {
    // Toughness 10: a hit point every 240 s, 15 an hour.
    let hour = |rest: bool, status: Option<&str>| {
        let mut w = world_on(ALONE, "hp = 1000");
        let player = w.player_id();
        set_hp(&mut w, 100);
        if let Some(id) = status {
            afflict(&mut w, player, id, 1, None);
        }
        if rest {
            w.apply(&Action::Rest(Rest::For(Duration::hours(1))));
        } else {
            run(&mut w, "wait*600");
        }
        hp(&w) - 100
    };
    assert_eq!(hour(false, None), 15);
    assert_eq!(hour(true, None), 30, "twice as fast resting");
    assert_eq!(hour(false, Some("status_weary")), 7, "half as fast");
    assert_eq!(hour(true, Some("status_weary")), 15, "the two together");
    // Bleeding stops it while it lasts (half a minute here), then it costs and heals as usual.
    let mut w = world_on(ALONE, "hp = 1000");
    let player = w.player_id();
    set_hp(&mut w, 100);
    afflict(&mut w, player, "bleeding", 1, None);
    assert_eq!(w.healing_rate(player), 0);
    run(&mut w, "wait*5");
    assert_eq!((hp(&w), w.state().player().regen), (97, 0));
    assert_eq!(w.healing_rate(player), 100);
}

#[test]
fn creatures_bleed_to_death_where_the_player_sees_it() {
    let mut w = world_on("#####\n#@.r#\n#####\n", "hp = 1000");
    let (player, rat) = (w.player_id(), ActorId(1));
    // Four hit points against five degrees (a hit point every 2 s): dead within 8 s.
    afflict(&mut w, rat, "bleeding", 5, Some(player));
    let mut died = None;
    for _ in 0..3 {
        let out = w.apply(&Action::Wait);
        if let Some(e) = (out.events.iter()).find(|e| matches!(e, Event::Died { .. })) {
            died = Some(e.clone());
            break;
        }
    }
    let bleeding = status(&w, "bleeding");
    assert!(
        matches!(died, Some(Event::Died { actor, of: Some(s), .. }) if actor == rat && s == bleeding),
        "{died:?}"
    );
    assert!(!w.state.actors.contains_key(&rat), "gone");
    assert_eq!(times_said_part(&w, "The giant rat bleeds to death."), 1);
}

#[test]
fn a_creature_bled_to_death_by_the_players_wound_is_their_kill() {
    let bleed_out = |by: Option<ActorId>| {
        let mut w = world_on("#####\n#@.r#\n#####\n", "hp = 1000");
        let rat = ActorId(1);
        afflict(&mut w, rat, "bleeding", 5, by);
        for _ in 0..5 {
            w.apply(&Action::Wait);
        }
        assert!(!w.state.actors.contains_key(&rat), "it bled to death");
        w.player_xp()
    };
    let player = Some(ActorId(0));
    assert_eq!(
        bleed_out(player),
        10,
        "the player's wound: their kill, the first of its kind"
    );
    assert_eq!(
        bleed_out(Some(ActorId(7))),
        0,
        "another's wound: not theirs"
    );
    assert_eq!(bleed_out(None), 0);
}

#[test]
fn the_player_bleeds_to_death_at_the_moment_it_happens() {
    let mut w = world_on(ALONE, "hp = 1000");
    let player = w.player_id();
    set_hp(&mut w, 2);
    afflict(&mut w, player, "bleeding", 5, None);
    let start = w.time();
    let out = w.apply(&Action::Wait);
    let death = w.death().expect("bled out").clone();
    assert_eq!(death.of, Some(status(&w, "bleeding")));
    assert_eq!(death.by, None);
    assert_eq!(
        death.time,
        start + Duration::seconds(4),
        "two hit points, one every 2 s"
    );
    assert!(
        out.events
            .iter()
            .any(|e| matches!(e, Event::Died { actor, .. } if *actor == player))
    );
    assert_eq!(messages(&w).last().map(String::as_str), Some("You die..."));
    // Saved, it is still the same death.
    let bytes = crate::save::encode(&w);
    let loaded = crate::save::decode(&bytes, w.content().clone()).expect("loads");
    assert_eq!(loaded.death(), Some(&death));
}

#[test]
fn a_rest_goes_on_when_a_status_ends_and_says_so_once() {
    let mut w = world_on(ALONE, "hp = 1000");
    let player = w.player_id();
    set_hp(&mut w, 100);
    afflict(&mut w, player, "bleeding", 1, None);
    w.apply(&Action::Rest(Rest::For(Duration::hours(1))));
    assert_eq!(times_said_part(&w, "The bleeding stops."), 1);
    assert_eq!(
        messages(&w).last().map(String::as_str),
        Some("You rest for 1 hour.")
    );
    // Three lost in its 30 s, then 3570 s of rest at twice the pace: 29 back (240 s each).
    assert_eq!(hp(&w), 100 - 3 + 29);
}

#[test]
fn the_dev_skip_and_other_levels_pass_no_status_time() {
    // A wall between them: a rat beside the stairs would follow (`stair_followers.rs`).
    let mut w = world_on("######\n#@>#r#\n######\n", "hp = 1000");
    let (player, rat) = (w.player_id(), ActorId(1));
    afflict(&mut w, player, "poisoned", 2, None);
    afflict(&mut w, rat, "poisoned", 2, None);
    let before = effect(&w, player, "poisoned");
    run(&mut w, "skip:1h");
    assert_eq!(
        effect(&w, player, "poisoned"),
        before,
        "nobody lives through a skip"
    );
    // Downstairs, the rat's poison waits for the player to come back.
    run(&mut w, "move:E descend");
    let rat_before = effect(&w, rat, "poisoned");
    run(&mut w, "wait*30");
    assert_eq!(effect(&w, rat, "poisoned"), rat_before);
    assert_eq!(
        effect(&w, player, "poisoned"),
        None,
        "the player's own wore off"
    );
}

#[test]
fn a_cure_ends_what_names_it_and_nothing_else() {
    let mut w = world_on(ALONE, "hp = 1000");
    let player = w.player_id();
    afflict(&mut w, player, "bleeding", 3, None);
    afflict(&mut w, player, "poisoned", 3, None);
    let mut events = Vec::new();
    assert!(w.cure(player, "clear_head", &mut events));
    assert_eq!(effect(&w, player, "bleeding"), None);
    assert!(effect(&w, player, "poisoned").is_some());
    assert_eq!(
        events,
        [Event::Status {
            actor: player,
            status: status(&w, "bleeding"),
            began: false
        }]
    );
    assert!(
        !w.cure(player, "clear_head", &mut events),
        "nothing left to cure"
    );
    assert!(!w.cure(player, "antidote", &mut events));
}

#[test]
fn the_player_knows_their_own_statuses_but_sees_only_some_on_others() {
    let mut w = world_on("#####\n#@r.#\n#####\n", "hp = 1000");
    let (player, rat) = (w.player_id(), ActorId(1));
    afflict(&mut w, player, "poisoned", 1, None);
    afflict(&mut w, player, "bleeding", 1, None);
    afflict(&mut w, rat, "poisoned", 1, None);
    w.apply(&Action::Wait);
    let names = |w: &World| -> Vec<String> {
        (w.perception().own_effects())
            .map(|s| w.content().status(s).name.clone())
            .collect()
    };
    assert_eq!(
        names(&w),
        ["Bleeding", "Poisoned"],
        "the most important first"
    );
    assert_eq!(
        w.perception().effects_of(rat).count(),
        0,
        "poison does not show"
    );
    afflict(&mut w, rat, "bleeding", 1, None);
    w.apply(&Action::Wait);
    let shows: Vec<StatusId> = w.perception().effects_of(rat).collect();
    assert_eq!(shows, [status(&w, "bleeding")]);
    // The stats dump names them, never how bad they are.
    let rows = crate::dump::layer_rows(&w, crate::dump::Layer::Stats);
    assert!(
        rows.contains(&"Effects Bleeding, Poisoned".to_string()),
        "{rows:?}"
    );
}

#[test]
fn status_effects_are_saved_and_in_the_state_hash() {
    let mut w = world_on("#####\n#@r.#\n#####\n", "hp = 1000");
    let (player, rat) = (w.player_id(), ActorId(1));
    let plain = w.state_hash();
    afflict(&mut w, rat, "bleeding", 2, Some(player));
    afflict(&mut w, player, "poisoned", 6, None);
    assert_ne!(w.state_hash(), plain);
    run(&mut w, "wait*3");
    let bytes = crate::save::encode(&w);
    let mut loaded = crate::save::decode(&bytes, w.content().clone()).expect("loads");
    assert_eq!(loaded.state(), w.state());
    run(&mut w, "wait*20");
    run(&mut loaded, "wait*20");
    assert_eq!(loaded.state_hash(), w.state_hash());
    // A save whose effects this content cannot have is refused.
    let mut state = w.state().clone();
    let me = state.actors.get_mut(&player).expect("player");
    let effects = &mut me.inputs_unmade().effects;
    *effects = Default::default();
    effects.add(StatusId(0), w.content().status(StatusId(0)), 1, None);
    let unknown = u16::try_from(w.content().status_defs().len()).expect("a status id");
    effects
        .iter_mut()
        .for_each(|e| e.status = StatusId(unknown));
    assert!(matches!(
        World::from_state(w.content().clone(), state),
        Err(WorldError::InconsistentState(_))
    ));
}

#[test]
fn wounds_and_poison_replay() {
    let map = "#######\n#@k.n.#\n#..b..#\n#######\n";
    let mut w = world_on(map, "hp = 1000");
    let content = w.content().clone();
    let mut replay = Replay::new(&w);
    let actions = "afflict:poisoned*4 afflict:bleeding*2 wait*5";
    for action in parse_actions(actions).expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    let verified = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(content)
        .expect("the replay verifies");
    assert_eq!(verified.state_hash(), w.state_hash());
}

/// The player alone, suffering each of `statuses` (id, severity) in turn, after `seconds`.
fn suffered(statuses: &[(&str, u16)], hp: i32, seconds: u64) -> World {
    let mut w = world_on("####\n#@.#\n####\n", "hp = 30");
    let (player, now) = (w.state.player, w.state.time);
    for &(id, severity) in statuses {
        let status = w.content().status_id(id).expect(id);
        w.afflict(player, status, severity, None, &mut Vec::new());
    }
    w.player_mut().hp = hp;
    w.pass_time([player].into_iter(), now, seconds, &mut Vec::new());
    w
}

#[test]
fn a_tick_that_costs_no_hit_points_is_no_harm() {
    for (id, seconds) in [("holy_wrath", 6), ("ebbing", 20)] {
        let w = suffered(&[(id, 1), ("asleep", 1)], 30, seconds);
        let asleep = w.content().status_id("asleep").expect("asleep");
        assert!(w.state.player().effects.has(asleep), "{id} wakes no one");
    }
    let w = suffered(&[("holy_wrath", 1), ("swallowed", 3)], 1, 6);
    let swallowed = w.content().status_id("swallowed");
    assert_eq!(w.death().map(|d| d.of), Some(swallowed));
}

#[test]
fn nothing_comes_over_the_dead_player() {
    let mut w = suffered(&[], 1, 0);
    let player = w.state.player;
    let harm = crate::world::combat::fight::Harm::Barbs;
    assert!(w.hurt(player, 1, harm, &mut Vec::new()));
    let death = w.death().cloned();
    let stiffening = w.content().status_id("stiffening").expect("stiffening");
    let max = w.content().status(stiffening).max;
    let mut events = Vec::new();
    w.afflict(player, stiffening, max, None, &mut events);
    assert_eq!(events, []);
    assert_eq!(w.death().cloned(), death);
}
