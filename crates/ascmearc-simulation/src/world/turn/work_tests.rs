//! Long work and what is heard meanwhile: a calm sound (`noise::SoundKind::calm`:
//! townsfolk's footsteps out of sight) is said but does not stop the work; a fight heard does.
//! And the stat each work trains at its end.

use super::work::{Begun, stat_of};
use super::work_on::rotting_loaf;
use crate::geom::Dir;
use crate::object::Stack;
use crate::stats::Stat::{self, Dexterity, Intelligence};
use crate::test_support::{
    gives, gives_stack, object, pack_names, replays_and_saves, run as apply, scene, texts, trained,
    wear,
};
use crate::world::turn::rigged::at_bench;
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
    let (w, _) = replays_and_saves(w, "rest wait");
    assert!(texts(&w).iter().any(|m| m.contains("hear footsteps")));
}

/// The stack worked on is followed when one ahead of it in the pack rots away meanwhile.
#[test]
fn a_stack_ahead_rotting_away_leaves_the_work_its_own() {
    let mut w = maker(&[]);
    let (loaf, oil) = (rotting_loaf(&w), object(&w, "flask_of_oil"));
    gives_stack(&mut w, loaf);
    gives(&mut w, "arrow", 12);
    gives(&mut w, "flask_of_oil", 1);
    w.learn_scroll(oil);
    apply(&mut w, "craft:flaming_arrows:b");
    let left = pack_names(&w);
    assert!(left.iter().any(|n| n.contains("flaming arrow")), "{left:?}");
    assert!(!left.iter().any(|n| n.contains("bread")), "{left:?}");
}

/// One trained in every craft, carrying `pack` (a loose ruby as `ruby:<cut>`, what is in hand as
/// `held:<object>`).
fn maker(pack: &[&str]) -> World {
    let bench = scene("#####\n#...#\n#.@.#\n#...#\n#####").level("ambient = [120, 120, 120, 0]");
    let mut w = at_bench(bench, false, 1);
    for skill in ["alchemy", "jewelcraft", "woodcraft", "disable_device"] {
        trained(&mut w, skill, Some(200));
    }
    let content = w.content.clone();
    for &thing in pack {
        match thing.split_once(':') {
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
            Some((_, object)) => {
                let held = Stack::one(content.object_id(object).expect(object));
                let me = w.state.player;
                wear(&mut w, me, held);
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

/// Every work trains the stat its check is made with.
#[test]
fn each_work_trains_its_professions_stat() {
    type Begins = Box<dyn Fn(&World) -> Begun>;
    let rows: [(&[&str], Begins, Stat); 5] = [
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
            &["held:short_bow", "billet", "knife"],
            Box::new(craft("arrows", &[])),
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
