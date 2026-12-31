//! The training paths: each
//! hook that reports a use of the player's stats, one test each (or a few where one call
//! carries several), on content where every chance is 100 so a mark comes without a draw.

use crate::action::AttackKind;
use crate::combat::{Blow, Strike, roll_natural};
use crate::content::HAUL_GRAMS;
use crate::object::Stack;
use crate::skills::Use;
use crate::stats::{PerStat, Stat};
use crate::temperature::Temperature;
use crate::test_support::{
    Scene, here_mut, object, plain_marks, rig, scene, times_said_part, trained, wear,
};
use crate::world::levels::ice::Footing;
use crate::world::*;
use std::sync::LazyLock;

/// A yard: the player at `@`, water at `~`, an old altar at `A`, a kobold at `k`.
fn place() -> Scene {
    scene(
        "
#######
#@.k..#
#.~~..#
#A....#
#######",
    )
    .legend('~', "terrain = \"water\"")
    .legend('A', "terrain = \"altar\", side = \"unaligned\"")
    .legend('k', "creature = \"kobold\"")
    .sure_stat_marks()
}

static SURE: LazyLock<Arc<Content>> = LazyLock::new(|| place().content());

/// The yard, nobody but the player acting.
fn yard() -> World {
    place().seed(7).still().world()
}

fn run(world: &mut World, actions: &str) {
    crate::test_support::run(world, actions);
}

fn marks(world: &World) -> PerStat<i32> {
    world.state.player().rare().stat_marks
}

/// The marks `f` earned, stat by stat.
fn earned(w: &mut World, f: impl FnOnce(&mut World)) -> PerStat<i32> {
    let before = marks(w);
    f(w);
    let after = marks(w);
    let mut out = PerStat::splat(0);
    for stat in Stat::ALL {
        out[stat] = after[stat] - before[stat];
    }
    out
}

/// Only `stats` earned, `n` each.
fn only(stats: &[Stat], n: i32) -> PerStat<i32> {
    let mut out = PerStat::splat(0);
    for &stat in stats {
        out[stat] = n;
    }
    out
}

#[test]
fn the_skills_uses_that_are_stat_uses_too_train_both_from_one_report() {
    use Stat::*;
    for (used, stats) in [
        (Use::Pick, vec![Dexterity]),
        (Use::Disarm, vec![Dexterity, Intelligence]),
        (Use::Steal, vec![Dexterity]),
        (Use::Travel, vec![Toughness]),
        (Use::Appraise, vec![Intelligence]),
        (Use::Forage, vec![Intelligence]),
        (Use::Kick, vec![Strength]),
        (Use::Burdened, vec![Strength]),
        (Use::Dodge, vec![Dexterity]),
        (Use::Sneak, vec![Dexterity]),
        (Use::SneakAttack, vec![Dexterity]),
        (Use::Spot, vec![Willpower]),
        (Use::Study, vec![Intelligence]),
    ] {
        let mut w = yard();
        assert!(w.trains(used), "{used:?}");
        assert_eq!(
            earned(&mut w, |w| w.train(used)),
            only(&stats, 1),
            "{used:?}"
        );
    }
    // A search is no stat's use by itself: the search turn says what it found.
    let mut w = yard();
    assert_eq!(earned(&mut w, |w| w.train(Use::Search)), only(&[], 0));
}

