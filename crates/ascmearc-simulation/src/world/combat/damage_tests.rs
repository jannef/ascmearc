//! Damage types in the world: a blow does the kind that is better
//! against its target and is said with its verb, Protection stands by kind and never against an
//! element, resistances add up across what a creature is and wears, added damage rides along
//! unsoaked, only cuts and stabs bleed, poison damage poisons and its resistance works on that, the
//! plunge is cold, spells and traps are typed, and fights with resistances replay.

use crate::action::Event;
use crate::combat::{Blow, Strike};
use crate::content::{ContentFiles, DamageTypeId};
use crate::damage::{Damage, Protection, ResistanceWord};
use crate::magic::{Affix, Rarity};
use crate::object::Stack;
use crate::test_support::{
    CONTENT, Rolled, at_the_edge, enchanted, outfit, replays_and_saves, rig, rig_all, rig_blow,
    run, said, scene, severity,
};
use crate::world::*;

/// A lit room beside the built-in content: the player (`@`) between a salamander (`s`, immune
/// to fire and poison, with a fiery lick) and a frostling (`f`, half resistant to cold, poison,
/// and slashing, and weak to fire), both hostile and too tough to die in a test.
const MAP: &str = "\
##########
#.@s.f...#
#........#
##########
";

const CREATURES: &str = r##"
[[creature]]
id = "salamander"
level = 1
xp = 1
name = "salamander"
glyph = "s"
fg = "#ff8040"
faction = "vermin"
vision = "normal"
sight = 6
ears = -4
weight = 9000
base_hp = 200
stats = { strength = 1 }
immune = ["fire", "poison"]
attack = { damage = "1d2", damage_type = "fire", name = "lick", verb = "scorches" }

[[creature]]
id = "frostling"
level = 1
xp = 1
name = "frostling"
glyph = "f"
fg = "#a0d0ff"
faction = "vermin"
vision = "normal"
sight = 6
ears = -4
weight = 9000
base_hp = 200
stats = { strength = 1 }
resist = { cold = 50, poison = 50, slashing = 50, fire = -50 }
attack = { damage = "1d2", damage_type = "cold", name = "touch", verb = "chills" }
"##;

fn world() -> World {
    world_of(CREATURES)
}

fn world_of(creatures: &str) -> World {
    // Every scroll reads (`decipher_tests.rs` has the check): these are about what a read does.
    let kinds = scene(MAP.trim_end()).without_decipher();
    let kinds = kinds.file("data/creatures/salamander.toml", creatures);
    let kinds = (kinds.legend('s', "creature = \"salamander\""))
        .legend('f', "creature = \"frostling\"")
        .start("hp = 60\ncarry = [\"scroll_of_fireball\", \"long_sword\", \"club\"]");
    kinds.world()
}

fn kind(id: &str) -> DamageTypeId {
    CONTENT.damage_type_id(id).expect(id)
}

fn actor_of(w: &World, id: &str) -> ActorId {
    let creature = w.content().creature_id(id).expect(id);
    (w.state().actors.values())
        .find(|a| a.creature == creature)
        .map(|a| a.id)
        .expect("on the level")
}

/// The player wears `items` alone.
fn wear<const N: usize>(w: &mut World, items: [Stack; N]) {
    let player = w.state.player;
    outfit(w, player, items);
}

fn one(id: &str) -> Stack {
    Stack::one(CONTENT.object_id(id).expect(id))
}

/// `id` with one affix of `affix` at `tier` rolling `value`, identified or not.
fn magic(id: &str, affix: &str, tier: u8, value: i32, identified: bool) -> Stack {
    let affix = Affix {
        id: affix.into(),
        tier,
        value,
    };
    let mut stack = enchanted(&CONTENT, id, (Rarity::Magic, 8), vec![affix]);
    let def = CONTENT.object(stack.object);
    (stack.magic().expect("magic").check(def, &CONTENT)).expect("a valid item");
    if identified {
        stack.identify();
    }
    stack
}

