//! The `spell` effect of a power, Demonsoul's free spell on a
//! block from beside (never from range) and on a bash, through the spell's own code; its bash
//! bonus, fire immunity, and cold weakness; Deep Night's invisibility while worn, and the lights it
//! douses within its radius, carried ones too.

use crate::action::{Action, AttackKind, Event};
use crate::combat::{Blow, Category, Strike};
use crate::content::Trait;
use crate::geom::Pos;
use crate::object::Stack;
use crate::test_support::{
    Rolled, actor_at, outfit, rig_blow, rig_trial, said, scene, times_said_part,
};
use crate::world::combat::blow::Made;
use crate::world::test_actors::made;
use crate::world::*;

/// A shield whose power always goes off, so a test sees each trigger without a rigged draw.
const SURE: &str = r#"
[[unique]]
id = "test_sure_fire"
name = "Sure Fire"
object = "large_shield"
affixes = ["sturdy=3"]
level = 40
phrase = "It burns."
powers = [{ when = ["blocked", "bash"], effect = { kind = "spell", spell = "burning_hands", length = 4, damage = "6d6" } }]
"#;

// The player, a kobold beside them east, and another three cells off south-east. Lit.
fn world() -> World {
    let pit = scene("#########\n#.......#\n#.@o....#\n#.......#\n#....o..#\n#.......#\n#########");
    let you = "vision = \"normal\"\nstats = { strength = 14, dexterity = 14, toughness = 12 }";
    let pit = pit.level("ambient = [200, 200, 200, 0]").start(you);
    let pit = pit.legend('o', "creature = \"kobold\"");
    pit.file("data/uniques/test_sure_fire.toml", SURE)
        .seed(1)
        .world()
}

fn kobold_at(w: &World, at: Pos) -> ActorId {
    actor_at(w, at.x, at.y)
}

/// The player takes up unique `id` in `slot` (what they held there put away first).
fn wear(w: &mut World, slot: &str, id: &str) -> usize {
    let content = w.content().clone();
    let stack = content.unique(id).expect(id).stack.clone();
    let me = w.player_mut();
    me.edit(&content).inventory.push(stack, &content);
    let item = me.inventory.len() - 1;
    let slot = content.slot_id(slot).expect("slot");
    let taken = crate::equipment::slots_taken(&content, me.inventory[item].object, slot);
    me.edit(&content).inventory.put_on(&taken, item, &content);
    item
}

fn take_off(w: &mut World, item: usize) {
    let content = w.content.clone();
    w.edit_player().inventory.take_off(item, &content);
}

const BLOCKED: Blow = Blow {
    strike: Strike::Missed {
        by: Some(Category::Shield),
    },
    damage: 0,
    kind: None,
};

/// The spell blows `by` struck among `events`.
fn spell_blows(events: &[Event], by: ActorId) -> Vec<ActorId> {
    (events.iter())
        .filter_map(|e| match *e {
            Event::Attacked {
                attacker,
                target,
                kind: AttackKind::Spell,
                ..
            } if attacker == by => Some(target),
            _ => None,
        })
        .collect()
}

/// A melee blow blocked from beside casts the spell at the attacker, through the spell's code:
/// it is burnt (or dies), the bearer is never in the cone, and the lines come after the blow's.
#[test]
fn a_block_from_beside_casts_at_the_attacker() {
    let mut w = world();
    let player = w.player_id();
    wear(&mut w, "off_hand", "test_sure_fire");
    let kobold = kobold_at(&w, Pos::new(3, 2));
    let (hp, mine) = (w.state.actors[&kobold].hp, w.state.player().hp);
    let mut events = Vec::new();
    let bite = made(&w, kobold, AttackKind::Melee);
    w.resolve_triggers((kobold, player), (bite, None), BLOCKED, &mut events);
    // The cone strikes the kobold (and whoever stands behind it in the fan).
    assert!(spell_blows(&events, player).contains(&kobold));
    let hurt = w.state.actors.get(&kobold).is_none_or(|o| o.hp < hp);
    assert!(hurt, "the kobold is burnt");
    assert_eq!(w.state.player().hp, mine, "the bearer is never in the cone");
    assert!(
        events.iter().any(|e| matches!(e, Event::Spell { .. })),
        "the flames show"
    );
    w.say_news();
    let log = said(&w);
    assert!(
        log.iter().any(|m| m == "Flames leap from your shield!"),
        "{log:#?}"
    );
}

