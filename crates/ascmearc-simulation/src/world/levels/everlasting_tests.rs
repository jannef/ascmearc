//! Everlasting corpses: every keeper of Grundlēas
//! leaves a corpse that never rots (fresh at any age, never dropped from a pile or a pack, judged
//! fresh by a trained eye), and leaves it even when stoned. The Soulglass case is in
//! `soulglass_tests.rs`; the loader's refusals in `layer_boss_tests.rs`.

use crate::content::Trait;
use crate::object::Stack;
use crate::rot::Stage;
use crate::test_support::{Noticed, beside, scene};
use crate::time::{DAY, Duration, GameTime};
use crate::world::*;

/// A lit hall: the player, and a peaceful kobold far off (the template `beside` copies).
fn world() -> World {
    let mut w = scene("############\n#.@.......k#\n#..........#\n############")
        .legend('k', "creature = \"kobold\", faction = \"peaceful\"")
        .seed(3)
        .world();
    // Far enough into the calendar that a corpse can be a month old.
    w.state.time = GameTime::from_seconds(400 * DAY);
    w
}

fn corpse_of(w: &World, creature: &str) -> crate::content::ObjectId {
    let c = w.content().creature_id(creature).expect(creature);
    w.content().corpse_of(c).expect("a corpse")
}

#[test]
fn every_everlasting_corpse_keeps_and_lasts_for_ever() {
    let w = world();
    let content = w.content();
    let mut any = false;
    for def in (content.creature_defs().iter())
        .filter(|d| d.traits.has(Trait::Everlasting) && !d.traits.has(Trait::NoCorpse))
    {
        any = true;
        let id = def.id.as_str();
        let food = (content.object(corpse_of(&w, id)).food).expect("food");
        assert_eq!((food.keeps, food.lasts), (None, None), "{id}");
    }
    assert!(any, "the built-in content has everlasting dead");
    // An ordinary corpse still rots.
    let kobold = w.content().object(corpse_of(&w, "kobold"));
    assert!(kobold.food.expect("food").lasts.is_some());
}

/// A keeper's corpse a month old, and a kobold's.
fn month_old(w: &World) -> (Stack, Stack) {
    let died = GameTime::from_seconds(w.state.time.seconds() - 30 * DAY);
    let corpse = |id| Stack::corpse(corpse_of(w, id), died);
    (corpse("gnaegan"), corpse("kobold"))
}

#[test]
fn a_keepers_corpse_is_fresh_at_any_age() {
    let w = world();
    let (keeper, kobold) = month_old(&w);
    assert_eq!(w.stage(&keeper), Some(Stage::Fresh));
    assert_eq!(crate::rot::gone_at(w.content(), &keeper), None);
    assert_eq!(w.stage(&kobold), Some(Stage::Gone), "an ordinary one");
}

#[test]
fn a_keepers_corpse_never_rots_out_of_a_pile() {
    let mut w = world();
    let (keeper, kobold) = month_old(&w);
    let at = w.player_pos();
    (w.state.current_mut()).set_pile(at, vec![keeper.clone(), kobold]);
    w.rot_away();
    assert_eq!(w.state.current().objects_at(at), [keeper]);
}

#[test]
fn a_keepers_corpse_never_rots_out_of_a_pack() {
    let mut w = world();
    let (keeper, _) = month_old(&w);
    let player = w.state.player;
    crate::test_support::outfit(&mut w, player, []);
    crate::test_support::gives_stack(&mut w, keeper.clone());
    let later = w.state.time + Duration::seconds(365 * DAY);
    w.rot_pack(player, later);
    let pack = &w.state.player().inventory;
    assert_eq!(**pack, vec![keeper]);
    let rots = crate::world::health::rot::until_rots(pack, w.content(), later, &Default::default());
    assert_eq!(rots, None, "no step of time ends at it");
}

#[test]
fn a_trained_eye_judges_a_keepers_corpse_fresh() {
    let mut w = world();
    let (keeper, _) = month_old(&w);
    // The skill certain to tell, on whatever hour.
    crate::test_support::trained(&mut w, "appraise", Some(200));
    let told: Vec<Option<Stage>> = (0..24)
        .map(|hour| {
            let at = w.state.time + Duration::hours(hour);
            let (me, seed) = (w.state.player(), w.state.seed);
            crate::world::health::freshness::judged(w.content(), me, seed, &keeper, at)
        })
        .collect();
    assert!(told.contains(&Some(Stage::Fresh)), "told in a day's hours");
    assert!(told.iter().flatten().all(|&stage| stage == Stage::Fresh));
}

#[test]
fn a_keeper_stoned_to_death_leaves_its_corpse_not_a_statue() {
    let mut w = world();
    let player = w.state.player;
    let id = beside(&mut w, "gnaegan", Dir::E, 10, Noticed::ByPlayer);
    let at = w.state.actors[&id].pos;
    let stiffening = w.content().status_id("stiffening").expect("stiffening");
    for _ in 0..4 {
        if w.state.actors.contains_key(&id) {
            w.afflict(id, stiffening, 1, Some(player), &mut Vec::new());
        }
    }
    assert!(!w.state.actors.contains_key(&id), "stoned to death");
    let (level, _) = w.ground_truth();
    assert!(level.statues().get(&at).is_none(), "no statue");
    let corpse = corpse_of(&w, "gnaegan");
    assert!(
        level.objects_at(at).iter().any(|s| s.object == corpse),
        "its corpse where it fell"
    );
}
