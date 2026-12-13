//! The Scholar, Grit, and Delver talents (#240): each changes the one rule it
//! names; Skill focus raises the chosen trained skill, past 100 too; Treasure hunter's
//! prerequisite is either of two.

use crate::action::Meal;
use crate::burden::Burden;
use crate::character::CharacterSpec;
use crate::content::{ContentFiles, Need};
use crate::damage::Damage;
use crate::hunger::Hunger;
use crate::magic::{LootGrade, loot};
use crate::noise::{self, Act};
use crate::object::Stack;
use crate::rng::Rng;
use crate::stats::{PerStat, Stats};
use crate::talent::{self, Candidate};
use crate::test_support::{CONTENT as BUILTIN, run, said};
use crate::world::skills::search::{Hidden, Look};
use crate::world::*;

/// A human warrior in the showcase, every score 14.
fn world() -> World {
    let spec: CharacterSpec = "human,male,warrior".parse().expect("a character");
    let mut w =
        World::with_character(BUILTIN.clone(), "showcase", Some(7), Some(&spec)).expect("world");
    w.edit_player().stats = Stats::new(PerStat::splat(14), PerStat::splat(40));
    w
}

/// A lit hall of `map` (`@` the player, `D` a training dummy that never fights back), the
/// player carrying `pack` (a scenario's `carry`) with a thousand hit points to spare.
fn hall(map: &str, pack: &str) -> World {
    let mut files = ContentFiles::builtin();
    // Reads without the check (`decipher_tests.rs` has it): these are about what a read does.
    files.remove("data/rules/decipher.toml");
    files.insert(
        "data/creatures/dummy.toml",
        "[[creature]]\nid = \"dummy\"\nname = \"training dummy\"\nglyph = \"D\"\n\
         fg = \"#806040\"\nweight = 30000\nfaction = \"peaceful\"\nbase_hp = 1000\n\
         training = { percent = 50, melee = 20, ranged = 40, breaks = 25 }\n",
    );
    files.insert(
        "levels/wits_hall.toml",
        &format!(
            "name = \"Hall\"\nambient = [255, 255, 255, 0]\nmap = '''\n{map}'''\n[legend]\n\
             \"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
             \"D\" = {{ terrain = \"floor\", creature = \"dummy\" }}\n"
        ),
    );
    files.insert(
        "scenarios/wits_hall.toml",
        &format!(
            "name = \"Hall\"\nstart_level = \"wits_hall\"\nseed = 7\nhp = 1000\ncarry = {pack}\n"
        ),
    );
    let content = Arc::new(Content::load(&files).expect("test content is valid"));
    World::new(content, "wits_hall", None).expect("world")
}

/// The player takes talent `id` (one rank more), without a level to pick it at.
fn give(world: &mut World, id: &str) {
    world.player_takes(id, None);
}

#[test]
fn scroll_savant_reads_in_half_the_time_and_is_spared_its_burst() {
    let pack = "[\"scroll_of_fireball*3\"]";
    let map = "#######\n#@D...#\n#######\n";
    let mut w = hall(map, pack);
    let me = w.state.player;
    let hp = w.state.actors[&me].hp;
    let plain = run(&mut w, "read:a:2,1").remove(0);
    assert!(w.state.actors[&me].hp < hp, "the burst caught the reader");
    let mut w = hall(map, pack);
    give(&mut w, "scroll_savant");
    assert!(w.perception().bursts_spare_me());
    let quick = run(&mut w, "read:a:2,1").remove(0);
    assert_eq!(w.state.actors[&me].hp, hp, "spared");
    assert!(
        said(&w).iter().any(|m| m.contains("training dummy")),
        "the dummy is caught still: {:?}",
        said(&w)
    );
    assert_eq!(quick.elapsed.as_seconds() * 2, plain.elapsed.as_seconds());
}