#[test]
fn a_spell_cast_trains_the_stats_its_ladders_name() {
    let content = SURE.clone();
    let spell = |id: &str| content.spell(content.spell_id(id).expect(id));
    let trained = |id: &str| -> Vec<Stat> {
        let t = spell(id).trained_stats();
        Stat::ALL.into_iter().filter(|&s| t[s]).collect()
    };
    // Magic missile: damage by Intelligence, a reach by Willpower.
    let missile = spell("magic_missile");
    assert!(missile.grows.damage.is_some());
    assert_eq!(
        trained("magic_missile"),
        [Stat::Intelligence, Stat::Willpower]
    );
    // A spell whose roll has no ladder trains Intelligence; every ladder's stat is trained.
    for def in content.spells().iter() {
        let t = def.trained_stats();
        assert!(
            def.grows.named().iter().all(|(_, l)| t[l.stat]),
            "{}",
            def.id
        );
        if def.grows.roll().is_none() {
            assert!(t[Stat::Intelligence], "{}", def.id);
        }
    }
    let hex = (content.spells().iter())
        .find(|d| d.kind == crate::content::SpellPurpose::Hex)
        .expect("a hex");
    assert!(hex.trained_stats()[Stat::Presence], "{}", hex.id);
    // Cast: only the rules of the stats it names give marks.
    let mut w = yard();
    let got = earned(&mut w, |w| w.train_spell(missile));
    assert_eq!(got, only(&[Stat::Intelligence, Stat::Willpower], 1));
    let mut w = yard();
    let got = earned(&mut w, |w| w.train_spell(hex));
    let t = hex.trained_stats();
    for stat in Stat::ALL {
        let ruled = [Stat::Intelligence, Stat::Willpower, Stat::Presence].contains(&stat);
        assert_eq!(got[stat], i32::from(t[stat] && ruled), "{stat:?}");
    }
}

#[test]
fn an_attack_spell_that_hits_trains_dexterity() {
    let mut w = yard();
    let (player, other) = (w.state.player, ActorId(999));
    let hit = Blow {
        strike: Strike::Hit { critical: false },
        damage: 3,
        kind: None,
        ..Blow::missed(None)
    };
    let got = earned(&mut w, |w| {
        w.train_fight((player, other), AttackKind::Spell, &hit)
    });
    assert_eq!(got, only(&[Stat::Dexterity], 1));
}

#[test]
fn wading_deep_water_trains_strength_but_not_walking_its_ice() {
    let mut w = yard();
    let water = SURE.terrain_id("water").expect("water");
    let floor = SURE.terrain_id("floor").expect("floor");
    let got = earned(&mut w, |w| {
        w.train_wade(water, Footing::Plain);
        w.train_wade(water, Footing::Held { climb: false });
        w.train_wade(floor, Footing::Plain);
    });
    assert_eq!(got, only(&[Stat::Strength], 1));
    // A step into the yard's pool, in the game.
    let mut w = yard();
    assert_eq!(earned(&mut w, |w| run(w, "move:SE"))[Stat::Strength], 1);
}

#[test]
fn swimming_deep_water_trains_no_wading() {
    // A stroke is Swim's to train (`swim.rs`), frozen over or not.
    let mut w = yard();
    let deep = SURE.terrain_id("deep_water").expect("deep water");
    let got = earned(&mut w, |w| w.train_wade(deep, Footing::Plain));
    assert_eq!(got[Stat::Strength], 0);
}

#[test]
fn hauling_a_heavy_stack_trains_strength_once() {
    let mut w = yard();
    let rock = |n| Stack::new(SURE.object_id("dagger").expect("a dagger"), n);
    let light = rock(1);
    assert!(light.weight(&SURE) < HAUL_GRAMS);
    let many = (HAUL_GRAMS / light.weight(&SURE).max(1) + 1) as u32;
    let got = earned(&mut w, |w| {
        w.train_haul(&[rock(1)]);
        w.train_haul(&[rock(many), rock(many)]);
    });
    assert_eq!(got, only(&[Stat::Strength], 1));
}

#[test]
fn acting_while_hungry_trains_toughness_and_waiting_or_weakness_does_not() {
    let mut w = yard();
    let feed = |w: &mut World, n| {
        w.edit_player().rare().satiation = Some(crate::hunger::Satiation::new(n));
    };
    feed(&mut w, 1000);
    assert_eq!(w.player_hunger(), Some(crate::hunger::Hunger::Hungry));
    // A wait is a search: it may earn a search's marks, but never Toughness's.
    assert_eq!(earned(&mut w, |w| run(w, "wait"))[Stat::Toughness], 0);
    assert_eq!(earned(&mut w, |w| run(w, "move:S"))[Stat::Toughness], 1);
    feed(&mut w, 100);
    assert!(w.player_hunger() < Some(crate::hunger::Hunger::Hungry));
    assert_eq!(earned(&mut w, |w| run(w, "move:N"))[Stat::Toughness], 0);
}

