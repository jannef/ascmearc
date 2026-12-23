//! Rods: a rod in the missile weapon slot does its effect
//! for the user's mana (Channeler and Frugal caster cut it), reaching by the user's Willpower
//! (a ladder, as a spell's; the spell scaling design §7.5); sleep and
//! terror take creatures up to the rod's own level; no mana, no use; a rod type is unknown until used or identified; the effects dig, teleport,
//! and put to sleep or to flight; rod labels leave the scrolls' and wands' as they were.

use crate::stats::{PerStat, Stat, Stats};
use crate::talent::TalentMods;
use crate::test_support::{
    act, affixed, gives, here_mut, last, refused_files, replays_and_saves, rig_check, run,
    said_in_order, scene, severity, take, times_said_part, wear,
};
use crate::world::*;

/// The pack: a, a rod of digging; b, a rod of sleep; c, a rod of teleport other; d, a rod of
/// terror; e, a scroll of identify; f, a crossbow.
const PACK: &str = "carry = [\"rod_of_digging\", \"rod_of_sleep\", \"rod_of_teleport_other\", \
     \"rod_of_terror\", \"scroll_of_identify\", \"crossbow\"]";

/// A lit hall: the player (`@`) with two stone walls east of them, granite (`G`) beyond, and
/// two more stone walls beyond that; a rat (`r`) and an ogre (`o`) in the south.
const HALL: &str = "###############\n#.............#\n#..@##G##.....#\n#.............#\n\
                    #.......r.....#\n#.......o.....#\n###############\n";

fn world() -> World {
    world_of("rat", "ogre", &[])
}

/// The hall with creatures `south` at `r` and `farther` at `o`, and more content `extra`.
fn world_of(south: &str, farther: &str, extra: &[(&str, String)]) -> World {
    let mut place = scene(HALL)
        .legend('G', "terrain = \"granite\"")
        .legend('r', &format!("creature = \"{south}\""))
        .legend('o', &format!("creature = \"{farther}\""))
        .start(&format!("hp = 500\nmana = 40\n{PACK}"));
    for (path, text) in extra {
        place = place.file(path, text);
    }
    place.seed(3).world()
}

fn terrain_at(w: &World, x: i32, y: i32) -> String {
    let t = w.state.current().terrain.get(Pos::new(x, y)).copied();
    w.content.terrain(t.expect("in the level")).id.clone()
}

/// The creature of type `id`; its id.
fn creature(w: &World, id: &str) -> ActorId {
    (w.state.actors.values())
        .find(|a| a.id != w.state.player && w.content.creature(a.creature).id == id)
        .map(|a| a.id)
        .expect(id)
}

/// Puts actor `id` at (x, y) with plenty of hit points.
fn stand(w: &mut World, id: ActorId, x: i32, y: i32) {
    let content = w.content.clone();
    let actor = w.state.actors.get_mut(&id).expect("an actor");
    actor.pos = Pos::new(x, y);
    actor.hp = 1000;
    actor.edit(&content).hp_base = 1000;
    *w.perception = w.computed_perception();
}

/// Whether the player has been told `line`, or a line that holds it.
fn told(w: &World, line: &str) -> bool {
    times_said_part(w, line) > 0
}

#[test]
fn a_rod_of_digging_breaks_a_line_for_mana_and_names_itself() {
    let mut w = world();
    let first = w.lore().describe(&w.state.player().inventory[0]);
    assert!(first.ends_with(" rod"), "{first}");
    run(&mut w, "equip:missile_weapon:a");
    let mana = w.state.player().mana;
    let out = act(&mut w, "fire:12,2");
    assert!(out.took_turn);
    assert_eq!(w.state.player().mana, mana - 6, "the rod's cost, no charge");
    // Reach 3 at average Willpower: the two stone walls give way, the granite stops the line, and
    // the wall beyond it stands.
    assert_eq!(terrain_at(&w, 4, 2), "rubble");
    assert_eq!(terrain_at(&w, 5, 2), "rubble");
    assert_eq!(terrain_at(&w, 6, 2), "granite");
    assert_eq!(terrain_at(&w, 7, 2), "wall");
    let name = first.split_once(' ').expect("an article").1;
    said_in_order(
        &w,
        &format!("You zap the {name}."),
        "It is a rod of digging.",
    );
    assert!(told(&w, "The stone crumbles away before you."));
    let stack = &w.state.player().inventory[0];
    assert_eq!(w.lore().describe(stack), "a rod of digging");
    assert!(w.lore().knows(stack));
    assert!(
        out.events
            .iter()
            .any(|e| matches!(e, Event::WallBroken { .. }))
    );
}

