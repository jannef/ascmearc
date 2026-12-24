//! Spells aimed at a corpse (`world/magic/corpse_spell.rs`; the spell types design §7 entries 2, 29, 30):
//! Charnel burst, Grave feast, Rouse the dead and its berserk, on the shipped spells.

use crate::ability::{Ability, Aim};
use crate::action::{Action, Event, ReadTarget};
use crate::content::Stance;
use crate::dump::{self, Layer};
use crate::object::Stack;
use crate::test_support::{
    kobold_at, last, learn, peek, pond_hall, refuses, rig, run, spell_id, times_said, wizard_in,
};
use crate::time::Duration;
use crate::world::*;

/// The spell types' lit hall, the player at (2, 3) knowing the three spells, with mana.
fn world(seed: u64) -> World {
    let mut w = wizard_in(pond_hall(), seed);
    for spell in ["charnel_burst", "grave_feast", "rouse_the_dead"] {
        learn(&mut w, spell);
    }
    w.edit_player().mana_base = 400;
    w.player_mut().mana = 400;
    w.player_mut().weapon_skills = Default::default();
    w
}

/// A corpse of `creature` lies at `at`, died now.
fn lay(w: &mut World, creature: &str, at: Pos) {
    let content = w.content().clone();
    let kind = content.creature_id(creature).expect("a creature");
    let corpse = content.corpse_of(kind).expect("it leaves a corpse");
    let stack = Stack::corpse(corpse, w.state.time);
    let level = w.state.current_mut();
    let mut pile = level.objects_at(at).to_vec();
    pile.insert(0, stack);
    level.set_pile(at, pile);
    *w.perception = w.computed_perception();
}

fn cast(w: &mut World, spell: &str, at: Pos) {
    w.apply(&Action::Cast(spell.into(), Some(at)));
}

fn corpses_at(w: &World, at: Pos) -> usize {
    (w.state.current().objects_at(at).iter())
        .filter(|s| w.content().object(s.object).corpse.is_some())
        .count()
}

/// The actors of type `creature` on the level but those the hall's map placed in its closet.
fn of_type(w: &World, creature: &str) -> Vec<ActorId> {
    let kind = w.content().creature_id(creature).expect("a creature");
    (w.state.actors.values())
        .filter(|a| a.creature == kind && a.pos != Pos::new(20, 1))
        .map(|a| a.id)
        .collect()
}

/// The zombies of `creature` on the level.
fn zombies(w: &World, creature: &str) -> Vec<ActorId> {
    of_type(w, &format!("{creature}+zombie"))
}

/// The corpse on top at `at` has lain there until it rotted.
fn rot(w: &mut World, at: Pos) {
    let content = w.content().clone();
    let now = w.state.time.seconds();
    let pile = w.state.current_mut().objects.get_mut(&at).expect("a pile");
    let food = content.object(pile[0].object).food.expect("it rots");
    // Only just: it has not rotted away by the end of a turn.
    let age = food.keeps.expect("it rots").as_seconds();
    pile[0].set_died(Some(crate::time::GameTime::from_seconds(now - age)));
}

/// The percent chance a rise of the shipped Rouse the dead comes up berserk.
fn berserk_chance(w: &World) -> u32 {
    let rise = w
        .content()
        .spell(spell_id("rouse_the_dead"))
        .effect
        .rise
        .as_ref();
    u32::from(rise.expect("it raises").berserk)
}

/// The player's next rise rigged by its one draw to come up berserk (`berserk`) or serving: the
/// draw just under the chance, or on it.
fn rig_rise(w: &mut World, berserk: bool) {
    let chance = berserk_chance(w);
    let wanted = if berserk { chance - 1 } else { chance };
    rig(w, "corpse_spell/berserk/player", |rng| {
        rng.below(100) == wanted
    });
}

