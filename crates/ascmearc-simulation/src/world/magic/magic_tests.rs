//! Magic items in play: every effect applies through the rules while the item is worn or wielded,
//! identified or not; identifying reveals the affixes and nothing else leaks them; creatures drop
//! loot and generated levels hold it. That they are saved and replayed is
//! `world/items/curse_tests.rs`'s row.

use crate::action::{AttackKind, Positions};
use crate::burden::{Burden, with_carry};
use crate::combat::{self, Category, Profile};
use crate::noise::Act;
use crate::stats::Stat;
use crate::test_support::{
    UNEXPLODED, act, affixed, afflict, builtin, gives_stack, pack_names, rig_trial, run, said,
    scene, wear,
};
use crate::world::combat::shoot::break_chance;
use crate::world::items::loot::drop_level;
use crate::world::*;

/// A lit room of item level 3: the player, wearing `items` alone, and a kobold at peace.
fn wearing(items: &[Stack]) -> World {
    let mut w = scene("#########\n#@......#\n#.....k.#\n#########")
        .level("item_level = 3")
        .legend('k', "creature = \"kobold\"")
        .start("stats = { strength = 12, dexterity = 14, toughness = 10 }")
        .at_peace()
        .world();
    let player = w.player_id();
    for item in items {
        wear(&mut w, player, item.clone());
    }
    w.perceive(&mut Vec::new());
    w
}

/// An unidentified `object` with `affixes` (id and value).
fn magic(object: &str, affixes: &[(&str, i32)]) -> Stack {
    affixed(&builtin(), object, affixes)
}

fn plain(object: &str) -> Stack {
    Stack::one(builtin().object_id(object).expect(object))
}

fn me(w: &World) -> &Actor {
    w.state().player()
}

fn melee(items: &[Stack]) -> Profile {
    let w = wearing(items);
    me(&w).melee(w.content())
}

fn defence(w: &World, category: Category) -> i32 {
    w.defence_of(w.player_id()).bonus(category)
}

#[test]
fn attack_effects_on_a_weapon_change_its_blows() {
    let base = melee(&[plain("long_sword")]);
    let sharp = [("sharp", 1), ("of_precision", 1)];
    let p = melee(&[magic("long_sword", &sharp)]);
    assert_eq!((p.to_hit, p.bonus), (base.to_hit + 1, base.bonus + 1));
    let p = melee(&[magic("long_sword", &[("heavy", 3), ("keen", 1)])]);
    assert_eq!(p.extra.map(|d| d.to_string()), Some("1d3".into()));
    assert_eq!(p.threat, base.threat - 1, "threatens on one roll more");
    let w = wearing(&[magic("long_sword", &[("guarding", 1)])]);
    assert_eq!(defence(&w, Category::Parry), 1);
}

#[test]
fn global_attack_effects_change_every_attack() {
    let base = melee(&[]);
    let ring = magic("iron_ring", &[("accurate", 1), ("of_slaying", 1)]);
    let gloves = magic("leather_gloves", &[("vicious", 1), ("of_ruin", 1)]);
    let p = melee(&[ring, gloves]);
    assert_eq!((p.to_hit, p.bonus), (base.to_hit + 1, base.bonus + 1));
    assert_eq!((p.threat, p.crit), (base.threat - 1, base.crit + 1));
}

/// What a blow with the wielded weapon costs the player.
fn blow_price(w: &World) -> i64 {
    let skills = me(w).attack_skills(w.content(), AttackKind::Melee, None);
    let with = me(w).weapon_item(w.content());
    w.attack_price(w.player_id(), ActionKind::Melee, with, skills)
}

/// What a bash with the shield held costs the player.
fn bash_price(w: &World) -> i64 {
    let shield = me(w).shield(w.content()).map(|(s, _)| s);
    let skills = me(w).attack_skills(w.content(), AttackKind::Melee, shield);
    let with = me(w).shield_item(w.content());
    assert!(with.is_some(), "a shield to bash with");
    w.attack_price(w.player_id(), ActionKind::Melee, with, skills)
}

#[test]
fn speed_effects_make_attacks_and_steps_quicker() {
    let slow = wearing(&[plain("long_sword")]);
    let sword = magic("long_sword", &[("of_celerity", 8)]);
    let quick = wearing(&[sword, magic("leather_boots", &[("fleet", 8)])]);
    assert_eq!(blow_price(&quick), blow_price(&slow) * 92 / 100);
    let step = |w: &World| w.price_of(w.player_id(), ActionKind::Step);
    assert_eq!(step(&quick), step(&slow) * 92 / 100);
}

