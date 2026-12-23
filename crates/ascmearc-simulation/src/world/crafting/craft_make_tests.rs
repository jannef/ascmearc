//! Making a generic recipe (docs/dev/items.md "Making a recipe"): the grades by
//! margin and the extremes, the stock a part takes by weight, each grade's `Worked`, the failure's half
//! of the stock back, Temper refusing a crafted Masterwork, an item with no aspect always plain,
//! the wizard's steps and the dialog's plan, the refusals with no time, the hour's work end to
//! end with its mark, and an interruption that spends nothing.

use super::craft_make::make_out_for_test;
use super::rigged::bare;
use crate::object::Stack;
use crate::skills::SkillId;
use crate::test_support::{
    gives_pieces, last_text as said, pack_names, recipe, refuses, run as apply, scene, trained,
};
use crate::world::*;

/// A forge with its anvil at (5, 2), the player beside it at (4, 3), and at `k` a kobold, when
/// asked for.
const ROOM: &str = "\
###########
#.........#
#....A....#
#...@.....#
#.........#
#.......k.#
###########
";

/// The built-in content with [`ROOM`] and a ring of metal stock (no aspect) to forge; the kobold
/// only with `kobold`. The player (a craftsperson) carries nothing and has Metalcraft 50.
fn world(kobold: bool) -> World {
    let k = match kobold {
        true => "creature = \"kobold\"",
        false => "terrain = \"floor\"",
    };
    let mut w = scene(ROOM)
        .level("ambient = [120, 120, 120, 0]\n[[room]]\neffect = \"forge\"\narea = [0, 0, 10, 6]")
        .legend('A', "terrain = \"anvil\"")
        .legend('k', k)
        .start("character = { race = \"dwarf\", class = \"craftsperson\" }")
        .file(
            "data/recipes/metalcraft/ring.toml",
            "[[recipe]]\nid = \"ring\"\nresult = { object = \"iron_ring\" }\ndifficulty = 5\n\
         seconds = 600\nstation = \"anvil\"\n[recipe.parts]\nmain = \"stock\"\n",
        )
        .world();
    bare(&mut w);
    trained(&mut w, "metalcraft", Some(50));
    w
}

fn metalcraft(w: &World) -> SkillId {
    w.content.skill_id("metalcraft").expect("metalcraft")
}

/// A loose `gem` of the plain size, cut `cut`, at the end of the pack.
fn gem(w: &mut World, gem: &str, cut: &str) {
    let content = w.content.clone();
    let gems = content.gems();
    let mut cutting = gems.plain();
    cutting.cut = gems.cut_id(cut).expect(cut);
    let m = content.material_id(gem).expect(gem);
    let part = crate::item_parts::ItemPart::gem(&content, None, m, cutting);
    let stack = Stack::one(gems.object).with_parts(vec![part]);
    w.edit_player().inventory.push(stack, &content);
}

fn last(w: &World) -> &Stack {
    w.state
        .player()
        .inventory
        .last()
        .expect("something carried")
}

#[test]
fn the_margin_alone_sets_the_grade() {
    let content = crate::test_support::builtin();
    let settings = content.recipes().settings();
    let grade = |margin| grade(settings, margin);
    let (fine, marvellous, masterwork) = (settings.fine, settings.marvellous, settings.masterwork);
    assert_eq!(grade(-1), Grade::Failed);
    assert_eq!(grade(0), Grade::Plain);
    assert_eq!(grade(fine - 1), Grade::Plain);
    assert_eq!(grade(fine), Grade::Fine);
    assert_eq!(grade(marvellous - 1), Grade::Fine);
    assert_eq!(grade(marvellous), Grade::Marvellous);
    assert_eq!(grade(masterwork - 1), Grade::Marvellous);
    assert_eq!(grade(masterwork), Grade::Masterwork);
}