#[test]
fn without_the_mana_a_rod_does_nothing_and_takes_no_time() {
    let mut w = world();
    run(&mut w, "equip:missile_weapon:a");
    w.player_mut().mana = 5;
    let out = act(&mut w, "fire:12,2");
    assert!(!out.took_turn);
    assert_eq!(w.state.player().mana, 5);
    assert_eq!(terrain_at(&w, 4, 2), "wall");
    assert_eq!(last(&w), "You have not the mana to use it.");
    // Nor is the type learned by a use that never happened.
    assert!(!w.lore().is_identified(w.state.player().inventory[0].object));
}

/// Gives the player `willpower`, every other score 14.
fn set_willpower(w: &mut World, willpower: u8) {
    let mut scores = PerStat::splat(14);
    scores[Stat::Willpower] = willpower;
    w.edit_player().stats = Stats::new(scores, PerStat::splat(40));
}

#[test]
fn a_rods_cost_and_reach_are_told_once_its_type_is_known() {
    let mut w = world();
    assert_eq!(w.perception().own_rod(0), None);
    run(&mut w, "identify:a");
    assert!(w.perception().own_rod(0).is_some());
}

#[test]
fn reach_climbs_the_willpower_ladder_and_reads_no_level() {
    let mut w = world();
    let content = w.content.clone();
    let digging = content.rod_effect(content.rod_effect_index("digging").expect("digging"));
    let mut reach_at = |willpower: u8| {
        set_willpower(&mut w, willpower);
        w.state.player().rod_reach(digging)
    };
    let [low, base, top, past] = [1, 10, 40, 41].map(&mut reach_at);
    assert!(low == base && base < top && top == past);
    let before = reach_at(18);
    assert!(base < before && before < top);
    let level = w.player_level();
    run(&mut w, "xp:100000");
    assert!(w.player_level() > level);
    set_willpower(&mut w, 18);
    assert_eq!(w.state.player().rod_reach(digging), before);
}

/// A plain creature of `id` at `level`, as a content file.
fn leveled(id: &str, level: u8) -> (&'static str, String) {
    let path = if level == 20 {
        "data/creatures/zz_twenty.toml"
    } else {
        "data/creatures/zz_twenty_one.toml"
    };
    let text = format!(
        "[[creature]]\nid = \"{id}\"\nname = \"{id}\"\nglyph = \"b\"\nfg = \"#ffffff\"\n\
         level = {level}\nweight = 30000\nfaction = \"vermin\"\n\
         stats = {{ willpower = 1 }}\n"
    );
    (path, text)
}

#[test]
fn rods_of_sleep_and_terror_take_creatures_up_to_their_own_level() {
    let extra = [leveled("brute_twenty", 20), leveled("brute_twenty_one", 21)];
    let mut w = world_of("brute_twenty", "brute_twenty_one", &extra);
    let twenty = creature(&w, "brute_twenty");
    let twenty_one = creature(&w, "brute_twenty_one");
    stand(&mut w, twenty, 6, 4);
    stand(&mut w, twenty_one, 6, 5);
    run(&mut w, "equip:missile_weapon:b");
    let out = act(&mut w, "fire:6,4");
    assert!(out.took_turn);
    assert!(w.asleep(twenty), "level 20");
    assert!(!w.asleep(twenty_one), "level 21");
    assert!(told(&w, "The brute_twenty is asleep."));
    assert!(told(&w, "The brute_twenty_one shrugs it off."));
    // Terror the same: the level-20 one is frightened, the level-21 one is not.
    run(&mut w, "remove:missile_weapon equip:missile_weapon:d");
    run(&mut w, "fire:6,4");
    let afraid = |w: &World, id: ActorId| severity(w, id, "frightened").is_some();
    assert!(afraid(&w, twenty));
    assert!(!afraid(&w, twenty_one));
}

