//! Harm to gear and regeneration (`world/combat/corrode.rs`, `world/health/regen.rs`; the dread design §5.8
//! and §5.9): the roll and what it reaches, the material's chance, damaged then
//! destroyed, the weapon form, the once-only line of a piece withstanding it, acid resistance,
//! rust; a troll's pace and what stops it.

use super::corrode::chance;
use super::hands::Hand;
use super::powers::{Moments, Situation};
use crate::action::AttackKind;
use crate::content::ItemHarm;
use crate::item_parts::ItemPart;
use crate::object::Stack;
use crate::test_support::{Noticed, Rolled, beside, last, rig_each};
use crate::world::classes::class_active_tests::world;
use crate::world::test_actors::made;
use crate::world::*;

#[test]
fn acid_resistance_halves_the_chance() {
    assert_eq!(
        (chance(25, 0), chance(25, 25), chance(25, -50)),
        (25, 12, 25)
    );
}

/// The player in nothing but `pieces` (object id, slot id, material: none for its own), every
/// one worn or wielded, and their positions.
fn dressed(w: &mut World, pieces: &[(&str, &str, Option<&str>)]) -> Vec<usize> {
    let content = w.content().clone();
    let me = w.player_mut();
    me.edit(&content).inventory.set_stacks(Vec::new(), &content);
    me.edit(&content)
        .inventory
        .set_equipment(Default::default(), &content);
    let mut at = Vec::new();
    for &(object, slot, material) in pieces {
        let mut stack = Stack::one(content.object_id(object).expect(object));
        if let Some(m) = material {
            let m = content.material_id(m).expect(m);
            stack = stack.with_parts(vec![ItemPart::material(&content, None, m)]);
        }
        let item = w.state.player().inventory.len();
        w.edit_player().inventory.push(stack, &content);
        let slot = content.slot_id(slot).expect(slot);
        w.edit_player().inventory.put_on(&[slot], item, &content);
        at.push(item);
    }
    at
}

fn damaged(w: &World, item: usize) -> bool {
    (w.state.player().inventory[item].worked()).is_some_and(|worked| worked.damaged)
}

/// `n` melee hits of `attacker` on `target`, as far as acid goes.
fn hits(w: &mut World, (attacker, target): (ActorId, ActorId), n: usize) {
    for _ in 0..n {
        let asked = [
            (attacker, target, Moments::HARM_DONE),
            (target, attacker, Moments::HARM_TAKEN),
        ];
        for (owner, other, moment) in asked {
            let on = Situation {
                owner,
                moment,
                other,
                made: made(w, attacker, AttackKind::Melee),
                blow: None,
            };
            w.trigger(on, &mut Vec::new());
        }
    }
}

fn count(w: &World, line: &str) -> usize {
    (w.messages().iter())
        .filter(|m| m.display() == line)
        .count()
}

/// The chance in percent the player's piece at pack position `item` withstands `kind` by its
/// material (`item_damage.rs`).
fn withstands(w: &World, item: Option<usize>, kind: ItemHarm) -> u32 {
    let content = w.content();
    let stack = item.and_then(|i| w.state.player().inventory.get(i));
    let main = stack.and_then(|s| s.parts(content).first().map(|p| p.material));
    main.map_or(0, |m| u32::from(content.material(m).resists().of(kind)))
}

/// Rigs the next corroding hit of creature `bearer`'s (on or by the player): the chance made or
/// not, the piece at `index` of those it may reach drawn among `of`, and that piece (at pack
/// position `piece`) failing its material's chance to withstand.
fn rig_corrode(
    w: &mut World,
    bearer: ActorId,
    made: bool,
    (index, of): (usize, usize),
    piece: Option<usize>,
) {
    let content = w.content().clone();
    let creature = content.creature(w.state.actors[&bearer].creature);
    let harm = creature.corrodes.expect("it corrodes");
    let resistance = (content.damage_type_id(harm.kind.id()))
        .map_or(0, |t| w.resistances_of(w.state.player).get(Some(t)));
    let odds = chance(harm.chance, resistance);
    let label = format!("corrode/{}", w.state.actors.key(bearer));
    let roll = move |rng: &mut crate::rng::Rng| {
        rng.chance(odds) == made && (!made || rng.index(of) == index)
    };
    let holds = withstands(w, piece, harm.kind);
    // A sure withstanding (100) draws nothing.
    let fails = move |rng: &mut crate::rng::Rng| holds >= 100 || !rng.chance(holds);
    rig_each(
        w,
        &[(&label, &roll), ("item_damage/withstands/player", &fails)],
    );
}