#[test]
fn a_harmful_status_wearing_off_trains_toughness() {
    let mut w = yard();
    run(&mut w, "afflict:bleeding");
    let bleeding = SURE.status_id("bleeding").expect("bleeding");
    assert!(w.state.player().effects.has(bleeding));
    let (player, start) = (w.state.player, w.state.time);
    let got = earned(&mut w, |w| {
        w.pass_time(std::iter::once(player), start, 1800, &mut Vec::new());
    });
    assert!(!w.state.player().effects.has(bleeding));
    assert_eq!(got[Stat::Toughness], 1);
    // One that does no harm as it lasts (Hasted) trains nothing as it ends.
    let mut w = yard();
    let hasted = SURE.status_id("hasted").expect("hasted");
    run(&mut w, "afflict:hasted");
    let ended = [*w.state.player().effects.get(hasted).expect("hasted")];
    let player = w.state.player;
    assert_eq!(
        earned(&mut w, |w| w.train_shaking_off(player, &ended)),
        only(&[], 0)
    );
}

#[test]
fn a_weapon_ability_paid_in_stamina_trains_toughness() {
    let mut w = yard();
    let content = w.content().clone();
    let spear = content.object_id("spear").expect("a spear");
    let me = w.player_mut();
    me.edit(&content)
        .inventory
        .push(Stack::new(spear, 1), &content);
    let item = me.inventory.len() - 1;
    let slot = crate::equipment::free_slot(&content, me.equipment(), spear).expect("a free slot");
    me.edit(&content).inventory.put_on(
        &crate::equipment::slots_taken(&content, spear, slot),
        item,
        &content,
    );
    let table = content.weapon_skills();
    let spears = table.id("spears").expect("spears");
    w.player_mut().weapon_skills = crate::weapon_skills::WeaponSkills::from_values([(spears, 90)]);
    let stamina = content.resource_id("stamina").expect("stamina");
    let player = w.player_id();
    w.grant_resource(player, stamina);
    // The kobold outlasts the first blow (a starter has few hit points).
    for actor in w.state.actors.values_mut().filter(|a| a.id != player) {
        actor.edit(&content).hp_base += 20;
        actor.hp += 20;
    }
    run(&mut w, "move:E");
    let got = earned(&mut w, |w| run(w, "use:lunge:E"));
    assert_eq!(got[Stat::Toughness], 1, "{:#?}", w.messages());
}

#[test]
fn a_dawn_below_freezing_trains_toughness_at_that_check() {
    for (degrees, want) in [(-5, 1), (5, 0)] {
        let mut w = yard();
        here_mut(&mut w).temperature = Some(Temperature::degrees(degrees));
        let got = earned(&mut w, World::daily_stat_check);
        assert_eq!(got[Stat::Toughness], want, "{degrees} °C");
    }
}

#[test]
fn a_search_that_finds_nothing_trains_intelligence() {
    let mut w = yard();
    assert_eq!(
        earned(&mut w, |w| run(w, "search")),
        only(&[Stat::Intelligence], 1)
    );
}

#[test]
fn a_first_arrival_that_pays_trains_intelligence() {
    let mut w = yard();
    let got = earned(&mut w, |w| w.discover_level("depths:3"));
    assert_eq!(got, only(&[Stat::Intelligence], 1), "{:#?}", w.action.news);
}

#[test]
fn a_prayer_answered_trains_willpower() {
    let mut w = yard();
    run(&mut w, "move:S");
    let got = earned(&mut w, |w| run(w, "pray"));
    // The prayer's own, and that of a long action done to its end.
    assert_eq!(got[Stat::Willpower], 2, "{:#?}", w.messages());
}

