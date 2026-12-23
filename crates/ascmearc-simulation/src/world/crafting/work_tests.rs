//! Long work and what is heard meanwhile: a calm sound (`noise::SoundKind::calm`:
//! townsfolk's footsteps out of sight) is said but does not stop the work; a fight heard does.
//! And the stat each work trains at its end.

use super::rigged::at_bench;
use super::work::{Begun, stat_of};
use crate::geom::Dir;
use crate::object::Stack;
use crate::stats::Stat::{self, Dexterity, Intelligence, Strength, Willpower};
use crate::test_support::{
    gives, gives_pieces, gives_stack, replays_and_saves, run as apply, scene, texts, trained, wear,
};
use crate::world::*;

/// A cottar walks back and forth round the corner from the player, out of sight but in earshot.
const YARD: &str = "\
#####
#c..#
###.#
#@..#
#####
";

/// A kobold and one of the arena's rats fight round the corner from the player.
const PIT: &str = "\
#####
#kr.#
###.#
#@..#
#####
";

/// The built-in content on `map`; the player (a witch) carries two sprigs of moonwort.
fn world(map: &str) -> World {
    let mut w = scene(map)
        .level("ambient = [120, 120, 120, 0]")
        .legend('c', "creature = \"cottar\", route = \"E1 W1\"")
        .legend('k', "creature = \"kobold\"")
        .legend('r', "creature = \"rat\", faction = \"arena_rats\"")
        .start("character = { race = \"human\", class = \"witch\" }")
        .seed(3)
        .world();
    let content = w.content().clone();
    let me = w.player_mut();
    me.edit(&content).hp_base = 1000;
    me.hp = 1000;
    me.edit(&content).inventory.set_stacks(Vec::new(), &content);
    let moonwort = w.content.object_id("moonwort").expect("moonwort");
    let mut stack = Stack::one(moonwort);
    stack.count = 2;
    w.edit_player().inventory.push(stack, &content);
    w
}

#[test]
fn footsteps_heard_are_said_and_the_work_goes_on() {
    let mut w = world(YARD);
    let start = w.state.time;
    apply(&mut w, "craft:potion_of_healing");
    let said = texts(&w);
    assert!(
        said.iter().any(|m| m.contains("hear footsteps")),
        "the cottar is heard: {said:?}"
    );
    assert!(
        !said.iter().any(|m| m.contains("put down your work")),
        "{said:?}"
    );
    assert_eq!(w.state.time.since(start).as_seconds(), 1200, "{said:?}");
    // The cottar was only heard, never seen.
    let cottar = w.content.creature_id("cottar").expect("cottar");
    assert!(w.perception().actors().iter().all(|a| a.creature != cottar));
    // The footsteps (and the cottar's muttering) pass the message line by, but for the
    // last stretch's, read with the end; the work's own lines never do.
    let log = w.messages();
    let all: Vec<_> = log.iter().collect();
    assert!(all.iter().any(|m| m.passing), "{said:?}");
    for m in &all {
        assert!(
            !m.passing || m.text.contains("hear footsteps") || m.text.contains("hear a voice"),
            "{}",
            m.text
        );
    }
    assert!(!all.last().expect("a message").passing);
}

#[test]
fn a_fight_heard_stops_the_work() {
    let mut w = world(PIT);
    let start = w.state.time;
    apply(&mut w, "craft:potion_of_healing");
    let said = texts(&w);
    assert!(said.iter().any(|m| m.contains("hear fighting")), "{said:?}");
    assert!(
        said.last()
            .is_some_and(|m| m.ends_with("you put down your work.")
                || m.starts_with("You put down your work")),
        "{said:?}"
    );
    assert!(w.state.time.since(start).as_seconds() < 1200, "{said:?}");
}

#[test]
fn work_through_footsteps_replays() {
    let w = World::new(world(YARD).content, "scene", Some(3)).expect("world");
    let (w, _) = replays_and_saves(w, "rest:1h wait");
    assert!(texts(&w).iter().any(|m| m.contains("hear footsteps")));
}

