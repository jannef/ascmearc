//! The bargains of the old altars (`world/fixtures/boons.rs`; what each does is its talent's
//! effects, `data/talents/trees/195-bargain.toml`): how one is struck, and the good and the bad of
//! each. That a run can be won under any is `world/campaigns/ascmearc_tests.rs`.

use crate::ability::{Ability, Fit, Unavailable};
use crate::action::{Action, Event, Meal, ReadTarget};
use crate::combat::{Strike, roll_natural};
use crate::content::{ItemHarm, OutcomeDef, OutcomeKind, TalentId, ZoneKind};
use crate::damage::Damage;
use crate::geom::{Dir, Pos};
use crate::magic::Mods;
use crate::object::Stack;
use crate::stats::Stat;
use crate::test_support::{
    Noticed, affixed, afflict, carried, creature_at, gives, hp_lost, learn, object, rig,
    rig_all_at, rig_hits, run, scene, set_nutrition, severity, spawn_at, spell_id, terrain_at,
    times_said, times_said_part, train, wear,
};
use crate::world::combat::fight::Harm;
use crate::world::combat::item_damage::Harmed;
use crate::world::creatures::split::Split;
use crate::world::magic::cast::Cast;
use crate::world::magic::spell::Caster;
use crate::world::{ActorId, Cause, World};

const ALTAR: Pos = Pos::new(5, 2);
const EAST: Pos = Pos::new(5, 3);

/// The player, who knows a spell, beside an old altar, no one else about; no cast miscasts.
fn chapel() -> World {
    let room = "###########\n#.........#\n#....A....#\n#...@.....#\n#.........#\n###########\n";
    let mut w = (scene(room)
        .without_miscasts()
        .level("ambient = [120, 120, 120, 0]"))
    .level("[[room]]\neffect = \"altar\"\narea = [0, 0, 10, 5]\nside = \"neutral\"")
    .legend('A', "terrain = \"altar\"")
    .start("carry = [\"short_sword\"]\nwield = [\"short_sword\"]")
    .character("human,warrior")
    .world();
    learn(&mut w, "magic_missile");
    w
}

/// [`chapel`], and the same with `bargain` struck.
fn without_and_with(bargain: &str) -> (World, World) {
    let plain = chapel();
    let mut struck = plain.clone();
    run(&mut struck, &format!("gift:{bargain}"));
    (plain, struck)
}

/// Every bargain an old altar may strike.
fn bargains(w: &World) -> Vec<TalentId> {
    let table = w.content.outcomes().get("dead_altar").expect("the altar");
    (table.of(OutcomeKind::Bargain))
        .map(|o| o.effect.bargain.expect("a bargain of its kind"))
        .collect()
}

fn holds(w: &World, bargain: TalentId) -> bool {
    (w.state.player().rare().talents).has(&w.content.talents().get(bargain).id)
}

/// The player loses `damage` hit points to `harm`.
fn harm(w: &mut World, damage: i32, harm: Harm) {
    w.hurt(w.state.player, damage, harm, &mut Vec::new());
}

#[test]
fn a_prayer_strikes_a_bargain_for_life_and_spends_the_altar() {
    let fresh = chapel();
    let table = (fresh.content.outcomes().get("dead_altar")).expect("the altar");
    let end = fresh.state.time.seconds() + u64::from(table.seconds);
    let total: u32 = table.kinds.iter().sum();
    let all = bargains(&fresh);
    for (i, &bargain) in all.iter().enumerate() {
        let mut w = fresh.clone();
        rig_all_at(
            &mut w,
            end,
            ["outcome/kind/player", "outcome/in/player"],
            |[mut kind, mut which]| {
                kind.below(total) == total - 1 && which.below(all.len() as u32) == i as u32
            },
        );
        run(&mut w, "pray");
        assert!(holds(&w, bargain));
        assert_eq!(terrain_at(&w, ALTAR), "spent_altar");
        let name = &w.content.talents().get(bargain).name;
        assert_eq!(
            times_said(&w, &format!("The bargain is struck: {name}.")),
            1
        );
        let rows = crate::dump::layer_rows(&w, crate::dump::Layer::Talents);
        assert!(rows.contains(&format!("{name} (altar)")), "{rows:?}");
        let loaded = World::from_state(w.content.clone(), w.state().clone()).expect("loaded");
        assert!(holds(&loaded, bargain));
        assert_eq!(loaded.state_hash(), w.state_hash());
    }
}

