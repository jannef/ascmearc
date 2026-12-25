//! Weapon abilities in the world (the combat progression design §4, §6): each triggered
//! ability on a hand-made fight, for the player and for creatures with the rank alike, the abuse
//! rules (Rend once an attack and never on a bash, Staggered refreshed never stacked, Pinned
//! keeping the longer, Deep cut to bleeding's max, one riposte from the style and a switch
//! together, Light-footed spent by one action), no draw while no rank qualifies, the three
//! talents, the menu's rows, and the news of a rank that teaches one.

use super::blow::Made;
use super::powers::{Moments, Situation};
use crate::ability::{Ability, Unavailable};
use crate::action::AttackKind;
use crate::combat::{Category, Strike};
use crate::content::Trigger;
use crate::object::Stack;
use crate::test_support::{
    Rolled, Scene, actor_at, afflict, blow_label, draws, kobold_at, learn, level_to_spent,
    replays_and_saves, rig, rig_blow, rig_each, rig_trial, run, said, scene, showcase_caster,
    times_said, times_said_part, weapon_values as values, wear,
};
use crate::world::*;

// Sure blades that do a point or two, a cleaver that takes a third of a post at once, a foil that
// parries nearly everything, a staff that threatens on every roll, a shield to block and bash.
const OBJECTS: &str = r##"
[[object]]
id = "wa_knife"
name = "test knife"
glyph = ")"
fg = "#c0c0c0"
class = "melee_weapons"
materials = ["steel"]
weight = 300
value = 0
slot = "main_hand"
light_weapon = true
damage = "1d2"
to_hit = 20
category = "long_blades"
damage_type = "slashing"

[[object]]
id = "wa_cleaver"
name = "test cleaver"
glyph = ")"
fg = "#c0c0c0"
class = "melee_weapons"
materials = ["steel"]
weight = 1000
value = 0
slot = "main_hand"
damage = "1d2+38"
to_hit = 20
category = "long_blades"
damage_type = "slashing"

[[object]]
id = "wa_axe"
name = "test axe"
glyph = ")"
fg = "#c0c0c0"
class = "melee_weapons"
materials = ["steel"]
weight = 1000
value = 0
slot = "main_hand"
damage = "1d2+38"
to_hit = 20
category = "axes"
damage_type = "slashing"

[[object]]
id = "wa_foil"
name = "test foil"
glyph = ")"
fg = "#c0c0c0"
class = "melee_weapons"
materials = ["steel"]
weight = 500
value = 0
slot = "main_hand"
damage = "1d2"
parry = 20
category = "long_blades"
damage_type = "piercing"

[[object]]
id = "wa_staff"
name = "test staff"
glyph = ")"
fg = "#c0c0c0"
class = "melee_weapons"
materials = ["wood"]
weight = 1500
value = 0
slot = "main_hand"
two_handed = true
damage = "1d2"
to_hit = 20
threat = 2
category = "staves"
spell_hand = true
damage_type = "bludgeoning"

[[object]]
id = "wa_shield"
name = "test shield"
glyph = "["
fg = "#c0c0c0"
class = "shields"
armour_skill = "light_armour"
materials = ["wood"]
weight = 2500
value = 0
slot = "off_hand"
shield = 20
bash = "1d2"
"##;

// A post (the player's target), a spearman, and an archer that only stand (`world` keeps them
// from acting), and a brute that fights.
const CREATURES: &str = r##"
[[creature]]
id = "wa_post"
name = "post"
glyph = "p"
fg = "#806040"
weight = 60000
faction = "vermin"
speed = 100
base_hp = 100

[[creature]]
id = "wa_brute"
name = "brute"
glyph = "b"
fg = "#806040"
weight = 60000
faction = "vermin"
base_hp = 1000
attack = { damage = "1d2", damage_type = "bludgeoning", name = "fist", verb = "hits", to_hit = 2 }

[[creature]]
id = "wa_spearman"
name = "spearman"
glyph = "s"
fg = "#806040"
weight = 60000
faction = "vermin"
speed = 100
base_hp = 1000
weapon_skills = { spears = 50 }

[[creature]]
id = "wa_novice"
name = "novice"
glyph = "n"
fg = "#806040"
weight = 60000
faction = "vermin"
speed = 100
base_hp = 1000
weapon_skills = { spears = 40 }

[[creature]]
id = "wa_archer"
name = "archer"
glyph = "a"
fg = "#806040"
weight = 60000
faction = "vermin"
speed = 100
base_hp = 1000
weapon_skills = { bows = 50 }
"##;

/// Every weapon ability file emptied, and the talent effects naming them dropped.
fn without_abilities(mut scene: Scene) -> Scene {
    let files = crate::content::ContentFiles::builtin();
    for (path, _) in files.table("weapon_abilities") {
        scene = scene.file(path, "");
    }
    for (path, text) in files
        .table("talents")
        .filter(|(_, t)| t.contains("weapon_stamina"))
    {
        let kept: Vec<&str> = (text.lines())
            .filter(|l| !l.contains("weapon_stamina"))
            .collect();
        scene = scene.file(path, &kept.join("\n"));
    }
    scene
}

/// The game's content with the test objects, creatures, and `map`; `abilities` false leaves the
/// weapon abilities out.
fn content(map: &str, abilities: bool) -> Arc<Content> {
    let yard = (scene(map.trim_end()).without_miscasts())
        .file("data/objects/zz_wa_test.toml", OBJECTS)
        .file("data/creatures/zz_wa_test.toml", CREATURES)
        .legend('p', "creature = \"wa_post\"")
        .legend('b', "creature = \"wa_brute\"")
        .legend(
            's',
            "creature = \"wa_spearman\", carry = [\"spear\"], wield = \"spear\"",
        )
        .legend(
            'n',
            "creature = \"wa_novice\", carry = [\"spear\"], wield = \"spear\"",
        )
        .legend(
            'a',
            "creature = \"wa_archer\", carry = [\"short_bow\", \"arrow*5\"], \
             wield = [\"short_bow\", \"arrow\"]",
        )
        .legend(
            'A',
            "creature = \"wa_archer\", carry = [\"short_bow\"], wield = \"short_bow\"",
        );
    if abilities {
        yard
    } else {
        without_abilities(yard)
    }
    .content()
}