#[test]
fn the_built_in_content_types_every_source_of_damage() {
    let c = crate::test_support::builtin();
    for o in c.object_defs() {
        if let Some(attack) = &o.attack {
            assert!(!attack.kinds.is_empty(), "{} names no damage type", o.id);
        }
        if let Some(bash) = &o.bash {
            assert_eq!(bash.kinds.main(), c.unarmed_damage(), "{}", o.id);
        }
        if let Some(scroll) = o.read.as_ref().and_then(|r| r.scroll()) {
            let spell = c.spell(scroll.spell);
            if spell.kind == crate::content::SpellPurpose::Damage {
                assert!(spell.damage_type.is_some(), "{} casts untyped damage", o.id);
            }
        }
    }
    for creature in c.creature_defs() {
        if let Some(attack) = &creature.attack {
            assert!(
                !attack.attack.kinds.is_empty(),
                "{} bites untyped",
                creature.id
            );
        }
    }
    for trap in c.trap_defs() {
        if trap.effect.damage().is_some() {
            assert!(
                trap.effect.damage_kind().is_some(),
                "{} is untyped",
                trap.id
            );
        }
    }
    for terrain in c.terrain_defs() {
        if let Some(freeze) = &terrain.freeze {
            assert_eq!(freeze.kind, c.damage_type_id("cold"), "{}", terrain.id);
        }
    }
}

/// The player's blow at `target`, rigged to hit (they have noticed the player: no surprise,
/// `notice.rs`): the kind it did and the first line said of it.
fn hit(w: &mut World, target: ActorId) -> (Option<DamageTypeId>, String) {
    crate::test_support::noticed(w);
    let player = w.state.player;
    rig_blow(w, (player, target), Rolled::Hit);
    let mut events = Vec::new();
    w.state.messages = Default::default();
    w.attack(w.state.player, target, &mut events);
    let done = events.iter().find_map(|e| match e {
        Event::Attacked {
            strike: Some(strike),
            damage,
            ..
        } if strike.is_hit() => Some(*damage),
        _ => None,
    });
    let text = said(w).first().cloned().unwrap_or_default();
    (done.expect("a hit"), text)
}

#[test]
fn a_sword_stabs_a_foe_that_resists_slashing() {
    let mut w = world();
    let frostling = actor_of(&w, "frostling");
    wear(&mut w, [one("long_sword")]);
    let (done, text) = hit(&mut w, frostling);
    assert_eq!(done, Some(kind("piercing")));
    assert!(text.starts_with("You stab the frostling"), "{text}");
}

#[test]
fn a_sword_slashes_a_foe_that_resists_neither_kind() {
    // The salamander resists neither: the sword's first kind, slashing.
    let mut w = world();
    let salamander = actor_of(&w, "salamander");
    wear(&mut w, [one("long_sword")]);
    let (done, text) = hit(&mut w, salamander);
    assert_eq!(done, Some(kind("slashing")));
    assert!(text.starts_with("You slash the salamander"), "{text}");
}

#[test]
fn an_axe_says_its_own_verb() {
    let mut w = world();
    let salamander = actor_of(&w, "salamander");
    wear(&mut w, [one("battle_axe")]);
    let (_, text) = hit(&mut w, salamander);
    assert!(text.starts_with("You cleave the"), "{text}");
}

#[test]
fn bare_hands_hit_with_the_unarmed_kind() {
    let mut w = world();
    let salamander = actor_of(&w, "salamander");
    wear(&mut w, []);
    let (done, text) = hit(&mut w, salamander);
    assert_eq!(done, CONTENT.unarmed_damage());
    assert!(text.starts_with("You hit the salamander"), "{text}");
}