#[test]
fn a_bargain_struck_is_drawn_no_more() {
    let mut w = chapel();
    let content = w.content.clone();
    let table = content.outcomes().get("dead_altar").expect("the altar");
    let all = bargains(&w);
    let total: u32 = table.kinds.iter().sum();
    let mut struck = Vec::new();
    let offered = |w: &World| (table.of(OutcomeKind::Bargain)).any(|o| w.may_befall(o));
    while offered(&w) {
        rig(&mut w, "outcome/kind/player", |r| {
            r.below(total) == total - 1
        });
        let drawn = w.draw_outcome(table).expect("an outcome").effect.bargain;
        let drawn = drawn.expect("the last kind is the bargain");
        assert!(!struck.contains(&drawn));
        w.strike_bargain(drawn, &mut Vec::new());
        struck.push(drawn);
    }
    // All of them, but for Echo where the Hole in the world came first.
    assert!(struck.len() + 1 >= all.len(), "{struck:?}");
    // With none left the altar answers in the other kinds alone.
    let others = total - table.weight(OutcomeKind::Bargain);
    rig(&mut w, "outcome/kind/player", |r| {
        r.below(others) == others - 1
    });
    let last = w.draw_outcome(table).expect("an outcome");
    assert_eq!(last.kind, OutcomeKind::Bane);
}

#[test]
fn a_glass_saint_deals_twice_the_harm() {
    let mut plain = chapel();
    let foe = spawn_at(&mut plain, "kobold", EAST, 1000, Noticed::ByPlayer);
    rig_hits(&mut plain, "move:E");
    let mut struck = plain.clone();
    run(&mut struck, "gift:glass_saint");
    let hp = |w: &World| w.state.actors[&foe].hp;
    // A blow, then the wounds they left.
    let harms = |w: &mut World| {
        let whole = hp(w);
        run(w, "move:E");
        let (hit, when) = (hp(w), w.state.time);
        let (of, by) = (w.content.status_id("bleeding"), Some(w.state.player));
        w.hurt(foe, 3, Harm::Status { of, by, when }, &mut Vec::new());
        [whole - hit, hit - hp(w)]
    };
    let [blow, wound] = harms(&mut plain);
    assert!(blow > 0 && wound == 3);
    assert_eq!(harms(&mut struck), [2 * blow, 2 * wound]);
    let whole = hp(&struck);
    let barbs = Harm::Barbs(struck.state.player);
    struck.hurt(foe, 1, barbs, &mut Vec::new());
    assert_eq!(whole - hp(&struck), 2);
}

#[test]
fn a_glass_saint_suffers_twice_the_harm_but_pays_the_usual_price() {
    let (mut plain, mut struck) = without_and_with("glass_saint");
    let foe = creature_at(&mut struck, "kobold", EAST, Vec::new());
    let now = struck.state.time;
    let of = struck.content.status_id("poisoned");
    let status = Harm::Status {
        of,
        by: None,
        when: now,
    };
    let harms = [
        Harm::Actor(foe),
        Harm::Place,
        Harm::Fire,
        status,
        Harm::Starving(now),
    ];
    for (kind, times) in harms.map(|h| (h, 2)).into_iter().chain([(Harm::Price, 1)]) {
        let lost = [(&mut plain, 1), (&mut struck, times)].map(|(w, times)| {
            let max = w.state.player().max_hp();
            w.player_mut().hp = max;
            harm(w, 2, kind);
            (hp_lost(w, w.state.player), 2 * times)
        });
        assert!(
            lost.iter().all(|(lost, due)| lost == due),
            "{kind:?}: {lost:?}"
        );
    }
}

#[test]
fn never_hungry_ends_starvation_and_every_later_hunger() {
    let (_, mut w) = without_and_with("glass_saint");
    set_nutrition(&mut w, 0);
    run(&mut w, "gift:never_hungry");
    assert_eq!(w.player_hunger(), None);
    run(&mut w, "rest*24");
    assert_eq!((w.player_hunger(), hp_lost(&w, w.state.player)), (None, 0));
}

/// What a corpse does besides feeding is still done.
#[test]
fn never_hungry_may_still_eat() {
    let (_, mut w) = without_and_with("never_hungry");
    let corpse = w.content.object_id("kobold_corpse").expect("a corpse");
    let (here, now) = (w.player_pos(), w.state.time);
    (w.state.current_mut()).set_pile(here, vec![Stack::corpse(corpse, now)]);
    w.apply(&Action::Eat(Meal::Floor(0)));
    assert_eq!(w.laws_broken().eaten(), 1, "eaten, and held against them");
}

