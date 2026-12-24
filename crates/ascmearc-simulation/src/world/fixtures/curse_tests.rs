//! Cursed rooms (design §5; `world/fixtures/curse.rs`) and Consecrate
//! (`world/classes/consecrate.rs`): the dead killed inside rise two minutes later with the template
//! their corpse calls for, unless it is gone; a
//! whole cursed level; frozen floors catching up; Consecrate lifting a room or a level.

use crate::alignment::Score;
use crate::content::CreatureSpawn;
use crate::dump::{self, Layer};
use crate::test_support::{Scene, refused, run, scene, times_said};
use crate::world::*;

/// A hall, 30 wide, with a cursed room over x 10 to 19. Lit, so the player sees all of it.
const HALL: &str = "\
##############################
#@...........................#
#............................#
#............................#
##############################
";

/// A cell inside the room.
const INSIDE: Pos = Pos::new(11, 2);
/// A cell outside the room.
const OUTSIDE: Pos = Pos::new(3, 2);

/// The fixture content: the hall (cursed room, or the whole level cursed with `pervaded`) and a
/// plain level beside it.
fn curse(pervaded: bool) -> Scene {
    let (room, header) = if pervaded {
        ("", "effect = \"cursed\"\n")
    } else {
        ("[[room]]\neffect = \"cursed\"\narea = [10, 0, 19, 4]\n", "")
    };
    scene(HALL)
        .level("ambient = [120, 120, 120, 0]")
        .level(header)
        .level(room)
        .also(
            "test_curse_away",
            scene("#####\n#@..#\n#####").level("ambient = [120, 120, 120, 0]"),
        )
        // Consecrate always goes off.
        .without_miscasts()
}

fn world(pervaded: bool) -> World {
    curse(pervaded).world()
}

/// The creature standing at `p`, if any.
fn at(w: &World, p: Pos) -> Option<ActorId> {
    let level = w.state.current_level.clone();
    w.state.actor_at(&level, p).map(|a| a.id)
}

