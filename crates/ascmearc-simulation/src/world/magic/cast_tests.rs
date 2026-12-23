//! The one cast path (the spell scaling design §13): resolution, no cap
//! (decision 16), the shapes, the cost's armour, the ladders' rungs, the roll and rider hooks,
//! and the draws a cast makes. Spells the casters do not have are
//! tried as the wizard's Arcane bolt, its file replaced (the ability's id is the spell's).

use crate::action::Event;
use crate::combat::Strike;
use crate::test_support::{
    Rolled, draws, kobold_at, last, learn, level_to_spent, no_miscasts, rig_each, run, scene,
    showcase_caster, spell_id,
};
use crate::world::*;

use crate::stats::{PerStat, Stat, Stats};

/// The built-in content with the wizard's Arcane bolt (level 6) as `body` says: its shape,
/// resolution, and dice.
fn content_with_bolt(body: &str) -> Arc<Content> {
    let text = format!(
        "[[spell]]\ncomponents = [\"verbal\", \"somatic\"]\nid = \"arcane_bolt\"\nname = \"Arcane bolt\"\ndescription = \"x\"\n\
         difficulty = 14\nschool = \"evocation\"\nkind = \"damage\"\ndamage_type = \"force\"\n{body}\n"
    );
    // A deaf kobold: no hearing check draws on the stream counts.
    let kobold = include_str!("../../../../../assets/data/creatures/kobold.toml");
    (scene("").without_miscasts())
        .file("data/spells/arcane_bolt.toml", &text)
        .file(
            "data/creatures/kobold.toml",
            &kobold.replacen("ears = -2\n", "", 1),
        )
        .content()
}

/// Only the player and `target` (a deaf kobold) left on the level: no one else hears the casting
/// (a hearing check draws).
fn only(w: &mut World, target: ActorId) {
    let player = w.state.player;
    w.state.actors.retain(|&id, _| id == player || id == target);
}

/// A level-18 wizard knowing Arcane bolt, with `content`.
fn wizard(content: Arc<Content>) -> World {
    let mut w = showcase_caster(content, "wizard");
    level_to_spent(&mut w, 18);
    w.player_mut()
        .spells
        .insert(spell_id("arcane_bolt"), crate::skills::Trained::at(10));
    // `levelup:auto` takes Frugal caster at 18 (it took Attuned before it went); these tests
    // read the plain costs.
    w.player_forgets("frugal_caster");
    w
}

/// The player casts Arcane bolt at the cell `(dx, dy)` from them, with full hit points and
/// mana, `target` put back first where it stood (`(tx, ty)` from the player) with plenty of
/// hit points; what its blows on `target` were, and the hit points it lost.
pub(in crate::world) fn cast_at(
    w: &mut World,
    (dx, dy): (i32, i32),
    (target, (tx, ty)): (ActorId, (i32, i32)),
) -> (Vec<Strike>, i32) {
    let here = w.player_pos();
    let max = w.state.player().max_hp();
    w.player_mut().hp = max;
    w.player_mut().mana = 40;
    // Untrained in every school, so no rank its marks raise grows the dice between casts.
    w.player_mut().weapon_skills = Default::default();
    let kobold = w.state.actors.get_mut(&target).expect("the kobold");
    kobold.pos = Pos::new(here.x + tx, here.y + ty);
    kobold.hp = 10_000;
    *w.perception = w.computed_perception();
    let at = Pos::new(here.x + dx, here.y + dy);
    let out = w.apply(&Action::Cast("arcane_bolt".into(), Some(at)));
    let strikes = (out.events.iter())
        .filter_map(|e| match e {
            Event::Attacked {
                target: t,
                strike: Some(strike),
                ..
            } if *t == target => Some(*strike),
            _ => None,
        })
        .collect();
    (strikes, 10_000 - w.state.actors[&target].hp)
}

/// A level-18 wizard whose Arcane bolt is a 3d6 ray that rolls to hit, a kobold beside them
/// (cast at from three cells, the first on its way), and its blows' label.
fn ray_at_a_kobold() -> (World, ActorId, String) {
    let content =
        content_with_bolt("shape = \"ray\"\nresolution = \"attack\"\nrange = 6\ndamage = \"3d6\"");
    let mut w = wizard(content);
    let target = kobold_at(&mut w, (1, 0), 10_000);
    let label = format!("cast/strike/player/{}", w.state.actors.key(target));
    (w, target, label)
}