#[test]
fn a_blow_costs_by_its_weapons_own_attack_cost() {
    let cost = |id| i64::from(builtin().object(plain(id).object).attack_cost.expect(id));
    let price = |id| blow_price(&wearing(&[plain(id)]));
    let (long, great) = ("long_sword", "great_sword");
    assert!(cost(great) > cost(long));
    assert_eq!(price(great), price(long) * cost(great) / cost(long));
}

/// Neither the wielded weapon's own cost nor its affixes change a bash; what the player wears
/// quickens every attack, a bash too.
#[test]
fn a_shield_bash_costs_a_blow_with_the_shield() {
    let shield = || plain("small_shield");
    let plain_bash = bash_price(&wearing(&[shield()]));
    let quick = magic("long_sword", &[("of_celerity", 20)]);
    for weapon in [plain("rapier"), quick] {
        let w = wearing(&[weapon, shield()]);
        assert!(blow_price(&w) < plain_bash, "a quicker blow");
        assert_eq!(bash_price(&w), plain_bash);
    }
    let gloves = magic("leather_gloves", &[("of_celerity", 8)]);
    assert_eq!(
        bash_price(&wearing(&[shield(), gloves])),
        plain_bash * 92 / 100
    );
}

#[test]
fn ranged_effects_change_shots() {
    let shot = |bow: Stack, arrow: Stack| {
        let w = wearing(&[bow, arrow]);
        let range = me(&w).launcher_range(w.content()).expect("a bow");
        (me(&w).ranged(w.content()).expect("a shot"), range)
    };
    let (base, range) = shot(plain("long_bow"), plain("arrow"));
    // Strength 12 against the bow's 14: two short, made up by the draw; the arrow's own to-hit.
    let bow = magic("long_bow", &[("hunters", 2), ("steady", 2)]);
    let (p, farther) = shot(bow, magic("arrow", &[("glinting", 1)]));
    assert_eq!(farther, range + 2);
    assert_eq!((p.to_hit, p.bonus), (base.to_hit + 3, base.bonus + 2));
}

#[test]
fn durable_ammunition_breaks_less_often() {
    let c = builtin();
    let durable = magic("arrow", &[("of_durability", 50)]);
    let chance = break_chance(&plain("arrow"), &c);
    assert!(chance > 1);
    assert_eq!(break_chance(&durable, &c), chance / 2);
}

#[test]
fn a_thrown_weapons_affixes_reach_farther_and_hit_harder() {
    let thrown = |dagger: Stack| {
        let w = wearing(&[dagger]);
        let range = me(&w).throw_range(0, w.content()).expect("thrown");
        let bonus = me(&w).thrown(0, w.content()).expect("thrown").bonus;
        (range, bonus)
    };
    let (range, bonus) = thrown(plain("dagger"));
    let of_reach = magic("dagger", &[("of_reach", 2), ("sharp", 1)]);
    assert_eq!(thrown(of_reach), (range + 2, bonus + 1));
}

#[test]
fn defence_effects_raise_their_categories() {
    let base = wearing(&[plain("leather_jerkin"), plain("small_shield")]);
    let jerkin = [("reinforced", 1), ("of_evasion", 2)];
    let shield = [("sturdy", 3), ("of_the_tortoise", 4)];
    let w = wearing(&[
        magic("leather_jerkin", &jerkin),
        magic("small_shield", &shield),
        magic("iron_ring", &[("shimmering", 5)]),
    ]);
    for (category, more) in [
        (Category::Armour, 1),
        (Category::Dodge, 2),
        (Category::Shield, 3),
        (Category::Natural, 4),
        (Category::Deflection, 5),
    ] {
        let before = defence(&base, category);
        assert_eq!(defence(&w, category), before + more, "{category:?}");
    }
    let total = |w: &World| w.defence_of(w.player_id()).total();
    assert_eq!(total(&w), total(&base) + 15);
    assert_eq!(w.perception().own_defence(), total(&w));
}

#[test]
fn supple_armour_lets_dexterity_add_more() {
    let dexterity = |mail: Stack| {
        let lynx = magic("iron_ring", &[("of_the_lynx", 10)]);
        defence(&wearing(&[lynx, mail]), Category::Dexterity)
    };
    let capped = dexterity(plain("chain_mail"));
    assert_eq!(dexterity(magic("chain_mail", &[("supple", 1)])), capped + 1);
}

