//! Corpses, the living, and offences (`world/faith/sacrifice.rs`; its K3 tests): a corpse's worth
//! by its creature's
//! level and a faith's row of 0 over its side's; the living taken (an ally, a helpless one) and
//! slain by the player's hand with no corpse, what it carried left on the altar; the summoned,
//! the unique, the awake foe, and a god of the Light's altar leaving a creature be; a spoiled
//! offering buying nothing, adding the gravest strain once, rolling once in the tier the strain
//! gives, never below the offence's least; what Pray says.

use super::sacrifice_tests::{at, lay, lay_stacks, on_altar, rules, stack};
use super::test_chapel::{
    ALTAR, befell, believer_in, chapel, hurt, next_wrath, own, piety, place_text, pray, strained,
};
use crate::content::OutcomeTier;
use crate::content::offering::ANY;
use crate::object::Stack;
use crate::test_support::{CONTENT as BUILTIN, Noticed, afflict, sheep, spawn_at, times_said};
use crate::world::*;

/// `count` corpses of creature type `creature`, each its own stack.
fn corpses(w: &World, creature: &str, count: usize) -> Vec<Stack> {
    let id = w.content.creature_id(creature).expect(creature);
    let corpse = w.content.corpse_of(id).expect("a corpse");
    (0..count)
        .map(|_| Stack::corpse(corpse, w.state.time))
        .collect()
}

/// A creature of type `id` on the altar, as made, with hit points to spare.
fn on_the_altar(w: &mut World, id: &str) -> ActorId {
    spawn_at(w, id, ALTAR, 1000, Noticed::ByPlayer)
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
    afflict(w, id, "asleep", 1);
}

fn alive(w: &World, id: ActorId) -> bool {
    w.state.actors.contains_key(&id)
}

#[test]
fn a_corpse_counts_by_its_creatures_level_and_a_faiths_zero_cancels_its_sides() {
    // Five kobold corpses to the Never-Full, who takes any corpse at more than its worth.
    let mut w = at(&own("never_full"), "never_full", 0);
    let five = corpses(&w, "kobold", 5);
    let worth = rules(&w).worth(&w.content, &five[0]);
    lay_stacks(&mut w, five);
    pray(&mut w);
    assert!(on_altar(&w).is_empty(), "taken");
    let faith = w.state.player().rare().faith.expect("a faith");
    let table = BUILTIN.piety().table(faith).expect("a table");
    let percent = u64::from(table.offerings.corpses[ANY]);
    assert!(percent > 100);
    let most = w.content.piety().most;
    assert_eq!(piety(&w), rules(&w).piety(5 * worth * percent, most));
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
    // The Howl takes any living creature at more than its worth.
    // A goblin: a kobold drops its torch burning as it dies, perhaps on the altar (`torch.rs`).
    let mut w = at(&own("howl"), "howl", 0);
    let content = w.content.clone();
    hurt(&mut w);
    let goblin = ally_on_the_altar(&mut w, "goblin");
    // Worth the level it has risen to, not its type's.
    w.edit_actor(goblin).unwrap().own_level = 9;
    let gold_id = w.content.object_id("gold_coin").unwrap();
    w.edit_actor(goblin)
        .unwrap()
        .inventory
        .set_stacks(vec![Stack::new(gold_id, 7)], &content);
    pray(&mut w);
    assert!(!alive(&w, goblin), "slain");
    assert!(times_said(&w, "You slay the goblin on the altar.") > 0);
    assert!(times_said(&w, "The goblin dies.") == 0, "told once");
    let rules = rules(&w);
    let faith = w.state.player().rare().faith.expect("a faith");
    let table = BUILTIN.piety().table(faith).expect("a table");
    let percent = u64::from(table.offerings.living[ANY]);
    let worth = rules.living_worth(9) * percent;
    assert!(worth > 0 && percent > 100);
    assert_eq!(piety(&w), rules.piety(worth, w.content.piety().most));
    // By the player's hand: the kill counts as theirs.
    assert!(w.state.progress.discovered.kills.contains("goblin"));
    // No corpse; what it carried lies on the altar, no part of this offering.
    assert_eq!(on_altar(&w), ["gold_coin"]);
    let me = w.state.player();
    assert!(me.hp < me.max_hp(), "the offering, not the prayer");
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
    sheep(&mut w, matron);
    pray(&mut w);
    assert!(alive(&w, matron));
    // The Mynster takes no living thing.
    let mut w = at(&own("mynster"), "mynster", 0);
    let kobold = ally_on_the_altar(&mut w, "kobold");
    pray(&mut w);
    assert!(alive(&w, kobold));
    assert!(times_said(&w, "You worship.") > 0);
}

