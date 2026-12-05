//! A fresh corpse's gifts to the stats (`world/health/eat.rs::corpse_gifts`, design
//! `docs/design/stat-training.md` §8): sure training marks into the pile, a rare chance to widen
//! the potential, never a score; the tags' defaults under each creature's own `on_eat`; the
//! words; Gourmand's doubling; and nothing from a rotten or vomited corpse.

use crate::action::Meal;
use crate::content::ContentFiles;
use crate::stats::Stat;
use crate::test_support::{builtin, said_text as said};
use crate::world::*;

/// Food underfoot, nothing else about.
const PANTRY: &str = r##"
name = "Pantry"
ambient = [200, 200, 200, 0]
map = '''
#######
#@....#
#######
'''
[legend]
"@" = { terrain = "floor", spawn = "player" }
"##;

/// The built-in content with the pantry, each creature file's `from` replaced by `to`.
fn content_with(edits: &[(&str, &str)]) -> Arc<Content> {
    let mut files = ContentFiles::builtin();
    files.insert("levels/pantry.toml", PANTRY);
    files.insert(
        "scenarios/pantry.toml",
        "name = \"pantry\"\nstart_level = \"pantry\"\nhp = 1000\n",
    );
    for (from, to) in edits {
        let mut found = false;
        files.edit_table("creatures", |t| {
            found |= t.contains(from);
            t.replace(from, to)
        });
        assert!(found, "{from}");
    }
    Arc::new(Content::load(&files).expect("test content is valid"))
}

fn marks(w: &World, stat: Stat) -> i32 {
    w.state.player().stat_marks[stat]
}

/// Lays a corpse of `creature` that died `ago` seconds back on the player's cell and eats it,
/// after a meal that leaves room for it.
fn eat(w: &mut World, creature: &str, ago: u64) {
    lay(w, creature, ago);
    w.apply(&Action::Eat(Meal::Floor(0)));
}

/// [`eat`]'s corpse laid and the room for it made, not yet eaten.
fn lay(w: &mut World, creature: &str, ago: u64) {
    let corpse = (w.content().object_id(&format!("{creature}_corpse"))).expect("a corpse");
    let died = GameTime::from_seconds(w.time().seconds() - ago);
    let here = w.player_pos();
    w.state
        .current_mut()
        .set_pile(here, vec![Stack::corpse(corpse, died)]);
    let player = w.state.player;
    w.state.actors.get_mut(&player).unwrap().satiation = Some(crate::hunger::Satiation::new(1000));
}

fn pantry(content: &Arc<Content>) -> World {
    World::new(content.clone(), "pantry", Some(7)).expect("world")
}

#[test]
fn tags_give_corpses_their_gifts_and_a_creature_its_own_over_them() {
    let content = builtin();
    let gifts = |id: &str| {
        let creature = content.creature(content.creature_id(id).expect(id));
        let eat = creature.on_eat.clone().unwrap_or_default();
        (eat.train, eat.widen)
    };
    let one = |stat: Stat, n: u16| [(stat, n)].into_iter().collect();
    // A giant's heart: the giant tag's.
    let (train, widen) = gifts("hill_giant");
    assert_eq!(train, one(Stat::Strength, 60));
    assert_eq!(widen, [(Stat::Strength, 5)].into_iter().collect());
    // A troll: the troll tag's, its old hand-set chance gone under it.
    let (train, widen) = gifts("troll");
    assert_eq!(train, one(Stat::Toughness, 60));
    assert_eq!(widen, [(Stat::Toughness, 5)].into_iter().collect());
    // An ogre is a giant too, but its own `on_eat` sets the ogre row's Strength over the
    // giant's; the ogre tag's Toughness stays.
    let (train, widen) = gifts("ogre");
    assert_eq!(
        train,
        [(Stat::Strength, 40), (Stat::Toughness, 15)]
            .into_iter()
            .collect()
    );
    assert_eq!(widen, [(Stat::Strength, 2)].into_iter().collect());
    // Plain meat: an orc's 8 Toughness marks, the warlord's Strength of its own beside them.
    assert_eq!(gifts("orc_warrior").0, one(Stat::Toughness, 8));
    assert_eq!(
        gifts("orc_warlord").0,
        [(Stat::Strength, 18), (Stat::Toughness, 8)]
            .into_iter()
            .collect()
    );
    // The beetle, untagged, by hand.
    assert_eq!(gifts("beetle").0, one(Stat::Toughness, 60));
    // The undead switch their tags' gifts off.
    for creature in content.creature_defs() {
        if creature.tags.iter().any(|t| t == "undead")
            && let Some(eat) = &creature.on_eat
        {
            assert!(
                eat.train.is_empty() && eat.widen.is_empty(),
                "{}",
                creature.id
            );
        }
    }
}