#[test]
fn never_hungry_drinks_potions_for_nothing() {
    let (_, mut w) = without_and_with("never_hungry");
    let at = gives(&mut w, "potion_of_healing", 2);
    w.player_mut().hp = 1;
    let potion = w.content.object_id("potion_of_healing").expect("a potion");
    assert!(!w.state.known_scrolls.contains(&potion));
    w.apply(&Action::Eat(Meal::Pack(at)));
    assert_eq!(w.state.player().hp, 1);
    assert_eq!(
        carried(&w, "potion_of_healing"),
        1,
        "it is drunk all the same"
    );
    assert!(
        !w.state.known_scrolls.contains(&potion),
        "and tells nothing"
    );
    assert_eq!(
        times_said(&w, "It runs through you like water, and does nothing."),
        1
    );
}

#[test]
fn deaths_debtor_rises_at_half_the_health_until_there_is_nothing_to_halve() {
    let (_, mut w) = without_and_with("deaths_debtor");
    let mut max = w.state.player().max_hp();
    let mut deaths = 0;
    while max > 1 {
        harm(&mut w, 1000, Harm::Place);
        assert!(w.death().is_none());
        max /= 2;
        let me = w.state.player();
        assert_eq!((me.max_hp(), me.hp), (max, max));
        deaths += 1;
    }
    assert!(deaths > 1);
    harm(&mut w, 1000, Harm::Place);
    assert_eq!(w.death().and_then(|d| d.cause), Some(Cause::Altar));
}

#[test]
fn deaths_debtor_owes_for_life() {
    let (_, mut w) = without_and_with("deaths_debtor");
    let whole = w.state.player().max_hp();
    // Starved, too, unlike the Phoenix.
    let now = w.state.time;
    harm(&mut w, 1000, Harm::Starving(now));
    assert_eq!(w.state.player().max_hp(), whole / 2);
    // What they gain later counts at the same half, through a save.
    w.edit_player().hp_base += 10;
    let loaded = World::from_state(w.content.clone(), w.state().clone()).expect("loaded");
    assert_eq!(loaded.state.player().max_hp(), (whole + 10) / 2);
    // Nor does a level gained leave them more hit points than that.
    let level = w.player_level();
    w.player_mut().hp = w.state.player().max_hp();
    run(&mut w, "xp:1000");
    let me = w.state.player();
    assert!(w.player_level() > level);
    assert!(me.hp <= me.max_hp());
}

/// A spell's blow, a place's fire, a cloud, a heal, a teleport, and a foe's hex: all but nothing.
#[test]
fn no_magic_touches_a_hole_in_the_world() {
    let (mut plain, mut struck) = without_and_with("hole_in_the_world");
    for (w, touched) in [(&mut plain, true), (&mut struck, false)] {
        let events = &mut Vec::new();
        let (me, content) = (w.state.player, w.content.clone());
        let foe = creature_at(w, "kobold", EAST, Vec::new());
        let burn = Damage::new(3, content.damage_type_id("fire"));
        let hit = Strike::Hit { critical: false };
        w.spell_strikes(foe, me, (EAST, false), (burn, hit), true, events);
        assert_eq!(hp_lost(w, me) > 0, touched, "a bolt");
        w.player_mut().hp = w.state.player().max_hp();
        w.spell_hurts(Caster::Place, me, (EAST, false), burn, events);
        assert_eq!(hp_lost(w, me) > 0, touched, "a blast");
        w.player_mut().hp = 1;
        assert_eq!(w.heal_by_magic((me, me), 5, events) > 0, touched, "a heal");
        let sloth = spell_id("curse_of_sloth");
        let caster = w.state.actors[&foe].clone();
        let cast = Cast::echo(&caster, &content, (sloth, content.spell(sloth)));
        w.spell_goes_off(&cast, (EAST, w.player_pos()), events);
        assert_eq!(severity(w, me, "sluggish").is_some(), touched, "a hex");
        assert_eq!(w.teleport_away(me, events), touched, "a teleport");
        let here = w.player_pos();
        run(w, &format!("zone:fouled@{},{},1", here.x, here.y));
        w.zone_turn_start(me, events);
        assert_eq!(severity(w, me, "poisoned").is_some(), touched, "a cloud");
    }
}

#[test]
fn what_a_hole_in_the_world_wears_is_only_what_it_is_made_of() {
    let (mut plain, mut struck) = without_and_with("hole_in_the_world");
    let content = plain.content.clone();
    let bare = plain
        .state
        .player()
        .effective_stats()
        .score(Stat::Toughness);
    for (w, works) in [(&mut plain, true), (&mut struck, false)] {
        run(w, "remove:main_hand");
        let me = w.state.player;
        wear(
            w,
            me,
            content.unique("kettle_hat").expect("it").stack.clone(),
        );
        wear(
            w,
            me,
            affixed(&content, "long_sword", &[("of_the_ox", 1), ("keen", 2)]),
        );
        let me = w.state.player();
        assert_eq!(me.effective_stats().score(Stat::Toughness) > bare, works);
        assert_eq!(me.worn_powers(&content).count(), usize::from(works));
        assert_eq!(*me.mods() != Mods::NONE, works);
        let sword = (me.inventory.iter()).find(|s| s.object == object(w, "long_sword"));
        let local = me.local(sword.expect("it"), &content);
        assert_eq!(local != Mods::NONE, works);
    }
}