/// A world on `map` where the posts, spearmen, and archers never get to act: they only stand
/// (what they do comes of the triggers alone).
pub(super) fn world(map: &str) -> World {
    let mut w = World::new(content(map, true), "scene", None).expect("world");
    crate::test_support::noticed(&mut w);
    let content = w.content().clone();
    for actor in w.state.actors.values_mut() {
        if content.creature(actor.creature).speed == 100 {
            actor.energy = -1_000_000_000;
        }
    }
    w
}

/// Actor `id` holds `object` in a free slot it fits.
pub(super) fn give(w: &mut World, id: ActorId, object: &str) {
    let stack = Stack::one(crate::test_support::object(w, object));
    wear(w, id, stack);
}

fn severity(w: &World, id: ActorId, status: &str) -> u16 {
    let status = w.content().status_id(status).expect(status);
    (w.state.actors.get(&id))
        .and_then(|a| a.effects.get(status))
        .map_or(0, |e| e.severity)
}

fn hits(outcome: &Outcome, by: ActorId, kind: AttackKind) -> usize {
    (outcome.events.iter())
        .filter(|e| {
            matches!(e, Event::Attacked { attacker, kind: k, strike: Some(s), .. }
                if *attacker == by && *k == kind && s.is_hit())
        })
        .count()
}

fn attacks(outcome: &Outcome, by: ActorId, kind: AttackKind) -> usize {
    (outcome.events.iter())
        .filter(|e| matches!(e, Event::Attacked { attacker, kind: k, .. } if *attacker == by && *k == kind))
        .count()
}

#[test]
fn rend_fires_once_when_both_blades_hit_and_never_on_a_bash() {
    // Whether the main hand's blow lands, and the other's.
    for (off, twin, landed, rends) in [
        ("wa_knife", 40, [true, true], 1),
        ("wa_knife", 40, [true, false], 0),
        ("wa_knife", 40, [false, true], 0),
        ("wa_knife", 30, [true, true], 0), // Below the rank.
        // A blade and a shield, even at Twin Blades 10: a bash is no second hand.
        ("wa_shield", 100, [true, true], 0),
    ] {
        let mut w = world("#####\n#@p.#\n#####\n");
        let (player, post) = (w.player_id(), actor_at(&w, 2, 1));
        give(&mut w, player, "wa_knife");
        give(&mut w, player, off);
        let ranks = [
            ("long_blades", 10),
            ("twin_blades", twin),
            ("sword_and_board", 100),
        ];
        values(&mut w, player, &ranks);
        let bump = |w: &mut World| w.apply(&Action::Move(Dir::E));
        rig_trial(&mut w, bump, |_, out| {
            let blows = out.events.iter().filter_map(|e| match e {
                Event::Attacked {
                    attacker, strike, ..
                } if *attacker == player => Some(strike.is_some_and(|s| s.is_hit())),
                _ => None,
            });
            blows.eq(landed)
        });
        let hp = w.state.actors[&post].hp;
        bump(&mut w);
        let case = format!("{off}, Twin Blades {twin}, {landed:?}");
        assert_eq!(
            times_said_part(&w, "Your blades rend the post."),
            rends,
            "{case}"
        );
        // Rend is one roll of the main hand's dice on top of the blows.
        let lost = hp - w.state.actors[&post].hp;
        assert!(rends == 0 || lost >= 3, "two blows and the rend: {lost}");
    }
}

/// The player (a knife and a shield, Sword and Board at `value`) beside the brute, the seed
/// rigged so that the brute's blow in the next wait is blocked by the shield: the world and
/// the brute.
fn blocking(value: u16) -> (World, ActorId) {
    let mut w = world("#####\n#@b.#\n#####\n");
    let (player, brute) = (w.player_id(), actor_at(&w, 2, 1));
    give(&mut w, player, "wa_knife");
    give(&mut w, player, "wa_shield");
    values(
        &mut w,
        player,
        &[("long_blades", 10), ("sword_and_board", value)],
    );
    rig_trial(
        &mut w,
        |w| w.apply(&Action::Wait),
        |_, out| {
            (out.events.iter()).any(|e| {
                matches!(e, Event::Attacked { attacker, strike: Some(Strike::Missed { by: Some(Category::Shield) }), .. }
                    if *attacker == brute)
            })
        },
    );
    (w, brute)
}

#[test]
fn staggering_block_staggers_the_striker_one_degree() {
    let (mut w, brute) = blocking(40);
    w.apply(&Action::Wait);
    assert_eq!(severity(&w, brute, "staggered"), 1);
}

#[test]
fn staggering_block_is_said() {
    let (mut w, _) = blocking(40);
    w.apply(&Action::Wait);
    let said = said(&w);
    assert!(said.iter().any(|m| m.starts_with("You block")), "{said:#?}");
    assert!(
        said.iter()
            .any(|m| m == "The brute staggers from your shield."),
        "{said:#?}"
    );
}

#[test]
fn staggered_twice_in_one_action_is_one_degree() {
    // Kept for one slowed action: a second only refreshes it.
    let mut w = world("#####\n#@b.#\n#####\n");
    let (player, brute) = (w.player_id(), actor_at(&w, 2, 1));
    let staggered = w.content().status_id("staggered").expect("staggered");
    let mut events = Vec::new();
    w.afflict(brute, staggered, 1, Some(player), &mut events);
    w.afflict(brute, staggered, 1, Some(player), &mut events);
    assert_eq!(severity(&w, brute, "staggered"), 1);
}