/// The ray, its attack roll rigged to `rolled`: its blows on the kobold and the harm.
fn ray_rolled(rolled: Rolled) -> (Vec<Strike>, i32) {
    let (mut w, target, label) = ray_at_a_kobold();
    rig_each(&mut w, &[(&label, &|rng| rolled.rolls(rng))]);
    cast_at(&mut w, (3, 0), (target, (1, 0)))
}

#[test]
fn an_attack_spell_strikes_the_first_creature_on_its_way() {
    let (strikes, _) = ray_rolled(Rolled::Hit);
    assert_eq!(strikes, [Strike::Hit { critical: false }]);
}

#[test]
fn an_attack_spell_can_miss_and_a_miss_does_no_harm() {
    let (strikes, hurt) = ray_rolled(Rolled::Miss);
    assert!(
        matches!(strikes[..], [Strike::Missed { .. }]),
        "{strikes:?}"
    );
    // Less a hit point the kobold may have mended as the turn passed.
    assert!((-1..=0).contains(&hurt), "{hurt}");
}

#[test]
fn an_attack_spell_can_critical() {
    let (strikes, _) = ray_rolled(Rolled::Critical);
    assert_eq!(strikes, [Strike::Hit { critical: true }]);
}

#[test]
fn nothing_holds_an_attack_spells_critical() {
    // 3d6 rolls 18 at most; a critical rolls it again, and nothing holds it (decisions 4, 16): a
    // seed under which one passes 18 is there to be found.
    let (mut w, target, _) = ray_at_a_kobold();
    crate::test_support::rig_trial(
        &mut w,
        |w| cast_at(w, (3, 0), (target, (1, 0))),
        |_, (strikes, hurt)| strikes == [Strike::Hit { critical: true }] && hurt > 18,
    );
    let (_, hurt) = cast_at(&mut w, (3, 0), (target, (1, 0)));
    assert!((19..=36).contains(&hurt), "{hurt}");
}

/// `body` (2d6) cast at a kobold two cells off: its blows on it, the harm, and the harm its dice
/// drew (mirrored from the cast's draw).
fn auto_cast(body: &str) -> (Vec<Strike>, i32, i32) {
    let body = format!("{body}\ndamage = \"2d6\"");
    let mut w = wizard(content_with_bolt(&body));
    let target = kobold_at(&mut w, (2, 0), 10_000);
    // A bolt's roll is its target's; a line's, one for all it strikes (`spell.rs`).
    let label = match body.contains("line") {
        true => "spell/bolt/player".to_string(),
        false => format!("cast/auto/player/{}", w.state.actors.key(target)),
    };
    let rolled = "2d6".parse::<crate::dice::Roll>().expect("a roll");
    let rolled = rolled.roll(&mut crate::test_support::peek(&w, &label), 0);
    let (strikes, hurt) = cast_at(&mut w, (2, 0), (target, (2, 0)));
    (strikes, hurt, rolled)
}

const AUTO_AND_AREA: [&str; 2] = [
    "shape = \"bolt\"\nresolution = \"auto\"\nrange = 6",
    "shape = \"line\"\nresolution = \"area\"\nlength = 6",
];

#[test]
fn auto_and_area_spells_never_miss_nor_critical() {
    for body in AUTO_AND_AREA {
        let (strikes, ..) = auto_cast(body);
        assert_eq!(strikes, [Strike::Hit { critical: false }], "{body}");
    }
}

#[test]
fn auto_and_area_spells_harm_by_their_dice_as_drawn() {
    // 2d6: Scroll adept's rung is the spell scrolls' only (decision 12).
    for body in AUTO_AND_AREA {
        let (_, hurt, rolled) = auto_cast(body);
        assert_eq!(hurt, rolled, "{body}");
    }
}

#[test]
fn evasion_halves_an_area_but_not_a_bolt() {
    for (body, halved) in [
        ("shape = \"line\"\nresolution = \"area\"\nlength = 6", true),
        ("shape = \"bolt\"\nresolution = \"auto\"\nrange = 6", false),
    ] {
        let content = content_with_bolt(&format!("{body}\ndamage = \"2d6\""));
        // The same cast against the same roll, the kobold with Evasion and without.
        let hurt = |evades: bool| {
            let mut w = wizard(content.clone());
            let target = kobold_at(&mut w, (2, 0), 10_000);
            if evades {
                let kobold = w.state.actors.get_mut(&target).expect("there");
                kobold.take_talent(&content, "evasion", None);
            }
            cast_at(&mut w, (2, 0), (target, (2, 0))).1
        };
        let (full, evaded) = (hurt(false), hurt(true));
        assert!(full >= 2, "{body}: {full}");
        let expected = if halved { full / 2 } else { full };
        assert_eq!(evaded, expected, "{body}");
    }
}