#[test]
fn protection_stands_by_kind_and_never_against_an_element() {
    let [slashing, piercing, fire] = ["slashing", "piercing", "fire"].map(kind);
    let adjusted = [(slashing, 1), (slashing, 1), (piercing, -1), (fire, 5)];
    let pv = Protection::new(&CONTENT, 4, adjusted);
    assert_eq!(pv.base, 4);
    for (done, against) in [
        (Some(slashing), 6),
        (Some(piercing), 3),
        (Some(kind("bludgeoning")), 4),
        (Some(fire), 0),
        (None, 4),
    ] {
        assert_eq!(pv.against(done), against, "{done:?}");
    }
}

#[test]
fn the_salamanders_fiery_lick_is_never_soaked() {
    // The mail turns nothing of it: a hit burns.
    let mut w = world();
    let player = w.state.player;
    wear(&mut w, [one("chain_mail"), one("iron_helm")]);
    let salamander = actor_of(&w, "salamander");
    rig_blow(&mut w, (salamander, player), Rolled::Hit);
    let blow = w.attack(salamander, player, &mut Vec::new());
    assert_eq!(
        blow.map(|b| b.strike),
        Some(Strike::Hit { critical: false })
    );
}

#[test]
fn resistances_add_up_across_what_one_wears_known_or_not() {
    let mut w = world();
    let (player, cold) = (w.state.player, kind("cold"));
    let mut resists = |items: Vec<Stack>| {
        outfit(&mut w, player, items);
        w.resistances_of(player).get(Some(cold))
    };
    let amulet = magic("gold_amulet", "of_warmth", 4, 30, false);
    let (cloak, coat) = (one("fur_cloak"), one("padded_coat"));
    let own = [&cloak, &coat].map(|piece| resists(vec![piece.clone()]));
    assert!(own[0] > 0 && own[1] > 0, "{own:?}");
    let sum = own[0] + own[1] + 30;
    assert_eq!(resists(vec![cloak, coat, amulet]), sum);
    let harm = Damage::new(100, Some(cold));
    assert_eq!(w.resistances_of(player).meets(harm).harm, 100 - sum);
}

/// Every way harm reaches a creature takes its share by the whole total, above 100 and below
/// −100 too. A resistance draws nothing, so each way does the same harm before it.
#[test]
fn every_way_of_harm_counts_the_whole_resistance() {
    let blow = |w: &mut World, id: ActorId| {
        let from = actor_of(w, "salamander");
        rig_blow(w, (from, id), Rolled::Hit);
        w.attack(from, id, &mut Vec::new());
    };
    // No fireball: it may leave one burning, which ticks besides.
    let spell = |w: &mut World, id: ActorId| {
        let by = crate::world::magic::spell::Caster::Actor(w.state.player);
        let at = w.state.actors[&id].pos;
        w.spell_hurts(
            by,
            id,
            (at, false),
            Damage::new(11, Some(kind("fire"))),
            &mut Vec::new(),
        );
    };
    let fire = |w: &mut World, id: ActorId| {
        let at = w.state.actors[&id].pos;
        crate::test_support::lay_terrain(w, at, "dry_grass");
        w.ignite(Some(kind("fire")), &[at]);
        w.fire_turn_start(id, &mut Vec::new());
    };
    type Way<'a> = &'a dyn Fn(&mut World, ActorId);
    let ways: [(&str, Way); 3] = [
        ("a blow", &blow),
        ("a spell", &spell),
        ("burning ground", &fire),
    ];
    for (name, harm) in ways {
        let taken = |percent: i32| {
            let resist = format!("resist = {{ fire = {percent} }}");
            let was = "resist = { cold = 50, poison = 50, slashing = 50, fire = -50 }";
            let mut w = world_of(&CREATURES.replace(was, &resist));
            let id = actor_of(&w, "frostling");
            let hp = w.state.actors[&id].hp;
            harm(&mut w, id);
            hp - w.state.actors[&id].hp
        };
        let plain = taken(0);
        assert!(plain > 0, "{name}");
        assert_eq!(taken(-50), plain + (plain + 1) / 2, "{name} at −50 %");
        assert_eq!(taken(-200), 3 * plain, "{name} at −200 %");
        assert_eq!((taken(100), taken(140)), (0, 0), "{name} at 100 % and over");
    }
}