/// A missile blocked, a blow blocked from farther off, a blow not blocked: nothing; and nothing
/// is drawn for them.
#[test]
fn a_block_from_range_or_a_hit_casts_nothing() {
    let mut w = world();
    let player = w.player_id();
    wear(&mut w, "off_hand", "test_sure_fire");
    let kobold = kobold_at(&w, Pos::new(5, 4));
    let before = crate::test_support::draws(&w);
    let cases = [
        (AttackKind::Ranged, BLOCKED),
        (AttackKind::Thrown, BLOCKED),
        (AttackKind::Melee, BLOCKED),
        (
            AttackKind::Melee,
            Blow {
                strike: Strike::Missed {
                    by: Some(Category::Dexterity),
                },
                ..BLOCKED
            },
        ),
    ];
    for (kind, blow) in cases {
        let mut events = Vec::new();
        let made = made(&w, kobold, kind);
        w.resolve_triggers((kobold, player), (made, None), blow, &mut events);
        assert!(spell_blows(&events, player).is_empty(), "{kind:?}");
    }
    assert_eq!(crate::test_support::draws(&w), before);
}

/// The bearer of the sure-fire shield beside the kobold, and the outcome of the first turn,
/// rigged so that the kobold's blows (a quick weapon strikes more than once a wait) come out as
/// `wanted` says; and the kobold.
fn the_turn_where(wanted: impl Fn(&[Option<Strike>]) -> bool) -> (World, Outcome, ActorId) {
    let mut w = world();
    wear(&mut w, "off_hand", "test_sure_fire");
    let kobold = kobold_at(&w, Pos::new(3, 2));
    let turn = |w: &mut World| w.apply(&Action::Wait);
    rig_trial(&mut w, turn, |_, outcome| {
        let strikes: Vec<Option<Strike>> = (outcome.events.iter())
            .filter_map(|e| match *e {
                Event::Attacked {
                    attacker, strike, ..
                } if attacker == kobold => Some(strike),
                _ => None,
            })
            .collect();
        !strikes.is_empty() && wanted(&strikes)
    });
    let outcome = turn(&mut w);
    (w, outcome, kobold)
}

#[test]
fn a_creatures_blocked_blow_brings_the_fire_in_play() {
    let blocked = Strike::Missed {
        by: Some(Category::Shield),
    };
    let (w, outcome, kobold) = the_turn_where(|s| s.contains(&Some(blocked)));
    assert!(spell_blows(&outcome.events, w.player_id()).contains(&kobold));
}

#[test]
fn a_creatures_blow_the_shield_did_not_block_brings_nothing() {
    let blocked = Strike::Missed {
        by: Some(Category::Shield),
    };
    let (w, outcome, _) = the_turn_where(|s| !s.contains(&Some(blocked)));
    assert!(spell_blows(&outcome.events, w.player_id()).is_empty());
}

/// A bash with it casts the spell at the one bashed.
#[test]
fn a_bash_casts_at_the_one_bashed() {
    let mut w = world();
    let player = w.player_id();
    // One on each arm: a blow is a bash.
    wear(&mut w, "main_hand", "test_sure_fire");
    wear(&mut w, "off_hand", "test_sure_fire");
    let kobold = kobold_at(&w, Pos::new(3, 2));
    w.state.actors.get_mut(&kobold).expect("the kobold").hp = 1000;
    rig_blow(&mut w, (player, kobold), Rolled::Hit);
    // The attack alone: the kobold's own blow, blocked, would bring the fire too.
    let mut events = Vec::new();
    w.player_attacks(kobold, true, &mut events);
    w.say_news();
    // The flames fan toward the one bashed: it is burnt.
    let flames = (events.iter())
        .any(|e| matches!(e, Event::Spell { origin, .. } if *origin == w.player_pos()));
    assert!(flames, "{events:?}");
    assert!(spell_blows(&events, player).contains(&kobold));
    let log = said(&w);
    let at = |part: &str| log.iter().position(|m| m.contains(part));
    let (bash, fire) = (at("bash"), at("Flames leap from your shield!"));
    assert!(bash.is_some() && bash < fire, "the bash first: {log:#?}");
}

/// A unique's bash bonus adds to the bash's damage.
#[test]
fn demonsouls_bash_hits_harder() {
    let mut w = world();
    let demonsoul = w.content().unique("demonsoul").expect("Demonsoul");
    let (more, plain) = (demonsoul.bash, Stack::one(demonsoul.stack.object));
    let own = demonsoul.stack.clone();
    let player = w.player_id();
    let mut bonus = |stack: Stack| {
        outfit(&mut w, player, [stack]);
        w.state.player().bash(w.content()).expect("a bash").1.bonus
    };
    assert!(more > 0);
    assert_eq!(bonus(own), bonus(plain) + more);
}

