//! Magic items in play: every effect applies through the rules while
//! the item is worn or wielded, identified or not; identifying reveals the affixes and nothing
//! else leaks them; items survive saves and replays; creatures drop loot and generated levels hold
//! it, deterministically.

use crate::action::{AttackKind, Positions};
use crate::combat::{self, Category, Profile};
use crate::content::{ContentFiles, Effect};
use crate::magic::{Affix, Magic, Rarity};
use crate::noise::Act;
use crate::stats::Stat;
use crate::test_support::{builtin, run};
use crate::world::creatures::fixture_factions::make_peace;
use crate::world::*;

// A lit room: the player, and a kobold behind a door.
const LEVEL: &str = r##"
name = "Vault"
ambient = [255, 255, 255, 0]
item_level = 3
map = '''
#########
#@......#
#.......#
#.....k.#
#########
'''
[legend]
"@" = { terrain = "floor", spawn = "player" }
"k" = { terrain = "floor", creature = "kobold" }
"##;

fn content() -> Arc<Content> {
    let mut files = ContentFiles::builtin();
    // At peace: the kobold stands by.
    make_peace(&mut files);
    files.insert("levels/vault.toml", LEVEL);
    files.insert(
        "scenarios/vault.toml",
        "name = \"Vault\"\nstart_level = \"vault\"\n\
         stats = { strength = 12, dexterity = 14, toughness = 10 }\n",
    );
    Arc::new(Content::load(&files).expect("test content is valid"))
}

fn world() -> World {
    World::new(content(), "vault", None).expect("world")
}

/// One `object` with the affixes `(id, value)` (each tier 1), magic or (with a name) rare.
fn magic(w: &World, object: &str, affixes: &[(&str, i32)], identified: bool) -> Stack {
    let c = w.content();
    let rare = affixes.len() > 2;
    let magic = Magic {
        rarity: if rare { Rarity::Rare } else { Rarity::Magic },
        level: 1,
        affixes: (affixes.iter())
            .map(|(id, value)| Affix {
                id: (*id).into(),
                tier: 1,
                value: *value,
            })
            .collect(),
        name: rare.then(|| "Grim Bite".into()),
        identified,
        carried: 0,
        curse_known: false,
        unique: None,
    };
    let id = c.object_id(object).expect("object");
    Stack::with_magic(id, 1, magic)
}

fn plain(w: &World, object: &str) -> Stack {
    Stack::one(w.content().object_id(object).expect("object"))
}

/// The player carries `stack` and wears or wields it in `slot`; returns its letter.
fn wear(w: &mut World, slot: &str, stack: Stack) -> usize {
    let content = w.content().clone();
    let player = w.state.player;
    let actor = w.state.actors.get_mut(&player).expect("player");
    actor.edit(&content).inventory.push(stack, &content);
    let item = actor.inventory.len() - 1;
    let slot = content.slot_id(slot).expect("slot");
    let object = actor.inventory[item].object;
    let taken = crate::equipment::slots_taken(&content, object, slot);
    for &s in &taken {
        if let Some(other) = actor.equipment().get(s) {
            actor.edit(&content).inventory.take_off(other, &content);
        }
    }
    actor
        .edit(&content)
        .inventory
        .put_on(&taken, item, &content);
    item
}

/// The player carries `stack` without wearing it.
fn carry(w: &mut World, stack: Stack) {
    let content = w.content.clone();
    let player = w.state.player;
    w.edit_actor(player)
        .expect("player")
        .inventory
        .push(stack, &content);
}

fn me(w: &World) -> &Actor {
    w.state().player()
}

fn defence(w: &World) -> combat::Defence {
    w.defence_of(w.state.player)
}