#[test]
fn a_hole_in_the_world_works_no_magic() {
    let (_, mut w) = without_and_with("hole_in_the_world");
    learn(&mut w, "spark");
    let scroll = gives(&mut w, "scroll_of_blessing", 1);
    let wand = gives(&mut w, "wand_of_fireball", 1);
    let time = w.state.time;
    run(&mut w, "use:spark:5,3");
    assert_eq!(times_said(&w, "No magic stirs in you."), 1);
    w.read(scroll, None, &mut Vec::new());
    w.zap(wand, EAST, &mut Vec::new());
    assert_eq!(times_said_part(&w, "is dead in your hands."), 2);
    assert_eq!((w.state.time, carried(&w, "scroll_of_blessing")), (time, 1));
    // A god is no magic: a prayer is not refused as one.
    let me = w.state.player();
    let refused = Ability::Pray.fit(me, &w.content);
    assert_ne!(refused, Fit::Blocked(Unavailable::NoMagic));
}

#[test]
fn a_creature_that_is_a_hole_in_the_world_casts_nothing() {
    let mut w = chapel();
    let (me, here) = (w.state.player, w.player_pos());
    let shaman = creature_at(&mut w, "kobold+shaman", EAST, Vec::new());
    w.state.actors.get_mut(&shaman).expect("there").mana = 20;
    assert!(w.creature_spell(shaman, me, here).is_some());
    let content = w.content.clone();
    let it = w.state.actors.get_mut(&shaman).expect("there");
    it.take_talent(&content, "hole_in_the_world", None);
    assert_eq!(w.creature_spell(shaman, me, here), None);
}

/// The magic on them as the bargain falls ends, a form's too; a wound's bleeding does not.
#[test]
fn a_hole_in_the_world_sheds_the_magic_on_it() {
    let mut w = chapel();
    let me = w.state.player;
    let magic = ["hasted", "bear_shaped", "ill_wished", "fortified"];
    for status in magic.into_iter().chain(["bleeding"]) {
        afflict(&mut w, me, status, 1);
    }
    assert!(magic.iter().all(|s| severity(&w, me, s).is_some()));
    run(&mut w, "gift:hole_in_the_world");
    assert!(magic.iter().all(|s| severity(&w, me, s).is_none()));
    assert!(w.state.player().rare().underneath.is_none());
    assert!(severity(&w, me, "bleeding").is_some());
}

#[test]
fn a_hole_in_the_world_is_not_burnt_by_an_altar_polymorphed_or_raised_by_a_stone() {
    let (mut plain, mut struck) = without_and_with("hole_in_the_world");
    let content = plain.content.clone();
    let table = content.outcomes().get("dead_altar").expect("the altar");
    let burns = (table
        .of(OutcomeKind::Bane)
        .find(|o| o.effect.burn.is_some()))
    .expect("one");
    for (w, touched) in [(&mut plain, true), (&mut struck, false)] {
        let race = |w: &World| w.lineage().map(str::to_string);
        let before = race(w);
        w.polymorph("trap");
        assert_eq!(race(w) != before, touched);
        assert_eq!(w.may_befall(burns), touched);
        let foe = creature_at(w, "kobold", EAST, Vec::new());
        let stone = content.unique("cracked_resurrection_stone").expect("it");
        wear(w, foe, stone.stack.clone());
        rig(w, "unique/restore", |rng| rng.chance(50));
        assert_eq!(w.try_restore(w.state.player, &mut Vec::new()), touched);
    }
}

/// Rising is no healing magic: it stops the bleeding all the same.
#[test]
fn deaths_debtor_stops_bleeding_in_a_hole_in_the_world() {
    let (_, mut w) = without_and_with("deaths_debtor");
    run(&mut w, "gift:hole_in_the_world");
    let me = w.state.player;
    afflict(&mut w, me, "bleeding", 3);
    harm(&mut w, 1000, Harm::Place);
    assert!(w.death().is_none() && severity(&w, me, "bleeding").is_none());
}