/// A plain shield's bash casts nothing, with the unique of its kind on the other arm.
#[test]
fn a_bash_with_the_plain_shield_beside_it_casts_nothing() {
    let mut w = world();
    let content = w.content().clone();
    let plain = wear(&mut w, "main_hand", "test_sure_fire");
    let object = w.state.player().inventory[plain].object;
    (w.edit_player().inventory).change(plain, &content, |s| *s = Stack::new(object, 1));
    wear(&mut w, "off_hand", "test_sure_fire");
    let (player, kobold) = (w.player_id(), kobold_at(&w, Pos::new(3, 2)));
    let mut events = Vec::new();
    w.player_attacks(kobold, true, &mut events);
    let bashed = |e: &Event| matches!(e, Event::Attacked { attacker, .. } if *attacker == player);
    assert!(events.iter().any(bashed));
    assert_eq!(spell_blows(&events, player), []);
}

/// A lit yard: the player at (1, 2), and two kobolds beside each other, (2, 1) and (3, 1), whose
/// power casts `spell` at the moment `when`.
fn kobolds(when: &str, spell: &str) -> (World, ActorId, ActorId) {
    let power = format!(
        "id = \"kobold\"\npowers = [{{ when = \"{when}\", effect = {{ kind = \"spell\", \
         spell = \"{spell}\", length = 4, damage = \"1d4\" }} }}]\n"
    );
    let yard = scene("######\n#.kk.#\n#@...#\n######\n").legend('k', "creature = \"kobold\"");
    let yard = yard.level("ambient = [200, 200, 200, 0]");
    let yard = yard.edit("data/creatures/kobold.toml", "id = \"kobold\"\n", &power);
    let w = yard.world();
    let (one, other) = (actor_at(&w, 2, 1), actor_at(&w, 3, 1));
    (w, one, other)
}

/// Two whose powers set each other off, each answering whatever strikes it with a ray: a blow
/// brings the one's answer and the other's to that, and there it ends.
#[test]
fn two_powers_that_set_each_other_off_end() {
    let (mut w, one, other) = kobolds("struck", "ray_of_frost");
    let mut most = 0;
    for _ in 0..40 {
        for id in [one, other] {
            w.state.actors.get_mut(&id).expect("a kobold").hp = 1000;
        }
        let bite = w.state.actors[&one].melee(w.content());
        let mut events = Vec::new();
        w.attack_with(one, other, AttackKind::Melee, bite, &mut events);
        let bolts = [one, other].map(|by| spell_blows(&events, by).len());
        assert!(bolts[0] <= 1 && bolts[1] <= 1, "{events:?}");
        most = most.max(bolts[0] + bolts[1]);
        assert_eq!(w.blow.chain, 0);
    }
    assert_eq!(most, 2, "each answered once");
    w.say_news();
    let log = said(&w);
    assert!(
        log.iter()
            .any(|m| m == "Ray of frost bursts from the kobold unbidden!"),
        "{log:#?}"
    );
}

/// A hit brings a ray, and the ray's own hit another: each strikes once and is said once, in its
/// own words.
#[test]
fn a_spell_set_off_by_a_spell_is_told_once() {
    let (mut w, one, other) = kobolds("hit", "ray_of_frost");
    let mut struck = 0;
    for _ in 0..40 {
        w.state.actors.get_mut(&other).expect("a kobold").hp = 1000;
        let bite = w.state.actors[&one].melee(w.content());
        let mut events = Vec::new();
        w.attack_with(one, other, AttackKind::Melee, bite, &mut events);
        let rays = spell_blows(&events, one).len();
        struck += rays;
        if rays == 2 {
            w.say_news();
            assert_eq!(
                times_said_part(&w, "ray of frost"),
                struck,
                "{:#?}",
                said(&w)
            );
            return;
        }
    }
    panic!("no ray set off another");
}

/// A shield thrown is no bash.
#[test]
fn a_thrown_shield_is_no_bash() {
    let (mut w, one, other) = kobolds("bash", "burning_hands");
    let shield = w.content().object_id("large_shield");
    let mut brings = |kind| {
        w.state.actors.get_mut(&other).expect("a kobold").hp = 1000;
        let blow = w.state.actors[&one].melee(w.content());
        let with = Made {
            with: shield,
            ..made(&w, one, kind)
        };
        let mut events = Vec::new();
        w.resolve(one, other, with, blow, false, &mut events);
        spell_blows(&events, one).len()
    };
    assert!(brings(AttackKind::Melee) > 0);
    assert_eq!(brings(AttackKind::Thrown), 0);
}