#[test]
fn the_old_stat_is_an_unknown_field() {
    let mut files = ContentFiles::builtin();
    let beetle = "train = { toughness = 60 }";
    files.edit_table("creatures", |t| {
        t.replace(beetle, "stat = { toughness = 10 }")
    });
    let e = Content::load(&files).expect_err("refused").to_string();
    assert!(e.contains("unknown field `stat`"), "{e}");
}

#[test]
fn a_corpse_gives_marks_never_a_score_and_many_are_felt() {
    let content = content_with(&[]);
    let mut w = pantry(&content);
    let stats = w.state.player().stats;
    let before = marks(&w, Stat::Toughness);
    eat(&mut w, "beetle", 0);
    assert!(said(&w, "Crunchy."));
    assert_eq!(marks(&w, Stat::Toughness), before + 60);
    assert!(said(&w, "Something of its hardiness passes into you."));
    assert_eq!(w.state.player().stats, stats, "no score, no potential");
    assert!(!said(&w, "You feel tougher!"));
    // A rat's few marks are quiet.
    let mut w = pantry(&content);
    eat(&mut w, "rat", 0);
    assert_eq!(marks(&w, Stat::Toughness), before + 4);
    assert!(!(w.messages().iter()).any(|m| m.text.starts_with("Something of its")));
}

#[test]
fn a_rotten_or_vomited_corpse_gives_nothing() {
    let content = content_with(&[(
        "on_eat = { message = \"This kobold meat tastes terrible!\", vomit = 40 }",
        "on_eat = { message = \"This kobold meat tastes terrible!\", vomit = 100 }",
    )]);
    let mut w = pantry(&content);
    // (Other uses may train other stats meanwhile: the kobold's and the beetle's Toughness.)
    let before = marks(&w, Stat::Toughness);
    eat(&mut w, "kobold", 0);
    assert!(said(&w, "You vomit!"));
    // The corpse gives nothing, and vomiting is a deed: it takes Toughness marks (#724).
    let after_vomit = before - 10;
    assert_eq!(marks(&w, Stat::Toughness), after_vomit);
    // Rotten: 10 hours dead, past its 8.
    eat(&mut w, "beetle", 10 * 3600);
    assert!(said(&w, "Ugh! The cave beetle corpse was rotten."));
    // No gift (a rotten corpse may make one vomit again: another deed, never a gain).
    assert!(marks(&w, Stat::Toughness) <= after_vomit);
}

/// The content with the beetle's corpse widening Toughness one time in five.
fn widening() -> Arc<Content> {
    content_with(&[(
        "train = { toughness = 60 }",
        "train = { toughness = 60 }, widen = { toughness = 20 }",
    )])
}

/// A fresh beetle eaten (by a Gourmand if `gourmand`), the widen draw (`eat/widen/player`, made
/// as the meal ends) rigged to `draw` of 100: the world after, and the Toughness potential
/// before.
fn widen_drawn(gourmand: bool, draw: u32) -> (World, u8) {
    let mut w = pantry(&widening());
    if gourmand {
        w.player_mut().talents.take("gourmand", None);
    }
    lay(&mut w, "beetle", 0);
    let mut meal = w.clone();
    meal.apply(&Action::Eat(Meal::Floor(0)));
    let ends = meal.time().seconds();
    crate::test_support::rig_all_at(&mut w, ends, ["eat/widen/player"], |[mut r]| {
        r.below(100) == draw
    });
    let potential = w.state.player().stats.potential(Stat::Toughness);
    w.apply(&Action::Eat(Meal::Floor(0)));
    (w, potential)
}

#[test]
fn a_corpse_widens_the_potential_when_its_draw_falls_under_the_chance() {
    let (w, before) = widen_drawn(false, 19);
    assert_eq!(
        w.state.player().stats.potential(Stat::Toughness),
        before + 1
    );
    assert!(said(&w, "You feel you could grow tougher yet."));
}