#[test]
fn a_hole_in_the_world_reads_that_magic_is_dead() {
    let (plain, struck) = without_and_with("hole_in_the_world");
    let dead = |w: &World, stack: &Stack| {
        (w.perception().describe_item(stack).iter())
            .any(|l| l.english(&w.content).ends_with("is dead in your hands."))
    };
    let content = &plain.content;
    let plain_sword = Stack::new(object(&plain, "long_sword"), 1);
    let sword = affixed(content, "long_sword", &[("keen", 2)]);
    let wand = Stack::new(object(&plain, "wand_of_fireball"), 1);
    assert!(!dead(&plain, &sword) && !dead(&struck, &plain_sword));
    assert!(dead(&struck, &sword) && dead(&struck, &wand));
    let ring = Stack::new(object(&plain, "thorn_ring"), 1);
    assert!(!dead(&plain, &ring) && dead(&struck, &ring));
}

/// The objects on [`EAST`] and how many of each.
fn left_at_east(w: &World) -> Vec<(String, u32)> {
    (w.state.current().objects_at(EAST).iter())
        .map(|s| (w.content.object(s.object).id.clone(), s.count))
        .collect()
}

#[test]
fn a_gold_touched_kill_leaves_coins_and_what_a_quest_wants() {
    let mut w = chapel();
    let foe = spawn_at(&mut w, "kobold", EAST, 1, Noticed::ByPlayer);
    run(&mut w, "wish:unique:ducal_ring");
    let content = w.content.clone();
    let ring = w
        .state
        .player()
        .inventory
        .iter()
        .last()
        .expect("the ring")
        .clone();
    let dagger = Stack::new(content.object_id("dagger").expect("a dagger"), 1);
    for stack in [ring.clone(), dagger] {
        let mut foe = w.edit_actor(foe).expect("the kobold");
        foe.inventory.push(stack, &content);
    }
    rig_hits(&mut w, "move:E");
    let mut struck = w.clone();
    run(&mut struck, "gift:gold_touched move:E");
    run(&mut w, "move:E");
    let plain = left_at_east(&w);
    let ring = content.object(ring.object).id.clone();
    for id in ["kobold_corpse", "dagger", &ring] {
        assert!(plain.iter().any(|(o, _)| o == id), "{id}: {plain:?}");
    }
    let mut gold = left_at_east(&struck);
    gold.sort();
    let level = u32::from(
        content
            .creature(content.creature_id("kobold").expect("one"))
            .level,
    )
    .max(1);
    assert_eq!(gold.len(), 2, "{gold:?}");
    assert!(gold.iter().any(|(o, _)| *o == ring));
    let coins = gold
        .iter()
        .find(|(o, _)| o == "gold_coin")
        .expect("coins")
        .1;
    assert!((level..=6 * level).contains(&coins), "{coins}");
    assert_eq!(times_said(&struck, "The kobold turns to gold."), 1);
}

#[test]
fn only_the_gold_touched_ones_own_kills_turn() {
    let (_, mut w) = without_and_with("gold_touched");
    let foe = spawn_at(&mut w, "kobold", EAST, 1, Noticed::ByPlayer);
    let (of, when) = (w.content.status_id("bleeding"), w.state.time);
    let mut bled = w.clone();
    let by = Some(bled.state.player);
    bled.hurt(foe, 1, Harm::Status { of, by, when }, &mut Vec::new());
    assert!(matches!(&left_at_east(&bled)[..], [(gold, _)] if gold == "gold_coin"));
    w.hurt(foe, 1, Harm::Fire, &mut Vec::new());
    assert!(left_at_east(&w).iter().any(|(o, _)| o == "kobold_corpse"));
}

/// Cutting a creature up earns no more gold than it does experience.
#[test]
fn a_half_turns_to_a_quarter_of_the_gold() {
    let (_, mut w) = without_and_with("gold_touched");
    let foe = spawn_at(&mut w, "black_pudding", EAST, 1, Noticed::ByPlayer);
    let mut cut = w.clone();
    let half = cut.state.actors.get_mut(&foe).expect("the pudding");
    half.rare_mut().split_from = Some(Split::Half);
    let [whole, half] = [w, cut].map(|mut w| {
        let me = Harm::Actor(w.state.player);
        w.hurt(foe, 1, me, &mut Vec::new());
        left_at_east(&w)[0].1
    });
    assert!(whole >= 4);
    assert_eq!(half, whole / 4);
}

#[test]
fn healing_magic_wounds_one_inside_out_and_can_kill() {
    let (_, mut w) = without_and_with("inside_out");
    gives(&mut w, "potion_of_healing", 1);
    let me = w.state.player;
    afflict(&mut w, me, "bleeding", 1);
    let at = w.state.player().inventory.len() - 1;
    let mut low = w.clone();
    low.player_mut().hp = 1;
    let whole = w.state.player().hp;
    w.apply(&Action::Eat(Meal::Pack(at)));
    assert!(w.state.player().hp < whole);
    assert!(
        severity(&w, me, "bleeding").is_some(),
        "it stops no bleeding"
    );
    assert_eq!(times_said(&w, "The healing tears at you from within."), 1);
    assert_eq!(times_said(&w, "You feel your wounds close."), 0);
    low.apply(&Action::Eat(Meal::Pack(at)));
    assert_eq!(low.death().and_then(|d| d.cause), Some(Cause::Healing));
}

