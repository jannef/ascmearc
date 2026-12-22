//! Theft on a cooldown and the blink to reach you:
//! `snatch.rs` and `blink.rs`, with the bearers' rows.

use crate::action::AttackKind;
use crate::character::CharacterSpec;
use crate::content::CreatureSpawn;
use crate::geom::Pos;
use crate::object::Stack;
use crate::stats::Stat;
use crate::test_support::{CONTENT as BUILTIN, last};
use crate::world::combat::powers::Moments;
use crate::world::*;

/// A kitted human warrior in the showcase (seed 7), alone on the level, carrying only what they
/// wear and wield, in an open room of floor 21 by 11 cells walled round, its west end at the
/// player's cell.
fn arena() -> World {
    let content = crate::test_support::builtin();
    let spec: CharacterSpec = "human,warrior".parse().expect("a character");
    let mut w = World::start_run(
        BUILTIN.clone(),
        "showcase",
        Some(7),
        Some(&spec),
        None,
        true,
    )
    .expect("world");
    let player = w.state.player;
    w.state.actors.retain(|&id, _| id == player);
    let me = w.player_mut();
    for i in (0..me.inventory.len()).rev() {
        if !me.equipment().holds(i) {
            me.edit(&content).inventory.remove_one(i, &content);
        }
    }
    let (floor, wall) = (
        w.content().terrain_id("floor").expect("floor"),
        w.content().terrain_id("wall").expect("wall"),
    );
    let me = w.player_pos();
    for dy in -6i32..=6 {
        for dx in -1..=21 {
            let edge = dy.abs() == 6 || dx == -1 || dx == 21;
            let p = Pos::new(me.x + dx, me.y + dy);
            w.set_terrain(p, if edge { wall } else { floor });
            let level = w.state.current_mut();
            level.traps.remove(&p);
        }
    }
    w
}

/// A creature of type `kind` at `p`, of the undead (hostile to the player).
fn put(w: &mut World, kind: &str, p: Pos) -> ActorId {
    let undead = w.content().factions().id("undead").expect("undead");
    let spawn = CreatureSpawn {
        creature: w.content().creature_id(kind).expect("a creature"),
        faction: Some(undead),
        alignment: None,
        npc: None,
        pos: p,
        route: Vec::new(),
        carry: Vec::new(),
        equipment: Default::default(),
        rolls_gear: false,
        asleep: false,
        status: Vec::new(),
    };
    let (content, level) = (w.content.clone(), w.state.current_level.clone());
    crate::world::levels::travel::make_creature(&mut w.state, &content, &level, &spawn)
}

/// Gives the player `count` of object `id`, at the end of their pack; its position.
fn give(w: &mut World, id: &str, count: u32) -> usize {
    let content = w.content.clone();
    let object = w.content().object_id(id).expect("an object");
    let me = w.player_mut();
    me.edit(&content)
        .inventory
        .push(Stack::new(object, count), &content);
    me.inventory.len() - 1
}

fn has_status(w: &World, who: ActorId, id: &str) -> bool {
    let status = w.content().status_id(id).expect("a status");
    w.state.actors[&who].effects.has(status)
}

fn clear_status(w: &mut World, who: ActorId, id: &str) {
    let content = w.content.clone();
    let status = w.content().status_id(id).expect("a status");
    let actor = w.state.actors.get_mut(&who).expect("an actor");
    actor.edit(&content).effects.remove(status);
}

fn carries(w: &World, who: ActorId, id: &str) -> u32 {
    let object = w.content().object_id(id).expect("an object");
    (w.state.actors[&who].inventory.iter())
        .filter(|s| s.object == object)
        .map(|s| s.count)
        .sum()
}

/// Lets `thief` try its luck on a hit, the cooldown cleared, until it takes something (at most
/// `tries` times); how many tries it took.
fn snatch_until(w: &mut World, thief: ActorId, tries: u32) -> Option<u32> {
    let player = w.state.player;
    let before = w.state.actors[&thief].inventory.len();
    for n in 1..=tries {
        clear_status(w, thief, "theft");
        w.asked(
            (thief, player),
            (Moments::WOUND_DEALT, AttackKind::Melee),
            &mut Vec::new(),
        );
        if w.state.actors[&thief].inventory.len() > before {
            return Some(n);
        }
    }
    None
}