#[test]
fn a_creature_resists_by_its_type() {
    let w = world();
    let (salamander, frostling) = (actor_of(&w, "salamander"), actor_of(&w, "frostling"));
    let taken = |id, by| {
        w.resistances_of(id)
            .meets(Damage::new(10, Some(kind(by))))
            .harm
    };
    assert_eq!(taken(salamander, "fire"), 0);
    assert_eq!(
        (taken(frostling, "fire"), taken(frostling, "cold")),
        (15, 5)
    );
}

#[test]
fn the_player_is_told_their_resistances_in_words() {
    let mut w = world();
    wear(&mut w, [magic("gold_amulet", "of_warmth", 4, 30, false)]);
    w.perceive(&mut Vec::new());
    let shown = w.perception().own_resistances().to_vec();
    assert_eq!(shown, [(kind("cold"), ResistanceWord::Resistant)]);
    let rows = crate::dump::layer_rows(&w, crate::dump::Layer::Stats);
    assert!(rows.contains(&"Resistant to cold".to_string()), "{rows:?}");
    assert!(!rows.iter().any(|r| r.contains('%')), "{rows:?}");
    let json = crate::dump::json(&w, &[], false);
    assert_eq!(json["resistances"]["cold"], "resistant");
}

#[test]
fn a_flaming_arrows_shot_carries_the_arrows_own_fire() {
    let mut w = world();
    wear(&mut w, [one("short_bow"), one("flaming_arrow")]);
    let shot = w.state.player().ranged(w.content()).expect("a shot");
    assert_eq!(shot.kinds.main(), Some(kind("piercing")));
    let riders: Vec<_> = shot.riders.iter().map(|r| r.kind).collect();
    assert_eq!(riders, [kind("fire")]);
}

#[test]
fn a_flaming_dagger_still_stabs_a_foe_immune_to_its_fire() {
    // The fire does nothing to the salamander; the point is not resisted with it.
    let mut w = world();
    let salamander = actor_of(&w, "salamander");
    wear(&mut w, [magic("dagger", "flaming", 4, 4, false)]);
    let player = w.state.player;
    rig_blow(&mut w, (player, salamander), Rolled::Hit);
    let mut events = Vec::new();
    w.attack(w.state.player, salamander, &mut events);
    let strike = events.iter().find_map(|e| match e {
        Event::Attacked { strike, .. } => *strike,
        _ => None,
    });
    assert_eq!(strike, Some(Strike::Hit { critical: false }));
}

/// Every shipped elemental prefix (Flaming, Freezing, ...) at its top tier rides a dagger's blow
/// as one die of its own kind, after the point; no rider is ever soaked (`crate::combat`).
#[test]
fn every_elemental_prefix_rides_a_blow_as_its_die() {
    let mut w = world();
    let elemental: Vec<_> = (CONTENT.affixes().all().iter())
        .filter(|a| a.effect == crate::content::Effect::Elemental)
        .collect();
    assert!(!elemental.is_empty(), "elemental prefixes ship");
    for a in elemental {
        let (tier, top) = (a.tiers.len() as u8, a.tiers.last().expect("tiers"));
        wear(&mut w, [magic("dagger", &a.id, tier, top.max, false)]);
        let blow = w.state.player().melee(w.content());
        assert_eq!(blow.kinds.main(), Some(kind("piercing")));
        let dice = crate::dice::Dice::of(u32::from(top.dice), top.max as u32);
        let element = a.damage_type.expect("an elemental affix names its kind");
        let riders: Vec<_> = blow.riders.iter().map(|r| (r.kind, r.dice)).collect();
        assert_eq!(riders, [(element, dice)], "{}", a.id);
    }
}