#[test]
fn without_the_styles_rank_a_block_never_staggers() {
    let (mut w, brute) = blocking(30);
    w.apply(&Action::Wait);
    assert_eq!(severity(&w, brute, "staggered"), 0);
}

#[test]
fn pinned_keeps_the_longer_and_blocks_a_step() {
    let mut w = world("#####\n#@.p#\n#####\n");
    let player = w.player_id();
    let pinned = w.content().status_id("pinned").expect("pinned");
    let mut events = Vec::new();
    w.afflict(player, pinned, 3, None, &mut events);
    w.afflict(player, pinned, 1, None, &mut events);
    assert_eq!(severity(&w, player, "pinned"), 3, "the longer kept");
    w.afflict(player, pinned, 2, None, &mut events);
    assert_eq!(severity(&w, player, "pinned"), 3, "never added");
    let from = w.player_pos();
    // The step is a struggle (`hold.rs`): failed, they stay.
    rig(&mut w, "hold/struggle/player", |r| {
        crate::combat::roll_natural(r) == crate::combat::FUMBLE
    });
    w.apply(&Action::Move(Dir::E));
    assert_eq!(w.player_pos(), from, "pinned where they stand");
}

#[test]
fn deep_cut_bleeds_more_on_a_big_hit_up_to_the_max() {
    let bled = |value: u16, before: u16| {
        let mut w = world("#####\n#@p.#\n#####\n");
        let (player, post) = (w.player_id(), actor_at(&w, 2, 1));
        give(&mut w, player, "wa_cleaver");
        values(&mut w, player, &[("long_blades", value)]);
        if before > 0 {
            let bleeding = w.content().status_id("bleeding").expect("bleeding");
            w.afflict(post, bleeding, before, None, &mut Vec::new());
        }
        rig_blow(&mut w, (player, post), Rolled::Hit);
        w.apply(&Action::Move(Dir::E));
        severity(&w, post, "bleeding")
    };
    assert_eq!(bled(50, 0), bled(40, 0) + 1, "a degree more");
    assert_eq!(bled(50, 5), 5, "never past bleeding's max");
}

/// Actor `target` is Stunned (a sneak attack's second door: it need not be unaware).
fn stun(w: &mut World, target: ActorId) {
    let stunned = w.content().status_id("stunned").expect("stunned");
    w.afflict(target, stunned, 1, None, &mut Vec::new());
}

/// The stream of the turns of a status the player's weapon ability gives `post`.
fn turns_label(w: &World, post: ActorId) -> String {
    let actors = &w.state.actors;
    let (player, post) = (actors.key(w.player_id()), actors.key(post));
    format!("weapon_ability/status/{player}/{post}")
}

/// The player, with `values_of`, attacks the post `ahead` by `action` (a blow or a shot), the post
/// Stunned first when `stunned`, the attack rigged to hit and a status's turns, if it rolls
/// any, to `turns` (a 1d2): the post's `status` then.
fn sneak_status(
    (map, ahead): (&str, (i32, i32)),
    values_of: &[(&str, u16)],
    (action, stunned, status, turns): (Action, bool, &str, i32),
) -> u16 {
    let mut w = world(map);
    let (player, post) = (w.player_id(), actor_at(&w, ahead.0, ahead.1));
    if matches!(action, Action::Fire(_)) {
        give(&mut w, player, "short_bow");
        let arrow = w.content().object_id("arrow").expect("arrow");
        wear(&mut w, player, Stack::new(arrow, 40));
    } else {
        give(&mut w, player, "dagger");
    }
    values(&mut w, player, values_of);
    let kind = match action {
        Action::Fire(_) => AttackKind::Ranged,
        _ => AttackKind::Melee,
    };
    if stunned {
        stun(&mut w, post);
    }
    let blow = blow_label(&w, player, post);
    let status_turns = turns_label(&w, post);
    let hit = |r: &mut crate::rng::Rng| Rolled::Hit.rolls(r);
    let rolled = |r: &mut crate::rng::Rng| r.range(1, 2) == turns;
    rig_each(&mut w, &[(&blow, &hit), (&status_turns, &rolled)]);
    let outcome = w.apply(&action);
    assert_eq!(hits(&outcome, player, kind), 1, "rigged to hit");
    severity(&w, post, status)
}

/// The bleeding of the post after a dagger's blow by one at daggers `value`.
fn bled(value: u16, stunned: bool) -> u16 {
    let fight = ("#####\n#@p.#\n#####\n", (2, 1));
    let values = [("daggers", value)];
    sneak_status(
        fight,
        &values,
        (Action::Move(Dir::E), stunned, "bleeding", 1),
    )
}

#[test]
fn knife_in_the_dark_bleeds_a_foe_a_dagger_sneak_attacks_a_degree_more() {
    // Anyone's dagger sneak attack: no skill needed for it; the same blows else.
    assert_eq!(bled(50, true), bled(40, true) + 1, "the vein found");
}

#[test]
fn knife_in_the_dark_does_not_bleed_a_foe_that_is_ready() {
    assert_eq!(bled(50, false), bled(40, false));
}

/// The pinning of the post after a shot by one at Marksman `value`, the turns rolled `turns`.
fn pinned(value: u16, stunned: bool, turns: i32) -> u16 {
    let fight = ("#######\n#@..p.#\n#######\n", (4, 1));
    let values = [("bows", 10), ("marksman", value)];
    sneak_status(
        fight,
        &values,
        (Action::Fire(Pos::new(4, 1)), stunned, "pinned", turns),
    )
}

#[test]
fn hunters_shot_pins_a_foe_a_shot_sneak_attacks_for_the_turns_it_rolls() {
    assert_eq!(pinned(60, true, 1), 1, "a turn");
    assert_eq!(pinned(60, true, 2), 2, "or two");
}

