//! The spellcasting affixes' hooks, each read where
//! the matching talent's is: of Thrift's `mana_cost` in [`Actor::mana_cost`], Mage-wrought's
//! `spell_ease` in [`Actor::worn_spell_cost`], of the Magus's `spell_to_hit`
//! ([`Actor::spell_to_hit`]), Potent's `spell_bonus`, of Lingering's `spell_duration`, and of
//! Farcasting's `spell_reach` through the spell hooks ([`Actor::spell_mods`]), and Baleful's
//! `spell_threat` in [`Actor::spell_threat`]. The tests bring fixture affixes with ranges of
//! their own, as `world/creatures/unique_tests.rs` brings its own unique.

use crate::combat::{DEFAULT_THREAT, Strike, THREATS};
use crate::content::Grip;
use crate::stats::Stat;
use crate::test_support::{
    affixed, kobold_at, learn, level_to_spent, outfit, run, scene, showcase_caster, spell_id, take,
    wear,
};
use crate::world::magic::cast_tests::{cast_at, scores};
use crate::world::*;

/// Fixture affixes, one per spellcasting effect, with ranges wide enough for every test.
const AFFIXES: &str = r#"
[[prefix]]
id = "fixture_mage_wrought"
name = "Mage-wrought"
effect = "spell_ease"
category = "spell_armour"
bases = ["body", "helmet", "shield"]
tiers = [{ level = 1, min = 1, max = 40 }]

[[prefix]]
id = "fixture_baleful"
name = "Baleful"
effect = "spell_threat"
category = "spell_critical"
bases = ["ring", "amulet"]
tiers = [{ level = 1, min = 1, max = 3 }]

[[prefix]]
id = "fixture_potent"
name = "Potent"
effect = "spell_bonus"
category = "spell_power"
bases = ["ring", "amulet"]
tiers = [{ level = 1, min = 1, max = 10 }]

[[suffix]]
id = "fixture_of_thrift"
name = "of Thrift"
effect = "mana_cost"
category = "mana_cost"
bases = ["ring", "amulet", "helmet"]
tiers = [{ level = 1, min = 1, max = 50 }]

[[suffix]]
id = "fixture_of_the_magus"
name = "of the Magus"
effect = "spell_to_hit"
category = "spell_to_hit"
bases = ["ring", "amulet"]
tiers = [{ level = 1, min = 1, max = 10 }]

[[suffix]]
id = "fixture_of_farcasting"
name = "of Farcasting"
effect = "spell_reach"
category = "spell_reach"
bases = ["ring", "amulet"]
tiers = [{ level = 1, min = 1, max = 5 }]

[[suffix]]
id = "fixture_of_lingering"
name = "of Lingering"
effect = "spell_duration"
category = "spell_duration"
bases = ["ring", "amulet"]
tiers = [{ level = 1, min = 1, max = 5 }]
"#;

/// An attack ray of level 6, 3d6, a die more at Intelligence 13 and two at 16: the wizard's
/// Arcane bolt, its file replaced.
const RAY: &str = "[[spell]]\ncomponents = [\"verbal\", \"somatic\"]\nid = \"arcane_bolt\"\nname = \"Arcane bolt\"\ndescription = \"x\"\n\
                   difficulty = 14\nschool = \"evocation\"\nkind = \"damage\"\ndamage_type = \"force\"\n\
                   shape = \"ray\"\nresolution = \"attack\"\nrange = 6\n\
                   damage = \"3d6\"\n[spell.grows]\n\
                   damage = \"intelligence 13 4d6, 16 5d6\"\n";

/// The built-in content with the fixture affixes, and Arcane bolt as [`RAY`] when `ray`.
fn content(ray: bool) -> Arc<Content> {
    // Every scroll reads (`decipher_tests.rs` has the check): these are about what a read does.
    let mut place =
        (scene("").without_decipher()).file("data/affixes/zz_spell_fixture.toml", AFFIXES);
    if ray {
        place = place.file("data/spells/arcane_bolt.toml", RAY);
    }
    place.content()
}

/// A level-18 wizard with `content`.
fn wizard(content: Arc<Content>) -> World {
    let mut w = showcase_caster(content, "wizard");
    level_to_spent(&mut w, 18);
    learn(&mut w, "arcane_bolt");
    // `levelup:auto` takes Frugal caster at 18 (it took Attuned before it went); these tests
    // read the plain costs.
    w.player_forgets("frugal_caster");
    w
}

