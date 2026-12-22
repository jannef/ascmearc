//! Blows that pick pockets (`pilfer.rs`): Snaffle's own hits and a knife's in the
//! Fambles, the coins first, the disarm, the contest, a killing blow, and the load's
//! refusals.

use super::pilfer::{Taken, taken};
use crate::action::AttackKind;
use crate::content::Pilfer;
use crate::object::Stack;
use crate::stats::{PerStat, Stats};
use crate::test_support::{CONTENT, said, scene, times_said};
use crate::world::*;

/// A lit hall: the player beside a kobold with a short sword in hand and coins and apples in its
/// pack; it has looked and noticed the player (`notice.rs`): no blow is a sneak attack.
fn world() -> World {
    let hall = scene("#######\n#.@k..#\n#######").legend(
        'k',
        "creature = \"kobold\", carry = [\"short_sword\", \"gold_coin*5\", \"apple*2\"], \
         wield = \"short_sword\"",
    );
    crate::test_support::noticing(hall.start("hp = 300").seed(1).world())
}

fn unique(id: &str) -> Stack {
    CONTENT.unique(id).expect(id).stack.clone()
}

fn object(id: &str) -> Stack {
    Stack::new(CONTENT.object_id(id).expect(id), 1)
}

/// The player carries `items`, each worn or wielded in the slot beside it.
fn equip(w: &mut World, items: &[(&str, Stack)]) {
    let content = w.content().clone();
    let me = w.player_mut();
    me.edit(&content)
        .inventory
        .set_stacks(items.iter().map(|(_, s)| s.clone()).collect(), &content);
    me.edit(&content)
        .inventory
        .set_equipment(Default::default(), &content);
    for (i, (slot, _)) in items.iter().enumerate() {
        me.edit(&content).inventory.put_on(
            &[content.slot_id(slot).expect("the slot")],
            i,
            &content,
        );
    }
}

fn kobold(w: &World) -> ActorId {
    (w.state.actors.values())
        .find(|a| a.id != w.state.player)
        .map(|a| a.id)
        .expect("the kobold")
}

/// The player's blow at the kobold, sure to hit.
fn strike(w: &mut World) {
    let player = w.state.player;
    let foe = kobold(w);
    let mut profile = w.state.player().melee(w.content());
    profile.to_hit += 100;
    w.attack_with(player, foe, AttackKind::Melee, profile, &mut Vec::new());
}

/// How much of object `id` the player carries.
fn carried(w: &World, id: &str) -> u32 {
    let object = CONTENT.object_id(id).expect(id);
    (w.state.player().inventory.iter())
        .filter(|s| s.object == object)
        .map(|s| s.count)
        .sum()
}

/// What lies on the kobold's cell.
fn at_its_feet(w: &World) -> Vec<String> {
    let at = w.state.actors[&kobold(w)].pos;
    (w.state.current().objects_at(at).iter())
        .map(|s| CONTENT.object(s.object).id.clone())
        .collect()
}

/// Rigs the player's next blow at the kobold to land and its draw of the Pilfer power (`stream`
/// after the blow's) to satisfy `wanted`.
fn rig_pilfer(w: &mut World, mut wanted: impl FnMut(&mut crate::rng::Rng) -> bool) {
    let foe = kobold(w);
    let me = w.state.actors.key(w.state.player).to_string();
    let them = w.state.actors.key(foe).to_string();
    let blow = format!("fight/strike/{me}/{them}");
    let pilfer = format!("unique/pilfer/{them}");
    crate::test_support::rig_all(w, [&blow, &pilfer], |[mut b, mut p]| {
        crate::combat::roll_natural(&mut b) != crate::combat::FUMBLE && wanted(&mut p)
    });
}

/// The player wields Snaffle at a kobold that will not die of it.
fn snaffling() -> World {
    let mut w = world();
    equip(&mut w, &[("main_hand", unique("snaffle"))]);
    let foe = kobold(&w);
    w.state.actors.get_mut(&foe).expect("kobold").hp = 10_000;
    w
}

#[test]
fn a_roll_below_the_disarm_takes_the_weapon_and_below_both_a_stack() {
    let p = Pilfer {
        chance: 30,
        contest: true,
        disarm: 10,
        skill: None,
    };
    let stack = |contest| Some(Taken::Stack { contest });
    assert_eq!(
        [9, 10, 39, 40].map(|roll| taken(p, roll, false)),
        [Some(Taken::Weapon), stack(true), stack(true), None]
    );
    assert_eq!(taken(p, 10, true), stack(false), "the dead contest nothing");
}