/// A giant rat at `p`.
fn rat_at(w: &mut World, p: Pos) -> ActorId {
    let spawn = CreatureSpawn {
        creature: w.content().creature_id("rat").expect("rat"),
        faction: None,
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

/// Kills whoever stands at `p` (a giant rat put there if nobody does), by `by` (the player, or
/// nobody).
fn kill(w: &mut World, p: Pos, by: Option<ActorId>) {
    let id = at(w, p).unwrap_or_else(|| rat_at(w, p));
    let now = w.state.time;
    let mut events = Vec::new();
    w.dies(id, by, None, now, &mut events);
}

/// The corpses of giant rats lying at `p`.
fn corpses(w: &World, p: Pos) -> u32 {
    let rat = w.content().creature_id("rat").expect("giant rat");
    let corpse = w.content().corpse_of(rat).expect("a rat's corpse");
    (w.state.current().objects_at(p).iter())
        .filter(|s| s.object == corpse)
        .map(|s| s.count)
        .sum()
}

/// The id of the type of whoever stands at `p`.
fn kind_at(w: &World, p: Pos) -> Option<&str> {
    at(w, p).map(|id| {
        w.content()
            .creature(w.state.actors[&id].creature)
            .id
            .as_str()
    })
}

#[test]
fn a_rise_is_refused_with_a_bad_time() {
    let (after, soon) = ("rise = \"2m\"", "rise = \"soon\"");
    refused(&[("room_effects", after, soon, "bad duration `soon`")]);
}

#[test]
fn the_dead_rise_after_two_minutes_as_what_their_corpse_makes() {
    let mut w = world(false);
    let died = w.state.time;
    kill(&mut w, INSIDE, None);
    assert_eq!(corpses(&w, INSIDE), 1);
    let rising = w.risings()[0];
    assert_eq!(
        (rising.pos(), rising.at()),
        (INSIDE, died + crate::time::Duration::minutes(2))
    );
    // Said with the death's news.
    run(&mut w, "wait");
    assert!(
        times_said(&w, "The giant rat's corpse twitches.") > 0,
        "{:?}",
        w.messages()
    );
    // Not yet after a minute...
    w.rest_until(w.time() + Duration::minutes(1), &mut Vec::new());
    assert_eq!(corpses(&w, INSIDE), 1);
    assert_eq!(w.risings().len(), 1);
    // ...and it has risen after two: the corpse is gone, and a zombie stands there.
    w.rest_until(w.time() + Duration::minutes(2), &mut Vec::new());
    assert_eq!(corpses(&w, INSIDE), 0);
    assert!(w.risings().is_empty());
    let risen = at(&w, INSIDE).expect("the risen dead");
    assert_eq!(kind_at(&w, INSIDE), Some("rat+zombie"));
    assert!(
        w.state.actors[&risen].inventory.is_empty(),
        "it carries nothing"
    );
    let line = "The giant rat's corpse rises as a giant rat zombie!";
    assert!(times_said(&w, line) > 0, "{:?}", w.messages());
}

#[test]
fn a_corpse_taken_or_eaten_does_not_rise() {
    let mut w = world(false);
    kill(&mut w, INSIDE, None);
    let level = w.state.current_mut();
    level.set_pile(INSIDE, Vec::new());
    w.rest_until(w.time() + Duration::minutes(3), &mut Vec::new());
    assert!(w.risings().is_empty());
    assert!(at(&w, INSIDE).is_none(), "nothing rose");
}

#[test]
fn a_corpse_carried_out_and_dropped_is_not_cursed_again() {
    let mut w = world(false);
    kill(&mut w, INSIDE, None);
    let pile = w.state.current().objects_at(INSIDE).to_vec();
    let level = w.state.current_mut();
    level.set_pile(INSIDE, Vec::new());
    level.set_pile(Pos::new(4, 2), pile);
    w.rest_until(w.time() + Duration::minutes(3), &mut Vec::new());
    assert!(at(&w, INSIDE).is_none() && at(&w, Pos::new(4, 2)).is_none());
}

/// A zombie leaves rotten remains, whose bones rise in their turn; bones leave nothing.
#[test]
fn a_body_rises_as_long_as_something_of_it_is_left() {
    let mut w = world(false);
    kill(&mut w, OUTSIDE, None);
    assert!(w.risings().is_empty(), "outside the room");
    for left in [Some("rat+zombie"), Some("rat+skeleton"), None] {
        kill(&mut w, INSIDE, None);
        assert_eq!(w.risings().len(), usize::from(left.is_some()));
        w.rest_until(w.time() + Duration::minutes(3), &mut Vec::new());
        assert_eq!(kind_at(&w, INSIDE), left);
    }
}

#[test]
fn on_a_cursed_level_the_dead_rise_anywhere() {
    let mut w = world(true);
    assert!(times_said(&w, "The dead do not rest in this place.") > 0);
    kill(&mut w, OUTSIDE, None);
    kill(&mut w, INSIDE, None);
    assert_eq!(w.risings().len(), 2);
    w.rest_until(w.time() + Duration::minutes(3), &mut Vec::new());
    assert!(at(&w, OUTSIDE).is_some() && at(&w, INSIDE).is_some());
}

#[test]
fn a_frozen_level_s_dead_rise_when_the_player_returns() {
    let mut w = world(false);
    kill(&mut w, INSIDE, None);
    w.travel("test_curse_away", None).expect("away");
    w.rest_until(w.time() + Duration::minutes(10), &mut Vec::new());
    // Nothing rose while the player was away...
    assert_eq!(w.state.levels["scene"].risings.len(), 1);
    w.travel("scene", None).expect("back");
    assert!(at(&w, INSIDE).is_none());
    // ...and it rises on the first turn back.
    run(&mut w, "wait");
    assert!(w.risings().is_empty());
    assert_eq!(kind_at(&w, INSIDE), Some("rat+zombie"));
}

#[test]
fn risings_are_saved_and_dumped() {
    let mut w = world(false);
    kill(&mut w, INSIDE, None);
    let json = serde_json::to_string(&w.state).expect("saves");
    let back: WorldState = serde_json::from_str(&json).expect("loads");
    assert_eq!(back.levels["scene"].risings, w.state.current().risings);
    assert!(json.contains("risings"));
    let text = dump::ascii(&w, &[Layer::Actors]);
    assert!(text.contains("rising rat at (11, 2) at "), "{text}");
}

/// A world of the fixture whose player has Consecrate, is Good, a priest of the Mynster (piety
/// 0), and has mana to spare.
fn priest(pervaded: bool) -> World {
    let mut w = world(pervaded);
    let mynster = w.content.faiths().id("mynster").expect("a faith");
    w.state
        .progress
        .piety
        .insert(mynster, crate::piety::Piety::new(0));
    let content = w.content.clone();
    let me = w.player_mut();
    me.rare_mut().faith = Some(mynster);
    me.take_talent(&content, "consecrate", None);
    me.rare_mut().alignment = Some(Score::new(500));
    me.edit(&content).mana_base = 40;
    me.mana = 40;
    w
}

#[test]
fn consecrate_lifts_a_cursed_room_for_good() {
    let mut w = priest(false);
    run(&mut w, "move:E*10");
    assert_eq!(w.state.player().pos, Pos::new(11, 1));
    let alignment = w.state.player().rare().alignment;
    let mana = w.state.player().mana;
    let start = w.state.time;
    // A corpse that would rise.
    let rat = w.content().creature_id("rat").expect("rat");
    let corpse = w.content().corpse_of(rat).expect("corpse");
    w.state
        .current_mut()
        .set_pile(INSIDE, vec![crate::object::Stack::corpse(corpse, start)]);
    w.state.current_mut().risings.push(Rising {
        at: start + crate::time::Duration::minutes(2),
        pos: INSIDE,
        from: rat,
    });
    run(&mut w, "use:consecrate");
    assert!(times_said(&w, "You kneel and pray to consecrate this place.") > 0);
    assert!(times_said(&w, "A stillness settles over the room: it is consecrated.") > 0);
    assert!(w.state.time.since(start) >= crate::time::Duration::minutes(1));
    assert!(w.state.current().rooms().is_empty(), "a plain room");
    assert!(w.risings().is_empty(), "nothing rises there now");
    assert_eq!(w.state.player().mana, mana - 15);
    assert!(w.state.player().rare().alignment > alignment, "a good deed");
    w.rest_until(w.time() + Duration::minutes(3), &mut Vec::new());
    assert!(at(&w, INSIDE).is_none());
    // Now there is nothing to consecrate: refused, no time.
    let turn = w.state.turn;
    run(&mut w, "use:consecrate");
    assert!(times_said(&w, "There is nothing here to consecrate.") > 0);
    assert_eq!(w.state.turn, turn);
}

#[test]
fn consecrate_lifts_a_whole_cursed_level() {
    let mut w = priest(true);
    run(&mut w, "use:consecrate");
    assert!(
        times_said(
            &w,
            "A stillness settles over the whole place: it is consecrated."
        ) > 0
    );
    assert_eq!(w.state.here().pervading, None);
}

#[test]
fn consecrate_is_refused_elsewhere_with_no_time_and_no_mana() {
    let mut w = priest(false);
    let (turn, mana) = (w.state.turn, w.state.player().mana);
    run(&mut w, "use:consecrate");
    assert!(times_said(&w, "There is nothing here to consecrate.") > 0);
    assert_eq!((w.state.turn, w.state.player().mana), (turn, mana));
    assert_eq!(w.state.current().rooms().len(), 1);
}

#[test]
fn consecrate_short_of_mana_is_refused() {
    let mut w = priest(false);
    w.player_mut().mana = 10;
    let turn = w.state.turn;
    run(&mut w, "use:consecrate");
    assert!(times_said(&w, "You have too little mana.") > 0);
    assert_eq!(w.state.turn, turn);
}