#[test]
fn only_cuts_and_stabs_bleed() {
    let mut w = world();
    let salamander = actor_of(&w, "salamander");
    let bleeding = CONTENT.status_id("bleeding").expect("bleeding");
    let big = |kind| Blow {
        strike: Strike::Hit { critical: true },
        damage: 100,
        kind,
        ..Blow::missed(None)
    };
    let mut events = Vec::new();
    w.wounded(
        salamander,
        &big(Some(kind("bludgeoning"))),
        None,
        &mut events,
    );
    assert!(w.state.actors[&salamander].effects.is_empty(), "a club");
    w.wounded(salamander, &big(Some(kind("fire"))), None, &mut events);
    assert!(w.state.actors[&salamander].effects.is_empty(), "a fireball");
    w.wounded(salamander, &big(Some(kind("piercing"))), None, &mut events);
    assert!(w.state.actors[&salamander].effects.get(bleeding).is_some());
    let frostling = actor_of(&w, "frostling");
    w.wounded(frostling, &big(None), None, &mut events);
    assert!(
        w.state.actors[&frostling].effects.get(bleeding).is_some(),
        "an untyped blow wounds as before"
    );
}

/// The world with a frostling of a thousand hit points that resists `percent` of poison.
fn poisonable(percent: i32) -> (World, ActorId) {
    let was = "resist = { cold = 50, poison = 50, slashing = 50, fire = -50 }";
    let mut w = world_of(&CREATURES.replace(was, &format!("resist = {{ poison = {percent} }}")));
    let id = actor_of(&w, "frostling");
    w.state.actors.get_mut(&id).expect("there").hp = 1000;
    (w, id)
}

/// Its degrees of Poisoned.
fn poisoned(w: &World, id: ActorId) -> u16 {
    severity(w, id, "poisoned").unwrap_or(0)
}

#[test]
fn every_hit_that_does_poison_damage_gives_a_degree_of_poisoned() {
    let blow = |w: &mut World, id: ActorId| {
        wear(w, [magic("dagger", "venomous", 4, 4, false)]);
        let player = w.state.player;
        rig_blow(w, (player, id), Rolled::Hit);
        w.attack(player, id, &mut Vec::new());
    };
    let from = |w: &World, id: ActorId| (w.state.actors[&id].pos, false);
    let venom = || Damage::new(4, Some(kind("poison")));
    let spell = |w: &mut World, id: ActorId| {
        let by = crate::world::magic::spell::Caster::Actor(w.state.player);
        w.spell_hurts(by, id, from(w, id), venom(), &mut Vec::new());
    };
    let trap = |w: &mut World, id: ActorId| {
        let trap = crate::content::TrapId(0);
        w.trap_hurts(trap, id, from(w, id), venom(), &mut Vec::new());
    };
    let place = |w: &mut World, id: ActorId| w.place_hurts(id, venom(), &mut Vec::new());
    type Way<'a> = &'a dyn Fn(&mut World, ActorId);
    let ways: [(&str, Way); 4] = [
        ("a blow", &blow),
        ("a spell", &spell),
        ("a trap", &trap),
        ("a place", &place),
    ];
    for (name, harm) in ways {
        let (mut w, id) = poisonable(0);
        harm(&mut w, id);
        assert_eq!(poisoned(&w, id), 1, "{name}");
        harm(&mut w, id);
        assert_eq!(poisoned(&w, id), 2, "{name}, again");
        // None where the poison took no hit point: resisted, or a shield's to take.
        let (mut w, id) = poisonable(100);
        harm(&mut w, id);
        assert_eq!(poisoned(&w, id), 0, "{name}, immune");
        let (mut w, id) = poisonable(0);
        let later = w.state.time + crate::time::Duration::seconds(60);
        w.grant_shield(id, 1000, later);
        harm(&mut w, id);
        assert_eq!(poisoned(&w, id), 0, "{name}, shielded");
    }
}

