//! Corpses, the living, and offences (`world/faith/sacrifice.rs`; its K3 tests): a corpse's worth
//! by its creature's
//! level and a faith's row of 0 over its side's; the living taken (an ally, a helpless one) and
//! slain by the player's hand with no corpse, what it carried left on the altar; the summoned,
//! the unique, the awake foe, and a god of the Light's altar leaving a creature be; a spoiled
//! offering buying nothing, adding the gravest strain once, rolling once in the tier the strain
//! gives, never below the offence's least; what Pray says.

use super::sacrifice_tests::{
    ALTAR, at, chapel, lay, lay_stacks, on_altar, own, piety, pray, rules, stack, strain, world_of,
};
use crate::content::{CreatureSpawn, OutcomeDef, OutcomeTier};
use crate::object::Stack;
use crate::test_support::{english_of, peek, said, times_said};
use crate::world::*;

/// `count` corpses of creature type `creature`, each its own stack.
fn corpses(w: &World, creature: &str, count: usize) -> Vec<Stack> {
    let id = w.content.creature_id(creature).expect(creature);
    let corpse = w.content.corpse_of(id).expect("a corpse");
    (0..count)
        .map(|_| Stack::corpse(corpse, w.state.time))
        .collect()
}

/// A creature of type `id` on the altar, hostile or as made, with hit points to spare.
fn on_the_altar(w: &mut World, id: &str) -> ActorId {
    let spawn = CreatureSpawn {
        creature: w.content().creature_id(id).expect("a creature"),
        faction: None,
        alignment: None,
        npc: None,
        pos: ALTAR,
        route: Vec::new(),
        carry: Vec::new(),
        equipment: Default::default(),
        rolls_gear: false,
        asleep: false,
        status: Vec::new(),
    };
    let (content, level) = (w.content.clone(), w.state.current_level.clone());
    let id = crate::world::levels::travel::make_creature(&mut w.state, &content, &level, &spawn);
    w.state.actors.get_mut(&id).expect("made").hp = 1000;
    id
}

/// An ally of type `id` on the altar, charmed (no summon).
fn ally_on_the_altar(w: &mut World, id: &str) -> ActorId {
    let creature = w.content().creature_id(id).expect("a creature");
    let spell = w.content().spell_id("beguile").expect("beguile");
    let source = AllySource::Charmed {
        spell,
        faction: None,
    };
    let id = w.make_ally(creature, ALTAR, source, None);
    w.state.actors.get_mut(&id).expect("made").hp = 1000;
    id
}

fn sleep(w: &mut World, id: ActorId) {
    let status = w.content().status_id("asleep").expect("asleep");
    w.afflict(id, status, 1, None, &mut Vec::new());
}

fn alive(w: &World, id: ActorId) -> bool {
    w.state.actors.contains_key(&id)
}

/// The outcome of `tier` the next offence's wrath draws (mirrored from its stream).
fn next_wrath(w: &World, tier: OutcomeTier) -> OutcomeDef {
    let table = w.content().divine_wrath().expect("the wrath table");
    let rows: Vec<&OutcomeDef> = (table.outcomes.iter()).filter(|o| o.tier == tier).collect();
    let n = w.state.progress.wrath;
    let mut mirror = peek(w, &format!("wrath/offence/{n}"));
    (*mirror.weighted(&rows, |o| o.weight).expect("a row")).clone()
}

/// Whether the log says a line of `outcome`.
fn befell(w: &World, outcome: &OutcomeDef) -> bool {
    let lines = said(w);
    (outcome.messages.iter().chain(&outcome.otherwise)).any(|m| lines.iter().any(|l| l == m))
}

#[test]
fn a_corpse_counts_by_its_creatures_level_and_a_faiths_zero_cancels_its_sides() {
    // Five kobold corpses (level 2) to the Never-Full, who takes any corpse at 200 percent.
    let mut w = at(&own("never_full"), "never_full", 0);
    let per = rules(&w).corpse;
    assert_eq!(per, 10, "from the file");
    let level = w
        .content
        .creature(w.content.creature_id("kobold").unwrap())
        .level;
    let five = corpses(&w, "kobold", 5);
    lay_stacks(&mut w, five);
    pray(&mut w);
    assert!(on_altar(&w).is_empty(), "taken");
    let gold = 5 * per as i32 * i32::from(level) * 2;
    assert_eq!(piety(&w), gold / 10);
    // The wicked side takes a sapient's corpse; the Reckoner's own row of 0 cancels it.
    let mut w = at(&own("reckoner"), "reckoner", 0);
    let one = corpses(&w, "kobold", 1);
    lay_stacks(&mut w, one);
    pray(&mut w);
    assert_eq!(on_altar(&w), ["kobold_corpse"], "left");
    assert!(
        times_said(&w, "You bow to the dark.") > 0,
        "the worship goes ahead"
    );
    // The Howl, of the same side, takes it.
    let mut w = at(&own("howl"), "howl", 0);
    let one = corpses(&w, "kobold", 1);
    lay_stacks(&mut w, one);
    pray(&mut w);
    assert!(on_altar(&w).is_empty());
}