/// Rigs the next snatch of `thief` at the player (`snatch/<thief>/<player>`: the Steal contest,
/// the player's Willpower against the thief's Dexterity, Steal, and hand) to be `made` at its
/// edge or failed by one.
fn rig_snatch(w: &mut World, thief: ActorId, made: bool) {
    let content = w.content().clone();
    let player = w.state.player;
    let them = &w.state.actors[&thief];
    let steals = content
        .creature(them.creature)
        .steals
        .as_ref()
        .expect("a thief");
    let hand = them.effective_stats().modifier(Stat::Dexterity)
        + them.skill_effect(&content, crate::skills::Effect::Steal)
        + steals.hand;
    let will = (w.state.player().effective_stats()).modifier(Stat::Willpower);
    let label = format!(
        "snatch/{}/{}",
        w.state.actors.key(thief),
        w.state.actors.key(player)
    );
    crate::test_support::rig(w, &label, |rng| {
        let theirs = crate::combat::roll_natural(rng);
        crate::combat::roll_natural(rng) == theirs + will - hand - i32::from(!made)
    });
}

/// `thief`'s melee hit on the player, its contest rigged `made` or failed by one.
fn snatch(w: &mut World, thief: ActorId, made: bool) {
    rig_snatch(w, thief, made);
    let player = w.state.player;
    w.asked(
        (thief, player),
        (Moments::WOUND_DEALT, AttackKind::Melee),
        &mut Vec::new(),
    );
}

/// The arena with a pixie (a thief of small things) east of the player, who carries 3 loaves and
/// 40 gold coins.
fn pixie_and_purse() -> (World, ActorId) {
    let mut w = arena();
    let me = w.player_pos();
    let pixie = put(&mut w, "pixie", me.step(Dir::E));
    w.perceive(&mut Vec::new());
    give(&mut w, "bread", 3);
    give(&mut w, "gold_coin", 40);
    (w, pixie)
}

/// The arena with a nymph (a thief of anything) east of the player, who carries only what they
/// wear and wield.
fn nymph() -> (World, ActorId) {
    let mut w = arena();
    let me = w.player_pos();
    let nymph = put(&mut w, "nymph", me.step(Dir::E));
    w.perceive(&mut Vec::new());
    (w, nymph)
}

#[test]
fn a_thief_s_hit_takes_a_small_stack_whole_on_a_made_contest() {
    let (mut w, pixie) = pixie_and_purse();
    snatch(&mut w, pixie, true);
    assert_eq!(
        carries(&w, pixie, "gold_coin"),
        40,
        "the coins, all of them"
    );
    assert_eq!(carries(&w, w.state.player, "gold_coin"), 0);
}

#[test]
fn a_thief_s_hit_takes_nothing_on_a_contest_failed_by_one() {
    let (mut w, pixie) = pixie_and_purse();
    snatch(&mut w, pixie, false);
    assert_eq!(carries(&w, w.state.player, "gold_coin"), 40);
    assert!(w.state.actors[&pixie].inventory.is_empty());
}

#[test]
fn a_thief_of_small_things_never_takes_what_is_not_small() {
    let (mut w, pixie) = pixie_and_purse();
    snatch(&mut w, pixie, true);
    assert_eq!(carries(&w, pixie, "bread"), 0, "bread is not small");
    assert_eq!(carries(&w, w.state.player, "bread"), 3);
}

#[test]
fn a_snatch_is_told() {
    let (mut w, pixie) = pixie_and_purse();
    snatch(&mut w, pixie, true);
    assert_eq!(last(&w), "The pixie snatches 40 gold coins from you!");
}

#[test]
fn a_snatch_puts_the_thief_on_its_cooldown() {
    let (mut w, pixie) = pixie_and_purse();
    snatch(&mut w, pixie, true);
    assert!(has_status(&w, pixie, "theft"));
}