/// What is left of 20 scrolls of fireball, and whether the scroll was kept in words, after one
/// read by a reader with `talents`, the keeping draw (if they have one) rigged to `kept`.
fn read_once(talents: &[&str], kept: bool) -> (u32, bool) {
    let mut w = hall(
        "##########\n#@.......#\n##########\n",
        "[\"scroll_of_fireball*20\"]",
    );
    for talent in talents {
        give(&mut w, talent);
    }
    let keep = (w.state.player().talent_mods(w.content()).magic).scroll_kept;
    if keep > 0 {
        crate::test_support::rig(&mut w, "read/kept/player", |r| {
            r.chance(u32::from(keep)) == kept
        });
    }
    run(&mut w, "read:a:7,1");
    let left = w.state.player().inventory.first().map_or(0, |s| s.count);
    let told = said(&w).contains(&"The writing does not fade from the scroll.".to_string());
    (left, told)
}

#[test]
fn spell_recall_keeps_the_scroll_when_its_draw_wins() {
    assert_eq!(
        read_once(&["scroll_savant", "spell_recall"], true),
        (20, true)
    );
}

#[test]
fn spell_recall_uses_the_scroll_up_when_its_draw_loses() {
    assert_eq!(
        read_once(&["scroll_savant", "spell_recall"], false),
        (19, false)
    );
}

#[test]
fn the_scroll_savant_alone_keeps_no_scroll() {
    assert_eq!(read_once(&["scroll_savant"], true), (19, false));
}

#[test]
fn a_reader_without_the_talents_keeps_no_scroll() {
    assert_eq!(read_once(&[], true), (19, false));
}

/// The rarity (0 normal, 1 magic, 2 rare) of a find at item level 6 of at least `grade` made
/// from `rng` by a finder of `luck` (Treasure hunter's `rarity`).
fn rarity_found(luck: i32, grade: LootGrade, mut rng: Rng) -> Option<usize> {
    let finder = loot::Finder {
        rarity: luck,
        ..loot::Finder::NONE
    };
    crate::test_support::found_with(&BUILTIN, &mut rng, 6, grade, finder)
        .map(|s| s.rarity() as usize)
}

/// A stream on which a find of `grade` is `plain` without luck and `lucky` with Treasure
/// hunter's 50: the rarity's one draw, the same for both.
fn draw_where(grade: LootGrade, plain: usize, lucky: usize) -> Rng {
    crate::test_support::rigged_stream("wits-test", |r| {
        rarity_found(0, grade, r.clone()) == Some(plain)
            && rarity_found(50, grade, r.clone()) == Some(lucky)
    })
}

#[test]
fn treasure_hunter_finds_magic_on_a_draw_that_was_plain() {
    let rng = draw_where(LootGrade::Any, 0, 1);
    assert_eq!(rarity_found(0, LootGrade::Any, rng.clone()), Some(0));
    assert_eq!(rarity_found(50, LootGrade::Any, rng), Some(1));
}

#[test]
fn treasure_hunter_finds_a_rare_on_a_magic_drops_draw_that_was_magic() {
    // A find that is magic at least (a creature's drop): rare instead.
    let rng = draw_where(LootGrade::Magic, 1, 2);
    assert_eq!(rarity_found(0, LootGrade::Magic, rng.clone()), Some(1));
    assert_eq!(rarity_found(50, LootGrade::Magic, rng), Some(2));
}

#[test]
fn treasure_hunter_leaves_the_map_as_it_is() {
    // Only what the loot rolls changes, not where the floor's finds lie: each one's cell is
    // drawn on the generator its find draws from (`mapgen::place_loot`).
    let content = &BUILTIN;
    let id = "depths:2";
    let plain = crate::mapgen::generate(content, ("showcase", 5), id, None).expect("level");
    let lucky = crate::mapgen::generate_with(
        content,
        ("showcase", 5),
        id,
        None,
        loot::Finder {
            rarity: 50,
            ..loot::Finder::NONE
        },
    )
    .expect("level");
    assert_eq!(plain.terrain, lucky.terrain);
    assert_eq!(plain.creatures, lucky.creatures);
}

