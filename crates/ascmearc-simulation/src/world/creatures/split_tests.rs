//! Splitting and dying into: a blade cuts the charnel heap in two and a mace does not, a half's
//! kill pays a quarter and counts for no quest, and worms crawl out of a dead wormhost on its
//! side.

use super::split::Split;
use crate::action::AttackKind;
use crate::combat::Blow;
use crate::test_support::{
    Rolled, all_of, first_of, known, refused_files, rig_blow, run, said, scene, times_said,
};
use crate::world::combat::fight::Harm;
use crate::world::combat::powers::{Moments, Situation};
use crate::world::test_actors::made;
use crate::world::*;

/// A lit hall: the player at (3, 2) wielding `wield`, `creature` beside them east.
fn world_with(creature: &str, wield: &str) -> World {
    scene("#######\n#.....#\n#..@C.#\n#.....#\n#######")
        .legend('C', &format!("creature = \"{creature}\""))
        .start(&format!("wield = [\"{wield}\"]"))
        .world()
}

/// Actor `id` at `hp` hit points.
fn at_hp(w: &mut World, id: ActorId, hp: i32) {
    w.state.actors.get_mut(&id).expect("it").hp = hp;
}

/// The player's hand kills `id`.
fn kill(w: &mut World, id: ActorId) {
    let player = Harm::Actor(w.state.player);
    assert!(w.hurt(id, 1000, player, &mut Vec::new()));
}

/// A blow of damage kind `kind` that left creature `heap` alive, as far as splitting goes.
fn cut(w: &mut World, heap: ActorId, kind: &str) {
    let on = Situation {
        owner: heap,
        moment: Moments::WOUND_TAKEN,
        other: w.state.player,
        made: made(w, heap, AttackKind::Melee),
        power: None,
        blow: Some(Blow {
            kind: w.content().damage_type_id(kind),
            ..Blow::missed(None)
        }),
    };
    w.trigger(on, &mut Vec::new());
}

#[test]
fn a_cut_halves_what_has_twice_the_least() {
    for (hp, halves) in [
        (15, None),
        (16, Some((8, 8))),
        (41, Some((21, 20))),
        (80, Some((40, 40))),
    ] {
        assert_eq!(super::split::halves(hp, 8), halves, "{hp}");
    }
}

#[test]
fn a_kill_pays_by_what_was_killed() {
    for (made, percent, share) in [
        (None, 100, (100, true)),
        (None, 50, (50, true)),
        (Some(Split::Half), 100, (25, false)),
        // An ally's share of it too.
        (Some(Split::Half), 50, (12, false)),
        (Some(Split::Corpse), 100, (10, false)),
    ] {
        assert_eq!(
            Split::share(made, percent),
            share,
            "{made:?} at {percent} %"
        );
    }
}

#[test]
fn a_cut_leaves_a_half_beside_it_and_nothing_else_does() {
    let mut w = world_with("charnel_heap", "long_sword");
    let heap = first_of(&w, "charnel_heap");
    at_hp(&mut w, heap, 41);
    // Blunt, fire, acid, and no kind at all: one heap still.
    for k in ["bludgeoning", "fire", "acid", ""] {
        cut(&mut w, heap, k);
    }
    assert_eq!(all_of(&w, "charnel_heap"), [heap]);
    cut(&mut w, heap, "piercing");
    let heaps = all_of(&w, "charnel_heap");
    assert_eq!(heaps.len(), 2);
    let (old, new) = (&w.state.actors[&heap], &w.state.actors[&heaps[1]]);
    assert_eq!((old.hp, new.hp), (21, 20));
    let made = (old.rare().split_from, new.rare().split_from);
    assert_eq!(made, (None, Some(Split::Half)));
    assert!(new.pos.chebyshev(old.pos) == 1, "beside it");
    assert_eq!(new.faction(w.content()), old.faction(w.content()));
    assert!(new.inventory.is_empty(), "no gear");
}

#[test]
fn a_half_cut_off_a_risen_creature_is_of_its_level() {
    let mut w = world_with("charnel_heap", "long_sword");
    let heap = first_of(&w, "charnel_heap");
    let content = w.content().clone();
    let me = w.state.actors.get_mut(&heap).expect("it");
    let level = me.own_level + 9;
    me.grow_to(&content, level);
    let most = me.max_hp();
    cut(&mut w, heap, "slashing");
    let heaps = all_of(&w, "charnel_heap");
    assert_eq!(heaps.len(), 2);
    for half in heaps {
        let half = &w.state.actors[&half];
        assert_eq!((half.own_level, half.max_hp()), (level, most));
    }
}