#[test]
fn a_corpse_widens_nothing_when_its_draw_falls_on_the_chance() {
    let (w, before) = widen_drawn(false, 20);
    assert_eq!(w.state.player().stats.potential(Stat::Toughness), before);
    assert!(!said(&w, "You feel you could grow tougher yet."));
}

#[test]
fn a_widened_potential_leaves_the_score() {
    let score = pantry(&widening())
        .state
        .player()
        .stats
        .score(Stat::Toughness);
    let (w, _) = widen_drawn(false, 19);
    assert_eq!(w.state.player().stats.score(Stat::Toughness), score);
}

#[test]
fn gourmand_doubles_a_corpses_marks() {
    let mut w = pantry(&widening());
    w.player_mut().talents.take("gourmand", None);
    let before = marks(&w, Stat::Toughness);
    eat(&mut w, "beetle", 0);
    assert_eq!(marks(&w, Stat::Toughness), before + 120);
}

#[test]
fn gourmand_widens_on_a_draw_under_twice_the_chance() {
    let (w, before) = widen_drawn(true, 39);
    assert_eq!(
        w.state.player().stats.potential(Stat::Toughness),
        before + 1
    );
}

#[test]
fn gourmand_widens_nothing_on_a_draw_of_twice_the_chance() {
    let (w, before) = widen_drawn(true, 40);
    assert_eq!(w.state.player().stats.potential(Stat::Toughness), before);
}

/// The player's Decipher script, `None` while untrained.
fn decipher(w: &World) -> Option<u16> {
    let id = w.content().skill_id("decipher_script").expect("the skill");
    w.state.player().skills.value(id)
}

/// Sets the player's Decipher script (`None`: untrained), their other skills as they were.
fn set_decipher(w: &mut World, value: Option<u16>) {
    let id = w.content().skill_id("decipher_script").expect("the skill");
    let mut skills = crate::skills::Skills::default();
    for (other, trained) in w.state.player().skills.iter().filter(|(s, _)| *s != id) {
        skills.add(other, i32::from(trained.value));
    }
    if let Some(v) = value {
        skills.add(id, i32::from(v));
    }
    w.player_mut().skills = skills;
}

const LEARN: &str = "Strange letters swim before your eyes, and settle into sense.";
const RISE: &str = "The letters come clearer.";

#[test]
fn a_casters_corpse_teaches_decipher_script_up_to_its_cap() {
    let content = content_with(&[]);
    // The necromancer's: 6, up to 45.
    let gift = |id: &str| {
        let creature = content.creature(content.creature_id(id).expect(id));
        (creature.on_eat.as_ref()).and_then(|e| e.skills.get("decipher_script").copied())
    };
    let necromancer = gift("necromancer").expect("a caster's gift");
    assert_eq!((necromancer.gives, necromancer.up_to), (6, 45));
    // Beasts and the undead teach nothing.
    assert_eq!(gift("beetle"), None);
    assert_eq!(gift("mummy_priest"), None);
    // Untrained: learned at its `gives`.
    let mut w = pantry(&content);
    set_decipher(&mut w, None);
    eat(&mut w, "necromancer", 0);
    assert_eq!(decipher(&w), Some(6));
    assert!(said(&w, LEARN));
    assert!(!said(&w, RISE));
    // Trained: it rises by it.
    let mut w = pantry(&content);
    set_decipher(&mut w, Some(10));
    eat(&mut w, "necromancer", 0);
    assert_eq!(decipher(&w), Some(16));
    assert!(said(&w, RISE) && !said(&w, LEARN));
    // Never past the cap, and nothing at it.
    let mut w = pantry(&content);
    set_decipher(&mut w, Some(42));
    eat(&mut w, "necromancer", 0);
    assert_eq!(decipher(&w), Some(45));
    let mut w = pantry(&content);
    set_decipher(&mut w, Some(45));
    eat(&mut w, "necromancer", 0);
    assert_eq!(decipher(&w), Some(45));
    assert!(!said(&w, RISE) && !said(&w, LEARN));
    // Above the cap (from other sources): nothing taken.
    let mut w = pantry(&content);
    set_decipher(&mut w, Some(80));
    eat(&mut w, "necromancer", 0);
    assert_eq!(decipher(&w), Some(80));
}