#[test]
fn attack_effects_on_a_weapon_change_its_blows() {
    let mut plain_w = world();
    let sword = plain(&plain_w, "long_sword");
    wear(&mut plain_w, "main_hand", sword);
    let base = me(&plain_w).melee(plain_w.content());

    let mut w = world();
    let sword = magic(&w, "long_sword", &[("sharp", 1), ("of_precision", 1)], true);
    wear(&mut w, "main_hand", sword);
    let p = me(&w).melee(w.content());
    assert_eq!((p.to_hit, p.bonus), (base.to_hit + 1, base.bonus + 1));

    let mut w = world();
    let sword = magic(&w, "long_sword", &[("heavy", 3), ("keen", 1)], true);
    wear(&mut w, "main_hand", sword);
    let p = me(&w).melee(w.content());
    assert_eq!(p.extra.map(|d| d.to_string()), Some("1d3".into()));
    assert_eq!(
        p.threat,
        base.threat - 1,
        "keen: criticals threaten on one roll more"
    );

    let mut w = world();
    let sword = magic(&w, "long_sword", &[("guarding", 1)], true);
    wear(&mut w, "main_hand", sword);
    assert_eq!(defence(&w).bonus(Category::Parry), 1);
}

#[test]
fn global_attack_effects_change_every_attack() {
    let mut w = world();
    let base = me(&w).melee(w.content());
    let ring = magic(&w, "iron_ring", &[("accurate", 1), ("of_slaying", 1)], true);
    wear(&mut w, "left_ring", ring);
    let gloves = magic(
        &w,
        "leather_gloves",
        &[("vicious", 1), ("of_ruin", 1)],
        true,
    );
    wear(&mut w, "hands", gloves);
    let p = me(&w).melee(w.content());
    assert_eq!(p.to_hit, base.to_hit + 1, "bare hands, accurate");
    assert_eq!(p.bonus, base.bonus + 1);
    assert_eq!(p.threat, base.threat - 1);
    assert_eq!(p.crit, base.crit + 1);
}

/// What a blow with the wielded weapon costs the player.
fn blow_price(w: &World) -> i64 {
    let skills = me(w).attack_skills(w.content(), AttackKind::Melee, None);
    let with = me(w).weapon_item(w.content());
    w.attack_price(w.state.player, ActionKind::Melee, with, skills)
}

/// What a bash with the shield held costs the player.
fn bash_price(w: &World) -> i64 {
    let shield = me(w).shield(w.content()).map(|(s, _)| s);
    let skills = me(w).attack_skills(w.content(), AttackKind::Melee, shield);
    let with = me(w).shield_item(w.content());
    assert!(with.is_some(), "a shield to bash with");
    w.attack_price(w.state.player, ActionKind::Melee, with, skills)
}

#[test]
fn speed_effects_make_attacks_and_steps_quicker() {
    let mut w = world();
    let player = w.state.player;
    let sword = plain(&w, "long_sword");
    wear(&mut w, "main_hand", sword);
    let melee = blow_price(&w);
    let floor = w
        .content()
        .terrain(w.content().terrain_id("floor").expect("floor"))
        .clone();
    let step = w.step_price(player, &floor, false);
    let sword = magic(&w, "long_sword", &[("of_celerity", 8)], true);
    wear(&mut w, "main_hand", sword);
    assert_eq!(blow_price(&w), melee * 92 / 100);
    let boots = magic(&w, "leather_boots", &[("fleet", 8)], true);
    wear(&mut w, "feet", boots);
    assert_eq!(w.step_price(player, &floor, false), step * 92 / 100);
    // A great sword is slower, by its own attack cost against the long sword's.
    let cost = |id| (w.content().object_id(id)).and_then(|o| w.content().object(o).attack_cost);
    let (long, slow) = (cost("long_sword"), cost("great_sword"));
    let great = plain(&w, "great_sword");
    wear(&mut w, "main_hand", great);
    let (long, slow) = (
        i64::from(long.expect("a cost")),
        i64::from(slow.expect("a cost")),
    );
    assert_eq!(blow_price(&w), melee * slow / long);
}