#[test]
fn an_ally_on_the_altar_is_slain_by_your_hand_and_leaves_no_corpse() {
    // The Howl takes any living creature at 150 percent.
    // A goblin: a kobold drops its torch burning as it dies, perhaps on the altar (`torch.rs`).
    let mut w = at(&own("howl"), "howl", 0);
    let content = w.content.clone();
    hurt_player(&mut w);
    let goblin = ally_on_the_altar(&mut w, "goblin");
    let gold_id = w.content.object_id("gold_coin").unwrap();
    w.edit_actor(goblin)
        .unwrap()
        .inventory
        .set_stacks(vec![Stack::new(gold_id, 7)], &content);
    pray(&mut w);
    assert!(!alive(&w, goblin), "slain");
    assert!(times_said(&w, "You slay the goblin on the altar.") > 0);
    assert!(times_said(&w, "The goblin dies.") == 0, "told once");
    let level = i32::from(
        w.content
            .creature(w.content.creature_id("goblin").unwrap())
            .level,
    );
    let living = rules(&w).living as i32;
    assert_eq!(living, 30, "from the file");
    assert_eq!(piety(&w), living * level * 150 / 100 / 10);
    // By the player's hand: the kill counts as theirs.
    assert!(w.state.progress.discovered.kills.contains("goblin"));
    // No corpse; what it carried lies on the altar, no part of this offering.
    assert_eq!(on_altar(&w), ["gold_coin"]);
    let me = w.state.player();
    assert!(me.hp < me.max_hp(), "the offering, not the prayer");
}

fn hurt_player(w: &mut World) {
    let max = w.state.player().max_hp();
    w.player_mut().hp = max / 2;
}

#[test]
fn a_helpless_foe_is_taken_and_an_awake_one_is_not() {
    // The Dark takes a living sapient: a sleeping kobold.
    let mut w = at(&own("dark"), "dark", 0);
    let kobold = on_the_altar(&mut w, "kobold");
    sleep(&mut w, kobold);
    pray(&mut w);
    assert!(!alive(&w, kobold));
    assert!(piety(&w) > 0);
    assert!(
        !on_altar(&w).contains(&"kobold_corpse".to_string()),
        "no corpse"
    );
    // Awake, it is no offering: the worship goes ahead.
    let mut w = at(&own("dark"), "dark", 0);
    let kobold = on_the_altar(&mut w, "kobold");
    pray(&mut w);
    assert!(alive(&w, kobold));
    assert!(times_said(&w, "You bow to the dark.") > 0);
}

#[test]
fn the_summoned_the_unique_and_a_god_of_the_light_leave_a_creature_be() {
    // A summoned ally is worth nothing and not taken.
    let mut w = at(&own("howl"), "howl", 0);
    let creature = w.content.creature_id("kobold").unwrap();
    let summoned = AllySource::Summoned { spell: None };
    let kobold = w.make_ally(creature, ALTAR, summoned, None);
    pray(&mut w);
    assert!(alive(&w, kobold));
    assert!(times_said(&w, "You bow to the dark.") > 0);
    // A unique, helpless, is never taken.
    let mut w = at(&own("howl"), "howl", 0);
    let matron = on_the_altar(&mut w, "drow_matron");
    assert!(w.content.creature(w.state.actors[&matron].creature).unique);
    sleep(&mut w, matron);
    pray(&mut w);
    assert!(alive(&w, matron));
    // Nor in a sheep's body.
    crate::test_support::sheep(&mut w, matron);
    pray(&mut w);
    assert!(alive(&w, matron));
    // The Mynster takes no living thing.
    let mut w = at(&own("mynster"), "mynster", 0);
    let kobold = ally_on_the_altar(&mut w, "kobold");
    pray(&mut w);
    assert!(alive(&w, kobold));
    assert!(times_said(&w, "You worship.") > 0);
}