#[test]
fn poison_mends_one_inside_out_whose_wounds_still_close() {
    let (mut plain, mut struck) = without_and_with("inside_out");
    for w in [&mut plain, &mut struck] {
        w.player_mut().hp = 5;
        let me = w.state.player;
        afflict(w, me, "poisoned", 1);
        run(w, "wait*30");
        assert!(severity(w, me, "poisoned").is_none(), "worn off");
    }
    // One tick: 10 given in place of 1 taken.
    assert_eq!(struck.state.player().hp, plain.state.player().hp + 11);
    for w in [&mut plain, &mut struck] {
        w.player_mut().hp = 1;
        run(w, "rest rest");
    }
    assert!(struck.state.player().hp > 1);
    assert_eq!(struck.state.player().hp, plain.state.player().hp);
}

/// The object in the player's main hand.
fn in_hand(w: &World) -> Option<String> {
    let me = w.state.player();
    (me.main_weapon(&w.content)).map(|i| w.content.object(me.inventory[i].object).id.clone())
}

#[test]
fn a_wed_weapon_never_leaves_the_hand() {
    let (_, mut w) = without_and_with("wed_to_the_blade");
    let wed = in_hand(&w).expect("a weapon in hand");
    let item = w.state.player().main_weapon(&w.content).expect("in hand");
    let letter = crate::action::position_text(item);
    let dagger = gives(&mut w, "dagger", 1);
    let other = crate::action::position_text(dagger);
    for way in [
        "remove:main_hand".to_string(),
        format!("drop:{letter}"),
        format!("throw:{letter}:8,3"),
        format!("equip:main_hand:{other}"),
        format!("equip:off_hand:{letter}"),
    ] {
        let turn = w.state.turn;
        run(&mut w, &way);
        assert_eq!(
            (in_hand(&w), w.state.turn),
            (Some(wed.clone()), turn),
            "{way}"
        );
    }
    assert!(w.may_use_up(item).is_err(), "no craft uses it up");
    w.decurse();
    assert_eq!(in_hand(&w), Some(wed.clone()));
    for harm in [ItemHarm::Acid, ItemHarm::Rust] {
        assert_eq!(w.harm_item(item, harm), Harmed::Withstood);
    }
}

#[test]
fn a_wed_weapon_grows_by_its_bearers_own_kills() {
    let (mut plain, mut w) = without_and_with("wed_to_the_blade");
    let edge = |w: &World| {
        let blow = w.state.player().melee(&w.content);
        (blow.to_hit, blow.bonus)
    };
    let me = Harm::Actor(w.state.player);
    let kill = |w: &mut World, harm| {
        let foe = spawn_at(w, "kobold", EAST, 1, Noticed::ByPlayer);
        w.hurt(foe, 1, harm, &mut Vec::new());
    };
    // Ten for the first, twenty more for the second; what another cause kills counts for nothing.
    for kills in 1..=30 {
        kill(&mut w, me);
        kill(&mut w, Harm::Fire);
        let grown = i32::from(kills >= 10) + i32::from(kills >= 30);
        // Beside one of as many kills and no bargain.
        kill(&mut plain, me);
        let (to_hit, bonus) = edge(&plain);
        assert_eq!(edge(&w), (to_hit + grown, bonus + grown), "{kills}");
    }
}

#[test]
fn no_one_is_wed_without_a_weapon_in_hand() {
    let mut w = chapel();
    let content = w.content.clone();
    let table = content.outcomes().get("dead_altar").expect("the altar");
    for bargain in bargains(&w) {
        if content.talents().get(bargain).id != "wed_to_the_blade" {
            w.strike_bargain(bargain, &mut Vec::new());
        }
    }
    let kind = |w: &mut World| {
        w.reseed(1);
        w.draw_in(table, OutcomeKind::Bargain).map(|o| o.id.clone())
    };
    assert_eq!(kind(&mut w), Some("wed_to_the_blade".into()));
    run(&mut w, "remove:main_hand");
    assert_eq!(kind(&mut w), None);
}

/// A caster under no bargain and under Echo, with mana to spare, their sights fresh, and a kobold
/// on [`EAST`] and one two cells off behind them, each of 500 hit points; the two kobolds.
fn casters() -> (World, World, [ActorId; 2]) {
    let mut plain = chapel();
    let far = Pos::new(1, 3);
    let foes = [EAST, far].map(|at| spawn_at(&mut plain, "kobold", at, 500, Noticed::Each));
    plain.player_mut().mana = 60;
    *plain.perception = plain.computed_perception();
    let mut struck = plain.clone();
    run(&mut struck, "gift:echo");
    (plain, struck, foes)
}