#[test]
fn a_hezrous_hit_that_makes_the_chance_eats_at_worn_mail() {
    let mut w = world("warrior");
    let player = w.state.player;
    let mail = dressed(&mut w, &[("chain_mail", "body", None)])[0];
    let hezrou = beside(&mut w, "hezrou", Dir::E, 500, Noticed::ByPlayer);
    rig_corrode(&mut w, hezrou, true, (0, 1), Some(mail));
    hits(&mut w, (hezrou, player), 1);
    assert!(damaged(&w, mail));
    assert_eq!(last(&w), "The acid eats at your chain mail shirt.");
    let worked = w.state.player().inventory[mail].worked().cloned();
    assert_eq!(
        worked.and_then(|w| w.by),
        Some(crate::content::ItemHarm::Acid)
    );
}

#[test]
fn a_hezrous_hit_that_misses_the_chance_eats_nothing() {
    let mut w = world("warrior");
    let player = w.state.player;
    let mail = dressed(&mut w, &[("chain_mail", "body", None)])[0];
    let hezrou = beside(&mut w, "hezrou", Dir::E, 500, Noticed::ByPlayer);
    rig_corrode(&mut w, hezrou, false, (0, 1), Some(mail));
    hits(&mut w, (hezrou, player), 1);
    assert!(!damaged(&w, mail));
}

#[test]
fn a_hezrous_hit_on_damaged_mail_eats_it_away() {
    let mut w = world("warrior");
    let player = w.state.player;
    let mail = dressed(&mut w, &[("chain_mail", "body", None)])[0];
    let hezrou = beside(&mut w, "hezrou", Dir::E, 500, Noticed::ByPlayer);
    rig_corrode(&mut w, hezrou, true, (0, 1), Some(mail));
    hits(&mut w, (hezrou, player), 1);
    assert!(damaged(&w, mail));
    rig_corrode(&mut w, hezrou, true, (0, 1), Some(mail));
    hits(&mut w, (hezrou, player), 1);
    assert_eq!(last(&w), "The acid eats your chain mail shirt away.");
    assert!(w.state.player().inventory.is_empty());
    assert!(w.state.player().equipment().is_empty(), "nothing worn");
}

#[test]
fn a_blow_at_the_hezrou_draws_for_no_acid() {
    // Its armour acid eats nothing of the player's when they strike it: not even a draw.
    let mut w = world("warrior");
    let player = w.state.player;
    let sword = dressed(&mut w, &[("long_sword", "main_hand", None)])[0];
    let hezrou = beside(&mut w, "hezrou", Dir::E, 500, Noticed::ByPlayer);
    let draws = crate::test_support::draws(&w);
    hits(&mut w, (player, hezrou), 1);
    assert_eq!(crate::test_support::draws(&w), draws);
    assert!(!damaged(&w, sword));
}

#[test]
fn the_draw_may_take_a_piece_besides_the_body_armour() {
    let mut w = world("warrior");
    let player = w.state.player;
    let at = dressed(
        &mut w,
        &[
            ("chain_mail", "body", Some("adamantium")),
            ("iron_helm", "head", None),
        ],
    );
    let hezrou = beside(&mut w, "hezrou", Dir::E, 500, Noticed::ByPlayer);
    // The body armour comes first among the two: the helm is the second.
    rig_corrode(&mut w, hezrou, true, (1, 2), Some(at[1]));
    hits(&mut w, (hezrou, player), 1);
    assert!(damaged(&w, at[1]), "the helm");
    assert!(!damaged(&w, at[0]));
}

#[test]
fn the_draw_may_take_the_body_armour_whose_material_withstands() {
    let mut w = world("warrior");
    let player = w.state.player;
    let at = dressed(
        &mut w,
        &[
            ("chain_mail", "body", Some("adamantium")),
            ("iron_helm", "head", None),
        ],
    );
    let hezrou = beside(&mut w, "hezrou", Dir::E, 500, Noticed::ByPlayer);
    rig_corrode(&mut w, hezrou, true, (0, 2), Some(at[0]));
    hits(&mut w, (hezrou, player), 1);
    assert!(!damaged(&w, at[0]), "adamantium withstands acid");
    assert!(!damaged(&w, at[1]), "the draw took the mail alone");
    assert_eq!(
        last(&w),
        "The acid runs off your adamantium chain mail shirt."
    );
}