#[test]
fn a_line_strikes_everyone_on_it_and_a_bolt_the_first() {
    for (body, both) in [
        ("shape = \"line\"\nresolution = \"area\"\nlength = 6", true),
        ("shape = \"bolt\"\nresolution = \"auto\"\nrange = 6", false),
    ] {
        let mut w = wizard(content_with_bolt(&format!("{body}\ndamage = \"2d6\"")));
        let near = kobold_at(&mut w, (2, 0), 100);
        let far = kobold_at(&mut w, (4, 0), 100);
        w.apply(&Action::Cast(
            "arcane_bolt".into(),
            Some(Pos::new(w.player_pos().x + 4, w.player_pos().y)),
        ));
        assert!(w.state.actors[&near].hp < 100, "{body}");
        let far_hp = w.state.actors[&far].hp;
        assert_eq!(far_hp < 100, both, "{body}");
    }
}

#[test]
fn a_cone_fans_out_toward_its_aim() {
    let mut w = wizard(content_with_bolt(
        "shape = \"cone\"\nresolution = \"area\"\nlength = 3\ndamage = \"2d6\"\n\
         cast = { effect = \"fireball\" }",
    ));
    let ahead = kobold_at(&mut w, (2, 1), 100);
    let aside = kobold_at(&mut w, (0, 2), 100);
    let here = w.player_pos();
    let mana = w.state.player().mana;
    let out = w.apply(&Action::Cast(
        "arcane_bolt".into(),
        Some(Pos::new(here.x + 3, here.y)),
    ));
    assert!(w.state.actors[&ahead].hp < 100, "in the cone");
    assert_eq!(w.state.actors[&aside].hp, 100, "beside it");
    // Level 6 × 1.6 = 9.6: 10 mana.
    assert_eq!(mana - w.state.player().mana, 10);
    // Drawn as a burst around the caster over the cone's cells.
    let drawn = out.events.iter().any(|e| {
        matches!(e, Event::Spell { shape: crate::action::SpellShape::Burst { center, radius: 3 }, cells, .. }
            if *center == here && cells.contains(&Pos::new(here.x + 2, here.y + 1))
                && !cells.contains(&here))
    });
    assert!(drawn, "{:?}", out.events);
}

/// A level-18 wizard whose Arcane bolt is a 3d6 touch, and a kobold.
fn touch_wizard() -> (World, ActorId) {
    let mut w = wizard(content_with_bolt(
        "shape = \"touch\"\nresolution = \"touch\"\ndamage = \"3d6\"",
    ));
    let target = kobold_at(&mut w, (2, 0), 10_000);
    (w, target)
}

#[test]
fn a_touch_at_two_cells_is_refused_and_costs_nothing() {
    let (mut w, target) = touch_wizard();
    let turn = w.state.turn;
    let (strikes, _) = cast_at(&mut w, (2, 0), (target, (2, 0)));
    assert!(strikes.is_empty());
    assert_eq!(last(&w), "You can only touch someone next to you.");
    assert_eq!((w.state.turn, w.state.player().mana), (turn, 40));
}

#[test]
fn a_touch_strikes_the_one_beside() {
    let (mut w, target) = touch_wizard();
    let label = format!("cast/strike/player/{}", w.state.actors.key(target));
    rig_each(&mut w, &[(&label, &|rng| Rolled::Hit.rolls(rng))]);
    let (strikes, _) = cast_at(&mut w, (1, 0), (target, (1, 0)));
    assert_eq!(strikes, [Strike::Hit { critical: false }]);
}

#[test]
fn a_touch_costs_its_level_times_seven_tenths() {
    let (mut w, target) = touch_wizard();
    cast_at(&mut w, (1, 0), (target, (1, 0)));
    // Level 6 × 0.7: 4 mana.
    assert_eq!(40 - w.state.player().mana, 4);
}

