//! The utility affixes' hooks: a
//! worn `door_kick` joins the kick's Strength, `dig_percent` the work a turn, `hunger` the pace
//! of hunger, `trap_damage` the cut of a trap's blow (with Trap sense at most 75 % off), and
//! `disease_check` every disease check. Each applies unidentified, stops when taken off, and
//! works on a creature's gear where the rules read a creature at all. The affixes here are
//! fixtures (in the shipped files' categories, with values of their own), beside the shipped
//! Hobnailed, Delving, of Sustenance, of Wariness, and of Health. The pick-axe is a base item
//! (`tool`), found magic by loot.

use crate::character::CharacterSpec;
use crate::content::ItemKind;
use crate::damage::Damage;
use crate::magic::describe;
use crate::magic::{LootGrade, Numbers, may_roll};
use crate::rng::Rng;
use crate::stats::Stat;
use crate::test_support::{Scene, act, actor_at, affixed, scene, take, wear};
use crate::world::*;

/// One fixture affix file: `id` with `effect` on `bases`, a single tier of `value`, in the
/// shipped affix's `category` (every affix of one effect names one).
fn affix(kind: &str, id: &str, effect: &str, category: &str, bases: &str, value: i32) -> String {
    format!(
        "[[{kind}]]\nid = \"{id}\"\nname = \"{id}\"\neffect = \"{effect}\"\n\
         category = \"{category}\"\nbases = [{bases}]\n\
         tiers = [{{ level = 1, min = {value}, max = {value} }}]\n"
    )
}

/// A lit cellar: the player beside packed earth (E) to dig, a kobold standing by.
fn affix_cellar() -> Scene {
    let fixtures = [
        (
            "prefix",
            "zz_hobnailed",
            "door_kick",
            "kick",
            "\"boots\"",
            4,
        ),
        (
            "prefix",
            "zz_delving",
            "dig_percent",
            "digging",
            "\"tool\"",
            50,
        ),
        (
            "suffix",
            "zz_sustenance",
            "hunger",
            "hunger",
            "\"ring\"",
            30,
        ),
        (
            "suffix",
            "zz_wariness",
            "trap_damage",
            "traps",
            "\"boots\"",
            40,
        ),
        (
            "suffix",
            "zz_health",
            "disease_check",
            "disease",
            "\"ring\"",
            3,
        ),
    ];
    let mut place = scene("#######\n#@E...#\n#.....#\n#k....#\n#######")
        .legend('E', "terrain = \"packed_earth\"")
        .legend('k', "creature = \"kobold\"")
        .start("hp = 100\nstats = { strength = 10 }")
        .at_peace();
    for (kind, id, effect, category, bases, value) in fixtures {
        let text = affix(kind, id, effect, category, bases, value);
        place = place.file(&format!("data/affixes/{id}.toml"), &text);
    }
    place
}

static CONTENT: std::sync::LazyLock<Arc<Content>> =
    std::sync::LazyLock::new(|| affix_cellar().content());

/// A human warrior in the cellar.
fn world() -> World {
    let spec: CharacterSpec = "human,warrior".parse().expect("a character");
    World::with_character(CONTENT.clone(), "scene", Some(7), Some(&spec)).expect("world")
}

/// The cellar with one `object` of the affix `id` at `value`, unidentified, worn by `who`.
fn wearing(who: fn(&World) -> ActorId, object: &str, id: &str, value: i32) -> World {
    let mut w = world();
    let who = who(&w);
    wear(&mut w, who, affixed(&CONTENT, object, &[(id, value)]));
    w
}

fn player(w: &World) -> ActorId {
    w.player_id()
}

fn kobold(w: &World) -> ActorId {
    actor_at(w, 1, 3)
}

#[test]
fn hobnailed_boots_kick_as_if_stronger_and_stop_when_taken_off() {
    let bare = world();
    let bare = bare.kick_force(bare.state.player);
    let mut w = wearing(player, "leather_boots", "zz_hobnailed", 4);
    assert_eq!(w.kick_force(w.state.player), bare + 4);
    take(&mut w, "lockbreaker");
    let both = w.kick_force(w.state.player);
    act(&mut w, "remove:feet");
    assert_eq!(
        w.kick_force(w.state.player),
        both - 4,
        "beside Lockbreaker's"
    );
}

#[test]
fn a_delving_pick_axe_digs_faster() {
    let dig = |pick: Stack| {
        let mut w = world();
        w.learn_mining();
        let me = w.player_id();
        wear(&mut w, me, pick);
        act(&mut w, "dig:E").elapsed.as_seconds()
    };
    let plain = dig(Stack::one(CONTENT.object_id("pick_axe").expect("pick")));
    let delving = dig(affixed(&CONTENT, "pick_axe", &[("zz_delving", 50)]));
    // Half again the work a turn: two thirds the time.
    assert!(plain > 0);
    assert_eq!(delving, plain * 2 / 3);
}

