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
use crate::equipment;
use crate::test_support::{Scene, kobold_at, learn, level_to_spent, said, scene, showcase_caster};
use crate::weapon_skills::WeaponSkills;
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
    let content = w.content().clone();
    let me = w.state.actors.get_mut(&id).expect("the actor");
    let object = content.object_id(object).expect("an object");
    me.edit(&content)
        .inventory
        .push(crate::object::Stack::new(object, 1), &content);
    let item = me.inventory.len() - 1;
    let slot = equipment::free_slot(&content, me.equipment(), object).expect("a free slot");
    me.edit(&content).inventory.put_on(
        &equipment::slots_taken(&content, object, slot),
        item,
        &content,
    );
}

/// Actor `id`'s values are exactly `values`.
pub(super) fn values(w: &mut World, id: ActorId, values: &[(&str, u16)]) {
    let content = w.content().clone();
    let table = content.weapon_skills();
    let values = values.iter().map(|&(s, v)| (table.id(s).expect(s), v));
    w.state
        .actors
        .get_mut(&id)
        .expect("the actor")
        .weapon_skills = WeaponSkills::from_values(values);
}

pub(super) fn at(w: &World, x: i32, y: i32) -> ActorId {
    let level = &w.state.current().record.id;
    w.state.actor_at(level, Pos::new(x, y)).expect("someone").id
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
fn rend_fires_once_an_attack_with_both_blades_and_never_on_a_bash() {
    let mut w = world("#####\n#@p.#\n#####\n");
    let (player, post) = (w.player_id(), at(&w, 2, 1));
    give(&mut w, player, "wa_knife");
    give(&mut w, player, "wa_knife");
    values(&mut w, player, &[("long_blades", 10), ("twin_blades", 40)]);
    for _ in 0..4 {
        let before = said(&w).len();
        let hp = w.state.actors[&post].hp;
        let outcome = w.apply(&Action::Move(Dir::E));
        let both = hits(&outcome, player, AttackKind::Melee) == 2;
        let rends = (said(&w)[before..].iter())
            .filter(|m| m.contains("Your blades rend the post."))
            .count();
        assert_eq!(rends, usize::from(both), "{:#?}", &said(&w)[before..]);
        // Rend is one roll of the main hand's dice on top of the blows.
        let lost = hp - w.state.actors[&post].hp;
        assert!(!both || lost >= 3, "two blows and the rend: {lost}");
    }
    // Below the rank: no rend.
    let mut w = world("#####\n#@p.#\n#####\n");
    give(&mut w, player, "wa_knife");
    give(&mut w, player, "wa_knife");
    values(&mut w, player, &[("long_blades", 10), ("twin_blades", 30)]);
    for _ in 0..3 {
        w.apply(&Action::Move(Dir::E));
    }
    assert!(!said(&w).iter().any(|m| m.contains("rend")));
    // A blade and a shield, even at Twin Blades 10: a bash is no second hand.
    let mut w = world("#####\n#@p.#\n#####\n");
    give(&mut w, player, "wa_knife");
    give(&mut w, player, "wa_shield");
    values(
        &mut w,
        player,
        &[
            ("long_blades", 10),
            ("twin_blades", 100),
            ("sword_and_board", 100),
        ],
    );
    for _ in 0..6 {
        w.apply(&Action::Move(Dir::E));
    }
    assert!(!said(&w).iter().any(|m| m.contains("rend")));
}

/// The player (a knife and a shield, Sword and Board at `value`) beside the brute, the seed
/// rigged so that the brute's blow in the next wait is blocked by the shield: the world and
/// the brute.
fn blocking(value: u16) -> (World, ActorId) {
    let mut w = world("#####\n#@b.#\n#####\n");
    let (player, brute) = (w.player_id(), at(&w, 2, 1));
    give(&mut w, player, "wa_knife");
    give(&mut w, player, "wa_shield");
    values(
        &mut w,
        player,
        &[("long_blades", 10), ("sword_and_board", value)],
    );
    crate::test_support::rig_trial(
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
    let (player, brute) = (w.player_id(), at(&w, 2, 1));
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
    crate::test_support::rig(&mut w, "hold/slip/player", |r| {
        crate::combat::roll_natural(r) == crate::combat::FUMBLE
    });
    w.apply(&Action::Move(Dir::E));
    assert_eq!(w.player_pos(), from, "pinned where they stand");
}

#[test]
fn deep_cut_bleeds_more_on_a_big_hit_up_to_the_max() {
    let bled = |value: u16, before: u16| {
        let mut w = world("#####\n#@p.#\n#####\n");
        let (player, post) = (w.player_id(), at(&w, 2, 1));
        give(&mut w, player, "wa_cleaver");
        values(&mut w, player, &[("long_blades", value)]);
        if before > 0 {
            let bleeding = w.content().status_id("bleeding").expect("bleeding");
            w.afflict(post, bleeding, before, None, &mut Vec::new());
        }
        let outcome = w.apply(&Action::Move(Dir::E));
        assert_eq!(hits(&outcome, player, AttackKind::Melee), 1);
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

/// The player, with `values_of`, attacks the post `ahead` by `action` (a blow or a shot), the post
/// Stunned first when `stunned`, the attack rigged to hit and a status's turns, if it rolls
/// any, to `turns` (a 1d2): the post's `status` then.
fn sneak_status(
    (map, ahead): (&str, (i32, i32)),
    values_of: &[(&str, u16)],
    (action, stunned, status, turns): (Action, bool, &str, i32),
) -> u16 {
    let mut w = world(map);
    let content = w.content.clone();
    let (player, post) = (w.player_id(), at(&w, ahead.0, ahead.1));
    if matches!(action, Action::Fire(_)) {
        give(&mut w, player, "short_bow");
        let arrow = w.content().object_id("arrow").expect("arrow");
        let me = w.player_mut();
        me.edit(&content)
            .inventory
            .push(crate::object::Stack::new(arrow, 40), &content);
        let item = me.inventory.len() - 1;
        let content = w.content().clone();
        let me = w.player_mut();
        let slot = equipment::free_slot(&content, me.equipment(), arrow).expect("the quiver");
        me.edit(&content).inventory.put_on(
            &equipment::slots_taken(&content, arrow, slot),
            item,
            &content,
        );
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
    let blow = crate::test_support::blow_label(&w, player, post);
    let status_turns = format!(
        "weapon_ability/status/{}/{}",
        w.state.actors.key(player),
        w.state.actors.key(post)
    );
    let hit = |r: &mut crate::rng::Rng| crate::test_support::Rolled::Hit.rolls(r);
    let rolled = |r: &mut crate::rng::Rng| r.range(1, 2) == turns;
    crate::test_support::rig_each(&mut w, &[(&blow, &hit), (&status_turns, &rolled)]);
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

#[test]
fn the_sneak_attack_trigger_draws_nothing_without_the_rank() {
    // A sneak attack with no qualifying rank: the same draws with and without the abilities'
    // data.
    let run = |abilities: bool| {
        let content = content("#####\n#@p.#\n#####\n", abilities);
        let mut w = World::new(content, "scene", None).expect("world");
        let (player, post) = (w.player_id(), at(&w, 2, 1));
        give(&mut w, player, "dagger");
        values(&mut w, player, &[("daggers", 40)]);
        let mut hashes = Vec::new();
        for _ in 0..6 {
            stun(&mut w, post);
            w.apply(&Action::Move(Dir::E));
            hashes.push(w.state_hash());
        }
        hashes
    };
    assert_eq!(run(true), run(false));
}

#[test]
fn crushing_blow_stunning_bash_stunning_fist_and_trip_land_their_statuses() {
    // Crushing blow: a big hit with an axe.
    let mut w = world("#####\n#@p.#\n#####\n");
    let (player, post) = (w.player_id(), at(&w, 2, 1));
    give(&mut w, player, "wa_axe");
    values(&mut w, player, &[("axes", 50)]);
    w.apply(&Action::Move(Dir::E));
    assert_eq!(severity(&w, post, "staggered"), 1);
    // Staggering bash: a bash that hits (with a shield on each arm every blow is one).
    let mut w = world("#####\n#@p.#\n#####\n");
    give(&mut w, player, "wa_shield");
    give(&mut w, player, "wa_shield");
    values(&mut w, player, &[("shield_bash", 50)]);
    let mut landed = false;
    for _ in 0..8 {
        let outcome = w.apply(&Action::Move(Dir::E));
        if hits(&outcome, player, AttackKind::Melee) > 0 {
            landed = true;
            break;
        }
    }
    assert!(landed && severity(&w, post, "staggered") == 1);
    // Staggering fist and Trip, on a critical: fired as the critical line fires them.
    let fired = |w: &World, skill: &str, style: &str| Situation {
        owner: player,
        moment: Moments::on(Trigger::Critical),
        other: post,
        made: Made::handless(
            AttackKind::Melee,
            AttackSkills {
                skill: w.content().weapon_skills().id(skill),
                style: w.content().weapon_skills().id(style),
            },
        ),
        blow: None,
    };
    let mut w = world("#####\n#@p.#\n#####\n");
    values(&mut w, player, &[("serpent_style", 40)]);
    let f = fired(&w, "unarmed", "serpent_style");
    w.trigger(f, &mut Vec::new());
    assert_eq!(severity(&w, post, "staggered"), 1);
    let mut w = world("#####\n#@p.#\n#####\n");
    values(&mut w, player, &[("staff_fighter", 40)]);
    let f = fired(&w, "staves", "staff_fighter");
    w.trigger(f, &mut Vec::new());
    assert_eq!(severity(&w, post, "pinned"), 1, "a turn");
    // Trip through a real critical: a staff that threatens on every roll.
    let mut w = world("#####\n#@p.#\n#####\n");
    give(&mut w, player, "wa_staff");
    values(&mut w, player, &[("staves", 10), ("staff_fighter", 40)]);
    let mut pinned = false;
    for _ in 0..6 {
        w.apply(&Action::Move(Dir::E));
        pinned |= severity(&w, post, "pinned") > 0;
    }
    assert!(pinned);
    // Pinning shot: 1 to 3 turns, one draw.
    let mut w = world("#####\n#@p.#\n#####\n");
    values(&mut w, player, &[("marksman", 40)]);
    let f = fired(&w, "bows", "marksman");
    w.trigger(f, &mut Vec::new());
    assert!((1..=3).contains(&severity(&w, post, "pinned")));
}

#[test]
fn riposte_from_the_style_and_a_switch_together_is_one() {
    let mut w = world("#####\n#@b.#\n#####\n");
    let (player, brute) = (w.player_id(), at(&w, 2, 1));
    give(&mut w, player, "wa_foil");
    values(&mut w, player, &[("long_blades", 10), ("duelist", 40)]);
    w.player_mut().rare_mut().free_blows.riposte = true;
    // The brute's blow in the next wait turned by the player's Parry.
    let parried = move |out: &Outcome| {
        (out.events.iter())
            .filter(|e| matches!(e, Event::Attacked { attacker, strike: Some(Strike::Missed { by: Some(Category::Parry) }), .. } if *attacker == brute))
            .count()
    };
    crate::test_support::rig_trial(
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
    let spearman = at(&w, 3, 1);
    let outcome = w.apply(&Action::Move(Dir::E));
    assert_eq!(attacks(&outcome, spearman, AttackKind::Melee), 1);
    let mut w = world("#######\n#@.n..#\n#######\n");
    let novice = at(&w, 3, 1);
    let outcome = w.apply(&Action::Move(Dir::E));
    assert_eq!(attacks(&outcome, novice, AttackKind::Melee), 0);
}

#[test]
fn brace_of_steel_staggers_a_braced_foe() {
    // The player braces with a spear: the brute steps up and is struck, and staggers on a hit.
    let mut w = world("#######\n#@..b.#\n#######\n");
    let (player, brute) = (w.player_id(), at(&w, 4, 1));
    give(&mut w, player, "spear");
    values(&mut w, player, &[("spears", 50)]);
    w.player_takes("brace_of_steel", None);
    let mut staggered = false;
    for _ in 0..4 {
        let outcome = w.apply(&Action::Wait);
        let struck = (outcome.events.iter()).any(|e| {
            matches!(e, Event::Attacked { attacker, target, strike: Some(s), .. }
                if *attacker == player && *target == brute && s.is_hit())
        });
        staggered |= struck && severity(&w, brute, "staggered") == 1;
    }
    assert!(staggered, "{:#?}", said(&w));
}

#[test]
fn point_blank_shoots_only_with_ammunition_ready() {
    let mut w = world("#######\n#@.a..#\n#######\n");
    let archer = at(&w, 3, 1);
    let outcome = w.apply(&Action::Move(Dir::E));
    assert_eq!(attacks(&outcome, archer, AttackKind::Ranged), 1);
    // No arrows: nothing, and nothing drawn.
    let mut w = world("#######\n#@.A..#\n#######\n");
    let archer = at(&w, 3, 1);
    let outcome = w.apply(&Action::Move(Dir::E));
    assert_eq!(attacks(&outcome, archer, AttackKind::Ranged), 0);
}

#[test]
fn hit_and_run_halves_the_next_action_once() {
    let mut w = world("########\n#@...p.#\n########\n");
    let content = w.content.clone();
    let player = w.player_id();
    give(&mut w, player, "javelin");
    values(&mut w, player, &[("thrown", 10), ("skirmisher", 40)]);
    let target = Pos::new(5, 1);
    let mut light = false;
    for _ in 0..6 {
        let item = w.state.player().inventory.len() - 1;
        let outcome = w.apply(&Action::Throw { item, at: target });
        if hits(&outcome, player, AttackKind::Thrown) == 1 {
            light = true;
            break;
        }
        // Fetch it back for another throw.
        let javelin = w.content().object_id("javelin").expect("javelin");
        (w.edit_player().inventory).push(crate::object::Stack::new(javelin, 1), &content);
    }
    assert!(light, "{:#?}", said(&w));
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

#[test]
fn measure_parries_shots_and_throws() {
    let parry = |value: u16| {
        let mut w = world("#####\n#@p.#\n#####\n");
        let player = w.player_id();
        give(&mut w, player, "wa_foil");
        values(&mut w, player, &[("long_blades", 10), ("duelist", value)]);
        (
            w.target_against(player, false)
                .defence
                .bonus(Category::Parry),
            w.target_against(player, true)
                .defence
                .bonus(Category::Parry),
        )
    };
    let (blows, missiles) = parry(90);
    assert!(blows > 0);
    assert_eq!(missiles, 0, "a blade parries no arrow");
    let (blows, missiles) = parry(100);
    assert!(blows > 0);
    assert_eq!(missiles, blows, "Measure: it does");
}

#[test]
fn no_draws_while_no_rank_qualifies() {
    let run = |abilities: bool| {
        let content = content("#######\n#@b...#\n#######\n", abilities);
        let mut w = World::new(content, "scene", None).expect("world");
        let player = w.player_id();
        give(&mut w, player, "wa_knife");
        give(&mut w, player, "wa_shield");
        values(
            &mut w,
            player,
            &[("long_blades", 40), ("sword_and_board", 30)],
        );
        let mut hashes = Vec::new();
        for action in [Action::Move(Dir::E), Action::Wait] {
            for _ in 0..3 {
                w.apply(&action);
                hashes.push(w.state_hash());
            }
        }
        hashes
    };
    assert_eq!(run(true), run(false));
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
    crate::test_support::rig_trial(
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
        w.creature_casts(kobold, (bolt, player), &mut events);
        spell_blows(&events)
    };
    crate::test_support::rig_trial(&mut w, cast, |_, blows| blocked_first(&blows));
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
    // The kobold never acts: one reflection, then none until its turn.
    let (mut w, kobold, _) = blocked_bolt();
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
        for _ in 0..10 {
            let blows = cast_at_kobold(&mut w, kobold, "use:arcane_bolt");
            assert!(!blows.is_empty(), "{shape}: it reached the kobold");
            assert!(blows.iter().all(|b| b.0 != kobold), "{shape}: {blows:?}");
        }
    }
    let (mut w, kobold) = reflector(spell_content(RAY, true), "witch", 100);
    for _ in 0..5 {
        let blows = cast_at_kobold(&mut w, kobold, "use:hex_of_weakness");
        assert!(blows.iter().all(|b| b.0 != kobold));
    }
    assert!(severity(&w, kobold, "weakened") > 0, "hexed");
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
    // The way back is rigged to hit (a natural 22 or better, a threat not confirmed) and its
    // four dice to come to more than the 18 the unlifted 3d6 could do; among the seeds that
    // rig it, the first under which the kobold's shield blocks the bolt.
    let (mut w, kobold) = clever_caster();
    let player = w.player_id();
    let back = format!(
        "cast/strike/{}/{}",
        w.state.actors.key(kobold),
        w.state.actors.key(player)
    );
    let draws = w.state().draws.clone();
    let second = w.state().time.seconds();
    let high = |seed: u64| {
        let mut r = draws.peek(seed, second, &back);
        crate::combat::roll_natural(&mut r) >= crate::combat::SURE_HIT
            && crate::combat::roll_natural(&mut r) == crate::combat::FUMBLE
            && (0..4).map(|_| r.range(1, 6)).sum::<i32>() > 18
    };
    let seed = (0..10_000_000u64)
        .filter(|&seed| high(seed))
        .find(|&seed| {
            let mut copy = w.clone();
            copy.reseed(seed);
            blocked_first(&cast_at_kobold(&mut copy, kobold, "use:arcane_bolt"))
        })
        .expect("a seed");
    w.reseed(seed);
    let blows = cast_at_kobold(&mut w, kobold, "use:arcane_bolt");
    assert_eq!(turned_back(&blows, kobold), 1, "{blows:?}");
    let hurt = 10_000 - w.state.player().hp;
    assert!(hurt > 18, "past the unlifted dice: {hurt}");
}

#[test]
fn a_wands_bolt_is_turned_back() {
    let (mut w, kobold) = reflector(spell_content(RAY, true), "wizard", 100);
    let player = w.player_id();
    let content = w.content().clone();
    let wand = content.object_id("wand_of_scorching_ray").expect("a wand");
    let mut turned = 0;
    for _ in 0..3 {
        let me = w.player_mut();
        me.edit(&content)
            .inventory
            .push(crate::object::Stack::new(wand, 1), &content);
        let item = me.inventory.len() - 1;
        let equip = crate::action::parse_actions(&format!("equip:missile_weapon:{item}"));
        w.apply(&equip.expect("equip")[0]);
        for _ in 0..5 {
            w.spend_actions(kobold, &mut Vec::new());
            let blows = cast_at_kobold(&mut w, kobold, "fire");
            assert!(blows.first().is_some_and(|b| b.0 == player), "{blows:?}");
            turned += blows.iter().filter(|b| b.0 == kobold).count();
        }
    }
    assert!(turned > 0);
    assert!(
        (said(&w).iter()).any(|m| m == "The kobold's shield turns your scorching ray back at you."),
        "{:#?}",
        said(&w)
    );
}

#[test]
fn reflection_draws_nothing_without_a_qualifying_rank() {
    let run = |abilities: bool| {
        let (mut w, kobold) = reflector(spell_content(RAY, abilities), "wizard", 90);
        let mut hashes = Vec::new();
        for _ in 0..20 {
            cast_at_kobold(&mut w, kobold, "use:arcane_bolt");
            hashes.push(w.state_hash());
        }
        hashes
    };
    assert_eq!(run(true), run(false));
}

/// A champion with a knife, a shield, and Sword and Board 10, who fights, four cells east of
/// the player and their wand of scorching ray, readied; the player zaps it. The run's seed is
/// the first (from 0) under which the champion's shield blocks the zap, so a replay starts from
/// the same seed: the content, the world, and its replay.
fn champion() -> (Arc<Content>, World, crate::replay::Replay) {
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
    let content = range.content();
    let play = |seed: u64| {
        let mut w = range.clone().seed(seed).world();
        let (player, champion) = (w.player_id(), at(&w, 5, 1));
        let mut replay = crate::replay::Replay::new(&w);
        let mut blocked = false;
        for action in
            crate::action::parse_actions("equip:missile_weapon:a fire:5,1").expect("actions")
        {
            let out = w.apply(&action);
            replay.push(&action, &w);
            blocked |= (out.events.iter()).any(|e| {
                matches!(e, Event::Attacked { attacker, target, kind: AttackKind::Spell, strike: Some(BLOCKED), .. }
                    if *attacker == player && *target == champion)
            });
        }
        (w, replay, blocked)
    };
    let seed = (0..2000).find(|&s| play(s).2).expect("a seed");
    let (w, replay, _) = play(seed);
    (content, w, replay)
}

#[test]
fn a_creature_turns_the_players_wand_back() {
    let (_, w, _) = champion();
    assert!(
        (said(&w).iter())
            .any(|m| m == "The champion's shield turns your scorching ray back at you."),
        "{:#?}",
        said(&w)
    );
}

#[test]
fn a_fight_with_a_reflection_replays_exactly() {
    let (content, w, replay) = champion();
    let verified = crate::replay::Replay::from_json(&replay.to_json())
        .expect("json")
        .run(content)
        .expect("the replay verifies");
    assert_eq!(verified.state_hash(), w.state_hash());
}