#[test]
fn a_shield_bash_costs_a_blow_with_the_shield() {
    let mut w = world();
    let shield = plain(&w, "small_shield");
    wear(&mut w, "off_hand", shield);
    let plain_bash = bash_price(&w);
    // Neither the wielded weapon's own cost nor its affixes change a bash: a rapier's blows
    // are quicker, and so are those of a sword of celerity (quick enough that the shield's
    // slowness beside it, #2834 §8, leaves it quicker), but the shield is neither.
    for (object, affixes) in [
        ("rapier", &[][..]),
        ("long_sword", &[("of_celerity", 20)][..]),
    ] {
        let weapon = magic(&w, object, affixes, true);
        wear(&mut w, "main_hand", weapon);
        assert!(blow_price(&w) < plain_bash, "{object}: a quicker blow");
        assert_eq!(
            bash_price(&w),
            plain_bash,
            "{object}: the bash is the shield's"
        );
    }
    // What the player wears quickens every attack, a bash too.
    let gloves = magic(&w, "leather_gloves", &[("of_celerity", 8)], true);
    wear(&mut w, "hands", gloves);
    assert_eq!(bash_price(&w), plain_bash * 92 / 100);
}

#[test]
fn ranged_effects_change_shots_and_throws() {
    let mut w = world();
    let bow = plain(&w, "long_bow");
    wear(&mut w, "missile_weapon", bow);
    let mut arrows = plain(&w, "arrow");
    arrows.count = 10;
    wear(&mut w, "missiles", arrows);
    let base = me(&w).ranged(w.content()).expect("a shot");
    assert_eq!(me(&w).launcher_range(w.content()), Some(15));

    let mut w = world();
    let bow = magic(&w, "long_bow", &[("hunters", 2), ("steady", 2)], true);
    wear(&mut w, "missile_weapon", bow);
    let mut arrows = magic(&w, "arrow", &[("glinting", 1), ("of_durability", 30)], true);
    arrows.count = 10;
    let quiver = wear(&mut w, "missiles", arrows);
    let p = me(&w).ranged(w.content()).expect("a shot");
    assert_eq!(me(&w).launcher_range(w.content()), Some(17));
    // St 12 against the bow's 14: two short, made up by the draw; the arrows' own to-hit.
    assert_eq!(p.to_hit, base.to_hit + 2 + 1);
    assert_eq!(p.bonus, base.bonus + 2);
    let arrow = &me(&w).inventory[quiver];
    assert_eq!(
        crate::world::combat::shoot::break_chance(arrow, w.content()),
        30 * 70 / 100
    );

    let mut w = world();
    let dagger = magic(&w, "dagger", &[("of_reach", 2), ("sharp", 1)], true);
    let item = wear(&mut w, "main_hand", dagger);
    assert_eq!(me(&w).throw_range(item, w.content()), Some(7));
    let plain_throw = Profile::thrown(
        &w.content()
            .object(w.content().object_id("dagger").expect("dagger"))
            .attack
            .expect("a weapon"),
        &me(&w).effective_stats(),
    );
    assert_eq!(
        me(&w).thrown(item, w.content()).map(|p| p.bonus),
        Some(plain_throw.bonus + 1)
    );
}

