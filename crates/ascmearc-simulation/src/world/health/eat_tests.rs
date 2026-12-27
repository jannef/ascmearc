//! A fresh corpse's gifts to the stats (`world/health/eat.rs::corpse_gifts`): sure training marks
//! into the pile, a rare chance to widen
//! the potential, never a score; the tags' defaults under each creature's own `on_eat`; the
//! words; Gourmand's doubling; and nothing from a rotten or vomited corpse.

use crate::action::Meal;
use crate::content::{CorpseGifts, Trait};
use crate::stats::Stat;
use crate::test_support::{Scene, builtin, object, scene, times_said, trained};
use crate::world::*;

/// A lit pantry with nothing in it.
fn place() -> Scene {
    scene("#######\n#@....#\n#######").level("ambient = [200, 200, 200, 0]")
}

/// [`place`]'s content, each creature file's `from` replaced by `to`.
fn content_with(edits: &[(&str, &str)]) -> Arc<Content> {
    let edited = |place: Scene, (from, to): &(&str, &str)| place.edit("creatures", from, to);
    edits.iter().fold(place(), edited).content()
}

fn marks(w: &World, stat: Stat) -> i32 {
    w.state.player().rare().stat_marks[stat]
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
    w.edit_actor(player).unwrap().rare().satiation = Some(crate::hunger::Satiation::new(1000));
}

fn pantry(content: &Arc<Content>) -> World {
    World::new(content.clone(), "scene", Some(7)).expect("world")
}

/// What the corpse of a creature tagged `traits`, with `own` lines, gives the stats, and what each
/// of the tags gives by itself.
fn tagged(traits: &[&str], own: &str) -> (CorpseGifts, Vec<CorpseGifts>) {
    let odd = format!(
        "[[creature]]\nid = \"zz_odd\"\nname = \"odd one\"\nglyph = \"O\"\nfg = \"#806040\"\n\
         weight = 200000\nfaction = \"wildlife\"\ntraits = {traits:?}\n{own}\n"
    );
    let content = scene("").file("data/creatures/zz_odd.toml", &odd).content();
    let odd = content.creature(content.creature_id("zz_odd").expect("it"));
    let eat = odd.on_eat.clone().expect("gifts");
    let (train, widen) = (eat.train, eat.widen);
    let tags = &content.hunger().corpses.as_ref().expect("corpses").by_tag;
    let tags = traits.iter().map(|&t| tags[t].clone()).collect();
    (CorpseGifts { train, widen }, tags)
}

#[test]
fn a_corpse_gives_the_most_its_tags_give_each_stat() {
    let (both, tags) = tagged(&["giant", "ogre"], "");
    let [giant, ogre] = &tags[..] else {
        panic!("two tags");
    };
    let (strength, toughness) = (Stat::Strength, Stat::Toughness);
    assert!(
        giant.train[&strength] > ogre.train[&strength],
        "the premise"
    );
    let train = [
        (strength, giant.train[&strength]),
        (toughness, ogre.train[&toughness]),
    ];
    assert_eq!(both.train, train.into());
    assert!(
        giant.widen[&strength] > ogre.widen[&strength],
        "the premise"
    );
    assert_eq!(both.widen, giant.widen);
}

/// Stat by stat, and a 0 of its own gives nothing.
#[test]
fn a_creatures_own_gifts_stand_over_its_tags() {
    let (less, tags) = tagged(
        &["ogre"],
        "on_eat = { train = { strength = 7 }, widen = { strength = 1 } }",
    );
    let toughness = (Stat::Toughness, tags[0].train[&Stat::Toughness]);
    assert_eq!(less.train, [(Stat::Strength, 7), toughness].into());
    assert_eq!(less.widen, [(Stat::Strength, 1)].into());
    let (off, _) = tagged(
        &["ogre"],
        "on_eat = { train = { strength = 0 }, widen = { strength = 0 } }",
    );
    assert_eq!(off.train, [toughness].into());
    assert!(off.widen.is_empty());
}