#[test]
fn a_rotten_casters_corpse_teaches_nothing() {
    let content = content_with(&[]);
    let mut w = pantry(&content);
    set_decipher(&mut w, None);
    // Ten hours dead, past its eight.
    eat(&mut w, "necromancer", 10 * 3600);
    assert!(said(&w, "Ugh! The necromancer corpse was rotten."));
    assert_eq!(decipher(&w), None);
    assert!(!said(&w, LEARN));
}

#[test]
fn a_uniques_corpse_is_named_by_its_proper_name() {
    // #1660: "Gnægan the Rat King's corpse", never "the Gnægan the Rat King corpse".
    let content = content_with(&[]);
    let mut w = pantry(&content);
    let named = |id: &str| {
        let object = content.object_id(id).expect("a corpse");
        Stack::corpse(object, w.time()).describe(&content)
    };
    assert_eq!(named("gnaegan_corpse"), "Gnægan the Rat King's corpse");
    assert_eq!(named("kobold_corpse"), "a kobold corpse");
    eat(&mut w, "gnaegan", 60);
    assert!(said(&w, "You eat Gnægan the Rat King's corpse."));
    eat(&mut w, "kobold", 60);
    assert!(said(&w, "You eat the kobold corpse."));
}

#[test]
fn only_a_name_with_its_own_the_puts_the_corpse_first() {
    // #2715: "the last duke" leaves "a corpse of the last duke"; every other creature's corpse
    // keeps its name before "corpse".
    let content = content_with(&[]);
    let w = pantry(&content);
    let duke = content.object_id("last_duke_corpse").expect("a corpse");
    assert_eq!(
        Stack::corpse(duke, w.time()).describe(&content),
        "a corpse of the last duke"
    );
    let first: Vec<&str> = (content.object_defs().iter())
        .filter(|o| o.id.ends_with("_corpse") && o.name.starts_with("corpse"))
        .map(|o| o.id.as_str())
        .collect();
    assert_eq!(first, ["last_duke_corpse"]);
}

#[test]
fn skill_gifts_without_words_are_refused() {
    let necromancer = "on_eat = { skills = { decipher_script = { gives = 6, up_to = 45 } } }";
    let refused = |files: ContentFiles| Content::load(&files).expect_err("refused").to_string();
    let edited = |to: &str| {
        let mut files = ContentFiles::builtin();
        let mut found = false;
        files.edit_table("creatures", |t| {
            found |= t.contains(necromancer);
            t.replace(necromancer, to)
        });
        assert!(found);
        files
    };
    let e = refused(edited(
        "on_eat = { skills = { stealth = { gives = 6, up_to = 45 } } }",
    ));
    assert!(
        e.contains("`stealth` has no words in [corpses.skills]"),
        "{e}"
    );
    let mut files = ContentFiles::builtin();
    let text = include_str!("../../../../../assets/data/hunger.toml");
    files.insert(
        "data/hunger.toml",
        &text.replace("\ndecipher_script = {", "\ndecypher_script = {"),
    );
    let e = refused(files);
    assert!(e.contains("unknown skill `decypher_script`"), "{e}");
}

// Profane corpses (docs/design/profane-gifts.md §4, §7.2, §9; `world/character/profane.rs::profane_meal`):
// Gnægan's meal, the draw, and the pull toward evil.

/// A giant rat out of sight that walks into view while the player eats.
const LAIR: &str = r##"
name = "Lair"
ambient = [200, 200, 200, 0]
map = '''
#########
#@......#
#####.###
#####.###
#####1###
#########
'''
[legend]
"@" = { terrain = "floor", spawn = "player" }
"1" = { terrain = "floor", creature = "rat", route = "N3 S3" }
"##;

/// A run in the pantry (or `level`) as `character`, their score set to `score`.
fn eater(level: &str, character: &str, score: i32) -> World {
    let mut files = ContentFiles::builtin();
    files.insert("levels/pantry.toml", PANTRY);
    files.insert("levels/lair.toml", LAIR);
    for name in ["pantry", "lair"] {
        files.insert(
            &format!("scenarios/{name}.toml"),
            &format!("name = \"{name}\"\nstart_level = \"{name}\"\nhp = 1000\n"),
        );
    }
    let content = Arc::new(Content::load(&files).expect("test content is valid"));
    let spec: crate::character::CharacterSpec = character.parse().expect("a character");
    let mut w = World::start_run(content, level, Some(7), Some(&spec), None, true).expect("world");
    set_score(&mut w, score);
    w
}