/// One trained in every craft, beside an anvil, carrying `pack` (a piece of a material as
/// `piece:<material>`, a loose ruby as `ruby:<cut>`, what is in hand as `held:<object>`, the
/// damaged as `damaged:<object>`).
fn maker(pack: &[&str]) -> World {
    let bench = scene("#####\n#.A.#\n#.@.#\n#...#\n#####")
        .level("ambient = [120, 120, 120, 0]")
        .legend('A', "terrain = \"anvil\"");
    let mut w = at_bench(bench, false, 1);
    for skill in [
        "alchemy",
        "enchanting",
        "jewelcraft",
        "metalcraft",
        "woodcraft",
    ] {
        trained(&mut w, skill, Some(200));
    }
    trained(&mut w, "disable_device", Some(200));
    let content = w.content.clone();
    for &thing in pack {
        match thing.split_once(':') {
            Some(("piece", material)) => {
                gives_pieces(&mut w, material, 1);
            }
            Some(("ruby", cut)) => {
                let gems = content.gems();
                let cutting = crate::content::Cutting {
                    size: gems.size_id("large").expect("large"),
                    cut: gems.cut_id(cut).expect(cut),
                };
                let ruby = content.material_id("ruby").expect("ruby");
                let part = crate::item_parts::ItemPart::gem(&content, None, ruby, cutting);
                gives_stack(&mut w, Stack::one(gems.object).with_parts(vec![part]));
            }
            Some(("held", object)) => {
                let me = w.state.player;
                wear(
                    &mut w,
                    me,
                    Stack::one(content.object_id(object).expect(object)),
                );
            }
            Some((_, object)) => {
                let mut stack = Stack::one(content.object_id(object).expect(object));
                let mut worked = crate::magic::Worked::default();
                worked.damage(crate::content::ItemHarm::Rust);
                stack.set_worked(worked);
                gives_stack(&mut w, stack);
            }
            None => {
                gives(&mut w, thing, 1);
            }
        }
    }
    w
}

/// What `recipe` made of `picks` of the pack begins.
fn craft(recipe: &'static str, picks: &'static [usize]) -> impl Fn(&World) -> Begun {
    move |w| {
        let picks: Vec<_> = picks.iter().map(|&p| Some(p)).collect();
        w.plan_craft(recipe, &picks)
    }
}

/// Every work trains the stat its check is made with: its profession's, or its material's.
#[test]
fn each_work_trains_its_professions_stat() {
    type Begins = Box<dyn Fn(&World) -> Begun>;
    let rows: [(&[&str], Begins, Stat); 14] = [
        (
            &["glowcap"; 3],
            Box::new(craft("potion_of_sustenance", &[])),
            Intelligence,
        ),
        (&["ruby:uncut"], Box::new(craft("cut", &[0])), Dexterity),
        (
            &["long_sword", "ruby:fine"],
            Box::new(craft("set", &[0, 1])),
            Dexterity,
        ),
        (
            &["long_sword", "crystal_red"],
            Box::new(craft("kindle", &[0, 1])),
            Willpower,
        ),
        (
            &["knife", "piece:flint"],
            Box::new(craft("knife_by_hand", &[1])),
            Dexterity,
        ),
        (&["piece:steel"], Box::new(craft("knife", &[0])), Strength),
        (
            &["piece:iron"],
            Box::new(craft("iron_ring", &[0])),
            Dexterity,
        ),
        (
            &["held:short_bow", "arrowhead", "piece:hardwood", "knife"],
            Box::new(craft("arrows", &[1, 2])),
            Dexterity,
        ),
        (&["long_sword"], Box::new(|w| w.plan_temper(0)), Strength),
        (
            &["short_bow", "knife"],
            Box::new(|w| w.plan_whittle(0)),
            Dexterity,
        ),
        (
            &["piece:steel"],
            Box::new(|w| w.plan_field_forge(Some(Dir::E))),
            Strength,
        ),
        (
            &["damaged:long_sword"],
            Box::new(|w| w.plan_make_do(Some(0))),
            Strength,
        ),
        (
            &["damaged:short_bow"],
            Box::new(|w| w.plan_make_do(Some(0))),
            Dexterity,
        ),
        (
            &["arrow"; 3],
            Box::new(|w| w.plan_rig("tripwire", Some(Dir::E))),
            Dexterity,
        ),
    ];
    for (pack, begins, stat) in rows {
        let mut w = maker(pack);
        let begun = begins(&w);
        let spent = w.set_to(begun);
        assert_eq!(stat_of(&w, spent), Some(stat), "{pack:?}: {:?}", texts(&w));
    }
}