/// Actor `id` puts on one `object` with the affix `affix` at `value`, unidentified (affixes work
/// all the same).
fn puts_on(w: &mut World, id: ActorId, object: &str, affix: &str, value: i32) {
    let stack = affixed(w.content(), object, &[(affix, value)]);
    wear(w, id, stack);
}

/// The player puts on a ring with the affix `id` at `value`, on the left hand first.
fn ring(w: &mut World, id: &str, value: i32) {
    puts_on(w, w.player_id(), "iron_ring", id, value);
}

/// The mana the player pays for each of the costs `base`.
fn costs<const N: usize>(w: &World, base: [i32; N]) -> [i32; N] {
    base.map(|b| w.state.player().mana_cost(w.content(), b))
}

#[test]
fn of_thrift_cuts_every_mana_cost_but_never_below_one() {
    let mut w = wizard(content(false));
    assert_eq!(costs(&w, [10, 1, 0]), [10, 1, 0]);
    ring(&mut w, "fixture_of_thrift", 20);
    assert_eq!(costs(&w, [10, 1, 0]), [8, 1, 0]);
    run(&mut w, "remove:left_ring");
    assert_eq!(costs(&w, [10]), [10], "taken off");
}

#[test]
fn a_spells_price_is_the_cut_one_shown_and_paid() {
    let mut w = wizard(content(false));
    let content = w.content().clone();
    let bolt = content.spell_of(spell_id("arcane_bolt")).expect("the bolt");
    let plain = w.state.player().spell_cost(&content, bolt);
    ring(&mut w, "fixture_of_thrift", 50);
    let cut = w.state.player().spell_cost(&content, bolt);
    assert!(cut < plain, "{cut} of {plain}");
    let shown = w.perception().own_spell_cost(spell_id("arcane_bolt"));
    assert_eq!(shown, Some(cut));
    w.player_mut().mana = 40;
    run(&mut w, "drain:10");
    assert_eq!(w.state.player().mana, 35, "the dev drain pays through it");
}

/// Frugal caster's 20 % and the rings' are summed before the one rounding, at most 50.
#[test]
fn of_thrift_joins_frugal_caster_before_the_rounding_and_never_past_half() {
    let mut w = wizard(content(false));
    take(&mut w, "frugal_caster");
    assert_eq!(costs(&w, [7]), [6], "7 × 0.8 = 5.6");
    ring(&mut w, "fixture_of_thrift", 10);
    assert_eq!(costs(&w, [7]), [5], "7 × 0.7 = 4.9");
    ring(&mut w, "fixture_of_thrift", 40);
    assert_eq!(costs(&w, [10, 7, 1]), [5, 4, 1]);
}

/// What the wizard in armour made of `pieces` (an object, its Mage-wrought ease) pays for it in
/// percent, and whether they cast in the armoured grip.
fn in_armour(w: &mut World, pieces: &[(&str, i32)]) -> (u32, bool) {
    let content = w.content().clone();
    let worn = pieces.iter().map(|&(object, ease)| match ease {
        0 => Stack::one(content.object_id(object).expect(object)),
        _ => affixed(&content, object, &[("fixture_mage_wrought", ease)]),
    });
    outfit(w, w.player_id(), worn);
    let me = w.state.player();
    let ray = content.spell(spell_id("ray_of_frost"));
    let armoured = (content.weapon_skills()).style_for(Grip::ArmouredSpell, &[]);
    let grip = me.spell_skills(&content, ray).style == armoured;
    (me.worn_spell_cost(&content), grip)
}

#[test]
fn mage_wrought_eases_its_own_piece_never_below_nothing() {
    let mut w = wizard(content(false));
    let mut cost = |pieces: &[_]| in_armour(&mut w, pieces).0;
    let (plate, helm) = (cost(&[("plate_armour", 0)]), cost(&[("great_helm", 0)]));
    assert!(plate > 15 && helm > 0, "{plate}, {helm}");
    assert_eq!(cost(&[("plate_armour", 15)]), plate - 15);
    assert_eq!(cost(&[("great_helm", 40)]), 0);
    let both = [("plate_armour", 0), ("great_helm", 40)];
    assert_eq!(cost(&both), plate, "the helm's ease never spills over");
}

/// The armoured grip reads the armour before any ease (the spell components design §5: "the
/// armour you stand in, not how well you wear it").
#[test]
fn a_fully_eased_armour_still_casts_in_the_armoured_grip() {
    let mut w = wizard(content(false));
    assert_eq!(in_armour(&mut w, &[]), (0, false));
    assert_eq!(in_armour(&mut w, &[("chain_mail", 40)]), (0, true));
}