/// Rigs the echo's choice to the `k`th of the player and the two kobolds.
fn echoes_at(w: &mut World, k: u32) {
    rig(w, "echo/player", |r| r.below(3) == k);
}

#[test]
fn a_spell_goes_off_again_at_whom_its_echo_chooses() {
    let (mut plain, struck, [near, far]) = casters();
    // The cast alone, not the kobolds' turns after it: the hit points each lost, and the mana.
    let cast = |w: &mut World| {
        let whom = [w.state.player, near, far];
        let (hp, mana) = (whom.map(|id| w.state.actors[&id].hp), w.state.player().mana);
        let at = Some(ReadTarget::Cell(EAST));
        w.cast_spell("magic_missile", at, &mut Vec::new());
        let left = whom.map(|id| w.state.actors[&id].hp);
        let lost = [0, 1, 2].map(|i| hp[i] - left[i]);
        (lost, mana - w.state.player().mana)
    };
    plain.player_mut().hp = 100;
    let ([_, once, _], price) = cast(&mut plain);
    assert!(once > 0 && price > 0);
    for (k, on) in [(0, "you"), (1, "the kobold"), (2, "the kobold")] {
        let mut w = struck.clone();
        w.player_mut().hp = 100;
        echoes_at(&mut w, k);
        let (lost, paid) = cast(&mut w);
        assert_eq!(paid, price, "paid once");
        let line = format!("Your spell echoes, and turns on {on}.");
        assert_eq!(times_said(&w, &line), 1, "{k}");
        assert!(lost[1] > 0, "the first is as aimed");
        assert_eq!((lost[0] > 0, lost[2] > 0), (k == 0, k == 2), "{lost:?}");
    }
}

/// A hex that lays no status is no harm to its caster: a zone is laid about them, and a wind, which
/// does nothing to them, turns only on another.
#[test]
fn an_echo_of_a_zone_lies_about_its_caster_and_a_wind_never_chooses_them() {
    let (_, mut w, foes) = casters();
    for spell in ["mirk", "gale"] {
        learn(&mut w, spell);
    }
    w.player_mut().mana = 500;
    let hp = w.state.player().hp;
    let here = w.player_pos();
    let echoed = |w: &World| times_said_part(w, "Your spell echoes");
    let far = Some(ReadTarget::Cell(Pos::new(9, 1)));

    let mut dark = w.clone();
    echoes_at(&mut dark, 0);
    dark.cast_spell("mirk", far, &mut Vec::new());
    let zone = dark.state.current().zone_at(here, dark.state.time);
    assert_eq!(zone.map(|z| z.kind()), Some(ZoneKind::Dark));
    assert_eq!(dark.state.player().hp, hp);

    let mut both = w.clone();
    both.cast_spell("gale", far, &mut Vec::new());
    let line = "Your spell echoes, and turns on the kobold.";
    assert_eq!(times_said(&both, line), 1);
    for foe in foes {
        w.state.actors.remove(&foe);
    }
    w.cast_spell("gale", far, &mut Vec::new());
    assert_eq!((echoed(&w), w.state.player().hp), (0, hp));
}

#[test]
fn an_echo_can_kill_its_caster() {
    let (_, mut w, _) = casters();
    w.player_mut().hp = 1;
    echoes_at(&mut w, 0);
    run(&mut w, "use:magic_missile:5,3");
    let spell = w.content.spell_id("magic_missile").expect("the spell");
    assert_eq!(w.death().and_then(|d| d.cause), Some(Cause::Spell(spell)));
}

#[test]
fn echo_is_offered_only_to_one_who_can_cast_a_spell_they_know() {
    let mut w = chapel();
    let content = w.content.clone();
    let table = content.outcomes().get("dead_altar").expect("the altar");
    let echo = |o: &&OutcomeDef| o.id == "echo";
    let echo = (table.of(OutcomeKind::Bargain).find(echo)).expect("the bargain");
    assert!(w.may_befall(echo));
    let mut hole = w.clone();
    run(&mut hole, "gift:hole_in_the_world");
    assert!(!hole.may_befall(echo));
    w.player_mut().spells = Default::default();
    assert!(!w.may_befall(echo));
}

/// A hall and a closet walled off to the east, brightly lit, the player the blind prophet.
fn blind_hall() -> World {
    let room = "################\n#.........#....#\n#...@.....#....#\n#.........#....#\n################\n";
    let mut w = (scene(room).level("ambient = [255, 255, 255, 0]"))
        .character("drow,warrior")
        .world();
    run(&mut w, "gift:blind_prophet");
    w
}