#[test]
fn a_resistance_keeps_degrees_of_poison_from_taking() {
    let status = CONTENT.status_id("poisoned").expect("poisoned");
    let dosed = |w: &mut World, id| {
        w.afflict(id, status, 1, None, &mut Vec::new());
        poisoned(w, id)
    };
    for (percent, chance, degrees) in [(50, 50, (1, 0)), (75, 25, (1, 0)), (-50, 50, (2, 1))] {
        let (w, id) = poisonable(percent);
        let label = format!("status/dose/{}/poisoned", w.state.actors.key(id));
        at_the_edge(&w, &label, chance, |w| dosed(w, id), degrees);
    }
    let (mut w, id) = poisonable(100);
    assert_eq!(dosed(&mut w, id), 0, "immune");
}

/// Doses of poison on one of a resistance: the hit points they cost, the share of one more left
/// as they wear off, in three-thousandths (a tick is 30 s at 100 %), decided by one draw, and the
/// seconds they last.
#[test]
fn a_resistance_lessens_poison_and_sheds_it_sooner() {
    let status = CONTENT.status_id("poisoned").expect("poisoned");
    for (percent, degrees, cost, share, lasts) in [
        (0, 1, 1, 0_u32, 30),
        (1, 1, 0, 2871, 29),
        (50, 1, 0, 1000, 20),
        (-50, 1, 2, 750, 45),
        (0, 4, 10, 0, 120),
        (50, 4, 3, 1000, 80),
        (-50, 4, 22, 1500, 180),
    ] {
        let (mut w, id) = poisonable(percent);
        let mut frostling = w.edit_actor(id).expect("there");
        frostling.hp_base = 1000;
        (frostling.effects).add(status, CONTENT.status(status), degrees, None);
        drop(frostling);
        w.state.actors.get_mut(&id).expect("there").hp = 1000;
        let label = format!("status/last/{}/poisoned", w.state.actors.key(id));
        // The draw one under the share costs a hit point more, the draw on it none.
        let edge = [
            share.checked_sub(1).map(|d| (d, cost + 1)),
            Some((share, cost)),
        ];
        for (draw, cost) in edge.into_iter().flatten() {
            let mut w = w.clone();
            rig_all(&mut w, [&label], |[mut r]| r.below(3000) == draw);
            let start = w.state.time;
            w.pass_time([id].into_iter(), start, lasts - 1, &mut Vec::new());
            assert!(poisoned(&w, id) > 0, "{percent} %, {degrees}");
            let start = start + crate::time::Duration::seconds(lasts - 1);
            w.pass_time([id].into_iter(), start, 1, &mut Vec::new());
            assert_eq!(poisoned(&w, id), 0, "{percent} %, {degrees}");
            let lost = 1000 - w.state.actors[&id].hp;
            assert_eq!(lost, cost, "{percent} %, {degrees}: a draw of {draw}");
        }
    }
}

#[test]
fn one_come_to_be_immune_is_rid_of_its_poison() {
    let status = CONTENT.status_id("poisoned").expect("poisoned");
    let (mut w, id) = poisonable(100);
    let def = CONTENT.status(status);
    (w.edit_actor(id).expect("there").effects).add(status, def, 4, None);
    assert_eq!(poisoned(&w, id), 4);
    let start = w.state.time;
    w.pass_time([id].into_iter(), start, 1, &mut Vec::new());
    assert_eq!(poisoned(&w, id), 0);
}

#[test]
fn a_spell_is_typed_and_says_when_it_does_no_harm() {
    let mut w = world();
    let salamander = actor_of(&w, "salamander");
    let frostling = actor_of(&w, "frostling");
    let hp = |w: &World, id| w.state.actors[&id].hp;
    let (s0, f0) = (hp(&w, salamander), hp(&w, frostling));
    // The scroll of fireball read at the salamander: it bursts on it, in the player's face.
    let out = w.apply(&"read:a:3,1".parse().expect("read"));
    assert!(out.took_turn);
    let texts = said(&w);
    assert!(
        texts
            .iter()
            .any(|t| t == "The fireball does the salamander no harm."),
        "{texts:?}"
    );
    assert_eq!(hp(&w, salamander), s0, "immune");
    assert!(hp(&w, frostling) < f0, "weak to fire, at the edge");
    let resisted = out.events.iter().any(|e| {
        matches!(
            e,
            Event::Attacked {
                target,
                strike: Some(Strike::Resisted),
                damage,
                ..
            } if *target == salamander && *damage == Some(kind("fire"))
        )
    });
    assert!(resisted, "{:?}", out.events);
    // A burst that the target resists in full bleeds nothing and wounds nothing.
    assert!(w.state.actors[&salamander].effects.is_empty());
}