/// A fresh corpse of `creature` at `at` roused, rigged to rise berserk (`want`) or serving: the
/// world and the zombie that rose.
fn rising(want: bool, creature: &str, at: Pos) -> (World, ActorId) {
    let mut w = world(1);
    lay(&mut w, creature, at);
    rig_rise(&mut w, want);
    cast(&mut w, "rouse_the_dead", at);
    let id = zombies(&w, creature)[0];
    assert_eq!(w.state.actors[&id].rare().risen.is_some(), want);
    (w, id)
}

/// `spell` cast at `at`, as an action.
fn at_cell(spell: &str, at: Pos) -> Action {
    Action::Cast(spell.into(), Some(at))
}

#[test]
fn they_are_refused_with_no_corpse_in_sight() {
    let mut w = world(1);
    // Nothing on the cell, and a corpse behind a wall the player cannot see.
    let behind = Pos::new(20, 1);
    lay(&mut w, "kobold", behind);
    let none = "There is no corpse there.";
    for (spell, at, line) in [
        (
            "charnel_burst",
            Pos::new(4, 3),
            "There is nothing there to burst.",
        ),
        ("rouse_the_dead", behind, none),
        ("grave_feast", Pos::new(3, 3), none),
    ] {
        refuses(&mut w, at_cell(spell, at), line);
    }
    assert_eq!(corpses_at(&w, behind), 1);
}

#[test]
fn one_cast_with_no_cell_asks_for_it() {
    let mut w = world(1);
    let turn = w.state.turn;
    w.apply(&Action::Cast("rouse_the_dead".into(), None));
    assert!(last(&w).starts_with("Cast it where?"));
    assert_eq!(w.state.turn, turn);
}

#[test]
fn the_perception_shows_the_corpses_in_sight_nearest_first() {
    let mut w = world(1);
    lay(&mut w, "kobold", Pos::new(9, 1));
    lay(&mut w, "kobold", Pos::new(4, 3));
    lay(&mut w, "kobold", Pos::new(20, 1));
    let view = w.perception();
    assert_eq!(
        view.corpses_in_sight(),
        vec![Pos::new(4, 3), Pos::new(9, 1)]
    );
    assert!(view.corpse_at(Pos::new(4, 3)));
    assert!(!view.corpse_at(Pos::new(20, 1)), "behind a wall");
}

#[test]
fn the_aim_is_named_a_corpse() {
    let w = world(1);
    for spell in ["charnel_burst", "grave_feast", "rouse_the_dead"] {
        assert_eq!(
            Ability::Spell(spell_id(spell)).aim(w.content()),
            Aim::Corpse
        );
    }
    let text = dump::ascii(&w, &[Layer::Abilities]);
    assert!(
        text.contains("Rouse the dead (spell): a corpse you see"),
        "{text}"
    );
    assert!(
        text.contains("Grave feast (spell): a corpse you see"),
        "{text}"
    );
    // The spells layer has words for a rise, which rolls nothing.
    let spells = dump::ascii(&w, &[Layer::Spells]);
    assert!(spells.contains("Rouse the dead (difficulty 32"), "{spells}");
    assert!(spells.contains("Charnel burst (difficulty 17"), "{spells}");
}

#[test]
fn the_burst_uses_the_corpse_up_where_it_lies() {
    let mut w = world(2);
    let at = Pos::new(9, 3);
    lay(&mut w, "kobold", at);
    // Standing in the way, it does not stop the burst: it flies nowhere.
    let between = kobold_at(&mut w, (3, 0), 500);
    let beside = kobold_at(&mut w, (8, 0), 500);
    let far = kobold_at(&mut w, (11, 0), 500);
    let (mana, turn) = (w.state.player().mana, w.state.turn);
    cast(&mut w, "charnel_burst", at);
    assert!(w.state.turn > turn);
    assert!(w.state.player().mana < mana);
    assert_eq!(corpses_at(&w, at), 0, "used up");
    let hp = |w: &World, id: ActorId| w.state.actors[&id].hp;
    assert!(hp(&w, beside) < 500, "beside it");
    assert_eq!(hp(&w, between), 500, "not on the way");
    assert_eq!(hp(&w, far), 500, "past its radius");
    // Its blood is spattered as a kill's.
    assert!(!w.state.current().blood.is_empty());
    // No second burst from it.
    let again = w.state.turn;
    cast(&mut w, "charnel_burst", at);
    assert_eq!(w.state.turn, again);
}