/// `plain` mana with the most talents and items may take off (`talent::MAX_MANA_CUT`), rounded
/// to the nearest as a cut is.
fn least(plain: i32) -> i32 {
    (plain * (100 - crate::talent::MAX_MANA_CUT) + 50) / 100
}

/// School focus's tenth on the bolt's school, Frugal caster's fifth, and a ring of Thrift's
/// two fifths stacked: more than half together.
fn take_every_cut(w: &mut World) {
    w.player_takes("school_focus", Some("evocation"));
    w.player_takes("frugal_caster", None);
    let content = w.content().clone();
    let magic = crate::magic::Magic {
        rarity: crate::magic::Rarity::Magic,
        level: 1,
        affixes: vec![crate::magic::Affix {
            id: "of_thrift".into(),
            tier: 1,
            value: 40,
        }],
        name: None,
        identified: false,
        carried: 0,
        curse_known: false,
        unique: None,
    };
    let ring = content.object_id("iron_ring").expect("a ring");
    let me = w.player_mut();
    me.edit(&content)
        .inventory
        .push(crate::object::Stack::with_magic(ring, 1, magic), &content);
    let item = me.inventory.len() - 1;
    let slot = content.slot_id("left_ring").expect("the slot");
    let taken = crate::equipment::slots_taken(&content, me.inventory[item].object, slot);
    me.edit(&content).inventory.put_on(&taken, item, &content);
}

#[test]
fn a_stack_of_mana_cuts_never_takes_a_spell_below_half() {
    let mut w = wizard(no_miscasts());
    let content = w.content().clone();
    let bolt = content.spell_of(spell_id("arcane_bolt")).expect("the bolt");
    let plain = w.state.player().spell_cost(&content, bolt);
    take_every_cut(&mut w);
    assert_eq!(w.state.player().spell_cost(&content, bolt), least(plain));
}

#[test]
fn a_cast_under_a_stack_of_mana_cuts_spends_half() {
    let (mut w, target) = touch_wizard();
    let content = w.content().clone();
    let touch = content
        .spell_of(spell_id("arcane_bolt"))
        .expect("the touch");
    let plain = w.state.player().spell_cost(&content, touch);
    take_every_cut(&mut w);
    cast_at(&mut w, (1, 0), (target, (1, 0)));
    assert_eq!(40 - w.state.player().mana, least(plain));
}

#[test]
fn armour_makes_spells_dearer() {
    let mut w = showcase_caster(no_miscasts(), "wizard");
    level_to_spent(&mut w, 18);
    learn(&mut w, "arcane_bolt");
    // `levelup:auto` takes Frugal caster at 18 (it took Attuned before it went); these tests
    // read the plain costs.
    w.player_forgets("frugal_caster");
    let content = w.content().clone();
    let bolt = content.spell_of(spell_id("arcane_bolt")).expect("the bolt");
    assert_eq!(w.state.player().spell_cost(&content, bolt), 11);
    let plate = content.object_id("plate_armour").expect("plate");
    let me = w.player_mut();
    me.edit(&content)
        .inventory
        .push(crate::object::Stack::new(plate, 1), &content);
    let item = me.inventory.len() - 1;
    run(&mut w, &format!("equip:body:{item}"));
    // 22 kg at 2 % a kilogram.
    assert_eq!(w.state.player().armour_spell_cost(&content), 44);
    // 6 × 1.8 × 1.44 = 15.55.
    assert_eq!(w.state.player().spell_cost(&content, bolt), 16);
    assert_eq!(
        w.perception().own_spell_cost(spell_id("arcane_bolt")),
        Some(16)
    );
}

#[test]
fn willpower_climbs_the_reach_ladder_to_its_last_rung() {
    let mut w = showcase_caster(no_miscasts(), "wizard");
    level_to_spent(&mut w, 18);
    // The shipped Arcane bolt: length 6; `willpower 14 7, 18 8`, the old rounding's values.
    let mut reach_at = |score: u8| {
        let mut scores = PerStat::splat(14);
        scores[Stat::Willpower] = score;
        w.edit_player().stats = Stats::new(scores, PerStat::splat(40));
        w.perception()
            .own_spell_reach(spell_id("arcane_bolt"))
            .and_then(|r| r.range)
    };
    assert_eq!(
        [
            reach_at(10),
            reach_at(13),
            reach_at(14),
            reach_at(17),
            reach_at(18),
            reach_at(30)
        ],
        [Some(6), Some(6), Some(7), Some(7), Some(8), Some(8)]
    );
}