#[test]
fn defence_effects_raise_their_categories() {
    let mut w = world();
    let (jerkin, shield) = (plain(&w, "leather_jerkin"), plain(&w, "small_shield"));
    wear(&mut w, "body", jerkin);
    wear(&mut w, "off_hand", shield);
    let base = defence(&w);
    let jerkin = magic(
        &w,
        "leather_jerkin",
        &[("reinforced", 1), ("of_evasion", 1)],
        true,
    );
    wear(&mut w, "body", jerkin);
    let shield = magic(
        &w,
        "small_shield",
        &[("sturdy", 1), ("of_the_tortoise", 1)],
        true,
    );
    wear(&mut w, "off_hand", shield);
    let ring = magic(&w, "iron_ring", &[("shimmering", 1)], true);
    wear(&mut w, "left_ring", ring);
    let d = defence(&w);
    assert_eq!(d.bonus(Category::Armour), base.bonus(Category::Armour) + 1);
    assert_eq!(d.bonus(Category::Shield), base.bonus(Category::Shield) + 1);
    assert_eq!(d.bonus(Category::Dodge), 1);
    assert_eq!(d.bonus(Category::Deflection), 1);
    assert_eq!(d.bonus(Category::Natural), 1);
    assert_eq!(d.total(), base.total() + 5);
    assert_eq!(w.perception().own_defence(), d.total());

    // Supple armour lets Dexterity add more: Dx 14 (+2) under chain mail's +4 is no limit, so a
    // nimble player needs more Dexterity to show it.
    let dexterity = |supple: bool| {
        let mut w = world();
        let ring = magic(&w, "iron_ring", &[("of_the_lynx", 10)], true);
        wear(&mut w, "left_ring", ring);
        let mail = match supple {
            true => magic(&w, "chain_mail", &[("supple", 1)], true),
            false => plain(&w, "chain_mail"),
        };
        wear(&mut w, "body", mail);
        defence(&w).bonus(Category::Dexterity)
    };
    assert_eq!(dexterity(false), 4, "chain mail caps Dexterity at +4");
    assert_eq!(dexterity(true), 5);
}

#[test]
fn life_stats_and_load_effects_apply_to_the_wearer() {
    let mut w = world();
    let content = w.content().clone();
    let (max, scores, load) = (
        me(&w).max_hp(),
        me(&w).effective_stats(),
        w.load_of(w.state.player),
    );
    let ring = magic(&w, "iron_ring", &[("hale", 4), ("of_the_bear", 1)], true);
    wear(&mut w, "left_ring", ring);
    let amulet = magic(&w, "bone_amulet", &[("of_the_mule", 5)], true);
    wear(&mut w, "neck", amulet);
    assert_eq!(me(&w).max_hp(), max + 4);
    let now = me(&w).effective_stats();
    assert_eq!(now.score(Stat::Strength), scores.score(Stat::Strength) + 1);
    assert_eq!(
        now.potential(Stat::Strength),
        scores.potential(Stat::Strength)
    );
    assert_eq!(
        w.perception().own_scores()[Stat::Strength],
        now.score(Stat::Strength)
    );
    // One more Strength is 3 kg more, the mule 5 kg more (kept a multiple of 3 g, so the
    // thirds stay exact).
    let limit = w.load_of(w.state.player).limit;
    assert_eq!(limit, crate::burden::with_carry(load.limit + 3000, 5));
    assert_eq!((limit - load.limit, limit % 3), (7998, 0));

    // Featherweight: lighter to carry.
    let mail = plain(&w, "chain_mail");
    let light = magic(&w, "chain_mail", &[("featherweight", 20)], true);
    assert_eq!(light.weight(&content), mail.weight(&content) * 80 / 100);

    // Taking off what raised the maximum leaves no hit points above it.
    let player = w.state.player;
    w.state.actors.get_mut(&player).expect("player").hp = max + 4;
    run(&mut w, "remove:left_ring");
    assert_eq!(me(&w).hp, max);
}

#[test]
fn regeneration_comes_faster() {
    let hurt_and_wait = |ring: Option<Stack>| {
        let mut w = world();
        if let Some(ring) = ring {
            wear(&mut w, "left_ring", ring);
        }
        let player = w.state.player;
        w.state.actors.get_mut(&player).expect("player").hp = 1;
        let now = w.state.time;
        w.pass_time(std::iter::once(player), now, 600, &mut Vec::new());
        me(&w).hp
    };
    let w = world();
    let mending = magic(&w, "iron_ring", &[("of_mending", 50)], true);
    // Toughness 10: one every 240 s, 160 s with half again as fast.
    assert_eq!(hurt_and_wait(None), 1 + 600 / 240);
    assert_eq!(hurt_and_wait(Some(mending)), 1 + 600 / 160);
}