#[test]
fn a_worn_stat_raises_the_score_and_not_the_potential() {
    let (base, w) = (
        wearing(&[]),
        wearing(&[magic("iron_ring", &[("of_the_bear", 1)])]),
    );
    let (before, now) = (me(&base).effective_stats(), me(&w).effective_stats());
    let strength = Stat::Strength;
    assert_eq!(now.score(strength), before.score(strength) + 1);
    assert_eq!(now.potential(strength), before.potential(strength));
    assert_eq!(w.perception().own_scores()[strength], now.score(strength));
}

#[test]
fn a_worn_carry_raises_the_limit_and_a_featherweight_piece_weighs_less() {
    let limit = |items: &[Stack]| {
        let w = wearing(items);
        w.load_of(w.player_id()).limit
    };
    let mule = magic("bone_amulet", &[("of_the_mule", 5)]);
    assert_eq!(limit(&[mule]), with_carry(limit(&[]), 5));
    let c = builtin();
    let light = magic("chain_mail", &[("featherweight", 20)]);
    assert_eq!(light.weight(&c), plain("chain_mail").weight(&c) * 80 / 100);
}

#[test]
fn taking_off_what_raised_the_hit_points_leaves_none_above_the_maximum() {
    let mut w = wearing(&[magic("iron_ring", &[("hale", 4)])]);
    let most = me(&wearing(&[])).max_hp();
    assert_eq!(me(&w).max_hp(), most + 4);
    w.player_mut().hp = most + 4;
    run(&mut w, "remove:left_ring");
    assert_eq!(me(&w).hp, most);
}

#[test]
fn regeneration_comes_faster() {
    let healed = |items: &[Stack]| {
        let mut w = wearing(items);
        w.player_mut().hp = 1;
        let (player, now) = (w.player_id(), w.state.time);
        w.pass_time(std::iter::once(player), now, 600, &mut Vec::new());
        me(&w).hp - 1
    };
    // Toughness 10: one every 240 s, 160 s with half again as fast.
    assert_eq!(healed(&[]), 600 / 240);
    let mending = magic("iron_ring", &[("of_mending", 50)]);
    assert_eq!(healed(&[mending]), 600 / 160);
}

/// Four degrees of poison: a point of Strength off the raised score, for every rule.
#[test]
fn worn_magic_raises_the_scores_status_effects_lower() {
    let mut w = wearing(&[magic("iron_ring", &[("of_the_bear", 2)])]);
    let to_hit = me(&w).melee(w.content()).to_hit;
    let player = w.player_id();
    afflict(&mut w, player, "poisoned", 4);
    w.perceive(&mut Vec::new());
    assert_eq!(me(&w).melee(w.content()).to_hit, to_hit - 1);
    let (own, base) = (
        w.perception().own_scores(),
        w.perception().own_base_scores(),
    );
    assert_eq!((own[Stat::Strength], base[Stat::Strength]), (13, 14));
}

#[test]
fn a_magic_weapon_readied_to_throw_keeps_its_magic_but_parries_nothing() {
    let readied = |sword: &Stack| {
        let mut w = wearing(&[]);
        gives_stack(&mut w, sword.clone());
        run(&mut w, "equip:missile_weapon:a");
        w
    };
    let base = readied(&plain("long_sword"));
    let sword = magic("long_sword", &[("sharp", 2), ("guarding", 1)]);
    let mut w = readied(&sword);
    let parry = |w: &World| defence(w, Category::Parry);
    assert_eq!(parry(&w), parry(&base), "only what is held parries");
    let range = me(&w).throw_range(0, w.content());
    assert_eq!(range, Some(combat::IMPROVISED_RANGE));
    let throw = |w: &World| me(w).thrown(0, w.content()).expect("thrown whole");
    assert_eq!(throw(&w).to_hit, throw(&base).to_hit);
    assert_eq!(throw(&w).bonus, throw(&base).bonus + 2);
    run(&mut w, "throw:a:4,1");
    assert!(me(&w).inventory.is_empty());
    let landed: Vec<&Stack> = w.state.current().objects.values().flatten().collect();
    assert_eq!(landed, [&sword], "it lands with its magic");
}