#[test]
fn a_spell_without_a_roll_draws_its_spellcraft_check_alone() {
    let mut w = showcase_caster(no_miscasts(), "priest");
    level_to_spent(&mut w, 3);
    let rng = draws(&w);
    let mut events = Vec::new();
    let spent = w.cast_spell("blessing", None, &mut events);
    assert!(matches!(spent, Spent::Turn(_)));
    assert!(w.state.player().effects.iter().next().is_some(), "blessed");
    assert_eq!(draws(&w), rng + 1, "the Spellcraft check alone");
}

/// Sets the player's scores in `scores` (every other 10, so its modifier is 0).
pub(in crate::world) fn scores(w: &mut World, scores: &[(Stat, u8)]) {
    let mut all = PerStat::splat(10);
    for &(stat, score) in scores {
        all[stat] = score;
    }
    w.edit_player().stats = Stats::new(all, PerStat::splat(40));
}

/// An auto bolt of level 6 that never misses: 2d6, a die more at Intelligence 13, a bigger
/// die at 16, a hotter core at 19.
const LADDER_BOLT: &str = "shape = \"bolt\"\nresolution = \"auto\"\nrange = 6\ndamage = \"2d6\"\n\
                           [spell.grows]\n\
                           damage = \"intelligence 13 3d6, 16 3d8, 19 3d8+1d10\"";

/// The player's own roll for Arcane bolt now, as text.
fn own_roll(w: &World) -> String {
    let content = w.content().clone();
    let bolt = content.spell(spell_id("arcane_bolt"));
    let roll = w.state.player().spell_roll(&content, bolt, CastBy::Own);
    roll.map(|r| r.to_string()).unwrap_or_default()
}

#[test]
fn the_rung_is_the_count_of_rungs_the_score_reaches() {
    let mut w = wizard(content_with_bolt(LADDER_BOLT));
    for (score, roll) in [
        (3, "2d6"),
        (12, "2d6"),
        (13, "3d6"),
        (15, "3d6"),
        (16, "3d8"),
        (19, "3d8+1d10"),
        (40, "3d8+1d10"),
    ] {
        scores(&mut w, &[(Stat::Intelligence, score)]);
        assert_eq!(own_roll(&w), roll, "Intelligence {score}");
    }
    // What a drain or a worn item does to the score counts: the effective score climbs.
    scores(&mut w, &[(Stat::Intelligence, 15)]);
    w.edit_player()
        .rare()
        .damage
        .take(Stat::Intelligence, 3, 15);
    assert_eq!(own_roll(&w), "2d6", "15 drained to 12");
}

/// A cast at each rung draws exactly the dice of that rung, one draw a die in group order, and
/// nothing before them (an auto bolt has no attack roll): the damage is that roll on the same
/// stream.
#[test]
fn a_cast_at_every_rung_draws_the_dice_of_that_rung() {
    let content = content_with_bolt(LADDER_BOLT);
    let mut w = wizard(content.clone());
    let target = kobold_at(&mut w, (2, 0), 10_000);
    only(&mut w, target);
    for score in [10, 13, 16, 19] {
        scores(&mut w, &[(Stat::Intelligence, score)]);
        let roll: crate::dice::Roll = own_roll(&w).parse().expect("a roll");
        for _ in 0..20 {
            let label = format!("cast/auto/player/{}", w.state.actors.key(target));
            let mut rng = crate::test_support::peek(&w, &label);
            // The Spellcraft check, and on a failure its total (`miscast.rs`).
            w.player_mut().weapon_skills = Default::default();
            let (me, bolt) = (w.state.player(), content.spell(spell_id("arcane_bolt")));
            let check = format!("miscast/check/{}", me.key);
            let failed = crate::check::roll(
                &mut crate::test_support::peek(&w, &check),
                me.cast_bonus(&content, bolt),
                me.cast_difficulty(&content, (spell_id("arcane_bolt"), bolt)),
            ) != crate::check::Checked::Made;
            let before = draws(&w);
            let (_, hurt) = cast_at(&mut w, (2, 0), (target, (2, 0)));
            // Less a hit point the kobold may have mended as the turn passed.
            let rolled = roll.roll(&mut rng, 0);
            assert!(
                (rolled - 1..=rolled).contains(&hurt),
                "Intelligence {score}: {hurt}"
            );
            assert_eq!(
                draws(&w),
                before + 2 + u64::from(failed),
                "nothing more drawn at Intelligence {score}"
            );
        }
    }
}