fn set_score(w: &mut World, value: i32) {
    let player = w.state.player;
    w.state.actors.get_mut(&player).expect("player").alignment =
        Some(crate::alignment::Score::new(value));
}

fn score(w: &World) -> i32 {
    w.state.player().alignment.expect("a score").value()
}

/// The profane gifts the player holds, by id.
fn gifts(w: &World) -> Vec<String> {
    let book = w.content.talents();
    (w.state.player().boons.iter())
        .filter(|b| {
            book.id(&b.id)
                .is_some_and(|t| w.content.profane().gift(t).is_some())
        })
        .map(|b| b.id.clone())
        .collect()
}

fn at(w: &World, text: &str) -> usize {
    let log = w.messages();
    let all: Vec<&str> = log.iter().map(|m| m.text.as_str()).collect();
    (all.iter().position(|m| *m == text)).unwrap_or_else(|| panic!("{text:?} in {all:?}"))
}

#[test]
fn gnaegans_meal_gives_its_signature_then_a_lesser_draw_then_the_deed() {
    let mut w = eater("pantry", "human,male,warrior", 0);
    eat(&mut w, "gnaegan", 0);
    let held = gifts(&w);
    assert_eq!(held.len(), 2, "{held:?}");
    assert_eq!(held[0], "rat_kings_court");
    let book = w.content.talents();
    let drawn = (w.content.profane())
        .gift(book.id(&held[1]).expect("a talent"))
        .expect("a gift");
    assert_eq!(drawn.tier, crate::content::GiftTier::Lesser, "lesser = 100");
    let name = &book.get(drawn.talent).name;
    // §4's order: the corpse's words, the signature, the draw, then the band's note.
    let order = [
        at(&w, "It is rats, many rats, and none of them fresh."),
        at(
            &w,
            "The squealing in your head dies down to a murmur, and you find you understand it.",
        ),
        at(&w, "You are Rat-king's court."),
        at(&w, &drawn.line),
        at(&w, &format!("You are {name}.")),
        at(&w, "You feel your heart harden."),
    ];
    assert!(order.is_sorted(), "{order:?}");
    // The deed: −300, in full from Neutral 0 (against no lean), into Callous.
    assert_eq!(score(&w), -300);
    // It always takes: no vomiting, and the signature's effects are read at their hooks.
    assert!(!said(&w, "You vomit!"));
    let mods = w.state.player().talent_mods(&w.content);
    let thick = if held[1] == "thick_blooded" { 2 } else { 0 };
    assert_eq!(mods.vigour.disease_checks, 4 + thick);
}

#[test]
fn an_interrupted_profane_meal_does_nothing() {
    let mut w = eater("lair", "human,male,warrior", 0);
    eat(&mut w, "gnaegan", 0);
    assert!(said(&w, "A giant rat comes into view; you stop eating."));
    assert!(gifts(&w).is_empty());
    assert_eq!(score(&w), 0);
    let here = w.player_pos();
    let corpse = w.content().object_id("gnaegan_corpse").expect("a corpse");
    let pile = w.state.current().objects_at(here);
    assert!(pile.iter().any(|s| s.object == corpse));
}

/// Records every gift of `tier` a draw could give as had by the player, until none is left.
fn give_all(w: &mut World, tier: crate::content::GiftTier) {
    let all: Vec<_> = (w.content.profane().iter())
        .filter(|g| g.tier == tier && g.drawn())
        .map(|g| g.talent)
        .collect();
    // Recorded as had, never taken: thirteen taken would end the eater (`profane_taken.rs`).
    for t in all {
        let id = w.content.talents().get(t).id.clone();
        w.state.gifts_received.insert(id);
    }
    assert_eq!(w.gift_pool(tier).0, 0, "{tier:?} emptied");
}

fn rolls(tier: crate::content::GiftTier) -> crate::content::ProfaneRolls {
    crate::content::ProfaneRolls {
        rolls: 1,
        tiers: [(tier, 100)].into(),
    }
}

fn tier_of(w: &World, t: crate::content::TalentId) -> crate::content::GiftTier {
    w.content.profane().gift(t).expect("a gift").tier
}