#[test]
fn a_sleeper_takes_no_turns_until_it_is_woken() {
    let mut w = world();
    let (rat, ogre) = (creature(&w, "rat"), creature(&w, "ogre"));
    w.state.actors.remove(&ogre);
    stand(&mut w, rat, 6, 4);
    run(&mut w, "equip:missile_weapon:b");
    let out = act(&mut w, "fire:6,4");
    assert!(out.took_turn);
    assert!(told(&w, "The giant rat is asleep."));
    assert!(w.asleep(rat));
    let at = w.state.actors[&rat].pos;
    run(&mut w, "wait*3");
    assert_eq!(w.state.actors[&rat].pos, at);
    assert!(w.asleep(rat));
}

#[test]
fn a_burst_out_of_reach_is_refused_and_costs_nothing() {
    let mut w = world();
    run(&mut w, "equip:missile_weapon:d");
    let mana = w.state.player().mana;
    let out = act(&mut w, "fire:13,5");
    assert!(!out.took_turn);
    assert_eq!(w.state.player().mana, mana);
    assert_eq!(last(&w), "That is out of range.");
}

/// A creature of type `id` at (6, 4), its check against the rod of terror rigged to fail (`None`:
/// it makes none), once the rod has been used on it: whether it is frightened.
fn terrified(id: &str, difficulty: Option<i32>) -> bool {
    let mut w = world_of(id, "ogre", &[]);
    let them = creature(&w, id);
    stand(&mut w, them, 6, 4);
    run(&mut w, "equip:missile_weapon:d");
    if let Some(difficulty) = difficulty {
        let modifier = w.state.actors[&them].check_modifier(&w.content, Stat::Willpower);
        let label = format!("fear/rod/{}", w.state.actors.key(them));
        rig_check(&mut w, &label, modifier, difficulty, false);
    }
    run(&mut w, "fire:6,4");
    severity(&w, them, "frightened").is_some()
}

/// Terror is the fear rule's: a rat (vermin) has no mind to frighten.
#[test]
fn a_rod_of_terror_frightens_the_minded() {
    assert!(terrified("kobold", Some(17)));
    assert!(!terrified("rat", None));
}

#[test]
fn a_rod_of_teleport_other_sends_away() {
    let mut w = world();
    let rat = creature(&w, "rat");
    run(&mut w, "equip:missile_weapon:c");
    stand(&mut w, rat, 5, 3);
    crate::test_support::known(&mut w, rat);
    *w.perception = w.computed_perception();
    assert!(act(&mut w, "fire:5,3").took_turn);
    assert_ne!(w.state.actors[&rat].pos, Pos::new(5, 3), "sent elsewhere");
    assert!(told(&w, "The giant rat vanishes!"));
}

#[test]
fn a_bolt_that_meets_no_one_still_costs_its_mana_and_time() {
    let mut w = world();
    run(&mut w, "equip:missile_weapon:c");
    let mana = w.state.player().mana;
    assert!(act(&mut w, "fire:3,1").took_turn);
    assert!(w.state.player().mana < mana);
    assert!(told(&w, "The bolt strikes nothing."));
}

#[test]
fn a_rod_of_teleport_other_fails_where_teleports_do() {
    let mut w = world();
    let rat = creature(&w, "rat");
    let ogre = creature(&w, "ogre");
    w.state.actors.remove(&ogre);
    here_mut(&mut w).no_teleport = true;
    run(&mut w, "equip:missile_weapon:c");
    stand(&mut w, rat, 5, 3);
    crate::test_support::known(&mut w, rat);
    *w.perception = w.computed_perception();
    run(&mut w, "fire:5,3");
    // Not sent away: it is at most a step from where the bolt met it.
    let pos = w.state.actors[&rat].pos;
    assert!(pos.chebyshev(Pos::new(5, 3)) <= 1, "it stays: {pos:?}");
    assert!(told(&w, "flickers, and stays put"));
    assert!(!told(&w, "vanishes"));
}

#[test]
fn a_talents_percent_cuts_a_rods_cost_to_one_at_least() {
    let mut mods = TalentMods::default();
    mods.magic.rod_cost_percent = -25;
    assert_eq!((mods.magic.rod_cost(12), mods.magic.rod_cost(1)), (9, 1));
}

