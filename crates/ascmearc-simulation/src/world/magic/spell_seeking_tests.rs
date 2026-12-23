//! A seeking bolt (`seeking = true`, Magic missile; `cast.rs::cast_single`): it flies past
//! everyone short of the cell aimed at and strikes only the one there (or the first at or past an
//! empty cell aimed at); a wall still stops it. With `shove = false` its force never shoves.

use crate::action::{Event, SpellShape};
use crate::test_support::{Scene, cast_untrained, kobold_at, pond_hall, put_back, wizard_in};
use crate::world::*;

/// The [`pond_hall`] with what `hall` changes, the player moved to (2, 5), on its open
/// south row.
fn hall_with(hall: Scene) -> World {
    let mut w = wizard_in(hall, 1);
    w.player_mut().pos = Pos::new(2, 5);
    w
}

fn hall() -> World {
    hall_with(pond_hall())
}

fn pos(w: &World, id: ActorId) -> Pos {
    w.state.actors[&id].pos
}

fn hp(w: &World, id: ActorId) -> i32 {
    w.state.actors[&id].hp
}

/// A kobold `dx` cells east of the player, of `most` maximum hit points but whole at 10 000 (so
/// it lives), held still: it never takes a turn.
fn kobold(w: &mut World, dx: i32, most: i32) -> (ActorId, Pos) {
    let id = kobold_at(w, (dx, 0), most);
    let at = pos(w, id);
    put_back(w, id, at);
    w.state.actors.get_mut(&id).expect("there").energy = i64::MIN / 4;
    (id, at)
}

/// Magic missile at a kobold of 6 hit points behind another: what it struck, whether the
/// one behind was driven from its cell, and whether the one in front took harm.
fn at_the_one_behind(w: &mut World) -> (Vec<crate::combat::Strike>, bool, bool) {
    let (front, near) = kobold(w, 2, 6);
    let (behind, far) = kobold(w, 5, 6);
    let struck = cast_untrained(w, "magic_missile", far, Some(behind));
    assert_eq!(pos(w, front), near);
    (struck, pos(w, behind) != far, hp(w, front) != 10_000)
}

#[test]
fn a_flight_ends_at_the_first_it_meets_or_a_seeking_one_at_or_past_its_mark() {
    let line: Vec<Pos> = (1..=5).map(|x| Pos::new(x, 0)).collect();
    let cell = |x| Pos::new(x, 0);
    // Where someone stands, what it seeks, the cells flown, and whom it strikes.
    let cases = [
        (&[][..], None, 5, None),
        (&[2, 4], None, 2, Some(2)),
        (&[2, 4], Some(4), 4, Some(4)),
        (&[2, 4], Some(3), 4, Some(4)),
        (&[2, 5], Some(5), 5, Some(5)),
        (&[2], Some(3), 5, None),
        // A wall stopped the line short of its mark.
        (&[2, 4], Some(9), 5, None),
    ];
    for (stand, seeks, cells, struck) in cases {
        let stands = |p: Pos| stand.contains(&p.x);
        let flown = super::cast::flight(line.clone(), seeks.map(cell), stands);
        let case = format!("{stand:?} seeking {seeks:?}");
        assert_eq!(flown, (line[..cells].to_vec(), struck.map(cell)), "{case}");
    }
}

#[test]
fn it_flies_past_the_one_in_front_to_the_one_aimed_at_and_never_shoves() {
    let mut w = hall();
    let (struck, shoved, front_harmed) = at_the_one_behind(&mut w);
    assert_eq!(struck.len(), 1, "the one aimed at, once");
    assert!(struck[0].is_hit(), "it never misses");
    assert!(!front_harmed, "the one in front untouched");
    assert!(!shoved, "no shove");
    // Without `shove = false` its force would knock it a cell away: every hit is a big one
    // against 6 hit points.
    let mut w = hall_with(pond_hall().edit("spells", "shove = false\n", ""));
    let (struck, shoved, _) = at_the_one_behind(&mut w);
    assert_eq!(struck.len(), 1);
    assert!(shoved, "force's shove");
}

#[test]
fn its_flight_is_drawn_from_the_caster_to_the_one_aimed_at() {
    let mut w = hall();
    kobold(&mut w, 2, 300);
    let (_, far) = kobold(&mut w, 5, 300);
    let max = w.state.player().max_hp();
    w.player_mut().hp = max;
    w.player_mut().mana = 400;
    let out = w.apply(&crate::action::Action::Cast(
        "magic_missile".into(),
        Some(far),
    ));
    let (path, by) = (out.events.iter())
        .find_map(|e| match e {
            Event::Spell {
                shape: SpellShape::Bolt { path },
                cast,
                ..
            } => Some((path.clone(), *cast)),
            _ => None,
        })
        .expect("its flight");
    let cells: Vec<Pos> = (3..=7).map(|x| Pos::new(x, 5)).collect();
    assert_eq!(
        path, cells,
        "through the one in front, ending on the target"
    );
    // The player's own cast, in its school: the client gathers mana at them by it.
    let by_player = crate::action::SpellCast {
        by: w.state.player,
        school: crate::content::School::Evocation,
    };
    assert_eq!(by, Some(by_player));
}

#[test]
fn a_wall_still_stops_it() {
    // On the north row, the hall's wall at (19, 1) stands between the player and the closet's
    // kobold at (20, 1); one more kobold stands in the open short of the wall.
    let mut w = wizard_in(pond_hall(), 1);
    w.player_mut().pos = Pos::new(2, 1);
    let (open, _) = kobold(&mut w, 3, 300);
    let closet = (w.state.actors.values())
        .find(|a| a.pos == Pos::new(20, 1))
        .map(|a| a.id)
        .expect("the closet's kobold");
    put_back(&mut w, closet, Pos::new(20, 1));
    w.state.actors.get_mut(&closet).expect("there").energy = i64::MIN / 4;
    // The player sees nothing past the wall, so cast as a creature casts: by `cast_single`.
    let content = w.content().clone();
    let def = content.spell(content.spell_id("magic_missile").expect("a spell"));
    let player = w.state.player;
    let here = w.player_pos();
    let shot = ("magic_missile", def.damage.expect("a roll"), 0);
    let mut made = Vec::new();
    w.cast_single(
        player,
        (here, Pos::new(20, 1), 20),
        shot,
        (def, None),
        &mut made,
    );
    let struck = (made.iter()).any(|e| matches!(e, Event::Attacked { .. }));
    assert!(!struck, "the wall between: {made:?}");
    let path = (made.iter()).find_map(|e| match e {
        Event::Spell {
            shape: SpellShape::Bolt { path },
            ..
        } => path.last().copied(),
        _ => None,
    });
    assert_eq!(path, Some(Pos::new(18, 1)), "it flies on to the wall");
    assert_eq!(hp(&w, closet), 10_000);
    assert_eq!(hp(&w, open), 10_000, "and it passed the one in the open by");
}

#[test]
fn only_magic_missile_seeks_and_the_other_force_spells_still_shove() {
    let content = pond_hall().content();
    let spell = |id: &str| content.spell(content.spell_id(id).expect("a spell"));
    let missile = spell("magic_missile");
    assert!(missile.seeking && !missile.shove);
    for id in ["arcane_bolt", "thunderclap", "shatter"] {
        let def = spell(id);
        assert!(def.shove && !def.seeking, "{id}");
    }
}