#[test]
fn an_offence_spoils_the_offering_adds_its_strain_and_brings_wrath_once() {
    // A kobold's corpse at the Mynster's (the goodly side's offence) beside 1000 gold.
    let mut w = at(&own("mynster"), "mynster", 0);
    let mut pile = corpses(&w, "kobold", 1);
    pile.push(stack(&w, "gold_coin", 1000));
    pile.push(stack(&w, "long_sword", 1));
    lay_stacks(&mut w, pile);
    let outcome = next_wrath(&w, OutcomeTier::Minor);
    pray(&mut w);
    assert_eq!(
        on_altar(&w),
        ["long_sword"],
        "the gold and the corpse taken, the sword left"
    );
    assert_eq!(piety(&w), 0, "it buys nothing");
    assert_eq!(w.strain_now(), 200, "the offence's strain");
    assert_eq!(w.state.progress.wrath, 1, "one roll");
    assert!(times_said(&w, "Your offering is an insult.") > 0);
    assert!(times_said(&w, "Your offering is taken.") == 0);
    assert!(befell(&w, &outcome), "minor at 200 strain");
    // Two offences: the gravest's strain, once.
    let mut w = at(&own("elder_light"), "elder_light", 0);
    let mut pile = corpses(&w, "kobold", 1);
    pile.extend(corpses(&w, "large_spider", 1));
    lay_stacks(&mut w, pile);
    pray(&mut w);
    assert!(on_altar(&w).is_empty());
    assert_eq!(w.strain_now(), 200, "the sapient's 200, not 200 + 100");
    assert_eq!(w.state.progress.wrath, 1);
}

#[test]
fn the_wraths_tier_is_the_strains_and_never_below_the_offences_least() {
    // A dragon's corpse at the Old Scales': 500 strain on 0, moderate.
    let mut w = at(&own("old_scales"), "old_scales", 0);
    let gorgon = corpses(&w, "gorgon", 1);
    lay_stacks(&mut w, gorgon);
    let outcome = next_wrath(&w, OutcomeTier::Moderate);
    pray(&mut w);
    assert_eq!(w.strain_now(), 500);
    assert!(befell(&w, &outcome));
    // Strain already high: the tier the strain gives, great.
    let mut w = at(&own("old_scales"), "old_scales", 0);
    strain(&mut w, 200);
    let gorgon = corpses(&w, "gorgon", 1);
    lay_stacks(&mut w, gorgon);
    let outcome = next_wrath(&w, OutcomeTier::Great);
    pray(&mut w);
    assert!(befell(&w, &outcome), "700 strain");
    // A least of great over a strain that gives minor.
    let gravest = chapel(&own("old_scales")).edit(
        "faiths",
        "{ corpse = \"dragon\", strain = 500, least_wrath = \"moderate\" }",
        "{ corpse = \"dragon\", strain = 10, least_wrath = \"great\" }",
    );
    let mut w = world_of(gravest, "old_scales", 0);
    let gorgon = corpses(&w, "gorgon", 1);
    lay_stacks(&mut w, gorgon);
    let outcome = next_wrath(&w, OutcomeTier::Great);
    pray(&mut w);
    assert_eq!(w.strain_now(), 10);
    assert!(befell(&w, &outcome), "great at least");
}

#[test]
fn a_living_spider_offends_the_weaver_and_its_death_counts_against_you() {
    let mut w = at(&own("weaver"), "weaver", 0);
    let spider = on_the_altar(&mut w, "large_spider");
    sleep(&mut w, spider);
    pray(&mut w);
    assert!(!alive(&w, spider), "consumed, as every offence is");
    assert_eq!(w.strain_now(), 200);
    assert_eq!(piety(&w), -5, "the kill's own deed, and nothing bought");
    assert!(times_said(&w, "Your offering is an insult.") > 0);
}

#[test]
fn pray_says_offerings_lie_for_an_offence_and_an_ally_the_god_takes() {
    let text = |w: &World| (w.perception().pray_place()).map(|m| english_of(w.content(), &m));
    // An offence reads as an offering: Pray does not tell.
    let mut w = at(&own("weaver"), "weaver", 0);
    let spider = corpses(&w, "large_spider", 1);
    lay_stacks(&mut w, spider);
    assert_eq!(text(&w).as_deref(), Some("Offerings lie on the altar."));
    // An ally on the Howl's altar.
    let mut w = at(&own("howl"), "howl", 0);
    lay(&mut w, &[]);
    let before = text(&w);
    ally_on_the_altar(&mut w, "kobold");
    w.perceive(&mut Vec::new());
    assert_ne!(text(&w), before);
    assert_eq!(text(&w).as_deref(), Some("Offerings lie on the altar."));
}