#[test]
fn a_pilfer_roll_below_the_disarm_plucks_the_weapon_from_the_hand() {
    let mut w = snaffling();
    let foe = kobold(&w);
    rig_pilfer(&mut w, |r| r.below(100) == 9);
    strike(&mut w);
    assert!(at_its_feet(&w).contains(&"short_sword".to_string()));
    assert!(
        w.state.actors[&foe].weapon_item(&CONTENT).is_none(),
        "its hand is empty"
    );
    assert_eq!(carried(&w, "gold_coin"), 0, "one or the other");
    assert_eq!(
        said(&w).last().map(String::as_str),
        Some("Your blade plucks the short sword from the kobold's hand!")
    );
}

#[test]
fn a_pilfer_roll_within_the_chance_takes_all_the_coins_first() {
    // Past the disarm (10) and below it and the chance together (40).
    for roll in [10, 39] {
        let mut w = snaffling();
        rig_pilfer(&mut w, |r| r.below(100) == roll);
        strike(&mut w);
        assert_eq!(carried(&w, "gold_coin"), 5, "roll {roll}");
        assert_eq!(
            carried(&w, "apple"),
            0,
            "never the apples while there are coins"
        );
        assert!(!at_its_feet(&w).contains(&"short_sword".to_string()));
        assert_eq!(
            said(&w).last().map(String::as_str),
            Some("Your blade comes away with 5 gold coins!")
        );
    }
}

#[test]
fn a_pilfer_roll_past_the_chance_takes_nothing() {
    let mut w = snaffling();
    rig_pilfer(&mut w, |r| r.below(100) == 40);
    strike(&mut w);
    assert_eq!(carried(&w, "gold_coin"), 0);
    assert!(at_its_feet(&w).is_empty());
}

#[test]
fn snaffle_takes_whatever_is_left_once_the_coins_are_gone() {
    let mut w = snaffling();
    let foe = kobold(&w);
    // Only the apples left loose.
    (w.edit_actor(foe).expect("kobold").inventory).edit_stacks(&CONTENT, |v| {
        v.retain(|s| CONTENT.object(s.object).id != "gold_coin")
    });
    rig_pilfer(&mut w, |r| r.below(100) == 10);
    strike(&mut w);
    assert_eq!(carried(&w, "apple"), 2, "the apples come away");
}

#[test]
fn snaffle_takes_nothing_from_empty_pockets_and_says_nothing() {
    let mut w = snaffling();
    let content = w.content.clone();
    let foe = kobold(&w);
    let kobold = w.state.actors.get_mut(&foe).expect("kobold");
    kobold
        .edit(&content)
        .inventory
        .set_stacks(Vec::new(), &content);
    kobold
        .edit(&content)
        .inventory
        .set_equipment(Default::default(), &content);
    // A roll that would disarm and one that would take: nothing in hand, nothing loose.
    for roll in [0, 10] {
        rig_pilfer(&mut w, |r| r.below(100) == roll);
        w.state.messages = Default::default();
        strike(&mut w);
        assert!(w.state.actors[&foe].inventory.is_empty());
        let said = said(&w);
        assert!(!said.iter().any(|l| l.contains("blade")), "{said:?}");
    }
}

/// The player in the Fambles, deft (18), with `weapon` in hand, at a dull kobold (Willpower 3)
/// that will not die of the cut.
fn in_the_fambles(weapon: &str) -> World {
    let mut w = world();
    let content = w.content.clone();
    w.edit_player().stats = Stats::new(PerStat::splat(18), PerStat::splat(40));
    let foe = kobold(&w);
    let kobold = w.state.actors.get_mut(&foe).expect("kobold");
    kobold.hp = 10_000;
    kobold.edit(&content).stats = Stats::new(PerStat::splat(3), PerStat::splat(40));
    equip(
        &mut w,
        &[("hands", unique("fambles")), ("main_hand", object(weapon))],
    );
    w
}

/// Rigs the next cut to land and the Fambles' contest (after its roll, which their chance of
/// 100 always passes) to be `won`.
fn rig_contest(w: &mut World, won: bool) {
    let judge = w.clone();
    let foe = kobold(w);
    rig_pilfer(w, |r| {
        r.below(100);
        judge.steal_contest(foe, r) == won
    });
}

#[test]
fn the_fambles_never_steal_with_a_sword() {
    let mut w = in_the_fambles("short_sword");
    rig_contest(&mut w, true);
    strike(&mut w);
    assert_eq!(carried(&w, "gold_coin"), 0);
}

#[test]
fn the_fambles_with_a_knife_take_when_the_contest_is_won() {
    let mut w = in_the_fambles("dagger");
    rig_contest(&mut w, true);
    strike(&mut w);
    assert_eq!(carried(&w, "gold_coin"), 5);
    assert!(times_said(&w, "You lift 5 gold coins from the kobold.") > 0);
    assert!(at_its_feet(&w).is_empty(), "the Fambles never disarm");
}