/// The boundary of a rung (Intelligence 15 → 16) changes the roll and nothing else: the reach,
/// the cost, the to-hit stay.
#[test]
fn a_rungs_boundary_changes_the_roll_and_nothing_else() {
    let mut w = wizard(no_miscasts());
    let content = w.content().clone();
    let fireball = content.spell(spell_id("fireball"));
    let read = |w: &World| {
        let me = w.state.player();
        (
            me.spell_roll(&content, fireball, CastBy::Own)
                .map(|r| r.to_string()),
            me.spell_reach(&content, fireball),
            me.spell_cost(&content, fireball),
            me.spell_to_hit(&content, fireball),
        )
    };
    scores(&mut w, &[(Stat::Intelligence, 15)]);
    let before = read(&w);
    scores(&mut w, &[(Stat::Intelligence, 16)]);
    let after = read(&w);
    assert_eq!(before.0.as_deref(), Some("6d6"));
    assert_eq!(after.0.as_deref(), Some("8d6"));
    assert_eq!((before.1, before.2, before.3), (after.1, after.2, after.3));
}

/// Sure hand's reroll (the roll hook) on a 3d6 auto bolt, the cast's draw rigged so that its
/// first die shows 1 and the die drawn again for it shows `again`: the harm it did and the draws
/// the cast made.
fn sure_hand_sends_back(again: impl Fn(i32) -> bool) -> (i32, u64) {
    let mut w = wizard(content_with_bolt(LADDER_BOLT));
    w.player_takes("sure_hand", None);
    scores(&mut w, &[(Stat::Intelligence, 13)]);
    assert_eq!(own_roll(&w), "3d6");
    let target = kobold_at(&mut w, (2, 0), 10_000);
    only(&mut w, target);
    let label = format!("cast/auto/player/{}", w.state.actors.key(target));
    crate::test_support::rig(&mut w, &label, |rng| {
        rng.range(1, 6) == 1 && again(rng.range(1, 6)) && rng.range(1, 6) > 1 && rng.range(1, 6) > 1
    });
    // The stream: 1, the die drawn again, then the other two.
    let mut rng = crate::test_support::peek(&w, &label);
    let dice: Vec<i32> = (0..4).map(|_| rng.range(1, 6)).collect();
    let before = draws(&w);
    let (_, hurt) = cast_at(&mut w, (2, 0), (target, (2, 0)));
    assert_eq!(hurt, dice[1] + dice[2] + dice[3], "{dice:?}");
    (hurt, draws(&w) - before)
}

#[test]
fn a_reroll_sends_back_a_die_showing_1() {
    sure_hand_sends_back(|again| again > 1);
}

#[test]
fn a_die_sent_back_and_showing_1_again_stands() {
    let (hurt, _) = sure_hand_sends_back(|again| again == 1);
    assert!(hurt <= 13, "the 1 stands: {hurt}");
}

#[test]
fn a_reroll_is_drawn_on_the_casts_own_stream() {
    let (_, drawn) = sure_hand_sends_back(|again| again > 1);
    assert_eq!(drawn, 2, "the Spellcraft check and the roll");
}

#[test]
fn a_spell_that_names_intelligence_aims_by_it() {
    let mut w = wizard(content_with_bolt(
        "shape = \"ray\"\nresolution = \"attack\"\nrange = 6\ndamage = \"3d6\"\n\
         aim = \"intelligence\"",
    ));
    let content = w.content().clone();
    scores(&mut w, &[(Stat::Intelligence, 18), (Stat::Dexterity, 4)]);
    let bolt = content.spell(spell_id("arcane_bolt"));
    assert_eq!(w.state.player().spell_to_hit(&content, bolt), 4);
}

#[test]
fn a_spell_that_names_no_aim_aims_by_dexterity() {
    let mut w = wizard(content_with_bolt(
        "shape = \"ray\"\nresolution = \"attack\"\nrange = 6\ndamage = \"3d6\"",
    ));
    let content = w.content().clone();
    scores(&mut w, &[(Stat::Intelligence, 18), (Stat::Dexterity, 4)]);
    let bolt = content.spell(spell_id("arcane_bolt"));
    assert_eq!(w.state.player().spell_to_hit(&content, bolt), -3);
}