/// Deeds that train one stat, each done once on ground laid for them all.
#[test]
fn each_of_these_deeds_trains_its_stat() {
    type Deed<'a> = (&'a str, Stat, &'a dyn Fn(&mut World));
    const PIT: Pos = Pos::new(2, 2);
    const WATER: Pos = Pos::new(4, 1);
    let ground = scene("#######\n#E@g~.#\n#.^...#\n#######")
        .legend('E', "terrain = \"packed_earth\"")
        .legend('g', "creature = \"gardener\"")
        .legend('~', "terrain = \"water\"")
        .legend('^', "trap = \"pit\"")
        .sure_stat_marks()
        .still()
        .world();
    let treads = |w: &mut World, footing| {
        let (me, at) = (w.state.player, w.player_pos());
        w.after_tread(me, (at, WATER), footing, &mut Vec::new());
    };
    let deeds: [Deed; 7] = [
        ("a wall dug", Stat::Strength, &|w| {
            w.learn_mining();
            let tool = Stack::one(object(w, "pick_axe"));
            wear(w, w.state.player, tool);
            run(w, "dig:W");
        }),
        ("a pit climbed out of", Stat::Dexterity, &|w| {
            w.spring_trap(PIT, w.state.player, &mut Vec::new());
        }),
        ("ice climbed onto", Stat::Dexterity, &|w| {
            treads(w, Footing::Held { climb: true });
        }),
        ("a plunge", Stat::Toughness, &|w| {
            treads(w, Footing::Broke { plunge: true });
        }),
        ("a hidden trap found", Stat::Intelligence, &|w| {
            rig(w, "search/active/2,2", |r| roll_natural(r) == 24);
            let found = w.counts.found;
            run(w, "search");
            assert_eq!(w.counts.found, found + 1);
        }),
        ("a first kill of its kind", Stat::Intelligence, &|w| {
            let kobold = w.content().creature_id("kobold").expect("kobolds");
            w.earn_kill(kobold);
            w.earn_kill(kobold);
        }),
        ("a place swapped", Stat::Presence, &|w| run(w, "move:E")),
    ];
    for (what, stat, deed) in deeds {
        let mut w = ground.clone();
        let got = earned(&mut w, deed);
        // Each turn of digging is a use of its own.
        let once = got[stat] == 1 || (what == "a wall dug" && got[stat] > 1);
        assert!(once, "{what}: {got:?} {:#?}", w.messages());
    }
}

#[test]
fn a_struggle_against_a_hold_trains_strength_and_willpower() {
    let mut w = yard();
    run(&mut w, "afflict:held");
    let got = earned(&mut w, |w| run(w, "move:E"));
    assert_eq!((got[Stat::Strength], got[Stat::Willpower]), (1, 1));
}

#[test]
fn a_drain_held_out_trains_willpower_and_a_creatures_trains_nothing_of_the_players() {
    let mut w = yard();
    let drain = crate::content::Drain {
        stat: Some(Stat::Strength),
        points: 1,
        check: Stat::Toughness,
        difficulty: -1000,
    };
    let player = w.state.player;
    let got = earned(&mut w, |w| w.drain(player, drain, None, &mut Vec::new()));
    // The check made: Toughness's resisting mark, and Willpower's for holding out.
    assert_eq!(got, only(&[Stat::Toughness, Stat::Willpower], 1));
    let kobold = (w.state.actors.keys().copied())
        .find(|&id| id != player)
        .expect("the kobold");
    let got = earned(&mut w, |w| w.drain(kobold, drain, None, &mut Vec::new()));
    assert_eq!(got, only(&[], 0));
}

#[test]
fn a_check_resisted_trains_the_stat_checked_and_never_holding_out() {
    // A rider's, a grab's, a disease's, fear's: one stat's `resisted` rule each, and no
    // Willpower for holding out (a drain's alone).
    for (stat, want) in [
        (Stat::Strength, only(&[Stat::Strength], 1)),
        (Stat::Dexterity, only(&[Stat::Dexterity], 1)),
        (Stat::Toughness, only(&[Stat::Toughness], 1)),
        (Stat::Willpower, only(&[Stat::Willpower], 1)),
        (Stat::Intelligence, only(&[], 0)),
        (Stat::Presence, only(&[], 0)),
    ] {
        let mut w = yard();
        let player = w.state.player;
        let got = earned(&mut w, |w| assert!(w.resists(player, None, stat, -1000, 0)));
        assert_eq!(got, want, "{stat:?}");
        // A check lost trains nothing.
        let got = earned(&mut w, |w| assert!(!w.resists(player, None, stat, 1000, 0)));
        assert_eq!(got, only(&[], 0), "{stat:?}");
    }
}