#[test]
fn treasure_hunter_asks_for_either_of_two() {
    let mut w = world();
    let content = w.content().clone();
    let book = content.talents();
    let def = book.get(book.id("treasure_hunter").expect("talent"));
    assert!(matches!(def.needs.iter().next(), Some(Need::Either(_))));
    let words: Vec<String> = def.needs.iter().map(|n| n.words(&content)).collect();
    assert_eq!(words, ["Intelligence 12 or Appraise 20"]);
    let may = |w: &World| {
        let who = Candidate::player(&content, w.state.player(), w.state.character.as_ref(), 1);
        talent::may_take(&content, &who, def, None).is_ok()
    };
    assert!(may(&w), "Intelligence 14");
    w.edit_player().stats = Stats::new(PerStat::splat(10), PerStat::splat(40));
    assert!(!may(&w));
    let appraise = content.skill_id("appraise").expect("appraise");
    w.edit_player().skills.add(appraise, 20);
    assert!(may(&w), "Appraise 20 will do");
}

#[test]
fn quick_learner_brings_a_roll_more_every_level() {
    let mut w = world();
    let rolls = w.level_rolls();
    give(&mut w, "quick_learner");
    assert_eq!(w.level_rolls(), rolls + 1);
}

#[test]
fn skill_focus_counts_the_chosen_trained_skill_higher_past_100_too() {
    use crate::skills::Effect;
    let content = BUILTIN.clone();
    let skill = content.skill_id("athletics").expect("athletics");
    // A warrior with Athletics at `value`, whose kick (a curve of 8 at 100, 12 at 200, rounded
    // down) reads the bonus; a talent due.
    let at = |value: i32| {
        let mut w = world();
        run(&mut w, "xp:4000");
        let due = &w.state.progress.due;
        assert!(due.iter().any(|d| d.talents > 0), "{due:?}");
        let had = i32::from(w.state.player().skills.value(skill).expect("trained"));
        w.edit_player().skills.add(skill, value - had);
        w
    };
    let kick = |w: &World| w.state.player().skill_effect(&content, Effect::Kick);

    let mut w = at(70);
    assert_eq!(kick(&w), 5);
    // A skill must be chosen, and one the player is trained in.
    run(&mut w, "talent:skill_focus");
    assert_eq!(
        said(&w).last().map(String::as_str),
        Some("Skill focus needs a choice: a skill you are trained in.")
    );
    let stealth = content.skill_id("stealth").expect("stealth");
    assert_eq!(w.state.player().skills.value(stealth), None);
    run(&mut w, "talent:skill_focus:stealth");
    assert_eq!(
        said(&w).last().map(String::as_str),
        Some("`stealth` is not a skill you are trained in.")
    );
    // The list holds the trained skills alone.
    let id = content.talents().id("skill_focus").expect("skill_focus");
    let def = content.talents().get(id);
    let ways = talent::openings(&content, &w.candidate(), def);
    assert!(ways.contains(&Some("athletics".to_string())), "{ways:?}");
    assert!(!ways.contains(&Some("stealth".to_string())), "{ways:?}");
    // The pick: 25 higher, the trained value as it was.
    run(&mut w, "talent:skill_focus:athletics");
    assert_eq!(
        said(&w).last().map(String::as_str),
        Some("You learn Skill focus (athletics).")
    );
    assert_eq!(kick(&w), 7, "read at 95");
    assert_eq!(w.state.player().skills.value(skill), Some(70));
    // One pick per skill.
    assert!(matches!(
        talent::may_take(&content, &w.candidate(), def, Some("athletics")),
        Err(talent::Refusal::Held)
    ));
    // It sums with Master of none (5 for every trained skill).
    give(&mut w, "master_of_none");
    assert_eq!(kick(&w), 8, "read at 100");

    // Past 100, the soft cap on growth and no ceiling.
    let mut w = at(100);
    assert_eq!(kick(&w), 8);
    run(&mut w, "talent:skill_focus:athletics");
    assert_eq!(kick(&w), 9, "read at 125");
}