#[test]
fn a_ring_of_sustenance_slows_hunger_and_keeps_the_pace_above_zero() {
    let before = world().hunger_percent();
    let mut w = wearing(player, "gold_ring", "zz_sustenance", 30);
    assert_eq!(w.hunger_percent(), before * 70 / 100);
    let me = w.player_id();
    let more = affixed(&CONTENT, "gold_ring", &[("zz_sustenance", 170)]);
    wear(&mut w, me, more);
    assert_eq!(w.hunger_percent(), 1);
}

/// What a trap's 20 piercing damage takes from `who`, given hit points enough that nothing of it is
/// cut short by dying.
fn trapped(w: &mut World, who: ActorId) -> i32 {
    let content = w.content.clone();
    let trap = w.content().trap_id("arrow").expect("a trap");
    let kind = w.content().damage_type_id("piercing");
    if let Some(actor) = w.state.actors.get_mut(&who) {
        actor.edit(&content).hp_base += 100;
        actor.hp += 100;
    }
    let hp = w.state.actors[&who].hp;
    let at = w.state.actors[&who].pos;
    w.trap_hurts(
        trap,
        who,
        (at, false),
        Damage::new(20, kind),
        &mut Vec::new(),
    );
    hp - w.state.actors[&who].hp
}

#[test]
fn wariness_and_trap_sense_soften_traps_by_at_most_three_quarters() {
    let hurt = |mut w: World, sense: bool| {
        if sense {
            take(&mut w, "trap_sense");
        }
        let me = w.player_id();
        trapped(&mut w, me)
    };
    let wary = |percent| wearing(player, "leather_boots", "zz_wariness", percent);
    assert_eq!(hurt(world(), false), 20);
    assert_eq!(hurt(wary(40), false), 12, "40 % less");
    let sense = hurt(world(), true);
    assert_eq!(hurt(wary(10), true), sense - 2, "10 % more of 20");
    assert_eq!(hurt(wary(90), true), 5, "held to 75 %");
}

#[test]
fn a_kobold_in_boots_of_wariness_is_hurt_less_by_traps() {
    let mut w = wearing(kobold, "leather_boots", "zz_wariness", 40);
    let k = kobold(&w);
    assert_eq!(trapped(&mut w, k), 12);
}

#[test]
fn a_ring_of_health_adds_to_every_disease_check_of_whoever_wears_it() {
    for who in [player, kobold] {
        let (bare, ringed) = (world(), wearing(who, "gold_ring", "zz_health", 3));
        for stat in [Stat::Toughness, Stat::Strength] {
            let check = |w: &World| w.disease_modifier(&w.state.actors[&who(w)], stat);
            assert_eq!(check(&ringed), check(&bare) + 3, "{stat:?}");
        }
    }
}

/// A pick-axe that digs faster (one with a `dig_percent` affix: Delving or the fixture) as loot
/// finds one at item level 3, on a stream rigged to find one.
fn delving_pick() -> Stack {
    let pick = CONTENT.object_id("pick_axe").expect("pick");
    let digs = |s: &Stack| {
        s.object == pick
            && (s.magic().expect("magic").rolled(&CONTENT).iter())
                .any(|r| r.def.effect == crate::content::Effect::DigPercent)
    };
    let found = |rng: &mut Rng| crate::test_support::found(&CONTENT, rng, 3, LootGrade::Magic);
    let mut rng =
        crate::test_support::rigged_stream("affix_utility", |r| found(r).is_some_and(|s| digs(&s)));
    found(&mut rng).expect("a Delving pick-axe")
}

#[test]
fn a_magic_pick_axe_rolls_only_what_a_tool_may() {
    let found = delving_pick();
    let pick = CONTENT.object(found.object);
    let magic = found.magic().expect("magic");
    assert!((magic.rolled(&CONTENT).iter()).all(|r| may_roll(
        &CONTENT,
        r.def,
        ItemKind::Tool,
        pick
    )));
}

#[test]
fn a_magic_pick_axe_shows_no_numbers() {
    assert!(Numbers::of(&delving_pick(), &CONTENT).is_empty());
}

#[test]
fn a_magic_pick_axes_description_gives_its_power() {
    let lines: Vec<String> = (describe::lines(&delving_pick(), &CONTENT).into_iter())
        .map(|l| l.english(&CONTENT))
        .collect();
    assert!(lines.contains(&"Digs at 10".to_string()), "{lines:?}");
}