/// A warrior of `faith` who prayed with a corpse of each of `creatures` and 1000 gold on their
/// god's altar.
fn offended(faith: &str, creatures: &[&str]) -> World {
    let mut w = at(&own(faith), faith, 0);
    let mut pile = vec![stack(&w, "gold_coin", 1000), stack(&w, "long_sword", 1)];
    for creature in creatures {
        pile.extend(corpses(&w, creature, 1));
    }
    lay_stacks(&mut w, pile);
    pray(&mut w);
    w
}

#[test]
fn an_offence_spoils_the_offering_and_brings_wrath_once() {
    // A kobold's corpse is the goodly side's offence.
    let w = offended("mynster", &["kobold"]);
    assert_eq!(
        on_altar(&w),
        ["long_sword"],
        "the gold and the corpse taken"
    );
    assert_eq!(piety(&w), 0, "it buys nothing");
    let faith = w.state.player().rare().faith.expect("a faith");
    let offences = &BUILTIN.piety().table(faith).expect("a table").offences;
    assert_eq!(w.strain_now(), offences.corpses["sapient"].strain);
    assert_eq!(w.state.progress.wrath, 1, "one roll");
    assert!(times_said(&w, "Your offering is an insult.") > 0);
    assert!(times_said(&w, "Your offering is taken.") == 0);
}

#[test]
fn of_two_offences_the_gravest_counts_once() {
    let strain = |creatures: &[&str]| {
        let w = offended("elder_light", creatures);
        assert_eq!(w.state.progress.wrath, 1, "{creatures:?}");
        assert_eq!(on_altar(&w), ["long_sword"], "{creatures:?}");
        w.strain_now()
    };
    let (kobold, spider) = (strain(&["kobold"]), strain(&["large_spider"]));
    assert!(kobold > spider && spider > 0, "{kobold} {spider}");
    assert_eq!(strain(&["large_spider", "kobold"]), kobold);
}

#[test]
fn the_wraths_tier_is_the_strains_and_never_below_the_offences_least() {
    // A dragon's corpse at the Old Scales', its strain and its least wrath rewritten.
    let tiers = BUILTIN.prayer().wrath;
    for (found, strain, least, tier) in [
        (0, 10, "minor", OutcomeTier::Minor),
        (0, 10, "moderate", OutcomeTier::Moderate),
        (0, 10, "great", OutcomeTier::Great),
        (0, tiers.great, "moderate", OutcomeTier::Great),
        (tiers.great, 10, "moderate", OutcomeTier::Great),
    ] {
        let dragons = |strain: u16, least: &str| {
            format!("{{ corpse = \"dragon\", strain = {strain}, least_wrath = \"{least}\" }}")
        };
        let chapel = chapel(&own("old_scales"));
        let chapel = chapel.edit("faiths", &dragons(500, "moderate"), &dragons(strain, least));
        let mut w = believer_in(chapel, "warrior", "old_scales", 0);
        strained(&mut w, found);
        let gorgon = corpses(&w, "gorgon", 1);
        lay_stacks(&mut w, gorgon);
        let outcome = next_wrath(&w, "offence", tier);
        pray(&mut w);
        assert_eq!(w.strain_now(), found + strain);
        assert!(befell(&w, &outcome), "{found}, {strain}, {least}");
    }
}

#[test]
fn a_living_spider_offends_the_weaver_and_its_death_counts_against_you() {
    let mut w = at(&own("weaver"), "weaver", 0);
    let spider = on_the_altar(&mut w, "large_spider");
    sleep(&mut w, spider);
    pray(&mut w);
    assert!(!alive(&w, spider), "consumed, as every offence is");
    assert!(w.strain_now() > 0);
    assert!(piety(&w) < 0, "the kill's own deed, and nothing bought");
    assert!(times_said(&w, "Your offering is an insult.") > 0);
}

#[test]
fn pray_says_offerings_lie_for_an_offence_and_an_ally_the_god_takes() {
    // An offence reads as an offering: Pray does not tell.
    let mut w = at(&own("weaver"), "weaver", 0);
    let spider = corpses(&w, "large_spider", 1);
    lay_stacks(&mut w, spider);
    assert_eq!(
        place_text(&w).as_deref(),
        Some("Offerings lie on the altar.")
    );
    // An ally on the Howl's altar.
    let mut w = at(&own("howl"), "howl", 0);
    lay(&mut w, &[]);
    let before = place_text(&w);
    ally_on_the_altar(&mut w, "kobold");
    w.perceive(&mut Vec::new());
    assert_ne!(place_text(&w), before);
    assert_eq!(
        place_text(&w).as_deref(),
        Some("Offerings lie on the altar.")
    );
}