#[test]
fn the_burden_line_eases_each_level_a_step_further() {
    use crate::stats::Stat;
    let mut w = world();
    let content = w.content.clone();
    let me = w.state.player;
    // Dexterity 30, so every burden's cap on it in Defence binds; nothing worn caps it, and no
    // Balance eases the slowdown.
    let mut scores = PerStat::splat(14);
    scores[Stat::Dexterity] = 30;
    w.edit_player().stats = Stats::new(scores, PerStat::splat(40));
    w.edit_player()
        .inventory
        .set_equipment(Default::default(), &content);
    w.edit_player().inventory.set_stacks(Vec::new(), &content);
    w.edit_player().skills = Default::default();
    let content = w.content().clone();
    let dex = (w.state.player().stats).modifier(Stat::Dexterity);
    let free_dv = w.perception().own_defence();
    let wait = w.price_of(me, crate::content::ActionKind::Wait);
    let base = w.load_of(me).limit;
    let dagger = content.object_id("dagger").expect("dagger");
    let weight = Stack::one(dagger).weight(&content);
    // Carries `num`/`den` of the limit now: the burden, the penalty, a wait's price, Defence.
    let at = |w: &mut World, num: u64, den: u64| {
        let count = u32::try_from(w.load_of(me).limit * num / den / weight).expect("count");
        w.edit_player()
            .inventory
            .set_stacks(vec![Stack::new(dagger, count)], &content);
        let load = w.load_of(me);
        let wait = w.price_of(me, crate::content::ActionKind::Wait);
        (
            load.burden(),
            load.penalty(),
            wait,
            w.perception().own_defence(),
        )
    };
    let dv = |cap: i32| free_dv - dex + dex.min(cap);
    let (burdened, strained) = (Burden::Burdened, Burden::Strained);
    // Without the line: Burdened ×1.25 and Dexterity +3, Strained ×1.5 and +1.
    assert_eq!(
        at(&mut w, 1, 2),
        (burdened, burdened, burdened.slow(wait), dv(3))
    );
    assert_eq!(
        at(&mut w, 5, 6),
        (strained, strained, strained.slow(wait), dv(1))
    );
    // Pack mule: a tenth more, 60 % of the slowdown off, the caps 1 higher.
    give(&mut w, "pack_mule");
    assert_eq!(w.load_of(me).limit, base * 110 / 100 / 3 * 3);
    assert_eq!(
        at(&mut w, 1, 2),
        (burdened, burdened, burdened.slow_eased(wait, 60), dv(4))
    );
    assert_eq!(
        at(&mut w, 5, 6),
        (strained, strained, strained.slow_eased(wait, 60), dv(2))
    );
    // Porter: a tenth more again, Burdened costs nothing, the caps 1 higher again.
    give(&mut w, "porter");
    assert_eq!(w.load_of(me).limit, base * 120 / 100 / 3 * 3);
    assert_eq!(
        at(&mut w, 1, 2),
        (burdened, Burden::Unburdened, wait, free_dv)
    );
    assert_eq!(
        at(&mut w, 5, 6),
        (strained, strained, strained.slow_eased(wait, 60), dv(3))
    );
    // Beast of burden: a tenth more again, and Strained costs what Burdened costs others.
    give(&mut w, "beast_of_burden");
    assert_eq!(w.load_of(me).limit, base * 130 / 100 / 3 * 3);
    assert_eq!(
        at(&mut w, 5, 6),
        (strained, burdened, burdened.slow_eased(wait, 60), dv(5))
    );
    // Overloaded is the end of it, whatever the line.
    assert_eq!(at(&mut w, 11, 10).1, Burden::Overloaded);
}

#[test]
fn each_step_of_the_burden_line_needs_the_one_before() {
    let book = BUILTIN.talents();
    for (id, before) in [("porter", "pack_mule"), ("beast_of_burden", "porter")] {
        let def = book.get(book.id(id).expect(id));
        let before = book.id(before).expect("the step before");
        assert_eq!(def.needs.talents, [before], "{id}");
    }
}