#[test]
fn below_marksman_six_hunters_shot_pins_nothing() {
    assert_eq!(pinned(50, true, 2), 0);
}

#[test]
fn hunters_shot_pins_no_foe_that_is_ready() {
    assert_eq!(pinned(60, false, 2), 0);
}

/// The player, holding `held` and with `ranks`, bumps the post, the blow rigged to `rolled`: the
/// degree of `status` it then has.
fn bumped(held: &[&str], ranks: &[(&str, u16)], rolled: Rolled, status: &str) -> u16 {
    let mut w = world("#####\n#@p.#\n#####\n");
    let (player, post) = (w.player_id(), actor_at(&w, 2, 1));
    for object in held {
        give(&mut w, player, object);
    }
    values(&mut w, player, ranks);
    rig_blow(&mut w, (player, post), rolled);
    w.apply(&Action::Move(Dir::E));
    severity(&w, post, status)
}

#[test]
fn a_blow_that_fires_an_ability_lands_its_status() {
    let staves = [("staves", 10), ("staff_fighter", 40)];
    for (what, held, ranks, rolled, status) in [
        (
            "crushing blow",
            &["wa_axe"][..],
            &[("axes", 50)][..],
            Rolled::Hit,
            "staggered",
        ),
        // With a shield on each arm every blow is a bash.
        (
            "staggering bash",
            &["wa_shield", "wa_shield"],
            &[("shield_bash", 50)],
            Rolled::Hit,
            "staggered",
        ),
        ("trip", &["wa_staff"], &staves, Rolled::Critical, "pinned"),
    ] {
        assert_eq!(bumped(held, ranks, rolled, status), 1, "{what}");
        assert_eq!(
            bumped(held, &[], rolled, status),
            0,
            "{what} without its rank"
        );
    }
}

#[test]
fn a_critical_fires_the_abilities_of_its_skill_and_style() {
    for (what, skill, style, status, turns) in [
        (
            "staggering fist",
            "unarmed",
            "serpent_style",
            "staggered",
            1,
        ),
        ("pinning shot", "bows", "marksman", "pinned", 1),
        ("pinning shot", "bows", "marksman", "pinned", 3),
    ] {
        let mut w = world("#####\n#@p.#\n#####\n");
        let (player, post) = (w.player_id(), actor_at(&w, 2, 1));
        values(&mut w, player, &[(style, 40)]);
        let table = w.content().weapon_skills();
        let skills = AttackSkills {
            skill: table.id(skill),
            style: table.id(style),
        };
        let fired = Situation {
            owner: player,
            moment: Moments::on(Trigger::Critical),
            other: post,
            made: Made::handless(AttackKind::Melee, skills),
            power: None,
            blow: None,
        };
        // The turns, where it rolls any (a 1d3).
        let label = turns_label(&w, post);
        rig(&mut w, &label, |r| r.range(1, 3) == turns);
        w.trigger(fired, &mut Vec::new());
        assert_eq!(severity(&w, post, status), turns as u16, "{what}");
    }
}

#[test]
fn riposte_from_the_style_and_a_switch_together_is_one() {
    let mut w = world("#####\n#@b.#\n#####\n");
    let (player, brute) = (w.player_id(), actor_at(&w, 2, 1));
    give(&mut w, player, "wa_foil");
    values(&mut w, player, &[("long_blades", 10), ("duelist", 40)]);
    w.player_mut().rare_mut().free_blows.riposte = true;
    // The brute's blow in the next wait turned by the player's Parry.
    let parried = move |out: &Outcome| {
        (out.events.iter())
            .filter(|e| matches!(e, Event::Attacked { attacker, strike: Some(Strike::Missed { by: Some(Category::Parry) }), .. } if *attacker == brute))
            .count()
    };
    rig_trial(
        &mut w,
        |w| w.apply(&Action::Wait),
        |_, out| parried(&out) == 1,
    );
    let outcome = w.apply(&Action::Wait);
    assert_eq!(
        attacks(&outcome, player, AttackKind::Melee),
        1,
        "one blow back"
    );
}

#[test]
fn a_creature_with_the_rank_braces_and_one_without_does_not() {
    let mut w = world("#######\n#@.s..#\n#######\n");
    let spearman = actor_at(&w, 3, 1);
    let outcome = w.apply(&Action::Move(Dir::E));
    assert_eq!(attacks(&outcome, spearman, AttackKind::Melee), 1);
    let mut w = world("#######\n#@.n..#\n#######\n");
    let novice = actor_at(&w, 3, 1);
    let outcome = w.apply(&Action::Move(Dir::E));
    assert_eq!(attacks(&outcome, novice, AttackKind::Melee), 0);
}

#[test]
fn brace_of_steel_staggers_a_braced_foe() {
    // The player braces with a spear: the brute steps up and is struck.
    let mut w = world("######\n#@.b.#\n######\n");
    let (player, brute) = (w.player_id(), actor_at(&w, 3, 1));
    give(&mut w, player, "spear");
    values(&mut w, player, &[("spears", 50)]);
    w.player_takes("brace_of_steel", None);
    rig_trial(
        &mut w,
        |w| w.apply(&Action::Wait),
        |_, out| hits(&out, player, AttackKind::Melee) == 1,
    );
    w.apply(&Action::Wait);
    assert_eq!(severity(&w, brute, "staggered"), 1, "{:#?}", said(&w));
}