#[test]
fn worn_magic_raises_the_scores_status_effects_lower() {
    let mut w = world();
    let content = w.content().clone();
    let ring = magic(&w, "iron_ring", &[("of_the_bear", 2)], true);
    wear(&mut w, "left_ring", ring);
    let strength = |w: &World| me(w).effective_stats().score(Stat::Strength);
    assert_eq!(strength(&w), 12 + 2);
    let to_hit = me(&w).melee(&content).to_hit;
    // Four degrees of poison: a point of Strength off the raised score, for every rule.
    run(&mut w, "afflict:poisoned*4");
    assert_eq!(strength(&w), 12 + 2 - 1);
    assert_eq!(me(&w).melee(&content).to_hit, to_hit - 1);
    let view = w.perception();
    assert_eq!(view.own_scores()[Stat::Strength], 13);
    assert_eq!(
        view.own_base_scores()[Stat::Strength],
        14,
        "the ring is no penalty"
    );
}

#[test]
fn a_magic_weapon_readied_to_throw_keeps_its_magic_but_parries_nothing() {
    let mut w = world();
    let content = w.content().clone();
    let base = defence(&w).bonus(Category::Parry);
    let sword = plain(&w, "long_sword");
    let item = wear(&mut w, "missile_weapon", sword);
    let plain_throw = me(&w).thrown(item, &content).expect("thrown whole");
    let mut w = world();
    let sword = magic(&w, "long_sword", &[("sharp", 2), ("guarding", 1)], true);
    let item = wear(&mut w, "missile_weapon", sword.clone());
    assert_eq!(
        defence(&w).bonus(Category::Parry),
        base,
        "only what is held parries"
    );
    let range = me(&w).throw_range(item, &content);
    assert_eq!(range, Some(combat::IMPROVISED_RANGE));
    let throw = me(&w).thrown(item, &content).expect("thrown whole");
    assert_eq!(throw.to_hit, plain_throw.to_hit);
    assert_eq!(
        throw.bonus,
        plain_throw.bonus + 2,
        "its own affixes ride along"
    );
    let letter = crate::action::letter(item).expect("a letter");
    run(&mut w, &format!("throw:{letter}:4,1"));
    assert!(me(&w).inventory.iter().all(|s| s.object != sword.object));
    let level = w.state.current();
    let landed: Vec<&Stack> = (1..8)
        .flat_map(|x| (1..4).map(move |y| Pos::new(x, y)))
        .flat_map(|p| level.objects_at(p))
        .collect();
    assert_eq!(landed, [&sword], "it lands with its magic");
}

#[test]
fn stealth_quiets_footsteps_and_light_shines_from_the_wearer() {
    let mut w = world();
    let to = w.player_pos().step(Dir::E);
    let loud = |w: &World| {
        let a = me(w);
        let burden = w.load_of(a.id).penalty();
        crate::noise::noise(w.content(), w.state.current(), a, burden, Act::Step(to))
            .map_or(0, |n| n.loudness)
    };
    let before = loud(&w);
    assert!(before > 0);
    let boots = magic(&w, "leather_boots", &[("of_stealth", 20)], true);
    wear(&mut w, "feet", boots);
    assert_eq!(loud(&w), before * 80 / 100);

    let glow = w.content().light_id("item_glow_faint").expect("glow");
    let glowing = |w: &World| {
        (w.perception().light_sources().iter())
            .any(|s| s.preset() == Some(glow) && s.pos() == Some(w.player_pos()))
    };
    assert!(!glowing(&w));
    let ring = magic(&w, "iron_ring", &[("of_light", 0)], false);
    wear(&mut w, "left_ring", ring);
    run(&mut w, "wait");
    assert!(
        glowing(&w),
        "an unidentified glowing ring lights its wearer too"
    );
    assert_eq!(me(&w).mods().light, Some(glow));
}