/// A wizard of [`RAY`]'s content with Dexterity 16 and `intelligence`, a ring or two of `affixes`
/// (id, value) on.
fn magus(intelligence: u8, affixes: &[(&str, i32)]) -> World {
    let mut w = wizard(content(true));
    scores(
        &mut w,
        &[(Stat::Dexterity, 16), (Stat::Intelligence, intelligence)],
    );
    for &(id, value) in affixes {
        ring(&mut w, id, value);
    }
    w
}

#[test]
fn of_the_magus_adds_to_a_spells_to_hit() {
    let to_hit = |w: World| {
        let bolt = w.content.spell(spell_id("arcane_bolt"));
        w.state.player().spell_to_hit(&w.content, bolt)
    };
    let ringed = to_hit(magus(10, &[("fixture_of_the_magus", 2)]));
    assert_eq!(ringed, to_hit(magus(10, &[])) + 2);
}

#[test]
fn of_lingering_adds_to_a_spells_degrees() {
    let degrees = |w: World| {
        let evil_eye = w.content.spell(spell_id("evil_eye"));
        w.state.player().spell_degrees(&w.content, evil_eye)
    };
    let ringed = degrees(magus(10, &[("fixture_of_lingering", 2)]));
    assert_eq!(ringed, degrees(magus(10, &[])).map(|d| d + 2));
}

/// Potent's bonus is on the roll after the ladder's rung and beside Keen mind's bigger dice.
#[test]
fn potent_adds_to_the_roll_its_rung_and_dice_leave() {
    let roll = |w: &World| {
        let bolt = w.content.spell(spell_id("arcane_bolt"));
        let roll = w.state.player().spell_roll(&w.content, bolt, CastBy::Own);
        roll.expect("a roll").to_string()
    };
    for (intelligence, dice) in [(10, "3d6+2"), (16, "5d6+2")] {
        assert_eq!(roll(&magus(intelligence, &[("fixture_potent", 2)])), dice);
    }
    let mut w = magus(16, &[("fixture_potent", 2)]);
    w.player_takes("keen_mind", Some("evocation"));
    assert_eq!(roll(&w), "5d7+2");
}

#[test]
fn of_farcasting_adds_to_the_range_never_to_the_radius() {
    let reach = |value: i32, id: &str| {
        let mut w = wizard(content(false));
        if value > 0 {
            ring(&mut w, "fixture_of_farcasting", value);
        }
        let reach = (w.state.player()).spell_reach(w.content(), w.content().spell(spell_id(id)));
        (reach.range, reach.radius)
    };
    for id in ["arcane_bolt", "blight"] {
        let (range, radius) = reach(0, id);
        assert!(range.is_some(), "{id}");
        // Past the ladder's last rung too: only the engine's reach holds it.
        for more in [1, 5] {
            let farther = (range.map(|r| r + more), radius);
            assert_eq!(reach(more as i32, id), farther, "{id}");
        }
    }
}

#[test]
fn baleful_widens_an_own_spells_threat_down_to_the_floor() {
    let mut w = wizard(content(true));
    let content = w.content().clone();
    let bolt = content.spell(spell_id("arcane_bolt"));
    let threat = |w: &World| w.state.player().spell_threat(&content, bolt);
    assert_eq!(threat(&w), DEFAULT_THREAT);
    ring(&mut w, "fixture_baleful", 2);
    assert_eq!(threat(&w), DEFAULT_THREAT - 2);
    ring(&mut w, "fixture_baleful", 60);
    assert_eq!(threat(&w), *THREATS.start());
}

/// The ray cast at a kobold next to a level-18 wizard, with Baleful 2 on a ring when `baleful`,
/// its attack roll (`cast/strike/player/<kobold>`) rigged to the lowest natural Baleful's wider
/// threat reaches, confirmed by a sure hit: its blows on the kobold.
fn cast_on_balefuls_edge(baleful: bool) -> Vec<Strike> {
    let mut w = wizard(content(true));
    let content = w.content().clone();
    let bolt = content.spell(spell_id("arcane_bolt"));
    let mut wider = w.clone();
    ring(&mut wider, "fixture_baleful", 2);
    let threat = i32::from(wider.state.player().spell_threat(&content, bolt));
    assert!(threat < i32::from(DEFAULT_THREAT), "wider: {threat}");
    if baleful {
        w = wider;
    }
    let target = kobold_at(&mut w, (1, 0), 10_000);
    let label = format!("cast/strike/player/{}", w.state.actors.key(target));
    crate::test_support::rig(&mut w, &label, |r| {
        use crate::combat::{SURE_HIT, roll_natural};
        roll_natural(r) == threat && roll_natural(r) >= SURE_HIT
    });
    cast_at(&mut w, (3, 0), (target, (1, 0))).0
}