#[test]
fn a_burst_on_a_rotten_corpse_and_on_ones_own_cell_goes_off() {
    let mut w = world(3);
    let here = w.player_pos();
    lay(&mut w, "kobold", here);
    // Rotten: its stage is not read.
    rot(&mut w, here);
    let hp = w.state.player().hp;
    cast(&mut w, "charnel_burst", here);
    assert_eq!(corpses_at(&w, here), 0);
    assert!(w.state.player().hp < hp, "no one is spared it");
}

#[test]
fn a_burst_out_of_range_is_refused() {
    let mut w = world(3);
    let far = Pos::new(17, 3);
    lay(&mut w, "kobold", far);
    refuses(
        &mut w,
        at_cell("charnel_burst", far),
        "That is out of range.",
    );
    assert_eq!(corpses_at(&w, far), 1);
}

#[test]
fn a_kill_of_the_burst_leaves_a_corpse_for_the_next() {
    let mut w = world(4);
    let at = Pos::new(7, 1);
    lay(&mut w, "kobold", at);
    let victim = kobold_at(&mut w, (6, -2), 1);
    let next = w.state.actors[&victim].pos;
    cast(&mut w, "charnel_burst", at);
    assert!(!w.state.actors.contains_key(&victim), "slain");
    assert_eq!(corpses_at(&w, at), 0);
    assert_eq!(corpses_at(&w, next), 1, "the next link of the chain");
    let turn = w.state.turn;
    cast(&mut w, "charnel_burst", next);
    assert!(w.state.turn > turn);
    assert_eq!(corpses_at(&w, next), 0);
}

#[test]
fn the_top_most_corpse_of_a_pile_is_the_one_used() {
    let mut w = world(4);
    let at = Pos::new(5, 1);
    lay(&mut w, "kobold", at);
    lay(&mut w, "ogre", at);
    cast(&mut w, "rouse_the_dead", at);
    assert_eq!(corpses_at(&w, at), 1);
    let kobold = w
        .content()
        .corpse_of(w.content().creature_id("kobold").expect("kobolds"));
    assert!(
        w.state
            .current()
            .objects_at(at)
            .iter()
            .any(|s| Some(s.object) == kobold)
    );
    assert_eq!(zombies(&w, "ogre").len(), 1);
}

/// A kobold's corpse beside a player with `hp` hit points and `mana` mana, feasted on: the world
/// after, what the feast's dice heal and give (one stream, the heal first), and its cost.
fn feasted(hp: i32, mana: i32) -> (World, [i32; 2], i32) {
    let mut w = world(5);
    let beside = Pos::new(3, 3);
    lay(&mut w, "kobold", beside);
    w.player_mut().hp = hp;
    w.player_mut().mana = mana;
    let content = w.content().clone();
    let feast = content.spell(spell_id("grave_feast"));
    let me = w.state.player();
    let heal = me.spell_roll(&content, feast, CastBy::Own).expect("dice");
    let cost = me.spell_cost(&content, feast);
    let mut rng = peek(&w, "corpse_spell/feast/player");
    let heals = heal.roll(&mut rng, 0);
    let gives = feast.effect.mana.expect("it gives mana").roll(&mut rng, 0);
    cast(&mut w, "grave_feast", beside);
    assert_eq!(corpses_at(&w, beside), 0, "used up");
    (w, [heals, gives], cost)
}

#[test]
fn the_feast_heals_and_gives_mana_by_its_dice() {
    let (w, [heals, gives], cost) = feasted(1, 100);
    let me = w.state.player();
    assert!(heals > 0 && gives > 0);
    assert_eq!((me.hp, me.mana), (1 + heals, 100 - cost + gives));
    let line = "You draw what life is left out of the kobold corpse.";
    assert_eq!(times_said(&w, line), 1);
}