#[test]
fn the_fambles_take_nothing_when_the_contest_is_lost() {
    let mut w = in_the_fambles("dagger");
    rig_contest(&mut w, false);
    strike(&mut w);
    assert_eq!(carried(&w, "gold_coin"), 0);
    assert!(at_its_feet(&w).is_empty(), "the Fambles never disarm");
}

#[test]
fn a_killing_cut_in_the_fambles_takes_before_the_body_falls() {
    let mut w = world();
    let content = w.content.clone();
    let foe = kobold(&w);
    let kobold = w.state.actors.get_mut(&foe).expect("kobold");
    kobold.hp = 1;
    // No hand could win this contest; the dead notice nothing.
    kobold.edit(&content).stats = Stats::new(PerStat::splat(30), PerStat::splat(40));
    w.edit_player().stats = Stats::new(PerStat::splat(3), PerStat::splat(40));
    equip(
        &mut w,
        &[
            ("hands", unique("fambles")),
            ("main_hand", object("dagger")),
        ],
    );
    let at = w.state.actors[&foe].pos;
    strike(&mut w);
    assert!(!w.state.actors.contains_key(&foe), "the kobold is dead");
    assert_eq!(carried(&w, "gold_coin"), 5, "in hand before the body fell");
    let left: Vec<String> = (w.state.current().objects_at(at).iter())
        .map(|s| CONTENT.object(s.object).id.clone())
        .collect();
    assert!(!left.contains(&"gold_coin".to_string()), "{left:?}");
    assert!(
        left.contains(&"apple".to_string()),
        "the rest falls: {left:?}"
    );
}

#[test]
fn the_load_holds_a_pilfer_to_a_weapon_or_a_worn_piece_with_a_skill() {
    let table = |object: &str, power: &str| {
        let affix = match object {
            "dagger" => "sharp=1",
            "leather_gloves" => "accurate=1",
            _ => "nimble=1",
        };
        format!(
            "[[unique]]\nid = \"zz_test\"\nname = \"Test\"\nobject = \"{object}\"\n\
             affixes = [\"{affix}\"]\npower = {{ {power}, phrase = \"It takes.\" }}\n"
        )
    };
    for (object, power, error) in [
        ("leather_gloves", "pilfer = 30", "a `skill`"),
        ("dagger", "pilfer = 30, skill = \"daggers\"", "no weapon"),
        (
            "leather_gloves",
            "pilfer = 30, skill = \"nunchaku\"",
            "unknown weapon skill",
        ),
        ("dagger", "pilfer = 95, disarm = 10", "1 to 100 together"),
        ("dagger", "pilfer = 0", "1 to 100 together"),
        ("dagger", "approach = 3", "worn armour"),
        ("leather_boots", "approach = 0", "1 or more"),
        (
            "dagger",
            "inflict = \"poisoned\", chance = 5, severity = 1, disarm = 5",
            "belong to `pilfer`",
        ),
    ] {
        let err = scene("").file("data/uniques/zz_test.toml", &table(object, power));
        let err = err.refusal();
        assert!(err.contains(error), "{power}: {err}");
    }
}

#[test]
fn a_kick_takes_nothing_with_snaffle_in_hand() {
    let mut w = snaffling();
    let (player, foe) = (w.state.player, kobold(&w));
    let blow = crate::test_support::blow_label(&w, player, foe);
    let pilfer = format!("unique/pilfer/{}", w.state.actors.key(foe));
    // Below the disarm: any blow of Snaffle's would pluck the kobold's weapon.
    crate::test_support::rig_each(
        &mut w,
        &[
            (&blow, &|rng| crate::test_support::Rolled::Hit.rolls(rng)),
            (&pilfer, &|rng| rng.below(100) == 0),
        ],
    );
    w.player_kicks(foe, Dir::E, true, &mut Vec::new());
    assert!(w.state.actors[&foe].hp < 10_000, "the kick landed");
    assert_eq!(at_its_feet(&w), Vec::<String>::new());
}

#[test]
fn a_plain_dagger_in_a_grown_hand_takes_nothing_with_snaffle_in_the_main_hand() {
    let mut w = snaffling();
    w.apply(&Action::Profane("extra_arm".into()));
    let arms = [
        ("main_hand", unique("snaffle")),
        ("third_hand", object("dagger")),
    ];
    equip(&mut w, &arms);
    let me = w.state.player();
    let struck = |with| {
        me.struck_with(
            w.content(),
            with,
            w.skills_of(w.state.player, AttackKind::Melee, with),
        )
    };
    assert_eq!(struck(None), Some(0), "Snaffle's own blow");
    assert_eq!(
        struck(CONTENT.object_id("dagger")),
        None,
        "the third hand's"
    );
}