#[test]
fn on_its_cooldown_a_thief_s_hit_takes_nothing() {
    let (mut w, pixie) = pixie_and_purse();
    let status = w.content().status_id("theft").expect("a status");
    w.afflict(pixie, status, 1, None, &mut Vec::new());
    snatch(&mut w, pixie, true);
    assert_eq!(carries(&w, w.state.player, "gold_coin"), 40);
}

#[test]
fn a_thief_s_shot_takes_nothing() {
    // Theft is up close.
    let (mut w, pixie) = pixie_and_purse();
    rig_snatch(&mut w, pixie, true);
    let player = w.state.player;
    w.asked(
        (pixie, player),
        (Moments::WOUND_DEALT, AttackKind::Ranged),
        &mut Vec::new(),
    );
    assert_eq!(carries(&w, player, "gold_coin"), 40);
}

#[test]
fn a_snatch_is_the_players_steal_contest_against_their_willpower() {
    // The roll a will of 10 loses to, a will of 18 keeps its loaf against: the one contest the
    // player's Steal makes.
    let (mut w, nymph) = nymph();
    give(&mut w, "bread", 1);
    let willpower = |w: &mut World, score: u8| {
        let mut scores = w.state.player().stats.scores();
        scores[crate::stats::Stat::Willpower] = score;
        w.edit_player().stats = crate::stats::Stats::new(scores, scores);
    };
    willpower(&mut w, 10);
    rig_snatch(&mut w, nymph, true);
    let mut strong = w.clone();
    willpower(&mut strong, 18);
    let player = w.state.player;
    w.asked(
        (nymph, player),
        (Moments::WOUND_DEALT, AttackKind::Melee),
        &mut Vec::new(),
    );
    strong.asked(
        (nymph, player),
        (Moments::WOUND_DEALT, AttackKind::Melee),
        &mut Vec::new(),
    );
    assert_eq!(carries(&w, nymph, "bread"), 1, "a will of 10 loses it");
    assert_eq!(carries(&strong, nymph, "bread"), 0, "a will of 18 keeps it");
}

#[test]
fn a_snatch_never_takes_what_is_worn_or_wielded() {
    let (mut w, nymph) = nymph();
    assert!((0..w.state.player().inventory.len()).any(|i| w.state.player().equipment().holds(i)));
    let count = w.state.player().inventory.len();
    snatch(&mut w, nymph, true);
    assert_eq!(w.state.player().inventory.len(), count);
}

#[test]
fn a_snatch_with_nothing_to_take_starts_no_cooldown() {
    let (mut w, nymph) = nymph();
    snatch(&mut w, nymph, true);
    assert!(!has_status(&w, nymph, "theft"));
}

#[test]
fn a_snatch_takes_the_loose_loaf_and_leaves_the_kit_on() {
    let (mut w, nymph) = nymph();
    let count = w.state.player().inventory.len();
    give(&mut w, "bread", 1);
    snatch(&mut w, nymph, true);
    assert_eq!(carries(&w, nymph, "bread"), 1);
    assert_eq!(w.state.player().inventory.len(), count);
    assert!((0..count).all(|i| w.state.player().equipment().holds(i)));
}

#[test]
fn what_it_took_falls_where_it_dies() {
    let mut w = arena();
    let me = w.player_pos();
    let at = me.step(Dir::E);
    let pixie = put(&mut w, "pixie", at);
    w.perceive(&mut Vec::new());
    give(&mut w, "gold_coin", 12);
    snatch(&mut w, pixie, true);
    assert_eq!(carries(&w, pixie, "gold_coin"), 12, "taken");
    let now = w.state.time;
    w.dies(pixie, Some(w.state.player), None, now, &mut Vec::new());
    let gold = w.content().object_id("gold_coin").expect("gold");
    let pile = w.state.current().objects_at(at);
    assert_eq!(
        (pile.iter().filter(|s| s.object == gold))
            .map(|s| s.count)
            .sum::<u32>(),
        12
    );
}

/// A quest's object is never stolen; the thief picks among the rest, or takes nothing.
/// The nymph's world with the player carrying 5 apples, which the showcase's quest asks for.
fn nymph_and_apples() -> (World, ActorId) {
    let (mut w, nymph) = nymph();
    let apple = w.content().object_id("apple").expect("apple");
    assert!(w.quest_objects().contains(&apple), "a quest asks for them");
    give(&mut w, "apple", 5);
    (w, nymph)
}