#[test]
fn effects_apply_only_while_worn_and_unidentified_ones_too() {
    let mut w = world();
    let content = w.content().clone();
    let scores = me(&w).effective_stats();
    let ring = magic(&w, "iron_ring", &[("of_the_bear", 1)], false);
    carry(&mut w, ring.clone());
    assert_eq!(
        me(&w).effective_stats(),
        scores,
        "carried, not worn: nothing"
    );
    let item = wear(&mut w, "left_ring", ring);
    let strength = me(&w).effective_stats().score(Stat::Strength);
    assert_eq!(
        strength,
        scores.score(Stat::Strength) + 1,
        "worn: it works, unknown"
    );

    // What the player is shown knows its rarity, never its affixes.
    let view = w.perception();
    let stack = &view.inventory()[item];
    assert_eq!(stack.describe(&content), "an iron ring (magic)");
    assert!(stack.known_magic().is_none());
    let json = crate::dump::json(&w, &[crate::dump::Layer::Inventory], false).to_string();
    assert!(!json.contains("of_the_bear"), "{json}");
    assert!(json.contains("\"rarity\":\"magic\""), "{json}");
    let rows = crate::dump::layer_rows(&w, crate::dump::Layer::Inventory).join("\n");
    assert!(!rows.contains("Bear"), "{rows}");
    // Dev dumps show the truth.
    let actors = crate::dump::layer_rows(&w, crate::dump::Layer::Actors).join("\n");
    assert!(
        actors.contains("iron ring of the Bear (unidentified)"),
        "{actors}"
    );
    assert!(actors.contains("magic strength +1"), "{actors}");

    // Identifying reveals it, and says so.
    assert_eq!(
        w.identify(item),
        Identified::Now("an iron ring of the Bear".into())
    );
    assert_eq!(w.identify(item), Identified::Known);
    assert_eq!(w.identify(25), Identified::NoSuchItem);
    let said: Vec<String> = w.messages().iter().map(|m| m.display()).collect();
    assert!(
        said.iter()
            .any(|m| m == "This is an iron ring of the Bear!"),
        "{said:?}"
    );
    let known = w.perception().inventory()[item].known_magic().cloned();
    assert_eq!(known.map(|m| m.affixes.len()), Some(1));
    let json = crate::dump::json(&w, &[], false).to_string();
    assert!(json.contains("of_the_bear"), "{json}");
}

#[test]
fn identifying_is_a_dev_action_that_takes_no_time() {
    let mut w = world();
    let (ring, dagger) = (
        magic(&w, "iron_ring", &[("of_the_bear", 1)], false),
        plain(&w, "dagger"),
    );
    carry(&mut w, ring);
    carry(&mut w, dagger);
    let turn = w.turn();
    let out = w.apply(&Action::Identify(Positions::default()));
    assert!(!out.took_turn && out.elapsed.is_zero());
    assert_eq!(w.turn(), turn);
    assert!(w.perception().inventory()[0].is_identified());
    w.apply(&Action::Identify(Positions::default()));
    let last = w.messages().iter().last().map(|m| m.display());
    assert_eq!(last.as_deref(), Some("There is nothing to identify (dev)."));
}

const STEPS: &str = "equip:main_hand:a identify:a drop:b wait pickup";

/// The vault, the player carrying a magic sword and seven magic arrows: the world, and its state
/// before any step.
fn carrying_magic() -> (World, WorldState) {
    let mut w = World::new(content(), "vault", None).expect("world");
    let sword = magic(&w, "long_sword", &[("sharp", 1), ("of_the_bear", 1)], false);
    carry(&mut w, sword);
    let mut arrows = magic(&w, "arrow", &[("sharp", 1)], true);
    arrows.count = 7;
    carry(&mut w, arrows);
    let state = w.state().clone();
    run(&mut w, STEPS);
    (w, state)
}

#[test]
fn magic_items_wielded_identified_dropped_and_picked_up_keep_their_names() {
    let (w, _) = carrying_magic();
    let names: Vec<String> = (w.perception().inventory().iter())
        .map(|s| s.describe(w.content()))
        .collect();
    assert_eq!(names, ["a Sharp long sword of the Bear", "7 Sharp arrows"]);
}