/// A part takes its share of the base's weight, counted in pieces: a variant as many of its own
/// lighter ones, a hide being eight pieces' worth, and never less than one.
#[test]
fn a_part_takes_its_share_of_the_bases_weight_in_pieces() {
    let content = scene("")
        .edit(
            "data/objects/buckler.toml",
            "weight = 1500",
            "weight = 4000",
        )
        .edit("data/objects/spear.toml", "weight = 1800", "weight = 5000")
        .content();
    let need = |id: &str, part, material: &str, batch| {
        let recipe = content.recipe(content.recipes().id(id).expect(id));
        let material = content.material_id(material).expect(material);
        super::craft_make::stock_need(&content, recipe, part, material, batch)
    };
    for (id, part, material, batch, pieces) in [
        ("buckler", 0, "iron", 1, 8),
        ("buckler", 0, "mithril", 1, 8),
        ("buckler_by_hand", 0, "leather", 1, 1),
        ("buckler_by_hand", 0, "leather", 3, 3),
        // The head is a fifth, the haft the rest.
        ("spear", 0, "iron", 1, 2),
        ("spear", 0, "iron", 2, 4),
        ("spear", 1, "wood", 1, 20),
        ("javelin", 0, "iron", 1, 1),
    ] {
        let got = need(id, part, material, batch);
        assert_eq!(got, Some(pieces), "{batch} {id}, part {part} of {material}");
    }
    // No piece is made of paper.
    assert_eq!(need("buckler", 0, "paper", 1), None);
}

#[test]
fn each_grade_is_a_worked_item_with_attempts_equal_to_its_improvements() {
    for (margin, improvements, name, words) in [
        (5, 0, "a short sword", "You have made a short sword."),
        (6, 1, "a Fine short sword", "This is a Fine short sword."),
        (
            12,
            2,
            "a Marvellous short sword",
            "This is a Marvellous short sword!",
        ),
        (
            20,
            3,
            "a Masterwork short sword",
            "You have made a Masterwork short sword!",
        ),
    ] {
        let mut w = world(false);
        gives_pieces(&mut w, "steel", 2);
        make_out_for_test(&mut w, "short_sword", &[Some(0), None], margin);
        assert_eq!(said(&w), words);
        assert_eq!(pack_names(&w), [name], "the ingots spent");
        let made = last(&w);
        assert!(made.is_identified());
        match improvements {
            0 => assert_eq!(made.worked(), None),
            n => {
                let worked = made.worked().expect("worked");
                assert_eq!(worked.improved.len(), n);
                assert_eq!(worked.attempts, n as u8);
            }
        }
    }
}

#[test]
fn a_crafted_fine_item_is_a_once_tempered_one_and_a_masterwork_cannot_be_tempered() {
    let mut w = world(false);
    gives_pieces(&mut w, "steel", 4);
    make_out_for_test(&mut w, "short_sword", &[Some(0), None], 6);
    let fine = last(&w).worked().expect("worked").attempts;
    assert_eq!(w.content.temper().against(fine), 13 + 2);
    make_out_for_test(&mut w, "short_sword", &[Some(0), None], 25);
    let at = w.state.player().inventory.len() - 1;
    assert!(!super::temper::workable(&w.content, last(&w)));
    refuses(
        &mut w,
        &Action::Temper { item: at },
        "It can be made no finer.",
    );
}

#[test]
fn a_failure_makes_nothing_and_gives_half_the_stock_back_and_the_gem_whole() {
    let mut w = world(false);
    trained(&mut w, "metalcraft", Some(60));
    gives_pieces(&mut w, "steel", 7);
    gem(&mut w, "ruby", "fair");
    make_out_for_test(&mut w, "great_sword", &[Some(0), Some(1)], -1);
    assert_eq!(
        said(&w),
        "The blade comes out brittle and you break it up for the metal."
    );
    // Seven ingots' worth: half is three and a half, four by the piece's rounding.
    assert_eq!(pack_names(&w), ["4 steel ingots", "a ruby"]);
    // A failure by far fails the same (a recipe with no `fumble` object has no worse).
    let mut w = world(false);
    gives_pieces(&mut w, "steel", 2);
    make_out_for_test(&mut w, "short_sword", &[Some(0), None], -30);
    assert_eq!(pack_names(&w), ["a steel ingot"]);
}