/// A quest's object is never stolen.
#[test]
fn a_snatch_never_takes_a_quests_object() {
    let (mut w, nymph) = nymph_and_apples();
    snatch(&mut w, nymph, true);
    assert_eq!(carries(&w, w.state.player, "apple"), 5);
    assert!(w.state.actors[&nymph].inventory.is_empty());
}

#[test]
fn a_snatch_at_only_a_quests_object_starts_no_cooldown() {
    let (mut w, nymph) = nymph_and_apples();
    snatch(&mut w, nymph, true);
    assert!(!has_status(&w, nymph, "theft"));
}

#[test]
fn beside_a_quests_object_a_snatch_takes_the_rest() {
    let (mut w, nymph) = nymph_and_apples();
    give(&mut w, "bread", 1);
    snatch(&mut w, nymph, true);
    assert_eq!(carries(&w, nymph, "bread"), 1);
    assert_eq!(carries(&w, w.state.player, "apple"), 5);
}

/// A thief that leaves nothing where it dies (risen, summoned) never steals, nor strikes
/// to steal.
#[test]
fn a_risen_or_summoned_thief_never_steals() {
    for summoned in [false, true] {
        let mut w = arena();
        let me = w.player_pos();
        let nymph = put(&mut w, "nymph", me.step(Dir::E));
        let (now, player) = (w.state.time, w.state.player);
        let them = w.state.actors.get_mut(&nymph).expect("nymph");
        match summoned {
            false => them.rare_mut().risen = Some(now),
            true => {
                w.state.actors.set_ally(
                    &w.content,
                    nymph,
                    Some(Ally {
                        master: player,
                        source: AllySource::Summoned { spell: None },
                        order: Default::default(),
                        retinue: false,
                        until: None,
                        rooted: false,
                    }),
                );
            }
        }
        w.perceive(&mut Vec::new());
        give(&mut w, "bread", 1);
        assert!(!w.snatches_at(nymph, player));
        assert_eq!(snatch_until(&mut w, nymph, 200), None);
        assert_eq!(carries(&w, player, "bread"), 1);
    }
}

#[test]
fn it_never_steals_from_a_creature() {
    let mut w = arena();
    let content = w.content.clone();
    let me = w.player_pos();
    let nymph = put(&mut w, "nymph", Pos::new(me.x + 5, me.y));
    let victim = put(&mut w, "kobold", Pos::new(me.x + 6, me.y));
    let bread = w.content().object_id("bread").expect("bread");
    w.edit_actor(victim)
        .expect("kobold")
        .inventory
        .set_stacks(vec![Stack::new(bread, 2)], &content);
    for _ in 0..200 {
        clear_status(&mut w, nymph, "theft");
        w.asked(
            (nymph, victim),
            (Moments::WOUND_DEALT, AttackKind::Melee),
            &mut Vec::new(),
        );
    }
    assert_eq!(carries(&w, victim, "bread"), 2);
    assert!(w.state.actors[&nymph].inventory.is_empty());
}

/// A blink dog at `dog`, ringed by `ring` kobolds of its side on the cells around it.
fn hemmed(w: &mut World, dog: Pos, ring: bool) -> ActorId {
    let id = put(w, "blink_dog", dog);
    if ring {
        for d in Dir::ALL {
            put(w, "kobold", dog.step(d));
        }
    }
    id
}