#[test]
fn balefuls_wider_threat_makes_an_own_cast_critical() {
    assert_eq!(
        cast_on_balefuls_edge(true),
        [Strike::Hit { critical: true }]
    );
}

#[test]
fn without_baleful_that_cast_is_no_critical() {
    assert_eq!(
        cast_on_balefuls_edge(false),
        [Strike::Hit { critical: false }]
    );
}

/// Zaps wand stack `wand` at the kobold `target` until it is empty, then reads scroll stack
/// `scroll` at it 40 times, the player's and the kobold's hit points put back each time; every
/// blow on it.
fn zap_and_read(w: &mut World, (scroll, wand): (usize, usize), target: ActorId) -> Vec<Strike> {
    let at = w.state.actors[&target].pos;
    run(w, &format!("equip:missile_weapon:{wand}"));
    let charges = w.state.player().inventory[wand].charges_left(w.content());
    let zaps = usize::from(charges.expect("a wand"));
    let actions = (0..zaps + 40).map(|i| {
        if i < zaps {
            format!("fire:{},{}", at.x, at.y)
        } else {
            format!("read:{scroll}:{},{}", at.x, at.y)
        }
    });
    let mut strikes = Vec::new();
    for text in actions {
        let action = &crate::action::parse_actions(&text).expect("parses")[0];
        w.state.actors.get_mut(&target).expect("kobold").hp = 10_000;
        let max = w.state.player().max_hp();
        w.player_mut().hp = max;
        let out = w.apply(action);
        assert!(out.took_turn, "{text}");
        strikes.extend(out.events.iter().filter_map(|e| match e {
            crate::action::Event::Attacked {
                target: t,
                strike: Some(strike),
                ..
            } if *t == target => Some(*strike),
            _ => None,
        }));
    }
    strikes
}

#[test]
fn a_scroll_and_a_wand_keep_their_own_aim_and_threat() {
    let mut plain = wizard(content(false));
    let target = kobold_at(&mut plain, (1, 0), 10_000);
    let content = plain.content().clone();
    let scroll = content
        .object_id("scroll_of_scorching_ray")
        .expect("scroll");
    let wand = content.object_id("wand_of_scorching_ray").expect("wand");
    let me = plain.player_mut();
    me.edit(&content)
        .inventory
        .push(Stack::new(scroll, 40), &content);
    me.edit(&content)
        .inventory
        .push(Stack::new(wand, 1), &content);
    let at = (me.inventory.len() - 2, me.inventory.len() - 1);
    let mut worn = World::from_state(content.clone(), plain.state().clone()).expect("restores");
    ring(&mut worn, "fixture_baleful", 30);
    ring(&mut worn, "fixture_of_the_magus", 10);
    let without = zap_and_read(&mut plain, at, target);
    let with = zap_and_read(&mut worn, at, target);
    assert!(without.len() >= 41, "{without:?}");
    assert_eq!(with, without, "the reader's rings change nothing");
}

#[test]
fn a_creature_wearing_them_reads_them_too() {
    let mut w = wizard(content(true));
    let content = w.content().clone();
    let kobold = kobold_at(&mut w, (2, 0), 10);
    let bolt = content.spell(spell_id("arcane_bolt"));
    let before = {
        let k = &w.state.actors[&kobold];
        (k.mana_cost(&content, 10), k.spell_to_hit(&content, bolt))
    };
    puts_on(&mut w, kobold, "iron_ring", "fixture_of_thrift", 30);
    puts_on(&mut w, kobold, "iron_ring", "fixture_of_the_magus", 2);
    puts_on(&mut w, kobold, "jade_amulet", "fixture_baleful", 1);
    let k = &w.state.actors[&kobold];
    assert_eq!(before.0, 10);
    assert_eq!(k.mana_cost(&content, 10), 7);
    assert_eq!(k.spell_to_hit(&content, bolt), before.1 + 2);
    assert_eq!(k.spell_threat(&content, bolt), DEFAULT_THREAT - 1);
}