#[test]
fn iron_will_trap_sense_and_keen_searcher_add_to_the_checks() {
    let mut w = world();
    let (active, passive) = (
        w.search_modifier(Look::Active, Hidden::Door(0)),
        w.search_modifier(Look::Passive, Hidden::Door(0)),
    );
    give(&mut w, "iron_will");
    assert_eq!(
        w.search_modifier(Look::Passive, Hidden::Door(0)),
        passive + 2
    );
    assert_eq!(w.search_modifier(Look::Active, Hidden::Door(0)), active);
    give(&mut w, "trap_sense");
    give(&mut w, "keen_searcher");
    assert_eq!(
        w.search_modifier(Look::Passive, Hidden::Door(0)),
        passive + 5
    );
    assert_eq!(w.search_modifier(Look::Active, Hidden::Door(0)), active + 7);
    assert_eq!(
        w.state
            .player()
            .talent_mods(w.content())
            .delving
            .search_reach,
        1
    );
}

#[test]
fn keen_searcher_reaches_a_cell_farther() {
    let map = "#####\n#@.S#\n#####\n";
    let search = |keen: bool| {
        let mut files = ContentFiles::builtin();
        files.remove("data/hunger.toml");
        files.insert(
            "levels/reach.toml",
            &format!(
                "name = \"Hall\"\nambient = [255, 255, 255, 0]\nmap = '''\n{map}'''\n[legend]\n\
                 \"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
                 \"S\" = {{ terrain = \"door_closed\", secret = 1 }}\n"
            ),
        );
        files.insert(
            "scenarios/reach.toml",
            "name = \"Hall\"\nstart_level = \"reach\"\nseed = 7\ncharacter = { race = \
             \"human\", gender = \"male\", class = \"warrior\" }\n",
        );
        let content = Arc::new(Content::load(&files).expect("valid"));
        let mut w = World::new(content, "reach", None).expect("world");
        if keen {
            give(&mut w, "keen_searcher");
        }
        run(&mut w, "search:5");
        said(&w).contains(&"You find a secret door!".to_string())
    };
    assert!(!search(false), "two cells off, out of reach");
    assert!(search(true));
}

#[test]
fn trap_sense_halves_what_traps_do() {
    let hurt = |sense: bool| {
        let mut w = world();
        if sense {
            give(&mut w, "trap_sense");
        }
        let me = w.state.player;
        let trap = w.content().trap_id("arrow").expect("a trap");
        let kind = w.content().damage_type_id("piercing");
        let hp = w.state.actors[&me].hp;
        let at = w.state.actors[&me].pos;
        w.trap_hurts(trap, me, (at, false), Damage::new(9, kind), &mut Vec::new());
        hp - w.state.actors[&me].hp
    };
    assert_eq!(hurt(false), 9);
    assert_eq!(hurt(true), 4);
}

#[test]
fn lockbreaker_kicks_harder_and_quieter_and_tunneler_digs_faster() {
    let mut w = world();
    let me = w.state.player;
    let at = w.state.actors[&me].pos;
    let loud = |w: &World| {
        let level = w.state.current();
        let actor = w.state.player();
        noise::noise(w.content(), level, actor, Burden::Unburdened, Act::Kick(at))
            .map_or(0, |n| n.loudness)
    };
    let before = loud(&w);
    give(&mut w, "lockbreaker");
    give(&mut w, "tunneler");
    assert_eq!(loud(&w), before / 2);
    let mods = w.state.player().talent_mods(w.content());
    assert_eq!((mods.delving.door_kick, mods.delving.dig_percent), (6, 50));
}

#[test]
fn gourmand_stops_short_of_bloated() {
    let content = crate::test_support::builtin();
    let eat = |gourmand: bool| {
        let mut w = world();
        if gourmand {
            give(&mut w, "gourmand");
        }
        let ration = w.content().object_id("ration").expect("ration");
        w.edit_player().inventory.push(Stack::one(ration), &content);
        let at = w.state.player().inventory.len() - 1;
        w.edit_player()
            .rare()
            .satiation
            .as_mut()
            .expect("hungers")
            .nutrition = 5000;
        w.apply(&Action::Eat(Meal::Pack(at)));
        let content = w.content().clone();
        (w.state.player().hunger(&content), said(&w))
    };
    let (hunger, _) = eat(false);
    assert_eq!(hunger, Some(Hunger::Bloated));
    let (hunger, said) = eat(true);
    assert_eq!(hunger, Some(Hunger::Satiated));
    assert!(said.contains(&"You eat your fill; the rest does you no good.".to_string()));
}