#[test]
fn a_blink_dog_hemmed_in_blinks_beside_its_target_then_walks_on_its_cooldown() {
    let mut w = arena();
    let me = w.player_pos();
    let player = w.state.player;
    let dog = hemmed(&mut w, Pos::new(me.x + 4, me.y), true);
    w.perceive(&mut Vec::new());
    assert_eq!(
        w.fight(dog, player, me),
        crate::world::creatures::ai::Plan::Blink(me)
    );
    let mut events = Vec::new();
    w.creature_blinks(dog, me, &mut events);
    let at = w.state.actors[&dog].pos;
    assert_eq!(at.chebyshev(me), 1, "beside the player");
    assert!(at.chebyshev(Pos::new(me.x + 4, me.y)) <= 6);
    assert!(has_status(&w, dog, "blink"));
    assert_eq!(last(&w), "The blink dog is suddenly beside you.");
    // Back in its ring, on its cooldown, it waits as any other would.
    w.state.actors.get_mut(&dog).expect("dog").pos = Pos::new(me.x + 4, me.y);
    assert_eq!(
        w.fight(dog, player, me),
        crate::world::creatures::ai::Plan::Wait
    );
    // Its cooldown eased, it blinks again.
    clear_status(&mut w, dog, "blink");
    assert_eq!(
        w.fight(dog, player, me),
        crate::world::creatures::ai::Plan::Blink(me)
    );
}

#[test]
fn an_anchored_blink_dog_never_blinks() {
    let mut w = arena();
    let me = w.player_pos();
    let player = w.state.player;
    let dog = hemmed(&mut w, Pos::new(me.x + 4, me.y), true);
    let anchor = w.content().tuning().teleport.expect("the rule").anchor;
    w.afflict(dog, anchor, 1, None, &mut Vec::new());
    w.perceive(&mut Vec::new());
    assert_eq!(
        w.fight(dog, player, me),
        crate::world::creatures::ai::Plan::Wait
    );
}

#[test]
fn an_open_way_is_walked_and_a_blink_needs_range_and_sight() {
    let mut w = arena();
    let me = w.player_pos();
    let player = w.state.player;
    // Unhemmed, it runs.
    let dog = hemmed(&mut w, Pos::new(me.x + 4, me.y), false);
    assert!(matches!(
        w.fight(dog, player, me),
        crate::world::creatures::ai::Plan::Step(_)
    ));
    w.state.actors.retain(|&id, _| id == player);
    // Too far: no cell beside the player lies within six of it.
    let far = hemmed(&mut w, Pos::new(me.x + 8, me.y), true);
    assert!(w.blink_landings(far, me).is_empty());
    assert_eq!(
        w.fight(far, player, me),
        crate::world::creatures::ai::Plan::Wait
    );
    w.state.actors.retain(|&id, _| id == player);
    // Out of its sight: a wall across the room (a door it cannot open, for all it knows)
    // hides every cell beside the player.
    let content = w.content().clone();
    let wall = content.terrain_id("wall").expect("wall");
    for dy in -5..=5 {
        let p = Pos::new(me.x + 2, me.y + dy);
        w.set_terrain(p, wall);
    }
    let shut = put(&mut w, "blink_dog", Pos::new(me.x + 4, me.y));
    assert!(w.blink_landings(shut, me).is_empty());
    assert_eq!(
        w.fight(shut, player, me),
        crate::world::creatures::ai::Plan::Wait
    );
}

#[test]
fn an_unseen_blink_says_nothing_and_the_blink_is_deterministic() {
    let landing = |w: &mut World| {
        let me = w.player_pos();
        let dog = hemmed(w, Pos::new(me.x + 4, me.y), true);
        w.creature_blinks(dog, me, &mut Vec::new());
        w.state.actors[&dog].pos
    };
    let (mut a, mut b) = (arena(), arena());
    assert_eq!(landing(&mut a), landing(&mut b));
    // Beside a kobold behind a wall the player cannot see through, nothing is said.
    let mut w = arena();
    let me = w.player_pos();
    let content = w.content().clone();
    let wall = content.terrain_id("wall").expect("wall");
    for dy in -5..=5 {
        let p = Pos::new(me.x + 2, me.y + dy);
        w.set_terrain(p, wall);
    }
    let dog = put(&mut w, "blink_dog", Pos::new(me.x + 8, me.y));
    let prey = Pos::new(me.x + 12, me.y);
    put(&mut w, "kobold", prey);
    w.perceive(&mut Vec::new());
    let before = w.messages().len();
    w.creature_blinks(dog, prey, &mut Vec::new());
    assert_eq!(w.state.actors[&dog].pos.chebyshev(prey), 1);
    assert_eq!(w.messages().len(), before);
}