#[test]
fn point_blank_shoots_only_with_ammunition_ready_and_the_arms_free() {
    // An archer with arrows, and one without; one closed over, and one raging.
    let (armed, without) = ("######\n#.@a.#\n######\n", "######\n#.@A.#\n######\n");
    for (map, status, shots) in [
        (armed, None, 1),
        (without, None, 0),
        (armed, Some("engulfed"), 0),
        (armed, Some("swallowed"), 0),
        (armed, Some("raging"), 1),
    ] {
        let mut w = world(map);
        let (player, archer) = (w.player_id(), actor_at(&w, 3, 1));
        if let Some(status) = status {
            afflict(&mut w, archer, status, 5);
        }
        let (from, before) = (Pos::new(1, 1), draws(&w));
        let mut events = Vec::new();
        w.step_up(player, from, &mut events);
        let shot =
            |e: &&Event| matches!(e, Event::Attacked { attacker, .. } if *attacker == archer);
        assert_eq!(events.iter().filter(shot).count(), shots, "{status:?}");
        assert_eq!(draws(&w) > before, shots > 0, "nothing shot, nothing drawn");
    }
}

#[test]
fn hit_and_run_halves_the_next_action_once() {
    let mut w = world("########\n#@...p.#\n########\n");
    let player = w.player_id();
    give(&mut w, player, "javelin");
    values(&mut w, player, &[("thrown", 10), ("skirmisher", 40)]);
    let target = Pos::new(5, 1);
    let post = actor_at(&w, 5, 1);
    rig_blow(&mut w, (player, post), Rolled::Hit);
    let item = w.state.player().inventory.len() - 1;
    w.apply(&Action::Throw { item, at: target });
    assert_eq!(
        severity(&w, player, "light_footed"),
        1,
        "given, not spent by the throw"
    );
    let quick = w.apply(&Action::Wait).elapsed;
    assert_eq!(
        severity(&w, player, "light_footed"),
        0,
        "spent by one action"
    );
    let slow = w.apply(&Action::Wait).elapsed;
    assert_eq!(quick * 2, slow, "the next action costs half");
}

/// The player, with `ranks` and holding `held`, takes `actions` beside the creature on `map`:
/// the state's hash after each, with the weapon abilities' data or without.
fn hashes(map: &str, held: &[&str], ranks: &[(&str, u16)], stunned: bool, data: bool) -> Vec<u64> {
    let mut w = World::new(content(map, data), "scene", None).expect("world");
    let (player, foe) = (w.player_id(), actor_at(&w, 2, 1));
    for object in held {
        give(&mut w, player, object);
    }
    values(&mut w, player, ranks);
    let actions = [Action::Move(Dir::E), Action::Wait];
    (actions.iter().cycle().take(6))
        .map(|action| {
            if stunned {
                stun(&mut w, foe);
            }
            w.apply(action);
            w.state_hash()
        })
        .collect()
}

#[test]
fn an_ability_draws_nothing_while_no_rank_qualifies() {
    // The hits, the blocks, and the sneak attacks of one a rank short of what they would fire.
    let board = [("long_blades", 40), ("sword_and_board", 30)];
    for (map, held, ranks, stunned) in [
        (
            "####\n#@b#\n####\n",
            &["wa_knife", "wa_shield"][..],
            &board[..],
            false,
        ),
        ("####\n#@p#\n####\n", &["dagger"], &[("daggers", 40)], true),
    ] {
        let fight = |data| hashes(map, held, ranks, stunned, data);
        assert_eq!(fight(true), fight(false), "{held:?}");
    }
    // A reflection's: a spell its shield blocked.
    let cast = |data| {
        let (mut w, kobold) = reflector(spell_content(RAY, data), "wizard", 90);
        rig_cast(&mut w, kobold, "use:arcane_bolt", blocked_first);
        cast_at_kobold(&mut w, kobold, "use:arcane_bolt");
        w.state_hash()
    };
    assert_eq!(cast(true), cast(false));
}

/// Skill scale: Brace (old rank 5) needs spears value 50.
#[test]
fn brace_is_taught_at_its_value_and_not_below() {
    let mut w = world("#####\n#@p.#\n#####\n");
    let player = w.player_id();
    let content = w.content().clone();
    let brace = content.weapon_ability_id("brace").expect("brace");
    let at = content.weapon_ability(brace).value;
    let knows =
        |w: &World| (w.state.player().weapon_abilities(&content).iter()).any(|(_, a)| *a == brace);
    values(&mut w, player, &[("spears", at - 1)]);
    assert!(!knows(&w), "short of Brace");
    values(&mut w, player, &[("spears", at)]);
    assert!(knows(&w), "its value teaches Brace");
}

#[test]
fn early_mastery_teaches_a_rank_sooner() {
    let mut w = world("#####\n#@p.#\n#####\n");
    let player = w.player_id();
    values(&mut w, player, &[("long_blades", 40)]);
    let content = w.content().clone();
    let deep = content.weapon_ability_id("deep_cut").expect("deep cut");
    let knows =
        |w: &World| (w.state.player().weapon_abilities(&content).iter()).any(|(_, a)| *a == deep);
    assert!(!knows(&w));
    w.player_takes("early_mastery", None);
    assert!(knows(&w));
}

#[test]
fn the_menu_lists_what_ranks_teach_greyed_as_firing_by_itself() {
    let mut w = world("#####\n#@p.#\n#####\n");
    let content = w.content().clone();
    w.apply(&Action::SetWeaponValue {
        skill: "long_blades".into(),
        value: 50,
    });
    assert!(
        (said(&w).iter())
            .any(|m| m == "You feel more skilled with long blades. You have learned the deep cut."),
        "{:#?}",
        said(&w)
    );
    let mine = w.perception().abilities();
    let deep = (mine.iter())
        .find(|a| matches!(a.ability, Ability::Weapon(..)))
        .expect("a weapon ability");
    assert_eq!(deep.ability.name(&content), "Long blades: Deep cut");
    assert_eq!(deep.unavailable, Some(Unavailable::FiresByItself));
    assert_eq!(deep.ability.action(&content, Some(Dir::E)), None);
    // Listed once, under the first skill that teaches it.
    let rows = mine
        .iter()
        .filter(|a| a.ability.id(&content) == "deep_cut")
        .count();
    assert_eq!(rows, 1);
}

// Spell reflection: Sword and Board's capstone turns a spell its shield blocked back.