#[test]
fn a_save_keeps_every_magic_item_as_it_is() {
    let (w, _) = carrying_magic();
    let bytes = crate::save::encode(&w);
    let back = crate::save::decode(&bytes, w.content().clone()).expect("loads");
    assert_eq!(back.state(), w.state());
    assert_eq!(back.state_hash(), w.state_hash());
}

#[test]
fn steps_with_magic_items_replay_from_the_same_start() {
    let (w, state) = carrying_magic();
    let mut again = World::from_state(w.content().clone(), state).expect("world");
    run(&mut again, STEPS);
    assert_eq!(again.state_hash(), w.state_hash());
}

#[test]
fn a_save_with_an_affix_the_content_lacks_is_refused() {
    let (w, _) = carrying_magic();
    let content = w.content.clone();
    let mut bad = w.state().clone();
    let player = bad.player;
    let ring = magic(&w, "iron_ring", &[("of_nonsense", 1)], false);
    (bad.actors
        .get_mut(&player)
        .expect("player")
        .edit(&content)
        .inventory)
        .push(ring, &content);
    assert!(World::from_state(w.content().clone(), bad).is_err());
}

/// The vault's first creature, a kobold.
fn a_kobold(w: &World) -> Actor {
    (w.state().actors.values())
        .find(|a| a.kind == ActorKind::Creature)
        .expect("kobold")
        .clone()
}

#[test]
fn a_creature_drops_the_same_loot_from_its_own_stream() {
    let w = world();
    let kobold = a_kobold(&w);
    assert_eq!(w.loot_of(&kobold), w.loot_of(&kobold));
}

#[test]
fn every_kobold_drop_is_unidentified_magic_or_a_gem_at_the_floors_level_or_higher() {
    // At the level's item level (3) or, by the exploding roll (#2784), higher.
    let w = world();
    let kobold = a_kobold(&w);
    assert!(w.content().creature(kobold.creature).loot > 0, "it drops");
    for id in 1..400 {
        let mut a = kobold.clone();
        a.id = ActorId(id);
        let Some(stack) = w.loot_of(&a).pop() else {
            continue;
        };
        if stack.gem(w.content()).is_some() {
            continue;
        }
        let magic = stack.magic().expect("magic or rare");
        assert!(magic.rarity >= Rarity::Magic && !magic.identified);
        assert!(magic.level >= 3, "{}", magic.level);
    }
}

/// A drop's item level is the dropping creature's, at least the floor's
/// (docs/design/affixes-systems.md §3): a kobold (level 1) drops at the level's 3, a
/// higher-level creature on the same floor at its own level.
#[test]
fn a_drop_rolls_at_the_creatures_level_at_least_the_floors() {
    let w = world();
    let content = w.content();
    let kobold = a_kobold(&w);
    assert_eq!(content.item_level(&kobold.level), 3);
    assert!(content.creature(kobold.creature).level < 3);
    assert_eq!(
        crate::world::items::loot::drop_level(content, &kobold.level, &kobold),
        3,
        "the floor's"
    );
    let (deeper, level) = deeper_than_the_floor(&w);
    assert_eq!(
        crate::world::items::loot::drop_level(content, &deeper.level, &deeper),
        level
    );
}

/// The vault's kobold made a creature above the floor's level that drops loot; that level.
fn deeper_than_the_floor(w: &World) -> (Actor, u8) {
    let content = w.content();
    let deep = (content.creature_defs().iter())
        .position(|d| d.level > 3 && d.loot > 0)
        .expect("a creature above the floor's level that drops loot");
    let mut a = a_kobold(w);
    a.edit(content).creature = crate::content::CreatureId(u16::try_from(deep).unwrap());
    let level = content.creature(a.creature).level;
    (a, level)
}

#[test]
fn every_drop_of_a_deeper_creature_is_at_its_level_or_higher() {
    // Made at it, or by the exploding roll (#2784) higher; never at the floor's.
    let w = world();
    let (mut a, level) = deeper_than_the_floor(&w);
    let mut seen = 0;
    for id in 1..400 {
        a.id = ActorId(id);
        if let Some(magic) = (w.loot_of(&a).pop().as_ref()).and_then(|s| s.magic().cloned()) {
            assert!(magic.level >= level, "above the floor's 3: {}", magic.level);
            seen += 1;
        }
    }
    assert!(seen > 0, "something to look at");
}