#[test]
fn the_feast_gives_nothing_past_the_maxima() {
    let whole = world(5);
    let (max_hp, max_mana) = (
        whole.state.player().max_hp(),
        whole.state.player().max_mana(),
    );
    let (w, [heals, gives], cost) = feasted(max_hp - 1, max_mana);
    assert!(heals > 1, "more than it lacks");
    let me = w.state.player();
    assert_eq!(
        (me.hp, me.mana),
        (max_hp, max_mana.min(max_mana - cost + gives))
    );
}

#[test]
fn the_feast_reaches_only_a_touch() {
    let mut w = world(5);
    let at = Pos::new(5, 3);
    lay(&mut w, "kobold", at);
    w.player_mut().hp = 1;
    let line = "You can only touch a corpse next to you.";
    refuses(&mut w, at_cell("grave_feast", at), line);
}

/// On the player's own cell it is within a touch.
#[test]
fn the_feast_wants_something_to_give() {
    let mut w = world(5);
    let here = w.player_pos();
    lay(&mut w, "kobold", here);
    let (max, full) = (w.state.player().max_hp(), w.state.player().max_mana());
    w.player_mut().hp = max;
    w.player_mut().mana = full;
    refuses(&mut w, at_cell("grave_feast", here), "You are not hurt.");
    assert_eq!(corpses_at(&w, here), 1);
    // Whole but short of mana it goes off.
    w.player_mut().mana = full - 50;
    let turn = w.state.turn;
    cast(&mut w, "grave_feast", here);
    assert!(w.state.turn > turn);
    assert_eq!(corpses_at(&w, here), 0);
}

/// What rises follows from the corpse alone: a zombie while there is flesh on it, a skeleton once it
/// has rotted, as what a zombie leaves has.
#[test]
fn a_corpse_rises_with_the_template_its_remains_call_for() {
    let at = Pos::new(6, 1);
    for (dead, rotten, rises) in [
        ("ogre", false, "ogre+zombie"),
        ("ogre", true, "ogre+skeleton"),
        ("ogre+zombie", false, "ogre+skeleton"),
        ("kobold_shaman", false, "kobold_shaman+zombie"),
        ("large_spider", false, "large_spider+zombie"),
    ] {
        let mut w = world(1);
        let content = w.content().clone();
        let kind = content.creature_id(dead).expect(dead);
        let left = crate::rot::corpse_left(&content, kind, w.state.time).expect("a corpse");
        w.state.current_mut().set_pile(at, vec![left]);
        *w.perception = w.computed_perception();
        if rotten {
            rot(&mut w, at);
        }
        rig_rise(&mut w, false);
        cast(&mut w, "rouse_the_dead", at);
        let risen = of_type(&w, rises);
        assert_eq!(risen.len(), 1, "{dead}, rotten {rotten}");
        let a = &w.state.actors[&risen[0]];
        assert!(
            a.pos.chebyshev(at) <= 1,
            "its turn has passed since it stood"
        );
        assert_eq!(a.hp, (a.max_hp() + 1) / 2, "half, rounded up");
        assert!(a.inventory.is_empty(), "no gear");
        assert_eq!(a.rare().npc, None);
    }
}

#[test]
fn a_serving_rise_is_the_spells_summoned_ally_for_a_while() {
    let (w, ogre) = rising(false, "ogre", Pos::new(6, 1));
    let ally = w.state.actors[&ogre].rare().ally.as_ref().expect("serving");
    assert_eq!(
        ally.source,
        AllySource::Summoned {
            spell: Some(spell_id("rouse_the_dead"))
        }
    );
    assert!(ally.until.is_some());
    assert_eq!(w.stance(ogre, w.state.player), Stance::Neutral);
    let dump = dump::ascii(&w, &[Layer::Actors]);
    // Ten minutes, fifteen at the hall's Presence 14.
    assert!(dump.contains("ally of #0 (summoned, 15 min"), "{dump}");
}