#[test]
fn the_undead_give_the_stats_nothing() {
    let content = builtin();
    let undead = (content.creature_defs().iter()).filter(|c| c.traits.has(Trait::Undead));
    let mut eaten = 0;
    for (id, eat) in undead.filter_map(|c| Some((&c.id, c.on_eat.as_ref()?))) {
        assert!(eat.train.is_empty() && eat.widen.is_empty(), "{id}");
        eaten += 1;
    }
    assert!(eaten > 0);
}

#[test]
fn the_old_stat_is_an_unknown_field() {
    let beetle = "train = { toughness = 60 }";
    let e = (scene("").edit("creatures", beetle, "stat = { toughness = 10 }")).refusal();
    assert!(e.contains("unknown field `stat`"), "{e}");
}

#[test]
fn a_corpse_gives_marks_never_a_score_and_many_are_felt() {
    let content = content_with(&[]);
    let mut w = pantry(&content);
    let stats = w.state.player().stats;
    let before = marks(&w, Stat::Toughness);
    eat(&mut w, "beetle", 0);
    assert!(times_said(&w, "Crunchy.") > 0);
    assert_eq!(marks(&w, Stat::Toughness), before + 60);
    assert!(times_said(&w, "Something of its hardiness passes into you.") > 0);
    assert_eq!(w.state.player().stats, stats, "no score, no potential");
    assert!(times_said(&w, "You feel tougher!") == 0);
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
    assert!(times_said(&w, "You vomit!") > 0);
    // The corpse gives nothing, and vomiting is a deed: it takes Toughness marks.
    let after_vomit = before - 10;
    assert_eq!(marks(&w, Stat::Toughness), after_vomit);
    // Rotten: 10 hours dead, past its 8.
    eat(&mut w, "beetle", 10 * 3600);
    assert!(times_said(&w, "Ugh! The cave beetle corpse was rotten.") > 0);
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
        w.player_takes("gourmand", None);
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
    assert!(times_said(&w, "You feel you could grow tougher yet.") > 0);
}