/// The game's content with the test objects and the wizard's Arcane bolt as `bolt` says (its
/// shape, resolution, and dice); `abilities` false leaves the weapon abilities out.
fn spell_content(bolt: &str, abilities: bool) -> Arc<Content> {
    // Spoken only, so a caster with a weapon and a shield in hand still casts it (a gesture
    // would need a free hand: the spell components design §8).
    let text = format!(
        "[[spell]]\ncomponents = [\"verbal\"]\nid = \"arcane_bolt\"\nname = \"Arcane bolt\"\ndescription = \"x\"\n\
         difficulty = 14\nschool = \"evocation\"\nkind = \"damage\"\ndamage_type = \"force\"\n{bolt}\n"
    );
    let spells = (scene("")
        .without_miscasts()
        .file("data/objects/zz_wa_test.toml", OBJECTS))
    .file("data/spells/arcane_bolt.toml", &text);
    if abilities {
        spells
    } else {
        without_abilities(spells)
    }
    .content()
}

/// An attack ray, 3d6, a die more at Intelligence 16, aimed with Intelligence.
const RAY: &str = "shape = \"ray\"\nresolution = \"attack\"\nrange = 6\n\
                   damage = \"3d6\"\naim = \"intelligence\"\n[spell.grows]\n\
                   damage = \"intelligence 16 4d6\"";

/// A level-18 `class` (a wizard: Arcane bolt) with `content`, and a kobold two cells east,
/// holding a knife and a shield, with Sword and Board at `value`; the kobold's id. No creature
/// acts.
fn reflector(content: Arc<Content>, class: &str, value: u16) -> (World, ActorId) {
    let mut w = showcase_caster(content, class);
    level_to_spent(&mut w, 18);
    learn(&mut w, "arcane_bolt");
    let kobold = kobold_at(&mut w, (2, 0), 10_000);
    give(&mut w, kobold, "wa_knife");
    give(&mut w, kobold, "wa_shield");
    values(
        &mut w,
        kobold,
        &[("long_blades", 10), ("sword_and_board", value)],
    );
    (w, kobold)
}

/// Keeps every creature from acting (those come since too).
fn freeze(w: &mut World) {
    let player = w.player_id();
    for actor in w.state.actors.values_mut() {
        if actor.id != player {
            actor.energy = -1_000_000_000;
        }
    }
}

/// The player, hit points and mana topped up (and plenty of both: no hit is a big one), no
/// status on them, takes `action` aimed at the kobold's cell, no creature acting; the spell
/// blows of it: (attacker, target, strike).
fn cast_at_kobold(w: &mut World, kobold: ActorId, action: &str) -> Vec<(ActorId, ActorId, Strike)> {
    w.edit_player().hp_base = 10_000;
    w.player_mut().hp = 10_000;
    w.edit_player().effects = Default::default();
    w.player_mut().mana = 40;
    w.state.actors.get_mut(&kobold).expect("kobold").hp = 10_000;
    freeze(w);
    let at = w.state.actors[&kobold].pos;
    let action = format!("{action}:{},{}", at.x, at.y);
    let actions = crate::action::parse_actions(&action).expect("an action");
    let out = w.apply(&actions[0]);
    spell_blows(&out.events)
}

/// The spell blows among `events`: (attacker, target, strike).
fn spell_blows(events: &[Event]) -> Vec<(ActorId, ActorId, Strike)> {
    (events.iter())
        .filter_map(|e| match *e {
            Event::Attacked {
                attacker,
                target,
                kind: AttackKind::Spell,
                strike: Some(strike),
                ..
            } => Some((attacker, target, strike)),
            _ => None,
        })
        .collect()
}

const BLOCKED: Strike = Strike::Missed {
    by: Some(Category::Shield),
};

type Blows = Vec<(ActorId, ActorId, Strike)>;

/// Rigs the seed so that the player's `action` at the kobold ([`cast_at_kobold`]) comes to
/// spell blows of which `premise` holds (tried on a copy).
fn rig_cast(w: &mut World, kobold: ActorId, action: &str, premise: impl Fn(&Blows) -> bool) {
    rig_trial(
        w,
        |w| cast_at_kobold(w, kobold, action),
        |_, blows| premise(&blows),
    );
}

/// Whether the first blow is a spell a shield blocked.
fn blocked_first(blows: &Blows) -> bool {
    blows.first().is_some_and(|b| b.2 == BLOCKED)
}

fn turned_back(blows: &Blows, kobold: ActorId) -> usize {
    blows.iter().filter(|b| b.0 == kobold).count()
}

/// The arcane bolt cast at the reflecting kobold (Sword and Board 10), the seed rigged to have
/// its shield block it: the world, the kobold, and the spell blows.
fn blocked_bolt() -> (World, ActorId, Blows) {
    let (mut w, kobold) = reflector(spell_content(RAY, true), "wizard", 100);
    rig_cast(&mut w, kobold, "use:arcane_bolt", blocked_first);
    let blows = cast_at_kobold(&mut w, kobold, "use:arcane_bolt");
    (w, kobold, blows)
}

#[test]
fn a_blocked_spell_is_turned_back_at_its_caster() {
    let (w, kobold, blows) = blocked_bolt();
    let player = w.player_id();
    assert_eq!(blows.len(), 2, "{blows:?}");
    assert_eq!((blows[1].0, blows[1].1), (kobold, player), "at its caster");
}