/// How loud a step of the player's is.
fn footstep(w: &World) -> u16 {
    let to = w.player_pos().step(Dir::E);
    let level = w.state.current();
    crate::noise::noise(w.content(), level, me(w), Burden::Unburdened, Act::Step(to))
        .map_or(0, |n| n.loudness)
}

#[test]
fn stealth_quiets_footsteps() {
    let before = footstep(&wearing(&[]));
    let boots = magic("leather_boots", &[("of_stealth", 50)]);
    assert_eq!(footstep(&wearing(&[boots])), before / 2);
}

#[test]
fn a_glowing_ring_lights_its_wearer_unidentified_too() {
    let glow = builtin().light_id("item_glow_faint");
    let glowing = |w: &World| {
        (w.perception().light_sources().iter())
            .any(|s| s.preset() == glow && s.pos() == Some(w.player_pos()))
    };
    assert!(!glowing(&wearing(&[])));
    let w = wearing(&[magic("iron_ring", &[("of_light", 0)])]);
    assert!(glowing(&w));
    assert_eq!(me(&w).mods().light, glow);
}

#[test]
fn a_skill_affix_raises_what_the_skill_gives() {
    let quiet = |w: &World| me(w).skill_effect(w.content(), crate::skills::Effect::Quiet);
    let base = wearing(&[]);
    let w = wearing(&[magic("leather_boots", &[("of_shadows", 30)])]);
    assert_eq!(quiet(&base), 0, "no stealth trained");
    assert!(quiet(&w) > 0);
    let stealth = w.content().skill_id("stealth").expect("stealth");
    assert_eq!(me(&w).mods().skills(), [(stealth, 30)]);
    // A term of the listener's hearing check: the step is as loud as ever.
    assert_eq!(footstep(&w), footstep(&base));
}

#[test]
fn effects_apply_only_while_worn() {
    let mut w = wearing(&[]);
    let strength = |w: &World| me(w).effective_stats().score(Stat::Strength);
    let before = strength(&w);
    gives_stack(&mut w, magic("iron_ring", &[("of_the_bear", 1)]));
    assert_eq!(strength(&w), before, "carried");
    run(&mut w, "equip:left_ring:a");
    assert_eq!(strength(&w), before + 1);
}

/// The player is shown an unidentified item's rarity, never its affixes; the dev layer of the
/// actors shows the truth.
#[test]
fn an_unidentified_items_affixes_are_in_the_truth_alone() {
    use crate::dump::{Layer, json, layer_rows};
    let w = wearing(&[magic("iron_ring", &[("of_the_bear", 1)])]);
    assert_eq!(pack_names(&w), ["an iron ring (magic)"]);
    assert!(w.perception().inventory()[0].known_magic().is_none());
    let shown = json(&w, &[Layer::Inventory], false).to_string();
    assert!(!shown.contains("of_the_bear"), "{shown}");
    assert!(shown.contains("\"rarity\":\"magic\""), "{shown}");
    let rows = layer_rows(&w, Layer::Inventory).join("\n");
    assert!(!rows.contains("Bear"), "{rows}");
    let truth = layer_rows(&w, Layer::Actors).join("\n");
    for part in ["iron ring of the Bear (unidentified)", "magic strength +1"] {
        assert!(truth.contains(part), "{truth}");
    }
}

#[test]
fn identifying_reveals_an_items_affixes_and_says_so() {
    let mut w = wearing(&[magic("iron_ring", &[("of_the_bear", 1)])]);
    let name = "an iron ring of the Bear";
    assert_eq!(w.identify(0), Identified::Now(name.into()));
    assert_eq!(w.identify(0), Identified::Known);
    assert_eq!(w.identify(25), Identified::NoSuchItem);
    assert!(said(&w).contains(&format!("This is {name}!")));
    let known = w.perception().inventory()[0].known_magic().cloned();
    assert_eq!(known.map(|m| m.affixes.len()), Some(1));
    let shown = crate::dump::json(&w, &[], false).to_string();
    assert!(shown.contains("of_the_bear"), "{shown}");
}

#[test]
fn identifying_is_a_dev_action_that_takes_no_time() {
    let mut w = wearing(&[]);
    gives_stack(&mut w, magic("iron_ring", &[("of_the_bear", 1)]));
    let turn = w.turn();
    let out = w.apply(&Action::Identify(Positions::default()));
    assert!(!out.took_turn && out.elapsed.is_zero());
    assert_eq!(w.turn(), turn);
    assert!(w.perception().inventory()[0].is_identified());
    act(&mut w, "identify");
    let last = said(&w).pop();
    assert_eq!(last.as_deref(), Some("There is nothing to identify (dev)."));
}