#[test]
fn the_plunge_through_the_ice_is_cold_and_resisted_as_such() {
    let ice = scene("#####\n#@t.#\n#####").level("temperature = -5");
    let ice = ice.legend('t', "terrain = \"water\", ice = 20").world();
    let lost = |warm: bool| {
        let mut w = ice.clone();
        if warm {
            wear(&mut w, [magic("gold_amulet", "of_warmth", 4, 30, false)]);
        }
        let player = w.state.player;
        let hp = w.state.player().hp;
        rig(&mut w, "ice/plunge/player", |rng| plunge().roll(rng) == 3);
        run(&mut w, "move:E");
        (
            hp - w.state.player().hp,
            w.resistances_of(player).get(Some(kind("cold"))),
        )
    };
    let ((bare, none), (warm, percent)) = (lost(false), lost(true));
    assert_eq!((none, percent), (0, 30));
    assert!(warm < bare, "{warm} of {bare}");
    assert_eq!(warm, crate::damage::resist(bare, percent));
}

/// What a fall through the ice of water does.
fn plunge() -> crate::dice::Dice {
    let water = CONTENT.terrain_id("water").expect("water");
    CONTENT.terrain(water).freeze.expect("it freezes").plunge
}

/// The frostling's touch on the player, rigged to hit: the world and what it made.
fn chilled() -> (World, Vec<Event>) {
    let mut w = world();
    let frostling = actor_of(&w, "frostling");
    let player = w.state.player;
    rig_blow(&mut w, (frostling, player), Rolled::Hit);
    let mut events = Vec::new();
    w.attack(frostling, player, &mut events);
    (w, events)
}

