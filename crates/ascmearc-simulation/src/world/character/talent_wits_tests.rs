//! The Scholar, Grit, and Delver talents: each changes the one rule it
//! names; Skill focus raises the chosen trained skill, past 100 too; Treasure hunter's
//! prerequisite is either of two.

use crate::action::Meal;
use crate::burden::Burden;
use crate::character::CharacterSpec;
use crate::content::Need;
use crate::damage::Damage;
use crate::hunger::Hunger;
use crate::magic::loot::{self, Origin, Spec};
use crate::magic::{LootGrade, Rarity};
use crate::noise::{self, Act};
use crate::object::Stack;
use crate::stats::{PerStat, Stat, Stats};
use crate::talent::{self, Candidate};
use crate::test_support::{CONTENT as BUILTIN, gives, object, outfit, run, said, scene, take};
use crate::world::skills::search::{Hidden, Look};
use crate::world::*;

/// A human warrior in the showcase, every score 14.
fn world() -> World {
    let spec: CharacterSpec = "human,warrior".parse().expect("a character");
    let mut w =
        World::with_character(BUILTIN.clone(), "showcase", Some(7), Some(&spec)).expect("world");
    w.edit_player().stats = Stats::new(PerStat::splat(14), PerStat::splat(40));
    w
}

/// A lit hall of `map` (`@` the player, `D` a training dummy that never fights back), the
/// player carrying `pack` (a scenario's `carry`) with a thousand hit points to spare.
fn hall(map: &str, pack: &str) -> World {
    scene(map)
        .legend('D', "creature = \"dummy\"")
        .without_decipher()
        .start(&format!("carry = {pack}"))
        .file(
            "data/creatures/dummy.toml",
            "[[creature]]\nid = \"dummy\"\nname = \"training dummy\"\nglyph = \"D\"\n\
         fg = \"#806040\"\nweight = 30000\nfaction = \"peaceful\"\nbase_hp = 1000\n\
         training = { percent = 50, melee = 20, ranged = 40, breaks = 25 }\n",
        )
        .seed(7)
        .world()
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
    take(&mut w, "scroll_savant");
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
        take(&mut w, talent);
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

/// The weights a find that is magic at least draws on, by hand: Treasure hunter's 50 make a rare
/// weigh half again as much, so a draw in that half finds a rare, a magic item without it.
#[test]
fn treasure_hunter_finds_a_rare_on_a_magic_drops_draw_that_was_magic() {
    let weight = |r| BUILTIN.affixes().rarity_weight(r);
    let (magic, rare) = (weight(Rarity::Magic), weight(Rarity::Rare));
    let rng = crate::test_support::rigged_stream("wits-test", |r| {
        r.clone().below(magic + rare) < magic && r.below(magic + rare * 3 / 2) >= magic
    });
    let spec = Spec::new(Origin::Drop, 6).grade(LootGrade::Magic);
    let sword = BUILTIN.object_id("long_sword").expect("a sword");
    let found = |rarity| {
        let finder = loot::Finder {
            rarity,
            ..loot::Finder::NONE
        };
        loot::make_unfinished(&BUILTIN, &spec, sword, 1, &finder, &mut rng.clone()).rarity()
    };
    assert_eq!((found(0), found(50)), (Rarity::Magic, Rarity::Rare));
}

#[test]
fn treasure_hunter_leaves_the_map_as_it_is() {
    // Only what the loot rolls changes, not where the floor's finds lie: each one's cell is
    // drawn on the generator its find draws from (`mapgen::place_loot`).
    let content = &BUILTIN;
    let id = "depths:2";
    let plain = crate::mapgen::generate(content, ("showcase", 5), id, None).expect("level");
    let visit = crate::mapgen::Visit {
        finder: loot::Finder {
            rarity: 50,
            ..loot::Finder::NONE
        },
        ..Default::default()
    };
    let lucky =
        crate::mapgen::generate_for(content, ("showcase", 5), id, None, &visit).expect("level");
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
    take(&mut w, "master_of_none");
    assert_eq!(kick(&w), 8, "read at 100");

    // Past 100, the soft cap on growth and no ceiling.
    let mut w = at(100);
    assert_eq!(kick(&w), 8);
    run(&mut w, "talent:skill_focus:athletics");
    assert_eq!(kick(&w), 9, "read at 125");
}

/// An unskilled warrior of Dexterity 30, so every burden's cap on it in Defence binds, holding
/// `talents`, who carries `num`/`den` of their own limit in daggers.
fn laden(talents: &[&str], (num, den): (u64, u64)) -> World {
    let mut w = world();
    let me = w.state.player;
    let mut scores = PerStat::splat(14);
    scores[Stat::Dexterity] = 30;
    let mut edit = w.edit_player();
    edit.stats = Stats::new(scores, PerStat::splat(40));
    edit.skills = Default::default();
    drop(edit);
    outfit(&mut w, me, []);
    for id in talents {
        take(&mut w, id);
    }
    let dagger = object(&w, "dagger");
    let weight = Stack::one(dagger).weight(w.content());
    let count = w.load_of(me).limit * num / den / weight;
    gives(&mut w, "dagger", u32::try_from(count).expect("a count"));
    w
}

/// The burden line, each talent after those before it.
const LINE: [&str; 3] = ["pack_mule", "porter", "beast_of_burden"];

#[test]
fn each_of_the_burden_line_carries_a_tenth_more() {
    let limit = |held: usize| {
        let w = laden(&LINE[..held], (0, 1));
        w.load_of(w.state.player).limit
    };
    let base = limit(0);
    for held in 1..=3 {
        // Kept a multiple of 3 grams.
        let tenths = 10 + held as u64;
        assert_eq!(limit(held), base * tenths / 10 / 3 * 3, "{held}");
    }
}

#[test]
fn the_burden_line_eases_each_burden_a_step_further() {
    use Burden::{Burdened, Overloaded, Strained, Unburdened};
    let free = laden(&[], (0, 1));
    let me = free.state.player;
    let (wait, dv) = (
        free.price_of(me, ActionKind::Wait),
        free.perception().own_defence(),
    );
    let dex = free.state.player().stats.modifier(Stat::Dexterity);
    // By the talents held and the share of the limit carried: the burden, the one its penalties
    // are of, how much of that one's slowdown is off, and the cap on Dexterity (none).
    for (held, share, burden, penalty, eased, cap) in [
        (0, (1, 2), Burdened, Burdened, 0, Some(3)),
        (0, (5, 6), Strained, Strained, 0, Some(1)),
        (1, (1, 2), Burdened, Burdened, 60, Some(4)),
        (1, (5, 6), Strained, Strained, 60, Some(2)),
        (2, (1, 2), Burdened, Unburdened, 0, None),
        (2, (5, 6), Strained, Strained, 60, Some(3)),
        (3, (5, 6), Strained, Burdened, 60, Some(5)),
        (3, (11, 10), Overloaded, Overloaded, 0, None),
    ] {
        let w = laden(&LINE[..held], share);
        let load = w.load_of(me);
        let why = format!("{held} of the line, {share:?}");
        assert_eq!((load.burden(), load.penalty()), (burden, penalty), "{why}");
        if burden == Overloaded {
            continue;
        }
        let price = penalty.slow_eased(wait, eased);
        assert_eq!(w.price_of(me, ActionKind::Wait), price, "{why}");
        let capped = cap.map_or(dex, |cap| dex.min(cap));
        assert_eq!(w.perception().own_defence(), dv - dex + capped, "{why}");
    }
}

#[test]
fn iron_will_trap_sense_and_keen_searcher_add_to_the_checks() {
    let mut w = world();
    let (active, passive) = (
        w.search_modifier(Look::Active, Hidden::Door(0)),
        w.search_modifier(Look::Passive, Hidden::Door(0)),
    );
    take(&mut w, "iron_will");
    assert_eq!(
        w.search_modifier(Look::Passive, Hidden::Door(0)),
        passive + 2
    );
    assert_eq!(w.search_modifier(Look::Active, Hidden::Door(0)), active);
    take(&mut w, "trap_sense");
    take(&mut w, "keen_searcher");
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
    let search = |keen: bool| {
        let mut w = scene("#####\n#@.S#\n#####")
            .legend('S', "terrain = \"door_closed\", secret = 1")
            .without_hunger()
            .character("human,warrior")
            .seed(7)
            .world();
        if keen {
            take(&mut w, "keen_searcher");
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
            take(&mut w, "trap_sense");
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
fn lockbreaker_kicks_doors_harder_and_half_as_loud() {
    let mut w = world();
    let at = w.player_pos();
    let loud = |w: &World| {
        let (level, me) = (w.state.current(), w.state.player());
        let made = noise::noise(w.content(), level, me, Burden::Unburdened, Act::Kick(at));
        made.expect("a bang").loudness
    };
    let (force, noise) = (w.kick_force(w.state.player), loud(&w));
    take(&mut w, "lockbreaker");
    assert!(w.kick_force(w.state.player) > force);
    assert_eq!(loud(&w), noise / 2);
}

#[test]
fn gourmand_stops_short_of_bloated() {
    let content = crate::test_support::builtin();
    let eat = |gourmand: bool| {
        let mut w = world();
        if gourmand {
            take(&mut w, "gourmand");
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