#[test]
fn magic_items_wielded_identified_dropped_and_picked_up_keep_their_names() {
    let mut w = wearing(&[]);
    let sword = [("sharp", 1), ("of_the_bear", 1)];
    gives_stack(&mut w, magic("long_sword", &sword));
    let mut arrows = magic("arrow", &[("sharp", 1)]);
    arrows.count = 7;
    gives_stack(&mut w, arrows);
    run(&mut w, "equip:main_hand:a identify drop:b wait pickup");
    let names = ["a Sharp long sword of the Bear", "7 Sharp arrows"];
    assert_eq!(pack_names(&w), names);
}

#[test]
fn a_save_with_an_affix_the_content_lacks_is_refused() {
    let ring = magic("iron_ring", &[("of_nonsense", 1)]);
    let mut w = wearing(&[]);
    gives_stack(&mut w, ring);
    let refused = World::from_state(w.content.clone(), (*w.state).clone());
    let said = refused.map(|_| ()).expect_err("refused").to_string();
    assert!(said.contains("carries objects"), "{said}");
}

/// The room's kobold as it dies, and as a creature above the floor's item level (3) that drops
/// loot; with each its type's level.
fn dying(w: &World) -> [(Actor, u8); 2] {
    let content = w.content();
    let kobold = (w.state.actors.values())
        .find(|a| a.kind == ActorKind::Creature)
        .expect("the kobold");
    let deep = (content.creature_defs().iter())
        .position(|d| d.level > 3 && d.loot > 0)
        .expect("a creature above the floor's level that drops loot");
    let mut deeper = kobold.clone();
    let mut edit = deeper.edit(content);
    edit.creature = crate::content::CreatureId(deep as u16);
    edit.own_level = content.creature(edit.creature).level;
    drop(edit);
    [kobold.clone(), deeper].map(|a| {
        let level = a.own_level;
        (a, level)
    })
}

#[test]
fn a_drop_rolls_at_the_creatures_level_at_least_the_floors() {
    let w = wearing(&[]);
    let [(kobold, low), (deeper, high)] = dying(&w);
    assert!(low < 3 && high > 3);
    assert_eq!(drop_level(3, &kobold), 3, "the floor's");
    assert_eq!(drop_level(3, &deeper), high);
}

#[test]
fn a_creatures_magic_drop_is_unidentified_and_of_its_drops_level() {
    let start = wearing(&[]);
    for (a, level) in dying(&start) {
        let mut w = start.clone();
        w.content = UNEXPLODED.clone();
        let magic = |w: &World| (w.loot_of(&a).iter()).find_map(|s| s.magic().cloned());
        rig_trial(&mut w, |w| magic(w), |_, dropped| dropped.is_some());
        let dropped = magic(&w).expect("rigged");
        assert!(!dropped.identified);
        assert_eq!(dropped.level, level.max(3));
    }
}

#[test]
fn a_levels_floor_and_its_loot_cells_give_finds_of_its_item_level() {
    use crate::mapgen::{Floor, Loot, Visit, generate, place_loot};
    let content = &**UNEXPLODED;
    let mut bare = generate(content, ("showcase", 43), "depths:8", None).expect("level");
    bare.objects.clear();
    let visit = Visit::default();
    let laid = |cells: usize, floor: u8| -> BTreeSet<u8> {
        let mut level = bare.clone();
        let cell = crate::magic::LootCell::from(crate::magic::LootGrade::Magic);
        let cells: Vec<_> = (0..cells)
            .map(|x| (Pos::new(x as i32, 0), cell.clone()))
            .collect();
        let floor = Floor {
            count: [floor, floor],
            purse: None,
        };
        let mut loot = Loot::new(43, "depths:8", &visit);
        place_loot(
            &mut level,
            content,
            &mut loot,
            &cells,
            (Some(floor), &visit),
        );
        (level.objects.values().flatten())
            .filter_map(|s| s.magic().map(|m| m.level))
            .collect()
    };
    assert_eq!(laid(3, 0), BTreeSet::from([8]), "the loot cells'");
    assert_eq!(laid(0, 250), BTreeSet::from([8]), "the floor's");
}
