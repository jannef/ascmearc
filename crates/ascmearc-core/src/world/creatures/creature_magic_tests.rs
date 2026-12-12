//! Creatures honour the mana affixes of what they wear and wield (#525): a
//! larger pool and a faster pace, read by the same hooks as the
//! player's (`Mods::worn`: `Actor::max_mana`, `World::mana_rate`), and a
//! summoner spends from the larger pool. A creature without them is unchanged.

use crate::equipment::Equipment;
use crate::test_support::builtin as content;
use crate::world::*;

/// The showcase's summoning hall, its goblin wizard stripped of whatever gear it rolled.
fn hall(content: &Arc<Content>) -> (World, ActorId) {
    let mut w = World::new(content.clone(), "summoners", None).expect("the summoning hall");
    let kind = content.creature_id("goblin_wizard").expect("a type");
    let wizard = (w.state.actors.values())
        .find(|a| a.creature == kind)
        .expect("the wizard")
        .id;
    let me = w.state.actors.get_mut(&wizard).expect("the wizard");
    me.inventory.set_stacks(Vec::new(), &crate::test_support::CONTENT);
    me.inventory.set_equipment(Equipment::default(), &crate::test_support::CONTENT);
    me.mana = me.max_mana(content);
    (w, wizard)
}

/// `actor` puts on one `object` with affix `id` at `value` in `slot`, as gear would give it.
fn wear(w: &mut World, actor: ActorId, (object, slot): (&str, &str), (id, value): (&str, i32)) {
    let content = w.content().clone();
    let magic = crate::magic::Magic {
        rarity: crate::magic::Rarity::Magic,
        level: 1,
        affixes: vec![crate::magic::Affix {
            id: id.into(),
            tier: 1,
            value,
        }],
        name: None,
        identified: false,
        carried: 0,
        curse_known: false,
        unique: None,
    };
    let object = content.object_id(object).expect("an object");
    let slot = content.slot_id(slot).expect("a slot");
    let me = w.state.actors.get_mut(&actor).expect("the actor");
    me.inventory.push(Stack::with_magic(object, 1, magic));
    me.inventory.put_on(&[slot], me.inventory.len() - 1, &crate::test_support::CONTENT);
}

/// The wizard's maximum mana and mana pace.
fn numbers(w: &World, id: ActorId) -> (i32, u32) {
    let me = &w.state.actors[&id];
    (me.max_mana(w.content()), w.mana_rate(id))
}

/// Mana it gets back over `seconds` from none.
fn regained(w: &mut World, id: ActorId, seconds: u64) -> i32 {
    w.state.actors.get_mut(&id).expect("the actor").mana = 0;
    let start = w.time();
    let mut events = Vec::new();
    w.pass_time(std::iter::once(id), start, seconds, &mut events);
    w.state.actors[&id].mana
}

#[test]
fn a_creature_wearing_mana_affixes_has_more_mana_sooner() {
    let content = content();
    let (mut plain, id) = hall(&content);
    let (mut worn, _) = hall(&content);
    // Its Concentration aside (it deepens the pool and quickens the pace too;
    // `concentration_tests.rs`): the affixes alone.
    for w in [&mut plain, &mut worn] {
        w.state.actors.get_mut(&id).expect("the wizard").skills = Default::default();
    }
    wear(&mut worn, id, ("gold_ring", "left_ring"), ("mystic", 5));
    wear(&mut worn, id, ("jade_amulet", "neck"), ("of_clarity", 50));

    // Without them it is as its type makes it: its mana and mind, the normal pace.
    let def = content.creature(content.creature_id("goblin_wizard").expect("type"));
    let me = &plain.state.actors[&id];
    let stats = me.effective_stats(&content);
    let base = crate::mana::max_mana(&stats, def.base_mana);
    assert_eq!(numbers(&plain, id), (base, 100));
    // With them: five more, half again as fast.
    assert_eq!(numbers(&worn, id), (base + 5, 150));

    // Half an hour from nothing: a point every `regen_seconds` of its Willpower at its pace.
    let willpower = stats.score(crate::stats::Stat::Willpower);
    let every = u64::from(crate::mana::regen_seconds(willpower));
    let half_hour = 30 * 60;
    let slow = regained(&mut plain, id, half_hour);
    let fast = regained(&mut worn, id, half_hour);
    assert_eq!(
        i64::from(slow),
        i64::try_from(half_hour / every).expect("small")
    );
    assert_eq!(
        i64::from(fast),
        i64::try_from(half_hour * 3 / 2 / every).expect("small")
    );
    assert!(fast > slow);
}

/// The goblin wizard's summoning's mana cost.
fn summoning_cost(content: &Content) -> i32 {
    content
        .creature(content.creature_id("goblin_wizard").expect("type"))
        .summon
        .as_ref()
        .expect("a summoner")
        .mana
}

/// The hall's goblin wizard, its own pool one short of a summoning's cost and full; with a
/// mystic ring on when `ringed`, made with it on as its gear would be, so it starts with all
/// of the larger pool.
fn wizard_short_of_mana(content: &Arc<Content>, ringed: bool) -> (World, ActorId) {
    let (mut w, id) = hall(content);
    let cost = summoning_cost(content);
    let me = w.state.actors.get_mut(&id).expect("the wizard");
    me.mana_base -= me.max_mana(content) - (cost - 1);
    me.mana = me.max_mana(content);
    if ringed {
        wear(&mut w, id, ("gold_ring", "left_ring"), ("mystic", 5));
        let me = w.state.actors.get_mut(&id).expect("the wizard");
        me.mana = me.max_mana(content);
    }
    (w, id)
}

/// A foe's cell within any summoning's range of `id`: the one beside it, east.
fn beside(w: &World, id: ActorId) -> Pos {
    let at = w.state.actors[&id].pos;
    Pos::new(at.x + 1, at.y)
}

#[test]
fn a_summoner_one_short_of_mana_summons_nobody() {
    let content = content();
    let (w, id) = wizard_short_of_mana(&content, false);
    assert!(!w.summons_at(id, beside(&w, id)));
}

#[test]
fn a_mystic_rings_mana_lets_it_summon() {
    let content = content();
    let (w, id) = wizard_short_of_mana(&content, true);
    assert!(w.summons_at(id, beside(&w, id)));
}

#[test]
fn the_summoning_is_paid_from_the_rings_larger_pool() {
    let content = content();
    let (mut w, id) = wizard_short_of_mana(&content, true);
    let full = w.state.actors[&id].mana;
    w.creature_summons(id, &mut Vec::new());
    assert_eq!(w.state.actors[&id].mana, full - summoning_cost(&content));
}