#[test]
fn a_generated_levels_floor_finds_are_at_its_item_level_or_higher() {
    let content = builtin();
    for depth in 1..=8 {
        let id = format!("depths:{depth}");
        let a = crate::mapgen::generate(&content, ("showcase", 43), &id, None).expect("level");
        // Loot: base items and scrolls, what has a loot frequency.
        let loot: Vec<(&Pos, &Stack)> = (a.objects.iter())
            .flat_map(|(p, pile)| pile.iter().map(move |s| (p, s)))
            .filter(|(_, s)| content.object(s.object).frequency > 0)
            .collect();
        // At the floor's item level, its danger (the Depths': its depth), but in a hoard, which
        // adds its own `loot_level`, and a shop's stock (`RestockRules::item_level`).
        let hoard = |p: &Pos| {
            (a.rooms.iter()).any(|r| {
                let e = content.room_effect(r.effect);
                (e.hoard.is_some() || e.swarm.is_some()) && r.contains(*p)
            }) || a.shops.iter().any(|s| s.contains(*p))
        };
        // A find may be made higher by the exploding roll (#2784), never lower.
        let floor = loot.iter().filter(|(p, _)| !hoard(p));
        for s in floor.filter_map(|(_, s)| s.magic()) {
            assert!(u32::from(s.level) >= depth, "depth {depth}: {}", s.level);
        }
    }
}

#[test]
fn the_showcases_magic_items_load_as_written() {
    let content = builtin();
    let w = World::new(content.clone(), "showcase", None).expect("world");
    let (level, _) = w.ground_truth();
    let names = |p: Pos| -> Vec<String> {
        level
            .objects_at(p)
            .iter()
            .map(|s| s.describe(&content))
            .collect()
    };
    assert_eq!(
        names(Pos::new(19, 14)),
        [
            "Dread Visage, a Masterwork iron helm",
            "a Sharp emerald-pommelled long sword of the Bear"
        ]
    );
    assert_eq!(
        names(Pos::new(18, 14)),
        ["a silver ring (magic)", "a Marvellous short bow (rare)"]
    );
    let helm = &level.objects_at(Pos::new(19, 14))[0];
    let mods = crate::magic::Mods::local(helm, &content);
    assert_eq!(mods.get(Effect::MaxHp), 0, "Hale is global");
}

#[test]
fn skill_affixes_raise_what_skills_give() {
    let mut w = world();
    let to = w.player_pos().step(Dir::E);
    let loud = |w: &World| {
        let a = me(w);
        let burden = w.load_of(a.id).penalty();
        crate::noise::noise(w.content(), w.state.current(), a, burden, Act::Step(to))
            .map_or(0, |n| n.loudness)
    };
    let quiet = |w: &World| me(w).skill_effect(w.content(), crate::skills::Effect::Quiet);
    let before = (loud(&w), quiet(&w));
    assert_eq!(before.1, 0, "no stealth trained");
    let boots = magic(&w, "leather_boots", &[("of_shadows", 30)], true);
    wear(&mut w, "feet", boots);
    // Stealth at 30 (untrained, from 0) on its curve (+12 at 15, +16 at 100): Quiet +12, a
    // term of the listener's hearing check; the step is as loud as ever.
    assert_eq!(quiet(&w), 12);
    assert_eq!(loud(&w), before.0);
    let stealth = w.content().skill_id("stealth").expect("stealth");
    assert_eq!(me(&w).mods().skills(), [(stealth, 30)]);
    let item = me(&w).inventory.len() - 1;
    let text = crate::magic::describe::lines(&me(&w).inventory[item], w.content());
    assert!(
        text.iter()
            .any(|l| l.english(w.content()) == "of Shadows: +30 to Stealth"),
        "{text:?}"
    );
}