#[test]
fn a_draw_falls_back_up_then_down_and_an_empty_table_gives_nothing() {
    use crate::content::GiftTier;
    let mut w = eater("pantry", "human,male,warrior", 0);
    // The lesser tier emptied: a lesser roll draws a greater gift (up first).
    give_all(&mut w, GiftTier::Lesser);
    let t = w.draw_gift(&rolls(GiftTier::Lesser)).expect("a gift");
    assert_eq!(tier_of(&w, t), GiftTier::Greater);
    // The greater emptied too: up again, to the dire.
    give_all(&mut w, GiftTier::Greater);
    let t = w.draw_gift(&rolls(GiftTier::Lesser)).expect("a gift");
    assert_eq!(tier_of(&w, t), GiftTier::Dire);
    // Every tier emptied: nothing.
    let mut w = eater("pantry", "human,male,warrior", 0);
    for tier in [GiftTier::Dire, GiftTier::Greater, GiftTier::Lesser] {
        give_all(&mut w, tier);
    }
    for tier in GiftTier::ALL {
        assert_eq!(w.draw_gift(&rolls(tier)), None, "{tier:?}");
    }
    // A meal with the table empty says so, and its signature and deed still take.
    eat(&mut w, "gnaegan", 0);
    assert!(said(&w, "Nothing more of it will take in you."));
    assert!(gifts(&w).iter().any(|g| g == "rat_kings_court"));
    assert_eq!(score(&w), -300);
}

#[test]
fn a_dire_roll_falls_to_the_greater_before_the_lesser() {
    use crate::content::GiftTier;
    let mut w = eater("pantry", "human,male,warrior", 0);
    give_all(&mut w, GiftTier::Dire);
    let t = w.draw_gift(&rolls(GiftTier::Dire)).expect("a gift");
    assert_eq!(tier_of(&w, t), GiftTier::Greater);
}

#[test]
fn the_profane_deed_counts_in_full_against_the_lean_and_less_with_it() {
    // A saint: against their lean, in full.
    let mut w = eater("pantry", "human,male,warrior", 1000);
    eat(&mut w, "gnaegan", 0);
    assert_eq!(score(&w), 700);
    // The evil: with their lean, by the share of the way left (300 × 500 ⁄ 1000).
    let mut w = eater("pantry", "human,male,warrior", -500);
    eat(&mut w, "gnaegan", 0);
    assert_eq!(score(&w), -650);
}

#[test]
fn a_paladins_zeal_deserts_them_at_the_meal() {
    let mut w = eater("pantry", "human,male,paladin", 500);
    let zeal = w.content().resource_id("zeal").expect("zeal");
    w.player_mut().resources.set(zeal, 4);
    eat(&mut w, "gnaegan", 0);
    let held = w.state.player().resources.get(zeal).map(|p| p.value);
    assert_eq!(held, Some(0));
    assert!(said(&w, "Your zeal deserts you."));
}

#[test]
fn the_loader_ties_a_profane_corpse_together() {
    let gnaegan = "gives = \"rat_kings_court\", profane = { rolls = 1, tiers = { lesser = 100 } }";
    let refused = |to: &str, says: &str| {
        let mut files = ContentFiles::builtin();
        files.replace_in_table("creatures", gnaegan, to);
        let e = Content::load(&files).expect_err(says).to_string();
        assert!(e.contains(says), "{e}");
    };
    refused(&format!("{gnaegan}, vomit = 10"), "never comes back up");
    refused("gives = \"rat_kings_court\"", "go together");
    refused(
        "profane = { rolls = 1, tiers = { lesser = 100 } }",
        "go together",
    );
    refused(
        "gives = \"rat_kings_court\", profane = { rolls = 1, tiers = { lesser = 60, greater = 30 } }",
        "sum to 90",
    );
    refused(
        "gives = \"rat_kings_court\", profane = { rolls = 0, tiers = { lesser = 100 } }",
        "at least one roll",
    );
    refused(
        "gives = \"hungering\", profane = { rolls = 1, tiers = { lesser = 100 } }",
        "whose `only` is not it",
    );
    // A signature's `only` names a creature whose corpse gives it, and weighs 0.
    let mut files = ContentFiles::builtin();
    files.replace_in_table("profane", "only = \"gnaegan\"", "only = \"rat\"");
    let e = Content::load(&files).expect_err("refused").to_string();
    assert!(e.contains("whose `only` is not it"), "{e}");
    let mut files = ContentFiles::builtin();
    files.replace_in_table("profane", "weight = 0\nonly", "weight = 5\nonly");
    let e = Content::load(&files).expect_err("refused").to_string();
    assert!(e.contains("weighs 0"), "{e}");
}