#[test]
fn a_willpower_drain_held_out_trains_willpower_twice() {
    // The check's `resisted` mark and the drain's own `held_out` one.
    let mut w = yard();
    let drain = crate::content::Drain {
        stat: Some(Stat::Strength),
        points: 1,
        check: Stat::Willpower,
        difficulty: -1000,
    };
    let player = w.state.player;
    let got = earned(&mut w, |w| w.drain(player, drain, None, &mut Vec::new()));
    assert_eq!(got, only(&[Stat::Willpower], 2));
}

#[test]
fn throwing_ones_voice_trains_presence() {
    let mut w = yard();
    let bluff = w.content().skill_id("bluff").expect("bluff");
    let trained = crate::skills::Trained {
        value: 10,
        marks: 0,
    };
    w.edit_player().skills = [(bluff, trained)].into_iter().collect();
    let got = earned(&mut w, |w| run(w, "throw_voice:5,3"));
    assert_eq!(got[Stat::Presence], 1, "{:#?}", w.messages());
}

#[test]
fn a_deal_trains_presence_more_when_negotiation_bettered_it() {
    let mut w = yard();
    assert_eq!(
        earned(&mut w, |w| w.train_deal()),
        only(&[Stat::Presence], 1)
    );
    let negotiation = SURE.skill_id("negotiation").expect("negotiation");
    w.edit_player().skills.add(negotiation, 40);
    assert!(
        w.state()
            .player()
            .skill_effect(&SURE, crate::skills::Effect::Bargain)
            > 0
    );
    assert_eq!(
        earned(&mut w, |w| w.train_deal()),
        only(&[Stat::Presence], 2)
    );
}

/// The town's one `who` is, put beside the player to the east.
fn beside_in_town(who: impl Fn(&World, &Actor) -> bool) -> World {
    let mut w = place().seed(7).world_of("ceaptun");
    plain_marks(&mut w);
    let me = w.state.player();
    let (at, level) = (me.pos.step(Dir::E), me.level);
    let found = (w.state.actors.values())
        .find(|a| a.level == level && a.rare().npc.is_some() && who(&w, a))
        .map(|a| a.id)
        .expect("someone to talk to");
    w.state.actors.get_mut(&found).expect("they").pos = at;
    w.perceive(&mut Vec::new());
    w
}

#[test]
fn the_first_chat_with_someone_trains_presence_twice_and_later_ones_once() {
    // Anyone, and the business partner.
    for partner in [false, true] {
        let mut w = beside_in_town(|_, a| (a.rare().npc.as_deref() == Some("wulfrun")) == partner);
        let first = earned(&mut w, |w| run(w, "chat:E"));
        let again = earned(&mut w, |w| run(w, "chat:E"));
        assert_eq!(first[Stat::Presence], 2, "{:#?}", w.messages());
        assert_eq!(again[Stat::Presence], 1);
    }
}

#[test]
fn inspiring_song_trains_presence() {
    let mut w = yard();
    trained(&mut w, "music", Some(10));
    run(&mut w, "wait");
    let pool = w.content().resource_id("inspiration").expect("inspiration");
    w.player_mut().rare_mut().resources.set(pool, 3);
    let got = earned(&mut w, |w| run(w, "sing:inspire"));
    assert_eq!(got[Stat::Presence], 1, "{:#?}", w.messages());
}

#[test]
fn a_guild_rank_won_trains_presence() {
    let asked = "quest-guild_quarry";
    let mut w = beside_in_town(|w, a| w.topics(a.id).iter().any(|t| t.id == asked));
    // Asked for the bounty, the player is made a Tin (asking itself trains nothing).
    let got = earned(&mut w, |w| run(w, &format!("ask:E:{asked}")));
    assert_eq!(times_said_part(&w, "names you a Tin"), 1);
    assert_eq!(got, only(&[Stat::Presence], 1));
}