#[test]
fn acid_runs_off_adamantium_and_says_so_once_in_a_life() {
    let mut w = world("warrior");
    let player = w.state.player;
    let mail = dressed(&mut w, &[("chain_mail", "body", Some("adamantium"))])[0];
    let hezrou = beside(&mut w, "hezrou", Dir::E, 500, Noticed::ByPlayer);
    for _ in 0..2 {
        rig_corrode(&mut w, hezrou, true, (0, 1), Some(mail));
        hits(&mut w, (hezrou, player), 1);
    }
    assert!(!damaged(&w, mail));
    assert_eq!(
        count(&w, "The acid runs off your adamantium chain mail shirt."),
        1
    );
    assert!(w.state.progress.happened("acid_runs_off"));
}

#[test]
fn acid_on_one_who_wears_nothing_says_nothing() {
    let mut w = world("warrior");
    let player = w.state.player;
    dressed(&mut w, &[]);
    let hezrou = beside(&mut w, "hezrou", Dir::E, 500, Noticed::ByPlayer);
    rig_corrode(&mut w, hezrou, true, (0, 1), None);
    hits(&mut w, (hezrou, player), 1);
    assert!(!w.state.progress.happened("acid_runs_off"));
}

#[test]
fn an_acid_spell_that_harms_the_player_eats_the_body_armour_first() {
    // Acid's `corrodes` (`[types]`, the potions wave 2 design §9.3): no chance roll, the body
    // armour first, the material's draw.
    let mut w = world("warrior");
    let player = w.state.player;
    let at = dressed(
        &mut w,
        &[
            ("iron_helm", "head", None),
            ("chain_mail", "body", Some("silk")),
        ],
    );
    let acid = w.content().damage_type_id("acid");
    let mut events = Vec::new();
    w.spell_type_lands(player, acid, &[player], &mut events);
    assert!(damaged(&w, at[1]), "silk never withstands acid");
    assert!(!damaged(&w, at[0]), "one piece");
    assert_eq!(last(&w), "The acid eats at your silk chain mail shirt.");
    w.spell_type_lands(player, acid, &[player], &mut events);
    assert_eq!(w.state.player().inventory.len(), 1, "eaten away");
    // Fire eats no gear.
    let fire = w.content().damage_type_id("fire");
    w.spell_type_lands(player, fire, &[player], &mut events);
    assert!(!damaged(&w, 0));
}

#[test]
fn the_ember_beetles_blood_pits_the_weapon_that_strikes_it() {
    let mut w = world("warrior");
    let player = w.state.player;
    let sword = dressed(&mut w, &[("long_sword", "main_hand", None)])[0];
    let beetle = beside(&mut w, "ember_beetle", Dir::E, 500, Noticed::ByPlayer);
    rig_corrode(&mut w, beetle, true, (0, 1), Some(sword));
    hits(&mut w, (player, beetle), 1);
    assert!(damaged(&w, sword));
    assert_eq!(last(&w), "Your long sword comes away pitted.");
}

#[test]
fn the_ember_beetles_blows_draw_for_no_acid() {
    // Its acid is in its blood: its blows on the player eat nothing, and draw nothing.
    let mut w = world("warrior");
    let player = w.state.player;
    let mail = dressed(&mut w, &[("chain_mail", "body", None)])[0];
    let beetle = beside(&mut w, "ember_beetle", Dir::E, 500, Noticed::ByPlayer);
    let draws = crate::test_support::draws(&w);
    hits(&mut w, (beetle, player), 1);
    assert_eq!(crate::test_support::draws(&w), draws);
    assert!(!damaged(&w, mail));
}

/// The player in chain mail with a long sword (mail first), a rust monster beside them.
fn against_rust(w: &mut World) -> (Vec<usize>, ActorId) {
    let at = dressed(
        w,
        &[
            ("chain_mail", "body", None),
            ("long_sword", "main_hand", None),
        ],
    );
    (
        at,
        beside(w, "rust_monster", Dir::E, 500, Noticed::ByPlayer),
    )
}

#[test]
fn the_rust_monsters_hit_rusts_worn_mail_and_never_the_wielded_sword() {
    // `what = "both"`; its hits reach what is worn alone, the mail the one piece.
    let mut w = world("warrior");
    let player = w.state.player;
    let (at, rust) = against_rust(&mut w);
    rig_corrode(&mut w, rust, true, (0, 1), Some(at[0]));
    hits(&mut w, (rust, player), 1);
    assert!(damaged(&w, at[0]));
    assert_eq!(last(&w), "Rust spreads over your chain mail shirt.");
    assert!(!damaged(&w, at[1]), "its hits eat no wielded sword");
}