#[test]
fn a_rise_uses_the_corpse_up_and_says_so() {
    let at = Pos::new(6, 1);
    let (w, _) = rising(false, "ogre", at);
    assert_eq!(corpses_at(&w, at), 0, "used up");
    assert!(times_said(&w, "The dead thing stirs, and stands.") > 0);
}

#[test]
fn a_serving_rise_departs_with_its_time_and_leaves_nothing() {
    let at = Pos::new(6, 1);
    let (mut w, ogre) = rising(false, "ogre", at);
    run(&mut w, "skip:1h wait");
    assert!(!w.state.actors.contains_key(&ogre), "gone with its time");
    assert_eq!(corpses_at(&w, at), 0, "nothing left behind");
}

#[test]
fn it_rises_on_its_own_cell_when_free() {
    let mut w = world(1);
    let at = Pos::new(6, 1);
    assert_eq!(w.rising_cell(at), Some(at));
    kobold_at(&mut w, (4, -2), 500);
    assert_eq!(w.rising_cell(at).map(|p| p.chebyshev(at)), Some(1));
}

#[test]
fn a_cast_stands_it_on_the_cell_found_for_it() {
    let mut w = world(1);
    let at = Pos::new(6, 1);
    lay(&mut w, "ogre", at);
    // Asleep on its feet: the corpse's own cell stays taken.
    let sitter = kobold_at(&mut w, (4, -2), 500);
    w.state.actors.get_mut(&sitter).expect("there").energy = i64::MIN / 4;
    rig_rise(&mut w, false);
    cast(&mut w, "rouse_the_dead", at);
    let p = w.state.actors[&zombies(&w, "ogre")[0]].pos;
    assert_eq!(p.chebyshev(at), 1);
}

#[test]
fn a_second_death_leaves_nothing() {
    for want in [false, true] {
        let at = Pos::new(6, 1);
        let (mut w, ogre) = rising(want, "ogre", at);
        let was = w.state.actors[&ogre].pos;
        w.state.actors.get_mut(&ogre).expect("there").hp = 1;
        let now = w.state.time;
        w.dies(ogre, None, None, now, &mut Vec::new());
        assert!(!w.state.actors.contains_key(&ogre));
        assert!(
            w.state.current().objects_at(was).is_empty(),
            "berserk {want}"
        );
    }
}

/// A body the template does not fit is refused before anything is spent, and the player is told why.
#[test]
fn a_body_no_template_fits_will_not_rise() {
    let will_not = "It will not rise for you.";
    let no_breath = "It drew no breath before it fell, so it will not rise.";
    for (creature, rotten, line) in [
        ("drow_matron", false, will_not),
        ("shopkeeper", false, will_not),
        ("zombie", false, no_breath),
        ("draugr", true, no_breath),
        ("mimic", false, no_breath),
    ] {
        let mut w = world(6);
        let at = Pos::new(6, 1);
        lay(&mut w, creature, at);
        if rotten {
            rot(&mut w, at);
        }
        refuses(&mut w, at_cell("rouse_the_dead", at), line);
        assert_eq!(corpses_at(&w, at), 1, "{creature}");
    }
}

/// How old a corpse is cannot be told by looking: that a rotten boneless one has nothing to rise on
/// is learnt by paying for the cast.
#[test]
fn a_rotten_boneless_corpse_is_learnt_of_only_by_paying() {
    let mut w = world(6);
    let at = Pos::new(6, 1);
    lay(&mut w, "large_spider", at);
    rot(&mut w, at);
    let (turn, mana) = (w.state.turn, w.state.player().mana);
    cast(&mut w, "rouse_the_dead", at);
    assert!(w.state.turn > turn);
    assert!(w.state.player().mana < mana);
    let line = "Its flesh has rotted, and it has no bones to rise on.";
    assert_eq!(times_said(&w, line), 1);
    assert_eq!(corpses_at(&w, at), 1, "nothing used up");
}