#[test]
fn a_creatures_spell_the_player_blocks_is_turned_back_at_it() {
    let content = spell_content(RAY, true);
    let (mut w, kobold) = reflector(content.clone(), "wizard", 0);
    let player = w.player_id();
    w.edit_player()
        .inventory
        .set_equipment(Default::default(), &content);
    give(&mut w, player, "wa_knife");
    give(&mut w, player, "wa_shield");
    let skills = [("long_blades", 10), ("sword_and_board", 100)];
    values(&mut w, player, &skills);
    w.edit_player().hp_base = 10_000;
    w.player_mut().hp = 10_000;
    w.state.actors.get_mut(&kobold).expect("kobold").mana = 1_000;
    let bolt = content.spell_id("arcane_bolt").expect("the bolt");
    let cast = |w: &mut World| -> Blows {
        let mut events = Vec::new();
        let at = crate::action::ReadTarget::Cell(w.player_pos());
        w.cast_at(kobold, (bolt, at), &mut events);
        spell_blows(&events)
    };
    rig_trial(&mut w, cast, |_, blows| blocked_first(&blows));
    let whose: Vec<_> = cast(&mut w).iter().map(|b| (b.0, b.1)).collect();
    assert_eq!(whose, [(kobold, player), (player, kobold)]);
}

#[test]
fn a_spell_turned_back_is_said() {
    let (w, _, _) = blocked_bolt();
    assert!(
        (said(&w).iter()).any(|m| m == "The kobold's shield turns your arcane bolt back at you."),
        "{:#?}",
        said(&w)
    );
}

#[test]
fn a_caster_their_own_spell_turned_back_kills_died_by_the_reflectors_hand() {
    let (mut w, kobold) = reflector(spell_content(RAY, true), "wizard", 100);
    rig_cast(&mut w, kobold, "use:arcane_bolt", |blows| {
        blocked_first(blows) && blows.get(1).is_some_and(|b| b.2.is_hit())
    });
    (w.player_mut().hp, w.player_mut().mana) = (1, 40);
    freeze(&mut w);
    let at = w.state.actors[&kobold].pos;
    let cast = format!("use:arcane_bolt:{},{}", at.x, at.y);
    w.apply(&crate::action::parse_actions(&cast).expect("an action")[0]);
    let death = w.death().expect("dead");
    let kobolds = w.content().creature_id("kobold");
    assert_eq!((death.by, death.cause), (kobolds, None));
}

#[test]
fn a_second_blocked_spell_in_the_reflectors_turn_is_not_turned_back() {
    // The kobold never acts: one reflection, then none until its turn, a save between or not.
    let (w, kobold, _) = blocked_bolt();
    let mut w = crate::save::decode(&crate::save::encode(&w), w.content.clone()).expect("loads");
    rig_cast(&mut w, kobold, "use:arcane_bolt", blocked_first);
    let blows = cast_at_kobold(&mut w, kobold, "use:arcane_bolt");
    assert_eq!(turned_back(&blows, kobold), 0, "once a turn: {blows:?}");
}

#[test]
fn its_action_spent_the_reflector_turns_a_blocked_spell_back_again() {
    let (mut w, kobold, _) = blocked_bolt();
    w.spend_actions(kobold, &mut Vec::new());
    rig_cast(&mut w, kobold, "use:arcane_bolt", blocked_first);
    let blows = cast_at_kobold(&mut w, kobold, "use:arcane_bolt");
    assert_eq!(turned_back(&blows, kobold), 1, "{blows:?}");
}

#[test]
fn a_rank_short_a_blocked_spell_is_never_turned_back() {
    let (mut w, kobold) = reflector(spell_content(RAY, true), "wizard", 90);
    rig_cast(&mut w, kobold, "use:arcane_bolt", blocked_first);
    let blows = cast_at_kobold(&mut w, kobold, "use:arcane_bolt");
    assert_eq!(turned_back(&blows, kobold), 0, "{blows:?}");
}

#[test]
fn a_reflected_spell_the_casters_shield_blocks_is_never_reflected_again() {
    let content = crate::test_support::builtin();
    let (mut w, kobold) = reflector(spell_content(RAY, true), "wizard", 100);
    let player = w.player_id();
    // The player blocks with a shield and the same rank.
    w.edit_player()
        .inventory
        .set_equipment(Default::default(), &content);
    give(&mut w, player, "wa_knife");
    give(&mut w, player, "wa_shield");
    values(
        &mut w,
        player,
        &[("long_blades", 10), ("sword_and_board", 100)],
    );
    rig_cast(&mut w, kobold, "use:arcane_bolt", |blows| {
        blocked_first(blows)
            && blows
                .get(1)
                .is_some_and(|b| b.0 == kobold && b.2 == BLOCKED)
    });
    let blows = cast_at_kobold(&mut w, kobold, "use:arcane_bolt");
    assert_eq!(blows.len(), 2, "no third flight: {blows:?}");
}

#[test]
fn bursts_cones_lines_and_hexes_are_never_turned_back() {
    for shape in [
        "shape = \"burst\"\nresolution = \"area\"\nrange = 6\nradius = 1\n\
         damage = \"1d2\"",
        "shape = \"cone\"\nresolution = \"area\"\nlength = 4\n\
         damage = \"1d2\"",
        "shape = \"line\"\nresolution = \"area\"\nlength = 4\n\
         damage = \"1d2\"",
    ] {
        let (mut w, kobold) = reflector(spell_content(shape, true), "wizard", 100);
        let blows = cast_at_kobold(&mut w, kobold, "use:arcane_bolt");
        assert!(!blows.is_empty(), "{shape}: it reached the kobold");
        assert!(blows.iter().all(|b| b.0 != kobold), "{shape}: {blows:?}");
    }
    let (mut w, kobold) = reflector(spell_content(RAY, true), "witch", 100);
    let hex = |w: &mut World| cast_at_kobold(w, kobold, "use:hex_of_weakness");
    rig_trial(&mut w, hex, |w, _| severity(w, kobold, "weakened") > 0);
    assert!(hex(&mut w).iter().all(|b| b.0 != kobold));
    assert_eq!(severity(&w, w.player_id(), "weakened"), 0, "nothing back");
}