#[test]
fn the_first_split_says_what_to_do_once() {
    let mut w = world_with("charnel_heap", "long_sword");
    let heap = first_of(&w, "charnel_heap");
    at_hp(&mut w, heap, 80);
    cut(&mut w, heap, "slashing");
    cut(&mut w, heap, "slashing");
    w.say_news();
    let first = "The charnel heap comes apart, and both halves crawl.";
    let later = "The charnel heap splits in two.";
    let said = [first, later].map(|line| times_said(&w, line));
    assert_eq!(said, [1, 1]);
}

#[test]
fn a_swords_hit_splits_the_heap_and_a_maces_never() {
    for (wield, heaps) in [("long_sword", 2), ("mace", 1)] {
        let mut w = world_with("charnel_heap", wield);
        let (player, heap) = (w.state.player, first_of(&w, "charnel_heap"));
        at_hp(&mut w, heap, 200);
        known(&mut w, heap);
        rig_blow(&mut w, (player, heap), Rolled::Hit);
        run(&mut w, "move:E");
        assert_eq!(all_of(&w, "charnel_heap").len(), heaps, "{wield}");
    }
}

#[test]
fn a_halfs_kill_pays_a_quarter_and_counts_for_no_quest() {
    let mut w = world_with("charnel_heap", "long_sword");
    let heap = first_of(&w, "charnel_heap");
    // The first kill's bonus aside.
    let kinds = &mut w.state.progress.discovered.kills;
    kinds.insert("charnel_heap".into());
    at_hp(&mut w, heap, 60);
    cut(&mut w, heap, "slashing");
    let half = all_of(&w, "charnel_heap")[1];
    let mut paid = |id| {
        let xp = w.state.experience;
        kill(&mut w, id);
        let counted = w.state.quests.killed("charnel_heap");
        (w.state.experience - xp, counted)
    };
    let ((quarter, none), (whole, one)) = (paid(half), paid(heap));
    assert!(quarter > 0);
    assert_eq!(quarter, whole / 4);
    assert_eq!((none, one), (0, 1));
}

#[test]
fn worms_crawl_out_of_a_dead_wormhost_on_its_side() {
    let mut w = world_with("wormhost", "long_sword");
    let host = first_of(&w, "wormhost");
    let (at, side) = {
        let host = &w.state.actors[&host];
        (host.pos, host.faction(w.content()))
    };
    kill(&mut w, host);
    w.say_news();
    let worms = all_of(&w, "grave_worm");
    assert!((2..=8).contains(&worms.len()), "{} worms", worms.len());
    for id in &worms {
        let worm = &w.state.actors[id];
        assert_eq!(worm.faction(w.content()), side, "of the wormhost's side");
        assert_eq!(worm.rare().split_from, Some(Split::Corpse));
        assert!(worm.pos.chebyshev(at) <= 1, "within its spread");
    }
    let line = format!("{} grave worms crawl out of the wormhost!", worms.len());
    assert_eq!(times_said(&w, &line), 1, "{:?}", said(&w));
}

#[test]
fn bad_splits_and_dies_into_are_refused() {
    let path = "data/creatures/zz_bad.toml";
    let bad = |text: &str| {
        format!(
            "[[creature]]\nid = \"zz_bad\"\nname = \"bad\"\nglyph = \"b\"\n\
             fg = \"#ffffff\"\nfaction = \"vermin\"\nweight = 1000\n{text}\n"
        )
    };
    refused_files(&[
        (
            path,
            bad("splits = { on = [\"slashing\"], least = 0 }"),
            "`least`",
        ),
        (
            path,
            bad("splits = { on = [\"sharp\"], least = 8 }"),
            "unknown damage type",
        ),
        (
            path,
            bad("dies_into = { creatures = [\"nobody\"], count = \"1\" }"),
            "unknown creature",
        ),
        (
            path,
            bad("dies_into = { creatures = [\"player\"], count = \"1\" }"),
            "cannot crawl out",
        ),
    ]);
}

#[test]
fn halves_and_crawlers_survive_a_save() {
    let mut w = world_with("charnel_heap", "long_sword");
    let heap = first_of(&w, "charnel_heap");
    at_hp(&mut w, heap, 60);
    cut(&mut w, heap, "slashing");
    let loaded = crate::save::decode(&crate::save::encode(&w), w.content().clone());
    let loaded = loaded.expect("loads");
    assert_eq!(loaded.state(), w.state());
    assert!((loaded.state.actors.values()).any(|a| a.rare().split_from == Some(Split::Half)));
}