#[test]
fn a_third_serving_rise_sends_the_oldest_back() {
    let mut w = world(1);
    let mut risen = Vec::new();
    for x in [5, 7, 9] {
        let at = Pos::new(x, 1);
        lay(&mut w, "kobold", at);
        let before: Vec<ActorId> = zombies(&w, "kobold");
        rig_rise(&mut w, false);
        cast(&mut w, "rouse_the_dead", at);
        let id = (zombies(&w, "kobold").into_iter())
            .find(|id| !before.contains(id))
            .expect("it rose");
        risen.push(id);
    }
    assert!(
        !w.state.actors.contains_key(&risen[0]),
        "the oldest departed"
    );
    assert!(w.state.actors.contains_key(&risen[1]));
    assert!(w.state.actors.contains_key(&risen[2]));
}

#[test]
fn the_allies_cap_refuses_before_anything_is_spent() {
    let mut w = world(10);
    let most = usize::from(w.content().allies().most);
    while w.allies_here(w.state.player).len() < most {
        run(&mut w, "ally:rat");
    }
    let spare = Pos::new(11, 1);
    let line = "You cannot lead more than this.";
    // The same for a rotten boneless one: a refusal for free says nothing of a corpse's age.
    for (creature, rotten) in [("kobold", false), ("large_spider", true)] {
        lay(&mut w, creature, spare);
        if rotten {
            rot(&mut w, spare);
        }
        refuses(&mut w, at_cell("rouse_the_dead", spare), line);
    }
    assert_eq!(corpses_at(&w, spare), 2);
}

#[test]
fn it_rises_berserk_when_its_draw_falls_under_the_chance() {
    rising(true, "kobold", Pos::new(6, 1));
}

#[test]
fn it_rises_serving_when_its_draw_falls_on_the_chance() {
    let (w, kobold) = rising(false, "kobold", Pos::new(6, 1));
    assert!(w.state.actors[&kobold].rare().ally.is_some());
}

#[test]
fn a_berserk_rise_says_it_knows_no_one() {
    let (w, _) = rising(true, "ogre", Pos::new(6, 1));
    assert!(times_said(&w, "The dead thing stands, and it knows no one.") > 0);
    assert_eq!(times_said(&w, "The dead thing stirs, and stands."), 0);
}

#[test]
fn a_berserk_one_serves_no_one_in_the_berserk_faction() {
    let (w, ogre) = rising(true, "ogre", Pos::new(6, 1));
    let content = w.content().clone();
    let a = &w.state.actors[&ogre];
    assert!(a.rare().ally.is_none(), "it serves no one");
    assert_eq!(
        content.factions().def(a.faction(&content).expect("one")).id,
        "berserk"
    );
    assert_eq!(a.hp, (a.max_hp() + 1) / 2);
    assert_eq!(w.allies_here(w.state.player).len(), 0, "no ally counted");
}

#[test]
fn a_berserk_one_is_hostile_to_its_caster_and_never_to_itself() {
    let (w, ogre) = rising(true, "ogre", Pos::new(6, 1));
    assert_eq!(w.stance(ogre, w.state.player), Stance::Hostile);
    assert_eq!(w.stance(ogre, ogre), Stance::Neutral, "never itself");
}

#[test]
fn a_berserk_one_is_hostile_to_the_players_ally_and_to_any_creature() {
    let (mut w, ogre) = rising(true, "ogre", Pos::new(6, 1));
    run(&mut w, "ally:wolf");
    let wolf = of_type(&w, "wolf")[0];
    assert_eq!(w.stance(ogre, wolf), Stance::Hostile);
    let kobold = kobold_at(&mut w, (6, 0), 500);
    assert_eq!(w.stance(ogre, kobold), Stance::Hostile);
}

/// A berserk ogre risen at `at`, and a kobold `(dx, dy)` from the player made berserk with it (its
/// faction and clock).
fn two_berserk(at: Pos, (dx, dy): (i32, i32)) -> (World, ActorId, ActorId) {
    let (mut w, ogre) = rising(true, "ogre", at);
    let kobold = kobold_at(&mut w, (dx, dy), 10_000);
    let one = w.state.actors[&ogre].rare();
    let (faction, until) = (one.faction_override, one.risen);
    let mut other = w.state.actors.get_mut(&kobold).expect("there").rare_mut();
    other.risen = until;
    other.faction_override = faction;
    drop(other);
    (w, ogre, kobold)
}