#[test]
fn a_blow_at_the_rust_monster_rusts_the_sword() {
    let mut w = world("warrior");
    let player = w.state.player;
    let (at, rust) = against_rust(&mut w);
    rig_corrode(&mut w, rust, true, (0, 1), Some(at[1]));
    hits(&mut w, (player, rust), 1);
    assert!(damaged(&w, at[1]));
    assert!(!damaged(&w, at[0]));
    assert_eq!(last(&w), "Your long sword comes away rusted.");
}

#[test]
fn leather_takes_no_rust_and_says_so_once_in_a_life() {
    let mut w = world("warrior");
    let player = w.state.player;
    let leather = dressed(&mut w, &[("chain_mail", "body", Some("leather"))])[0];
    let rust = beside(&mut w, "rust_monster", Dir::E, 500, Noticed::ByPlayer);
    for _ in 0..2 {
        rig_corrode(&mut w, rust, true, (0, 1), Some(leather));
        hits(&mut w, (rust, player), 1);
    }
    assert!(!damaged(&w, leather));
    assert_eq!(count(&w, "Your leather chain mail shirt takes no rust."), 1);
}

/// The player wearing the Turncoat (banded mail) and wielding Widowmaker (a steel stiletto),
/// and nothing else.
fn wearing_uniques(w: &mut World) {
    let content = w.content().clone();
    let me = w.player_mut();
    me.edit(&content).inventory.set_stacks(Vec::new(), &content);
    me.edit(&content)
        .inventory
        .set_equipment(Default::default(), &content);
    for (id, slot) in [("turncoat", "body"), ("widowmaker", "main_hand")] {
        let stack = content.unique(id).expect(id).stack.clone();
        let item = w.state.player().inventory.len();
        w.edit_player().inventory.push(stack, &content);
        let slot = content.slot_id(slot).expect(slot);
        w.edit_player().inventory.put_on(&[slot], item, &content);
    }
}

fn said_starting(w: &World, start: &str) -> usize {
    (w.messages().iter())
        .filter(|m| m.display().starts_with(start))
        .count()
}

/// Acid and rust never harm a unique, worn or struck with; the once-a-life withstood
/// line is all that is said, as for any piece that withstands.
#[test]
fn a_hezrous_acid_and_an_acid_spell_never_harm_a_unique() {
    let mut w = world("warrior");
    let player = w.state.player;
    wearing_uniques(&mut w);
    let before = w.state.player().inventory.clone();
    let hezrou = beside(&mut w, "hezrou", Dir::E, 500, Noticed::ByPlayer);
    rig_corrode(&mut w, hezrou, true, (0, 1), Some(0));
    hits(&mut w, (hezrou, player), 1);
    w.spell_eats_gear();
    w.spell_eats_gear();
    assert_eq!(w.state.player().inventory, before, "untouched");
    assert_eq!(
        said_starting(&w, "The acid runs off your"),
        1,
        "once in a life"
    );
    assert_eq!(said_starting(&w, "The acid eats"), 0);
}

#[test]
fn rust_never_harms_a_unique_worn_or_struck_with() {
    let mut w = world("warrior");
    let player = w.state.player;
    wearing_uniques(&mut w);
    let before = w.state.player().inventory.clone();
    let rust = beside(&mut w, "rust_monster", Dir::E, 500, Noticed::ByPlayer);
    rig_corrode(&mut w, rust, true, (0, 1), Some(0));
    hits(&mut w, (rust, player), 1);
    rig_corrode(&mut w, rust, true, (0, 1), Some(1));
    hits(&mut w, (player, rust), 1);
    assert_eq!(w.state.player().inventory, before, "untouched");
    assert!(!damaged(&w, 0) && !damaged(&w, 1));
    assert_eq!(said_starting(&w, "Rust spreads"), 0);
    let said = w.messages();
    let struck = (said.iter()).filter(|m| m.display().contains("comes away"));
    assert_eq!(struck.count(), 0);
}