/// A touch (Parry counts against it) cast by the player at the reflecting kobold beside them,
/// with a foil and a shield, the seed rigged to have its first blow come to `missed`: how many
/// blows the kobold turned back.
fn touched(missed: Strike) -> usize {
    let touch = "shape = \"touch\"\nresolution = \"touch\"\ndamage = \"1d6\"";
    let (mut w, kobold) = reflector(spell_content(touch, true), "wizard", 100);
    let content = w.content().clone();
    let me = w.state.actors.get_mut(&kobold).expect("kobold");
    me.edit(&content).inventory.set_stacks(Vec::new(), &content);
    me.edit(&content)
        .inventory
        .set_equipment(Default::default(), &content);
    give(&mut w, kobold, "wa_foil");
    give(&mut w, kobold, "wa_shield");
    let here = w.player_pos();
    w.state.actors.get_mut(&kobold).expect("kobold").pos = Pos::new(here.x + 1, here.y);
    *w.perception = w.computed_perception();
    rig_cast(&mut w, kobold, "use:arcane_bolt", |blows| {
        blows.first().is_some_and(|b| b.2 == missed)
    });
    let blows = cast_at_kobold(&mut w, kobold, "use:arcane_bolt");
    turned_back(&blows, kobold)
}

#[test]
fn a_touch_missed_by_parry_is_not_turned_back() {
    let parried = Strike::Missed {
        by: Some(Category::Parry),
    };
    assert_eq!(touched(parried), 0);
}

#[test]
fn a_touch_blocked_by_the_shield_is_turned_back() {
    assert_eq!(touched(BLOCKED), 1);
}

/// The reflecting kobold and a wizard of Intelligence 18 and Willpower 14.
fn clever_caster() -> (World, ActorId) {
    let (mut w, kobold) = reflector(spell_content(RAY, true), "wizard", 100);
    let mut all = crate::stats::PerStat::splat(10);
    all[crate::stats::Stat::Intelligence] = 18;
    all[crate::stats::Stat::Willpower] = 14;
    w.edit_player().stats = crate::stats::Stats::new(all, crate::stats::PerStat::splat(40));
    (w, kobold)
}

#[test]
fn the_casters_dice_climb_a_rung_at_intelligence_sixteen() {
    let (w, _) = clever_caster();
    let content = w.content().clone();
    let bolt = content.spell(content.spell_id("arcane_bolt").expect("bolt"));
    let roll = (w.state.player()).spell_roll(&content, bolt, crate::world::CastBy::Own);
    assert_eq!(
        roll.map(|r| r.to_string()).as_deref(),
        Some("4d6"),
        "a rung up from 3d6"
    );
}

#[test]
fn a_reflection_spends_no_more_mana() {
    let (mut w, kobold) = clever_caster();
    let content = w.content().clone();
    let bolt = content.spell(content.spell_id("arcane_bolt").expect("bolt"));
    let cost = w.state.player().spell_cost(&content, bolt);
    rig_cast(&mut w, kobold, "use:arcane_bolt", |blows| {
        turned_back(blows, kobold) == 1
    });
    let blows = cast_at_kobold(&mut w, kobold, "use:arcane_bolt");
    assert_eq!(turned_back(&blows, kobold), 1);
    assert_eq!(w.state.player().mana, 40 - cost, "paid once");
}

#[test]
fn a_reflected_bolt_rolls_the_casters_climbed_dice() {
    // Turned back, it hits, no critical, for more than the 18 the unlifted 3d6 could do: no seed
    // shows it were the way back the unlifted dice. Nor for more than the climbed 4d6.
    let (mut w, kobold) = clever_caster();
    let hit = Strike::Hit { critical: false };
    let hurt = |w: &World| 10_000 - w.state.player().hp;
    let cast = |w: &mut World| cast_at_kobold(w, kobold, "use:arcane_bolt");
    rig_trial(&mut w, cast, |w, blows| {
        let back = blows.iter().find(|b| b.0 == kobold);
        back.is_some_and(|b| b.2 == hit) && hurt(w) > 18
    });
    assert_eq!(turned_back(&cast(&mut w), kobold), 1);
    assert!(hurt(&w) <= 24, "{}", hurt(&w));
}

/// A champion with a knife, a shield, and Sword and Board 10, who fights, four cells east of
/// the player and their wand of scorching ray, readied; the player zaps it.
#[test]
fn a_creature_turns_the_players_wand_back_and_it_replays() {
    let range = (scene("#######\n#@...C#\n#######").without_miscasts())
        .file("data/objects/zz_wa_test.toml", OBJECTS)
        .file(
            "data/creatures/zz_wa_champion.toml",
            "[[creature]]\nid = \"wa_champion\"\nname = \"champion\"\nglyph = \"C\"\n\
             fg = \"#806040\"\nweight = 60000\nfaction = \"vermin\"\nspeed = 1000\nbase_hp = 1000\n\
             weapon_skills = { long_blades = 10, sword_and_board = 100 }\n",
        )
        .legend(
            'C',
            "creature = \"wa_champion\", carry = [\"wa_knife\", \"wa_shield\"], \
             wield = [\"wa_knife\", \"wa_shield\"]",
        )
        .start("carry = [\"wand_of_scorching_ray\"]");
    let zap = "equip:missile_weapon:a fire:5,1";
    let line = "The champion's shield turns your scorching ray back at you.";
    // The seed under which its shield blocks the zap.
    let mut rigged = range.world();
    let play = |w: &mut World| {
        run(w, zap);
    };
    rig_trial(&mut rigged, play, |w, ()| times_said(w, line) == 1);
    let (w, _) = replays_and_saves(range.seed(rigged.state.seed).world(), zap);
    assert_eq!(times_said(&w, line), 1, "{:#?}", said(&w));
    let mut others = w.state.actors.values().filter(|a| a.id != w.player_id());
    let champion = others.next().expect("the champion");
    assert_eq!(
        champion.hp,
        champion.max_hp(),
        "none of it for the champion"
    );
}