#[test]
fn two_berserk_ones_are_enemies() {
    let (w, ogre, kobold) = two_berserk(Pos::new(6, 1), (6, 0));
    assert_eq!(w.stance(ogre, kobold), Stance::Hostile);
}

#[test]
fn a_berserk_one_is_not_counted_as_the_levels_population() {
    let (mut w, _, kobold) = two_berserk(Pos::new(6, 1), (6, 0));
    let spawned = w.hostiles_here();
    w.state
        .actors
        .get_mut(&kobold)
        .expect("there")
        .rare_mut()
        .risen = None;
    assert_eq!(w.hostiles_here(), spawned + 1);
}

#[test]
fn the_dump_shows_a_berserk_ones_faction_and_time() {
    let (w, _) = rising(true, "ogre", Pos::new(6, 1));
    let dump = dump::ascii(&w, &[Layer::Actors]);
    assert!(dump.contains("risen, faction berserk, 15 min"), "{dump}");
}

/// Waits up to 30 turns for `attacker` to strike at `target` (a blow, whatever came of it).
fn strikes_at(w: &mut World, attacker: ActorId, target: ActorId) -> bool {
    (0..30).any(|_| {
        let out = w.apply(&Action::Wait);
        (out.events.iter()).any(|e| {
            matches!(e, Event::Attacked { attacker: a, target: t, .. } if *a == attacker && *t == target)
        })
    })
}

#[test]
fn a_berserk_one_comes_for_its_caster() {
    let (mut w, ogre) = rising(true, "ogre", Pos::new(3, 1));
    w.player_mut().hp = 10_000;
    let player = w.state.player;
    assert!(strikes_at(&mut w, ogre, player));
}

#[test]
fn two_berserk_ones_beside_each_other_fight() {
    // Far from the player, so neither comes for them first.
    let (mut w, ogre, other) = two_berserk(Pos::new(14, 5), (13, 2));
    assert!(strikes_at(&mut w, ogre, other) || strikes_at(&mut w, other, ogre));
}

#[test]
fn a_berserk_ones_clock_is_the_rises_time() {
    let (w, ogre) = rising(true, "ogre", Pos::new(16, 5));
    let until = w.state.actors[&ogre].rare().risen.expect("its clock");
    assert!(until > w.state.time + Duration::minutes(14));
    assert!(until <= w.state.time + Duration::minutes(15));
}

#[test]
fn a_berserk_one_departs_with_its_time_and_leaves_nothing() {
    // Far off and held still, nothing fights until the time is up.
    let at = Pos::new(16, 5);
    let (mut w, ogre) = rising(true, "ogre", at);
    run(&mut w, "skip:1h wait");
    assert!(!w.state.actors.contains_key(&ogre), "gone with its time");
    assert!(w.state.current().objects_at(at).is_empty());
}

#[test]
fn a_berserk_ones_kill_pays() {
    let (mut w, ogre) = rising(true, "ogre", Pos::new(16, 5));
    let before = w.perception().own_experience().xp;
    let (player, now) = (w.state.player, w.state.time);
    w.dies(ogre, Some(player), None, now, &mut Vec::new());
    assert!(w.perception().own_experience().xp > before, "pays");
}