/// Rigs the player's next blow at each of `foes` to hit, and the first of them, a rust monster, to
/// rust the piece at pack position `item`.
fn rig_rusting_blow(w: &mut World, foes: &[ActorId], item: usize) {
    let (player, content) = (w.state.player, w.content().clone());
    let harm = content.creature(w.state.actors[&foes[0]].creature).corrodes;
    let odds = chance(harm.expect("it corrodes").chance, 0);
    let holds = withstands(w, Some(item), ItemHarm::Rust);
    let rust = format!("corrode/{}", w.state.actors.key(foes[0]));
    let blows: Vec<String> = (foes.iter())
        .map(|&foe| crate::test_support::blow_label(w, player, foe))
        .collect();
    // A critical will do: two plain hits at once are too rare a seed.
    let hit =
        |rng: &mut crate::rng::Rng| crate::combat::roll_natural(rng) >= crate::combat::SURE_HIT;
    let made = |rng: &mut crate::rng::Rng| rng.chance(odds);
    let fails = |rng: &mut crate::rng::Rng| !rng.chance(holds);
    let mut wanted: Vec<crate::test_support::Wanted<'_>> =
        vec![(&rust, &made), ("item_damage/withstands/player", &fails)];
    for blow in &blows {
        wanted.push((blow, &hit));
    }
    rig_each(w, &wanted);
}

#[test]
fn a_sweeps_blows_after_its_sword_rusts_away_train_bare_hands() {
    let mut w = world("warrior");
    crate::test_support::whole_worth(&mut w);
    let sword = dressed(&mut w, &[("long_sword", "main_hand", None)])[0];
    while !damaged(&w, sword) {
        w.harm_item(sword, ItemHarm::Rust);
    }
    let rust = beside(&mut w, "rust_monster", Dir::N, 500, Noticed::ByPlayer);
    let kobold = beside(&mut w, "kobold", Dir::E, 500, Noticed::ByPlayer);
    w.player_mut().weapon_skills = Default::default();
    rig_rusting_blow(&mut w, &[rust, kobold], sword);
    w.strike_around(
        vec![(rust, true), (kobold, true)],
        Dir::N,
        0,
        &mut Vec::new(),
    );
    assert!(w.state.player().inventory.is_empty(), "rusted away");
    let unarmed = (w.content().weapon_skills()).of_role(crate::content::Role::Unarmed);
    let trained: Vec<_> = w.state.player().weapon_skills.trained().collect();
    assert!(
        trained.iter().any(|&(skill, _)| Some(skill) == unarmed),
        "{trained:?}"
    );
}

#[test]
fn rust_reaches_the_dagger_of_the_grown_hand_that_struck() {
    let mut w = world("warrior");
    w.apply(&Action::Profane("extra_arm".into()));
    let at = dressed(
        &mut w,
        &[
            ("long_sword", "main_hand", None),
            ("dagger", "off_hand", None),
            ("dagger", "third_hand", None),
        ],
    );
    let player = w.state.player;
    let rust = beside(&mut w, "rust_monster", Dir::E, 500, Noticed::ByPlayer);
    rig_rusting_blow(&mut w, &[rust], at[2]);
    let third = Hand::Grown(w.content().slot_id("third_hand").expect("a third hand"));
    let blow = w.hand_blow((player, rust), third, true, &mut Vec::new());
    w.strike_more(blow.expect("the dagger's"), true, &mut Vec::new());
    assert_eq!(
        at.iter().map(|&i| damaged(&w, i)).collect::<Vec<_>>(),
        [false, false, true]
    );
}

#[test]
fn rust_reaches_the_first_of_two_shields_whose_bash_opened() {
    let mut w = world("warrior");
    let iron = Some("iron");
    let at = dressed(
        &mut w,
        &[
            ("small_shield", "main_hand", iron),
            ("small_shield", "off_hand", iron),
        ],
    );
    // Without a rank in the style no second bash follows.
    w.player_mut().weapon_skills = Default::default();
    let rust = beside(&mut w, "rust_monster", Dir::E, 500, Noticed::ByPlayer);
    rig_rusting_blow(&mut w, &[rust], at[0]);
    w.player_attacks(rust, true, &mut Vec::new());
    assert_eq!([at[0], at[1]].map(|i| damaged(&w, i)), [true, false]);
}