#[test]
fn a_corpse_widens_nothing_when_its_draw_falls_on_the_chance() {
    let (w, before) = widen_drawn(false, 20);
    assert_eq!(w.state.player().stats.potential(Stat::Toughness), before);
    assert!(times_said(&w, "You feel you could grow tougher yet.") == 0);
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
    w.player_takes("gourmand", None);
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

const LEARN: &str = "Strange letters swim before your eyes, and settle into sense.";
const RISE: &str = "The letters come clearer.";

#[test]
fn a_cultists_corpse_teaches_decipher_script_up_to_its_cap() {
    let content = content_with(&[]);
    let cultist = content.creature(content.creature_id("cultist").expect("it"));
    let gift = (cultist.on_eat.as_ref()).and_then(|e| e.skills.get("decipher_script"));
    let gift = *gift.expect("its gift");
    let (gives, cap) = (u8::try_from(gift.gives), u8::try_from(gift.up_to));
    let (gives, cap) = (gives.expect("small"), cap.expect("small"));
    for (before, after, said) in [
        (None, gives, Some(LEARN)),
        (Some(10), 10 + gives, Some(RISE)),
        // Never past the cap, nothing at it, and nothing taken above it.
        (Some(cap - 1), cap, Some(RISE)),
        (Some(cap), cap, None),
        (Some(cap + 10), cap + 10, None),
    ] {
        let mut w = pantry(&content);
        trained(&mut w, "decipher_script", before);
        eat(&mut w, "cultist", 0);
        assert_eq!(decipher(&w), Some(u16::from(after)), "{before:?}");
        for line in [LEARN, RISE] {
            let times = usize::from(said == Some(line));
            assert_eq!(times_said(&w, line), times, "{before:?}: {line}");
        }
    }
}

#[test]
fn a_rotten_cultists_corpse_teaches_nothing() {
    let content = content_with(&[]);
    let mut w = pantry(&content);
    trained(&mut w, "decipher_script", None);
    // Ten hours dead, past its eight.
    eat(&mut w, "cultist", 10 * 3600);
    assert!(times_said(&w, "Ugh! The cultist corpse was rotten.") > 0);
    assert_eq!(decipher(&w), None);
    assert!(times_said(&w, LEARN) == 0);
}

#[test]
fn a_uniques_corpse_is_named_by_its_proper_name() {
    // "Gnægan the Rat King's corpse", never "the Gnægan the Rat King corpse".
    let content = content_with(&[]);
    let mut w = pantry(&content);
    let named = |id: &str| {
        let object = content.object_id(id).expect("a corpse");
        Stack::corpse(object, w.time()).describe(&content)
    };
    assert_eq!(named("gnaegan_corpse"), "Gnægan the Rat King's corpse");
    assert_eq!(named("kobold_corpse"), "a kobold corpse");
    eat(&mut w, "gnaegan", 60);
    assert!(times_said(&w, "You eat Gnægan the Rat King's corpse.") > 0);
    eat(&mut w, "kobold", 60);
    assert!(times_said(&w, "You eat the kobold corpse.") > 0);
}

/// "the last duke" leaves "a corpse of the last duke"; another's name stands before "corpse".
#[test]
fn a_name_with_its_own_the_puts_the_corpse_first() {
    let w = pantry(&content_with(&[]));
    let duke = Stack::corpse(object(&w, "last_duke_corpse"), w.time());
    assert_eq!(duke.describe(w.content()), "a corpse of the last duke");
}

#[test]
fn skill_gifts_without_words_are_refused() {
    let cultist = "on_eat = { skills = { decipher_script = { gives = 4, up_to = 30 } } }";
    let edited = |to: &str| scene("").edit("creatures", cultist, to).refusal();
    let e = edited("on_eat = { skills = { stealth = { gives = 4, up_to = 30 } } }");
    assert!(
        e.contains("`stealth` has no words in [corpses.skills]"),
        "{e}"
    );
    let e = (scene(""))
        .edit("hunger", "\ndecipher_script = {", "\ndecypher_script = {")
        .refusal();
    assert!(e.contains("unknown skill `decypher_script`"), "{e}");
}

// Profane corpses (`world/character/profane.rs::profane_meal`):
// Gnægan's meal, the draw, and the pull toward evil.

/// A giant rat out of sight that walks into view while the player eats.
fn lair() -> Scene {
    scene(
        "
#########
#@......#
#####.###
#####.###
#####1###
#########",
    )
    .level("ambient = [200, 200, 200, 0]")
    .legend('1', "creature = \"rat\", route = \"N3 S3\"")
}

/// A run in `place` as `character`, their score set to `score`.
fn eater(place: Scene, character: &str, score: i32) -> World {
    let mut w = place.character(character).kit().seed(7).world();
    set_score(&mut w, score);
    w
}

fn set_score(w: &mut World, value: i32) {
    let player = w.state.player;
    w.state
        .actors
        .get_mut(&player)
        .expect("player")
        .rare_mut()
        .alignment = Some(crate::alignment::Score::new(value));
}

fn score(w: &World) -> i32 {
    w.state.player().rare().alignment.expect("a score").value()
}

/// The profane gifts the player holds, by id.
fn gifts(w: &World) -> Vec<String> {
    let book = w.content.talents();
    (w.state.player().rare().boons.iter())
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

/// Gnægan's corpse eaten whole by a Neutral warrior.
fn gnaegans_meal() -> World {
    let mut w = eater(place(), "human,warrior", 0);
    eat(&mut w, "gnaegan", 0);
    w
}

#[test]
fn gnaegans_meal_gives_its_signature_and_a_lesser_draw() {
    let w = gnaegans_meal();
    let held = gifts(&w);
    assert_eq!(held.len(), 2, "{held:?}");
    assert_eq!(held[0], "rat_kings_court");
    let drawn = w.content.talents().id(&held[1]).expect("a talent");
    assert_eq!(tier_of(&w, drawn), crate::content::GiftTier::Lesser);
}

/// The corpse's words, the signature, the draw, then the band's note.
#[test]
fn gnaegans_meal_is_told_in_order() {
    let w = gnaegans_meal();
    let book = w.content.talents();
    let drawn = (w.content.profane())
        .gift(book.id(&gifts(&w)[1]).expect("a talent"))
        .expect("a gift");
    let name = &book.get(drawn.talent).name;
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
}

/// In full from Neutral (against no lean), and it always takes: no vomiting.
#[test]
fn gnaegans_meal_is_a_deed_that_always_takes() {
    let w = gnaegans_meal();
    assert_eq!(score(&w), -300);
    assert_eq!(times_said(&w, "You vomit!"), 0);
}

#[test]
fn an_interrupted_profane_meal_does_nothing() {
    let mut w = eater(lair(), "human,warrior", 0);
    eat(&mut w, "gnaegan", 0);
    assert!(times_said(&w, "A giant rat comes into view; you stop eating.") > 0);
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
    // Recorded as had, never taken: thirteen taken would doom the eater (`profane_taken.rs`).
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
    let mut w = eater(place(), "human,warrior", 0);
    // The lesser tier emptied: a lesser roll draws a greater gift (up first).
    give_all(&mut w, GiftTier::Lesser);
    let t = w.draw_gift(&rolls(GiftTier::Lesser)).expect("a gift");
    assert_eq!(tier_of(&w, t), GiftTier::Greater);
    // The greater emptied too: up again, to the dire.
    give_all(&mut w, GiftTier::Greater);
    let t = w.draw_gift(&rolls(GiftTier::Lesser)).expect("a gift");
    assert_eq!(tier_of(&w, t), GiftTier::Dire);
    // Every tier emptied: nothing.
    let mut w = eater(place(), "human,warrior", 0);
    for tier in [GiftTier::Dire, GiftTier::Greater, GiftTier::Lesser] {
        give_all(&mut w, tier);
    }
    for tier in GiftTier::ALL {
        assert_eq!(w.draw_gift(&rolls(tier)), None, "{tier:?}");
    }
    // A meal with the table empty says so, and its signature and deed still take.
    eat(&mut w, "gnaegan", 0);
    assert!(times_said(&w, "Nothing more of it will take in you.") > 0);
    assert!(gifts(&w).iter().any(|g| g == "rat_kings_court"));
    assert_eq!(score(&w), -300);
}

#[test]
fn a_dire_roll_falls_to_the_greater_before_the_lesser() {
    use crate::content::GiftTier;
    let mut w = eater(place(), "human,warrior", 0);
    give_all(&mut w, GiftTier::Dire);
    let t = w.draw_gift(&rolls(GiftTier::Dire)).expect("a gift");
    assert_eq!(tier_of(&w, t), GiftTier::Greater);
}

#[test]
fn the_profane_deed_counts_in_full_against_the_lean_and_less_with_it() {
    // A saint: against their lean, in full.
    let mut w = eater(place(), "human,warrior", 1000);
    eat(&mut w, "gnaegan", 0);
    assert_eq!(score(&w), 700);
    // The evil: with their lean, by the share of the way left (300 × 500 ⁄ 1000).
    let mut w = eater(place(), "human,warrior", -500);
    eat(&mut w, "gnaegan", 0);
    assert_eq!(score(&w), -650);
}

#[test]
fn the_loader_ties_a_profane_corpse_together() {
    let gnaegan = "gives = \"rat_kings_court\", profane = { rolls = 1, tiers = { lesser = 100 } }";
    let refused = |to: &str, says: &str| {
        let e = scene("").edit("creatures", gnaegan, to).refusal();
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
    let e = scene("")
        .edit("profane", "only = \"gnaegan\"", "only = \"rat\"")
        .refusal();
    assert!(e.contains("whose `only` is not it"), "{e}");
    let e = scene("")
        .edit("profane", "weight = 0\nonly", "weight = 5\nonly")
        .refusal();
    assert!(e.contains("weighs 0"), "{e}");
}

#[test]
fn a_ranks_meat_is_told_with_its_entrys_words() {
    let mut w = pantry(&content_with(&[]));
    eat(&mut w, "greater_ghast", 0);
    assert_eq!(times_said(&w, "Carrion upon carrion."), 1);
}