#[test]
fn the_scrolls_are_read_at_a_corpse() {
    let mut w = world(8);
    let content = w.content().clone();
    for (name, spell) in [
        ("scroll_of_charnel_burst", "charnel_burst"),
        ("scroll_of_grave_feast", "grave_feast"),
        ("scroll_of_rouse_the_dead", "rouse_the_dead"),
    ] {
        let object = content.object_id(name).expect("a scroll");
        let read = content.object(object).read.as_ref().expect("reads");
        assert_eq!(read.scroll().expect("a spell").spell, spell_id(spell));
        assert!(read.aimed(), "{name}");
    }
    let object = content
        .object_id("scroll_of_rouse_the_dead")
        .expect("a scroll");
    w.edit_player().inventory.set_stacks(Vec::new(), &content);
    w.edit_player()
        .inventory
        .push(Stack::new(object, 2), &content);
    let mana = w.state.player().mana;
    // No corpse there: refused, the scroll kept, no time.
    let turn = w.state.turn;
    w.apply(&Action::Read {
        item: 0,
        target: Some(ReadTarget::Cell(Pos::new(6, 1))),
    });
    assert_eq!(w.state.turn, turn);
    assert_eq!(w.state.player().inventory[0].count, 2);
    lay(&mut w, "kobold", Pos::new(6, 1));
    w.apply(&Action::Read {
        item: 0,
        target: Some(ReadTarget::Cell(Pos::new(6, 1))),
    });
    assert!(w.state.turn > turn);
    assert_eq!(w.state.player().inventory[0].count, 1);
    assert_eq!(w.state.player().mana, mana);
    assert_eq!(zombies(&w, "kobold").len(), 1);
}

#[test]
fn every_rise_names_a_faction_hostile_to_all() {
    let w = world(9);
    let factions = w.content().factions();
    let rises = (w.content().spells().iter()).filter_map(|s| Some((s, s.effect.rise.as_ref()?)));
    let mut any = false;
    for (spell, rise) in rises {
        any = true;
        let faction = factions.id(&rise.berserk_faction).expect("known");
        assert!(factions.def(faction).hostile_to_all, "{}", spell.id);
    }
    assert!(any, "some spell rises the dead");
}

#[test]
fn the_rise_and_corpse_fields_are_checked_at_load() {
    let spell = |effect: &str, kind: &str, shape: &str| {
        let text = format!(
            "[[spell]]\ncomponents = [\"verbal\", \"somatic\"]\nid = \"zz\"\nname = \"Z\"\ndescription = \"x\"\ndifficulty = 9\n\
             school = \"necromancy\"\nkind = \"{kind}\"\nshape = \"{shape}\"\n\
             resolution = \"{}\"\neffect = {effect}\n",
            if shape == "self" { "auto" } else { "touch" },
        );
        pond_hall()
            .file("data/spells/zz.toml", &text)
            .load()
            .map(|_| ())
            .map_err(|e| e.to_string())
    };
    let rise = "rise = { most = 2, minutes = 10, hit_points = 50, berserk = 10, \
                berserk_faction = \"berserk\", berserk_message = \"x\" }";
    // A rise needs a corpse.
    let err = spell(&format!("{{ {rise} }}"), "summon", "self").unwrap_err();
    assert!(err.contains("needs `corpse`"), "{err}");
    let ok = spell(
        &format!("{{ {rise}, corpse = \"kept\" }}"),
        "summon",
        "self",
    );
    assert!(ok.is_ok(), "{ok:?}");
    // What may ask for a corpse, and mana on a heal only.
    let err = spell("{ heal = \"1d4\", corpse = \"gone\" }", "heal", "touch").unwrap_err();
    assert!(err.contains("`consumed` or `kept`"), "{err}");
    let err = spell("{ heal = \"1d4\", corpse = \"kept\" }", "heal", "self").unwrap_err();
    assert!(err.contains("`corpse` is a burst's"), "{err}");
    let err = spell(&format!("{{ {rise} }}"), "heal", "self").unwrap_err();
    assert!(err.contains("has no `rise`"), "{err}");
}

#[test]
fn a_berserk_ones_clock_is_saved() {
    let (w, ogre) = rising(true, "ogre", Pos::new(16, 5));
    let clock = w.state.actors[&ogre].rare().risen;
    assert!(clock.is_some());
    let bytes = crate::save::encode(&w);
    let loaded = crate::save::decode(&bytes, w.content().clone()).expect("loads");
    assert_eq!(loaded.state.actors[&ogre].rare().risen, clock);
}