#[test]
fn an_item_with_no_aspect_comes_out_plain_whatever_the_margin() {
    type Stock<'a> = &'a [(&'a str, u32)];
    let rows: [(&str, Stock, &str); 6] = [
        ("ring", &[("steel", 1)], "a steel ring"),
        ("lantern", &[("iron", 1)], "a lantern"),
        ("pick_axe", &[("iron", 6)], "a pick-axe"),
        ("lute", &[("wood", 8), ("sinew", 1)], "a lute"),
        ("hide_tunic", &[("leather", 1)], "a hide tunic"),
        ("clogs", &[("wood", 5)], "a pair of clogs"),
    ];
    for (recipe, stock, name) in rows {
        let mut w = world(false);
        for &(material, count) in stock {
            gives_pieces(&mut w, material, count);
        }
        let picks: Vec<_> = (0..stock.len()).map(Some).collect();
        make_out_for_test(&mut w, recipe, &picks, 30);
        assert_eq!(said(&w), format!("You have made {name}."));
        assert_eq!(last(&w).worked(), None, "{recipe}");
    }
}

#[test]
fn the_wizard_steps_offer_what_fits_and_the_plan_names_the_item() {
    let mut w = world(false);
    let content = w.content.clone();
    gives_pieces(&mut w, "steel", 1);
    gives_pieces(&mut w, "mithril", 3);
    gem(&mut w, "ruby", "fair");
    gem(&mut w, "emerald", "uncut");
    let wood = w.content.material_id("hardwood").expect("hardwood");
    let billet = crate::piece::make(&w.content, wood, 5).expect("billets");
    w.edit_player().inventory.push(billet, &content);
    let view = w.perception();
    let steps = view.craft_steps(recipe(&w, "long_sword"));
    #[allow(clippy::type_complexity)]
    let shown: Vec<(String, bool, Vec<(usize, u32, bool)>)> = (steps.iter())
        .map(|s| {
            let options = s
                .options
                .iter()
                .map(|o| (o.at, o.takes, o.enough))
                .collect();
            (s.label_en().to_string(), s.optional, options)
        })
        .collect();
    // The blade: the steel (too few) and the mithril, never the wood; the pommel: the cut ruby,
    // never the uncut emerald.
    assert_eq!(
        shown,
        [
            (
                "blade".to_string(),
                false,
                vec![(0, 3, false), (1, 3, true)]
            ),
            ("pommel".to_string(), true, vec![(2, 1, true)]),
        ]
    );
    let plan = view
        .craft_plan_en(recipe(&w, "long_sword"), &[Some(1), Some(2)])
        .expect("a plan");
    assert_eq!(plan.verb, "Forge");
    assert_eq!(plan.name, "a ruby-pommelled mithril long sword");
    assert_eq!(plan.uses, "3 mithril ingots and the ruby");
    assert_eq!(plan.station, Some(crate::lang::Phrase::id("terrain:anvil")));
    assert_eq!(plan.time, "about 1 hour");
    // The rules' refusals, as the dialog would hear them.
    let refused = |picks: &[Option<usize>]| view.craft_plan_en(recipe(&w, "long_sword"), picks);
    assert_eq!(
        refused(&[Some(0)]).err().as_deref(),
        Some("You have too few of those.")
    );
    assert_eq!(
        refused(&[Some(4)]).err().as_deref(),
        Some("That will not do for the blade.")
    );
    assert_eq!(
        refused(&[Some(1), Some(3)]).err().as_deref(),
        Some("Only a cut gem can be set.")
    );
    assert_eq!(
        refused(&[]).err().as_deref(),
        Some("You must choose the blade.")
    );
    assert_eq!(
        refused(&[Some(9)]).err().as_deref(),
        Some("You carry no such thing.")
    );
}

#[test]
fn forging_takes_its_time_spends_the_stock_at_the_end_and_may_mark_metalcraft() {
    let mut w = world(false);
    // The ruby's work is on the check too: a smith sure of it.
    trained(&mut w, "metalcraft", Some(200));
    gives_pieces(&mut w, "steel", 3);
    gem(&mut w, "ruby", "fair");
    let start = w.state.time;
    apply(&mut w, "craft:short_sword:a,b");
    assert_eq!(w.state.time.since(start).as_seconds(), 3600);
    let names = pack_names(&w);
    assert_eq!(names[0], "a steel ingot");
    assert!(
        names[1].ends_with("ruby-pommelled short sword"),
        "{names:?}"
    );
    assert!(last(&w).is_identified());
    let marks = w
        .state
        .player()
        .skills
        .get(metalcraft(&w))
        .expect("trained")
        .marks;
    assert!(marks > 0);
}

/// The first training stream under which a ring forged to its end, from a steel ingot, gives
/// Strength its mark (40 % a time): the stream for a test of whether the mark is given.
fn marking_stream() -> crate::rng::Rng {
    use crate::stats::Stat;
    (0..1000u64)
        .map(crate::rng::Rng::training)
        .find(|training| {
            let mut w = world(false);
            gives_pieces(&mut w, "steel", 1);
            w.state.training = training.clone();
            let before = w.state.player().rare().stat_marks[Stat::Strength];
            apply(&mut w, "craft:ring:a");
            w.state.player().rare().stat_marks[Stat::Strength] > before
        })
        .expect("a stream under which the forging marks Strength")
}

/// The end of the work trains the stat it is made with, and no other.
#[test]
fn forging_done_trains_strength_and_not_dexterity() {
    use crate::stats::Stat;
    let mut w = world(false);
    gives_pieces(&mut w, "steel", 1);
    w.state.training = marking_stream();
    let before = w.state.player().rare().stat_marks;
    apply(&mut w, "craft:ring:a");
    let after = w.state.player().rare().stat_marks;
    assert!(after[Stat::Strength] > before[Stat::Strength]);
    assert_eq!(after[Stat::Dexterity], before[Stat::Dexterity]);
}

/// Cut short, the work trains nothing, on the stream under which its end would.
#[test]
fn forging_cut_short_trains_nothing() {
    use crate::stats::Stat;
    let mut w = world(true);
    gives_pieces(&mut w, "steel", 1);
    w.state.training = marking_stream();
    let before = w.state.player().rare().stat_marks;
    apply(&mut w, "craft:ring:a");
    assert!(said(&w).contains("put down your work"), "{}", said(&w));
    assert_eq!(
        w.state.player().rare().stat_marks[Stat::Strength],
        before[Stat::Strength]
    );
}

#[test]
fn a_craft_is_refused_with_no_time_beyond_skill_away_from_the_anvil_or_without_the_stock() {
    let mut w = world(false);
    trained(&mut w, "metalcraft", Some(30));
    gives_pieces(&mut w, "steel", 7);
    for (text, words) in [
        ("craft:great_sword:a", "That is beyond your skill."),
        ("craft:dagger", "You must choose the metal."),
        ("craft:dagger:a,a", "Only a cut gem can be set."),
        ("craft:knife:a,a", "That is more than the work takes."),
    ] {
        refuses(&mut w, text, words);
    }
    apply(&mut w, "move:S");
    refuses(&mut w, "craft:dagger:a", "There is no anvil here.");
}

#[test]
fn an_interrupted_work_spends_only_time() {
    let mut w = world(true);
    gives_pieces(&mut w, "steel", 2);
    let start = w.state.time;
    apply(&mut w, "craft:short_sword:a");
    assert!(said(&w).ends_with("put down your work."), "{}", said(&w));
    assert!(w.state.time.since(start).as_seconds() < 3600);
    assert_eq!(pack_names(&w), ["2 steel ingots"]);
}

/// Stock used up from before what is worn leaves the worn thing where it was: the
/// equipment follows the stacks moving up a place, never pointing at the next stack along.
#[test]
fn stock_used_up_leaves_what_is_worn_on() {
    let mut w = world(false);
    let content = w.content.clone();
    gives_pieces(&mut w, "steel", 2);
    gem(&mut w, "ruby", "fair");
    let dagger = w.content.object_id("dagger").expect("dagger");
    w.edit_player().inventory.push(Stack::one(dagger), &content);
    apply(&mut w, "equip:main_hand:c");
    let main = w.content.slot_id("main_hand").expect("main hand");
    assert_eq!(w.state.player().equipment().get(main), Some(2));
    apply(&mut w, "craft:short_sword:a,b");
    let me = w.state.player();
    assert!(me.inventory.len() < 3, "{:?}", pack_names(&w));
    let held = me.equipment().get(main).map(|i| me.inventory[i].object);
    assert_eq!(held, Some(dagger), "{:?}", pack_names(&w));
    assert!(me.equipment().is_valid_for(&me.inventory, &w.content));
}

/// Forging with an ornament gem adds the gem's `work` to the difficulty, as Set does;
/// the stat is the chosen stock's (steel: Strength), through the one crafting modifier.
#[test]
fn an_ornament_gems_work_is_on_the_forging_check() {
    let mut w = world(false);
    trained(&mut w, "metalcraft", Some(60));
    gives_pieces(&mut w, "steel", 7);
    gem(&mut w, "ruby", "fair");
    let content = w.content.clone();
    let def = content.recipe(recipe(&w, "great_sword"));
    let ruby = content
        .material(content.material_id("ruby").expect("ruby"))
        .work;
    assert_eq!(ruby, 4);
    let strength = w.craft_check(crate::stats::Stat::Strength, metalcraft(&w));
    let plain = super::craft_make::recipe_check_for_test(&w, "great_sword", &[Some(0), None]);
    assert_eq!(plain, (strength, def.difficulty));
    let set = super::craft_make::recipe_check_for_test(&w, "great_sword", &[Some(0), Some(1)]);
    assert_eq!(set, (strength, def.difficulty + ruby));
}