/// Channeler's cut is the base's, which Frugal caster's is taken from; the use spends it.
#[test]
fn channeler_cuts_a_rods_cost_before_frugal_caster() {
    let mut w = world();
    let content = w.content.clone();
    let rod = (content.object(w.state.player().inventory[2].object).rod).expect("a rod");
    let costs = |w: &World| {
        let me = w.state.player();
        (
            me.rod_base(&content, &rod).asked,
            me.rod_cost(&content, &rod),
        )
    };
    let plain = costs(&w).1;
    take(&mut w, "channeler");
    let (base, cost) = costs(&w);
    assert!(base == cost && cost < plain);
    take(&mut w, "frugal_caster");
    let (asked, cost) = costs(&w);
    assert!(asked == base && cost < base);
    run(&mut w, "equip:missile_weapon:c");
    let mana = w.state.player().mana;
    run(&mut w, "fire:3,1");
    assert_eq!(w.state.player().mana, mana - cost);
}

#[test]
fn a_stack_of_mana_cuts_never_takes_a_rod_below_half() {
    let mut w = world();
    let content = w.content().clone();
    let rod = (content.object(w.state.player().inventory[2].object).rod).expect("a rod");
    let plain = w.state.player().rod_cost(&content, &rod);
    // Channeler's quarter, Frugal caster's fifth, and a ring of Thrift's fifth.
    w.player_takes("channeler", None);
    w.player_takes("frugal_caster", None);
    let player = w.player_id();
    let ring = affixed(&content, "iron_ring", &[("of_thrift", 20)]);
    wear(&mut w, player, ring);
    let least = (plain * (100 - crate::talent::MAX_MANA_CUT) + 50) / 100;
    assert_eq!(w.state.player().rod_cost(&content, &rod), least);
}

#[test]
fn identifying_a_rod_tells_its_effect_and_cost() {
    let mut w = world();
    let appraised = |w: &World| {
        let stack = &w.state.player().inventory[1];
        let lines = crate::magic::describe::appraised(stack, w.lore(), Default::default());
        lines
            .iter()
            .map(|l| l.english(w.content()))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let text = appraised(&w);
    assert!(!text.contains("Holds") && !text.contains("mana"), "{text}");
    assert!(text.contains("what it does is unknown"), "{text}");
    assert!(act(&mut w, "read:e:b").took_turn);
    let stack = &w.state.player().inventory[1];
    assert_eq!(w.lore().describe(stack), "a rod of sleep");
    let text = appraised(&w);
    let mana = w.content.object(stack.object).rod.expect("a rod").mana;
    assert!(text.contains("Holds Sleep: "), "{text}");
    assert!(text.contains(&format!("Costs {mana} mana a use")), "{text}");
}

/// A rod, a wand, and a launcher share the missile weapon slot: what is in it alone is ready.
#[test]
fn what_is_in_the_missile_weapon_slot_alone_is_ready() {
    let mut w = world();
    gives(&mut w, "wand_of_fireball", 1);
    for (item, ready) in [
        ("a", (true, false, false)),
        ("f", (false, false, true)),
        ("g", (false, true, false)),
    ] {
        run(&mut w, &format!("equip:missile_weapon:{item}"));
        let (me, view) = (w.state.player(), w.perception());
        let rod = me.rod_item(&w.content).is_some();
        let wand = me.wand_item(&w.content).is_some();
        assert_eq!(
            (rod, wand, me.launcher(&w.content).is_some()),
            ready,
            "{item}"
        );
        assert_eq!(
            (view.ready_rod().is_some(), view.ready_wand().is_some()),
            (rod, wand)
        );
        run(&mut w, "remove:missile_weapon");
    }
}

#[test]
fn a_rod_used_and_known_replays_and_saves() {
    let (w, loaded) = replays_and_saves(world(), "equip:missile_weapon:a fire:12,2");
    let rod = w.state.player().inventory[0].object;
    assert!(w.lore().is_identified(rod) && loaded.lore().is_identified(rod));
}

#[test]
fn rod_data_is_checked() {
    refused_files(
        &[
            ("effect = \"flying\"\nmana = 3", "unknown rod effect `flying`"),
            ("effect = \"digging\"", "missing field `mana`"),
        ]
        .map(|(rod, message)| {
            let text = format!(
                "[[object]]\nid = \"test_rod\"\nname = \"test rod\"\nglyph = \"-\"\nfg = \"#ffffff\"\n\
                 class = \"rods\"\nmaterials = [\"iron\"]\nweight = 10\nvalue = 1\n\
                 slot = \"missile_weapon\"\n[object.rod]\n{rod}\n"
            );
            ("data/objects/test_rod.toml", text, message)
        }),
    );
}