#[test]
fn a_hit_that_lands_corrodes_through_the_blow() {
    let mut w = world("warrior");
    let player = w.state.player;
    let mail = dressed(&mut w, &[("chain_mail", "body", None)])[0];
    let hezrou = beside(&mut w, "hezrou", Dir::E, 500, Noticed::ByPlayer);
    w.player_mut().hp = 100_000;
    let struck = made(&w, hezrou, AttackKind::Melee);
    let profile = w.state.actors[&hezrou].melee(w.content());
    let content = w.content().clone();
    let harm = content.creature(w.state.actors[&hezrou].creature).corrodes;
    let odds = chance(harm.expect("it corrodes").chance, 0);
    let blow = crate::test_support::blow_label(&w, hezrou, player);
    let corrode = format!("corrode/{}", w.state.actors.key(hezrou));
    let hit = |rng: &mut crate::rng::Rng| Rolled::Hit.rolls(rng);
    let made = |rng: &mut crate::rng::Rng| rng.chance(odds);
    let holds = withstands(&w, Some(mail), ItemHarm::Acid);
    let never = |rng: &mut crate::rng::Rng| !rng.chance(holds);
    rig_each(
        &mut w,
        &[
            (&blow, &hit),
            (&corrode, &made),
            ("item_damage/withstands/player", &never),
        ],
    );
    let mut events = Vec::new();
    w.resolve(hezrou, player, struck, profile, false, &mut events);
    assert!(damaged(&w, mail));
}

#[test]
fn a_troll_heals_four_times_as_fast_until_fire_or_acid_stops_it() {
    let mut w = world("warrior");
    let troll = beside(&mut w, "troll", Dir::E, 10, Noticed::ByPlayer);
    let kobold = beside(&mut w, "kobold", Dir::E, 1, Noticed::ByPlayer);
    let pace = w.healing_rate(kobold);
    assert_eq!(w.healing_rate(troll), pace * 4);
    let content = w.content().clone();
    for status in ["burning", "corroded"] {
        let id = content.status_id(status).expect(status);
        let mut events = Vec::new();
        let mut w = World::from_state(w.content().clone(), w.state().clone()).expect("restores");
        w.afflict(troll, id, 1, None, &mut events);
        assert_eq!(w.healing_rate(troll), 0, "{status}");
        // The player's own too.
        let player = w.state.player;
        w.afflict(player, id, 1, None, &mut events);
        assert_eq!(w.healing_rate(player), 0, "{status}");
    }
    // The rotting troll heals as anything does.
    let rotting = beside(&mut w, "rotting_troll", Dir::E, 10, Noticed::ByPlayer);
    assert_eq!(w.healing_rate(rotting), w.healing_rate(kobold));
}

#[test]
fn the_player_sees_the_trolls_wounds_close() {
    let mut w = world("warrior");
    let troll = beside(&mut w, "troll", Dir::E, 10, Noticed::ByPlayer);
    *w.perception = w.computed_perception();
    let before = w.regenerating_hp(troll);
    assert_eq!(before, Some(10));
    w.say_wounds_close(troll, before);
    assert_ne!(last(&w), "The troll's wounds close.", "nothing healed yet");
    let max = w.state.actors[&troll].max_hp();
    w.state.actors.get_mut(&troll).expect("troll").hp = 10 + max / 10;
    w.say_wounds_close(troll, before);
    assert_eq!(last(&w), "The troll's wounds close.");
    // Neither the player nor a kobold is watched.
    let kobold = beside(&mut w, "kobold", Dir::E, 1, Noticed::ByPlayer);
    assert_eq!(w.regenerating_hp(kobold), None);
    assert_eq!(w.regenerating_hp(w.state.player), None);
}

#[test]
fn a_kick_at_the_rust_monster_never_rusts_the_sword_in_hand() {
    let mut w = world("warrior");
    let player = w.state.player;
    let (at, rust) = against_rust(&mut w);
    let harm = (w
        .content()
        .creature(w.state.actors[&rust].creature)
        .corrodes)
        .expect("corrodes");
    let holds = withstands(&w, Some(at[1]), harm.kind);
    let blow = crate::test_support::blow_label(&w, player, rust);
    let corrode = format!("corrode/{}", w.state.actors.key(rust));
    rig_each(
        &mut w,
        &[
            (&blow, &|rng| Rolled::Hit.rolls(rng)),
            (&corrode, &|rng| rng.chance(chance(harm.chance, 0))),
            ("item_damage/withstands/player", &|rng| !rng.chance(holds)),
        ],
    );
    let hp = w.state.actors[&rust].hp;
    w.player_kicks(rust, Dir::E, true, &mut Vec::new());
    assert!(w.state.actors[&rust].hp < hp, "the kick landed");
    assert!(!damaged(&w, at[1]));
}