#[test]
fn a_creatures_natural_attack_does_its_own_kind() {
    let (_, events) = chilled();
    match events.first() {
        Some(Event::Attacked {
            strike: Some(Strike::Hit { .. }),
            damage,
            ..
        }) => assert_eq!(*damage, CONTENT.damage_type_id("cold")),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_creatures_natural_attack_is_said_with_its_own_verb() {
    let (w, mut events) = chilled();
    let (reports, _) = w.perceive_events(&mut events);
    let texts: Vec<String> = (reports.iter())
        .map(|(m, _)| crate::test_support::english_of(w.content(), m))
        .collect();
    assert!(
        texts
            .iter()
            .any(|t| t.starts_with("The frostling chills you")),
        "{texts:?}"
    );
    assert!(
        texts
            .iter()
            .all(|t| t.starts_with("The frostling chills you")),
        "{texts:?}"
    );
}

#[test]
fn descriptions_say_kinds_added_damage_and_resistances() {
    let text = |s: &Stack| -> Vec<String> {
        (crate::magic::describe::lines(s, &CONTENT).into_iter())
            .map(|l| l.english(&CONTENT))
            .collect()
    };
    let mail = text(&one("chain_mail"));
    assert!(
        mail.contains(&"Protection 3 (+1 against slashing, \u{2212}1 against piercing)".into()),
        "{mail:?}"
    );
    let cloak = text(&one("fur_cloak"));
    assert!(cloak.contains(&"Resists cold 20%".into()), "{cloak:?}");
    let arrow = text(&one("flaming_arrow"));
    assert!(arrow.contains(&"Adds 1d4 fire damage".into()), "{arrow:?}");
    let sword = text(&one("long_sword"));
    assert!(
        sword.contains(&"Slashing or piercing damage".into()),
        "{sword:?}"
    );
    let mace = text(&one("mace"));
    assert!(mace.contains(&"Bludgeoning damage".into()), "{mace:?}");
    // Affixes, once identified.
    let flaming = text(&magic("dagger", "flaming", 4, 4, true));
    assert!(
        flaming.contains(&"Flaming IV: adds 1d4 fire damage".into()),
        "{flaming:?}"
    );
    let warm = text(&magic("gold_amulet", "of_warmth", 3, 20, true));
    assert!(
        warm.contains(&"Warmth III: +20% cold resistance".into()),
        "{warm:?}"
    );
    let hidden = text(&magic("gold_amulet", "of_warmth", 3, 20, false));
    assert!(!hidden.iter().any(|l| l.contains("cold")), "{hidden:?}");
}

#[test]
fn bad_typed_data_is_refused() {
    let bad = |path: &str, text: &str| scene("").file(path, text).refusal();
    let object = |fields: &str| {
        bad(
            "data/objects/zz_test.toml",
            &format!(
                "[[object]]\nid = \"zz_test\"\nname = \"test\"\nglyph = \"x\"\nfg = \"#ffffff\"\n\
                 class = \"melee_weapons\"\nmaterials = [\"iron\"]\nweight = 100\nvalue = 1\n\
                 {fields}\n"
            ),
        )
    };
    for (fields, why) in [
        ("damage_type = \"fire\"", "`damage_type` is for weapons"),
        (
            "slot = \"main_hand\"\ndamage = \"1d4\"\ncategory = \"daggers\"\ndamage_type = \"sonic\"",
            "unknown damage type `sonic`",
        ),
        (
            "slot = \"main_hand\"\ndamage = \"1d4\"\ncategory = \"daggers\"\n\
             damage_type = [\"slashing\", \"piercing\", \"bludgeoning\"]",
            "at most 2",
        ),
        (
            "added = { damage_type = \"fire\", damage = \"1d4\" }",
            "`added` is for weapons",
        ),
        (
            "resist = { fire = 20 }",
            "`resist` is for things worn or held",
        ),
        (
            "slot = \"body\"\nprotection = 2\nprotects = { fire = 1 }",
            "no physical damage type",
        ),
        (
            "slot = \"body\"\nprotects = { slashing = 1 }",
            "`protects` is for armour",
        ),
        ("verb = \"cleaves\"", "`verb` is for weapons"),
    ] {
        let err = object(fields);
        assert!(err.contains(why), "{fields}: {err}");
    }
    let err = bad(
        "data/affixes/zz_burning.toml",
        "[[prefix]]\nid = \"zz_burning\"\nname = \"Burning\"\neffect = \"elemental\"\ncategory = \"elemental\"\n\
         bases = [\"weapon\"]\ntiers = [{ level = 1, min = 2, max = 3 }]\n",
    );
    assert!(err.contains("names its `damage_type`"), "{err}");
    let err = bad(
        "data/affixes/zz_sharp.toml",
        "[[prefix]]\nid = \"zz_sharp\"\nname = \"Sharper\"\neffect = \"damage\"\ncategory = \"damage\"\n\
         damage_type = \"fire\"\nbases = [\"weapon\"]\ntiers = [{ level = 1, min = 1, max = 2 }]\n",
    );
    assert!(err.contains("`damage_type` is for affixes"), "{err}");
    let mut files = ContentFiles::builtin();
    files.flatten_table("status");
    files.edit_table("status", |t| {
        t.replace("from = [\"slashing\", \"piercing\"]", "from = [\"sonic\"]")
    });
    let err = Content::load(&files).expect_err("refused").to_string();
    assert!(err.contains("unknown damage type `sonic`"), "{err}");
}

#[test]
fn fights_with_resistances_replay_exactly() {
    replays_and_saves(world(), "equip:main_hand:b move:E*10 wait*4");
}