/// A touch reaches only one beside, however far the attack that set it off.
#[test]
fn a_touch_set_off_from_afar_reaches_no_one() {
    let (mut w, near, far) = kobolds("hit", "cause_wounds");
    let player = w.player_id();
    let touches = [near, far].map(|by| {
        let mut events = Vec::new();
        let shot = (made(&w, by, AttackKind::Ranged), None);
        w.resolve_triggers((by, player), shot, Blow::plain(1, None), &mut events);
        spell_blows(&events, by).len()
    });
    assert!(touches[0] > 0);
    assert_eq!(touches[1], 0);
}

/// Demonsoul's bearer is immune to fire and takes more from cold, while it is
/// held, and not after.
#[test]
fn demonsoul_makes_its_bearer_fireproof_and_cold_bitten() {
    let mut w = world();
    let player = w.player_id();
    let content = w.content().clone();
    let fire = content.damage_type_id("fire");
    let cold = content.damage_type_id("cold");
    let plain = w.resistances_of(player);
    let item = wear(&mut w, "off_hand", "demonsoul");
    let held = w.resistances_of(player);
    assert_eq!(held.get(fire), crate::damage::IMMUNE);
    assert!(held.get(cold) < plain.get(cold), "bitten by the cold");
    take_off(&mut w, item);
    assert_eq!(w.resistances_of(player).get(fire), plain.get(fire));
}

/// Deep Night: its wearer is invisible to a creature while it is worn, and seen once it is off.
#[test]
fn deep_night_hides_its_wearer_while_worn() {
    let mut w = world();
    let kobold = kobold_at(&w, Pos::new(3, 2));
    let seen = |w: &World| {
        let (o, me) = (&w.state.actors[&kobold], w.state.player());
        !crate::world::creatures::unseen::invisible_to(o, me)
    };
    assert!(seen(&w));
    let item = wear(&mut w, "cloak", "deep_night");
    assert!(w.state.player().is(Trait::Invisible));
    assert!(!seen(&w));
    take_off(&mut w, item);
    assert!(!w.state.player().is(Trait::Invisible));
    assert!(seen(&w));
}

// A dark hall: the player, a lamp three cells off, a burning skull (a carried light) seven off,
// a lamp ten off (the edge of the radius), and a lamp fifteen off.
fn lamps() -> World {
    let lamps = scene(
        "
#####################
#...................#
#.@..l......l....l..#
#...................#
#........s..........#
#...................#
#####################",
    );
    let lamps = lamps
        .level("ambient = [0, 0, 0, 0]")
        .start("vision = \"normal\"");
    let lamps = lamps.legend('l', "light = \"lamp\"");
    lamps
        .legend('s', "creature = \"burning_skull\"")
        .seed(1)
        .world()
}

/// Deep Night douses every light within ten cells of its wearer (Chebyshev, the edge too),
/// carried ones too (a creature's), and none beyond; the light map and what the player sees
/// follow, and the lights shine again once it is off.
#[test]
fn deep_night_douses_the_lights_within_its_radius() {
    let mut w = lamps();
    let skull = Pos::new(9, 4);
    let (near, edge, far) = (Pos::new(5, 2), Pos::new(12, 2), Pos::new(17, 2));
    let lit = |w: &mut World| {
        w.perceive(&mut Vec::new());
        let sources = w.perception().light_sources();
        let at: Vec<Pos> = sources.iter().filter_map(|s| s.pos()).collect();
        // How many lights reach the near lamp's cell.
        let reaching = (sources.iter())
            .filter(|s| s.contributions.iter().any(|&(p, _)| p == near))
            .count();
        (at, reaching)
    };
    let (before, bright) = lit(&mut w);
    for p in [near, edge, far, skull] {
        assert!(before.contains(&p), "{p} shines: {before:?}");
    }
    let item = wear(&mut w, "cloak", "deep_night");
    let (doused, dark) = lit(&mut w);
    for p in [near, edge, skull] {
        assert!(!doused.contains(&p), "{p} doused: {doused:?}");
    }
    assert!(
        doused.contains(&far),
        "beyond ten cells it shines: {doused:?}"
    );
    assert!(
        bright > 0 && dark < bright,
        "the lamp's cell is darker: {bright} → {dark}"
    );
    take_off(&mut w, item);
    let (again, _) = lit(&mut w);
    assert!(again.contains(&near) && again.contains(&skull), "{again:?}");
}