#[test]
fn a_blind_prophet_senses_the_living_through_walls_and_nothing_else() {
    let mut w = blind_hall();
    let kobold = creature_at(&mut w, "kobold", Pos::new(12, 2), Vec::new());
    train(&mut w, kobold, "stealth", Some(255));
    let skeleton = creature_at(&mut w, "skeleton", Pos::new(9, 2), Vec::new());
    // A noticing check, were there one, would fail.
    let key = |id| w.state.actors[&id].key;
    let check = format!("notice/{}/{}", key(w.state.player), key(kobold));
    rig(&mut w, &check, |rng| roll_natural(rng) == 2);
    w.perceive(&mut Vec::new());
    assert!(
        w.perception.shows(kobold),
        "noticed with no check, through the wall"
    );
    assert!(!w.perception.shows(skeleton));
    assert!(
        w.state
            .player()
            .noticed
            .contains_key(&w.state.actors[&kobold].key)
    );
    // Lit as the hall is, only the cells beside them are felt.
    let here = w.player_pos();
    let felt = (0..5).flat_map(|y| (0..16).map(move |x| Pos::new(x, y)));
    for p in felt.filter(|&p| p != w.state.actors[&kobold].pos) {
        assert_eq!(w.perception.in_sight(p), p.chebyshev(here) <= 1, "{p:?}");
    }
    // Of the kobold's cell they learn nothing but who is there.
    let at = w.state.actors[&kobold].pos;
    let dagger = Stack::one(object(&w, "dagger"));
    wear(&mut w, kobold, dagger.clone());
    let pile = vec![dagger];
    w.state.current_mut().objects.insert(at, pile);
    w.perceive(&mut Vec::new());
    assert!(w.perception.shows(kobold) && w.perception().objects(at).is_empty());
    assert!(w.perception().gear(kobold).next().is_none());
    assert_eq!(w.state.current().terrain.remembered(at), None);
    assert!(w.perception().light_sources().is_empty());
    let light = w.perception().light(here).expect("felt");
    assert_eq!(light.brightness(), 0, "bright as the hall is");
    assert!(
        !w.perception.dazzled(),
        "a drow's eyes no longer mind the light"
    );
}

/// What tells of sight is told as felt, a line inside another too.
#[test]
fn a_blind_prophet_is_told_of_what_they_feel() {
    let mut w = blind_hall();
    let beside = w.player_pos().step(Dir::E);
    let dagger = Stack::one(object(&w, "dagger"));
    w.state.current_mut().objects.insert(beside, vec![dagger]);
    run(&mut w, "move:E");
    assert!(
        crate::test_support::texts(&w)
            .iter()
            .any(|t| t == "You feel a dagger here.")
    );
    let rat = crate::lang::Phrase::literal("a rat");
    let came = crate::lang::Msg::new(crate::msg::turn::COMES_INTO_VIEW).role("who", rat);
    w.say(crate::lang::Msg::new(crate::msg::magic::READ_BROKEN_BY).role("came", came));
    assert_eq!(
        crate::test_support::texts(&w).last().expect("said"),
        "You feel a rat near; you stop reading."
    );
}

#[test]
fn the_undead_show_to_a_blind_prophet_only_as_they_touch_them() {
    let mut w = blind_hall();
    let beside = w.player_pos().step(Dir::E);
    let skeleton = creature_at(&mut w, "skeleton", beside, Vec::new());
    w.perceive(&mut Vec::new());
    assert!(!w.perception.shows(skeleton), "beside them, and not there");
    let casters = w.perception().unseen_casters();
    assert!(casters.is_empty(), "nor its shadow");
    w.glimpse(skeleton, w.state.player, false);
    w.perceive(&mut Vec::new());
    assert!(!w.perception.shows(skeleton), "a miss tells nothing");
    w.glimpse(skeleton, w.state.player, true);
    w.perceive(&mut Vec::new());
    assert!(w.perception.shows(skeleton));
}

#[test]
fn a_blind_prophet_sees_no_fire_but_beside_them() {
    let mut w = blind_hall();
    let here = w.player_pos();
    let outcomes = run(&mut w, "effect:fireball@6,2");
    let shown: Vec<Pos> = (outcomes.iter().flat_map(|o| &o.events))
        .filter_map(|e| match e {
            Event::Spell { cells, .. } => Some(cells),
            _ => None,
        })
        .flatten()
        .copied()
        .collect();
    assert!(!shown.is_empty());
    assert!(shown.iter().all(|p| p.chebyshev(here) <= 1), "{shown:?}");
}
