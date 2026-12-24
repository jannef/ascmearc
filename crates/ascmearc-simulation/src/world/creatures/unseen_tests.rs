//! The unseen (`world/creatures/unseen.rs`): the shadowy by
//! the light and beside the player, the invisible by status and by type, what shows them (Seeing,
//! Blood scent, the companion's nose, a blow that found it), striking at the unseen, the sound of
//! its blows, the self-buff step, the stalker's hunt, and creature sight of the invisible (and
//! hearing and striking at it).

use crate::geom::Pos;
use crate::noise::SoundKind;
use crate::perception::Perception;
use crate::test_support::{
    Rolled, attacks, events, first_of, rig_blow, run, said, scene, status, times_said,
};
use crate::world::*;

/// A room, the player at its west end, then a second room behind a wall (no way between them
/// but a corridor round the south): `s` a shadow, `d` a duergar warrior, `i` an invisible
/// stalker, `D` a duergar warrior in the far room.
const ROOM: &str = "\
######################
#@.........#.........#
#..........#......D..#
#..........#.........#
#..........###.#######
#....................#
######################
";

/// The fixture with `ambient` light (0 to 255, grey) and `map`.
fn world_with(map: &str, ambient: u8) -> World {
    let mut w = scene(map)
        .level(&format!("ambient = [{ambient}, {ambient}, {ambient}, 0]"))
        .legend('s', "creature = \"shadow\"")
        .legend('d', "creature = \"duergar_warrior\"")
        .legend('D', "creature = \"duergar_warrior\"")
        .legend('i', "creature = \"invisible_stalker\"")
        .seed(7)
        .world();
    crate::test_support::ungrade(&mut w);
    w
}

/// The room with one creature, `glyph`, put on `at`.
fn room_with(glyph: char, at: Pos, ambient: u8) -> (World, ActorId) {
    let mut lines: Vec<Vec<char>> = ROOM.lines().map(|l| l.chars().collect()).collect();
    for line in &mut lines {
        for c in line.iter_mut().filter(|c| **c == 'D') {
            *c = '.';
        }
    }
    lines[usize::try_from(at.y).expect("y")][usize::try_from(at.x).expect("x")] = glyph;
    let map: String = lines
        .iter()
        .map(|l| l.iter().collect::<String>() + "\n")
        .collect();
    let mut w = world_with(&map, ambient);
    let id = (w
        .state
        .actors
        .values()
        .find(|a| a.kind == ActorKind::Creature))
    .expect("it");
    let id = id.id;
    // The player has noticed it (`notice.rs`): what is under test is what their eyes miss.
    crate::test_support::known(&mut w, id);
    (w, id)
}

fn put(w: &mut World, id: ActorId, at: Pos) {
    w.state.actors.get_mut(&id).expect("the actor").pos = at;
}

fn compute(w: &mut World) -> Perception {
    w.computed_perception()
}

fn shows(w: &mut World, id: ActorId) -> bool {
    compute(w).shows(id)
}

fn has(w: &World, actor: ActorId, id: &str) -> bool {
    w.state.actors[&actor].effects.has(status(w, id))
}

fn afflict(w: &mut World, actor: ActorId, id: &str) {
    crate::test_support::afflict(w, actor, id, 1);
}

/// It neither moves nor acts: perception alone is under test.
fn hold(w: &mut World, id: ActorId) {
    w.state.actors.get_mut(&id).expect("the actor").energy = i64::MIN / 2;
}

// ---- the perception pass -------------------------------------------------------------------

#[test]
fn a_shadow_is_unseen_in_dim_light_but_beside_the_player_and_seen_in_full_light() {
    // Ambient 50: the room is visible to human eyes (threshold 40), but dim (under 80).
    let (mut w, shadow) = room_with('s', Pos::new(5, 2), 50);
    let view = compute(&mut w);
    assert!(view.is_visible(Pos::new(5, 2)), "its cell is in sight");
    assert!(!view.shows(shadow), "a shadow in the dim");
    assert!(!view.sees_actors_at(Pos::new(5, 2)), "no one shows there");
    put(&mut w, shadow, Pos::new(2, 2));
    assert!(shows(&mut w, shadow), "beside the player, a shadow is seen");
    let (mut w, shadow) = room_with('s', Pos::new(5, 2), 255);
    assert!(shows(&mut w, shadow), "a lit cell shows it");
}

#[test]
fn darkvision_does_not_show_a_shadow() {
    let (mut w, shadow) = room_with('s', Pos::new(4, 2), 0);
    w.state.vision = "darkvision".into();
    w.state.vision_dev = true;
    let view = compute(&mut w);
    assert!(view.is_visible(Pos::new(4, 2)), "darkvision sees the cell");
    assert!(!view.shows(shadow));
}

#[test]
fn a_cold_draught_tells_of_a_shadow_coming_near() {
    let (mut w, shadow) = room_with('s', Pos::new(9, 3), 50);
    hold(&mut w, shadow);
    let near = w.content().tuning().unseen.draught;
    for (away, told) in [(near + 1, 0), (near, 1)] {
        put(&mut w, shadow, Pos::new(1 + away, 1));
        run(&mut w, "wait");
        assert_eq!(times_said(&w, "You feel a cold draught."), told, "{away}");
    }
}

#[test]
fn an_invisible_stalker_is_never_seen_however_lit_and_near() {
    let (mut w, stalker) = room_with('i', Pos::new(2, 1), 255);
    assert!(!shows(&mut w, stalker), "beside the player, in full light");
    // Seeing shows it.
    let player = w.state.player;
    afflict(&mut w, player, "seeing");
    assert!(shows(&mut w, stalker));
}

#[test]
fn the_invisible_status_hides_a_duergar_in_full_light() {
    let (mut w, duergar) = room_with('d', Pos::new(5, 2), 255);
    hold(&mut w, duergar);
    assert!(shows(&mut w, duergar));
    afflict(&mut w, duergar, "invisible");
    assert!(!shows(&mut w, duergar));
}

#[test]
fn blood_scent_and_a_blow_that_found_it_show_the_unseen() {
    let (mut w, stalker) = room_with('i', Pos::new(5, 2), 255);
    let dim = |_: Pos| false;
    let unseen = |w: &World, scented: &[ActorId]| {
        unseen_by_player(&w.state, &w.content, &dim, scented, &[])
            .iter()
            .any(|c| c.id == stalker)
    };
    assert!(unseen(&w, &[]));
    assert!(!unseen(&w, &[stalker]), "Blood scent finds it");
    let turn = w.state.turn;
    w.state.actors.get_mut(&stalker).expect("it").mind.glimpsed = Some(turn);
    assert!(!unseen(&w, &[]), "the turn a blow found it");
    w.state.turn += 2;
    assert!(unseen(&w, &[]), "and gone again after");
}

#[test]
fn the_companions_nose_finds_the_unseen() {
    let (mut w, stalker) = room_with('i', Pos::new(6, 2), 255);
    hold(&mut w, stalker);
    run(&mut w, "ally:hound");
    let hound = w.allies_of(w.state.player)[0];
    let snel = CompanionData {
        lift: 0,
        name: "Snel".into(),
        grade: 1,
        scent: None,
        quarry: None,
    };
    (w.edit_actor(hound).expect("hound").ally())
        .expect("an ally")
        .source = AllySource::Companion(snel);
    put(&mut w, hound, Pos::new(1, 4));
    let nose = w.content().creature(w.state.actors[&hound].creature).nose;
    assert!(nose.is_some_and(|n| n >= 5), "a hound's nose");
    assert!(shows(&mut w, stalker), "within its nose");
    put(&mut w, stalker, Pos::new(9, 1));
    put(&mut w, hound, Pos::new(1, 5));
    assert!(!shows(&mut w, stalker), "beyond it");
}

// ---- striking at the unseen ----------------------------------------------------------------

#[test]
fn a_blow_at_the_unseen_is_at_minus_four() {
    let (w, stalker) = room_with('i', Pos::new(2, 1), 255);
    let player = w.state.player;
    let profile = w.state.player().melee(&w.content);
    let at = w.at_the_unseen(player, stalker, profile.clone());
    assert_eq!(
        at.to_hit,
        profile.to_hit + w.content().tuning().unseen.to_hit
    );
}

/// The invisible stalker beside the player, struck at once, the blow rigged to come to `rolled`;
/// what was said of it.
fn struck_at_the_unseen(rolled: Rolled) -> (World, ActorId, Vec<String>) {
    let (mut w, stalker) = room_with('i', Pos::new(2, 1), 255);
    let player = w.state.player;
    rig_blow(&mut w, (player, stalker), rolled);
    let from = w.messages().len();
    run(&mut w, "move:E");
    let now = (w.messages().iter().skip(from))
        .map(|m| m.display())
        .collect();
    (w, stalker, now)
}

#[test]
fn a_blow_at_the_unseen_is_struck_at_something() {
    let (_, _, said) = struck_at_the_unseen(Rolled::Miss);
    assert_eq!(
        said.first().map(String::as_str),
        Some("You strike at something.")
    );
}

#[test]
fn a_hit_on_the_unseen_shows_it_for_the_turn() {
    let (w, stalker, _) = struck_at_the_unseen(Rolled::Hit);
    assert!(w.perception().actors().iter().any(|a| a.id == stalker));
}

#[test]
fn a_miss_at_the_unseen_shows_nothing() {
    let (w, stalker, _) = struck_at_the_unseen(Rolled::Miss);
    assert!(w.perception().actors().iter().all(|a| a.id != stalker));
}

#[test]
fn the_glimpse_a_hit_gives_ends_with_the_turn() {
    let (mut w, stalker, _) = struck_at_the_unseen(Rolled::Hit);
    hold(&mut w, stalker);
    run(&mut w, "wait");
    assert!(w.perception().actors().iter().all(|a| a.id != stalker));
}

#[test]
fn an_unseen_blow_is_something_and_heard_where_it_came_from() {
    // Heard loud: with a hearing check, the sound's place is a guess (`hearing.rs`).
    let room = scene("#####\n#@i.#\n#...#\n#####").without_hearing_checks();
    let mut w = room.legend('i', "creature = \"invisible_stalker\"").world();
    let (player, stalker) = (w.player_id(), first_of(&w, "invisible_stalker"));
    rig_blow(&mut w, (stalker, player), Rolled::Hit);
    run(&mut w, "wait");
    let told = said(&w).iter().any(|m| m.starts_with("Something "));
    assert!(told, "{:?}", said(&w));
    let at = w.state.actors[&stalker].pos;
    let sounds = w.perception().sounds();
    let heard = (sounds.iter()).any(|s| s.kind == SoundKind::Fighting && s.pos == at);
    assert!(heard, "{sounds:?}");
}

// ---- the self-buff step --------------------------------------------------------------------

/// The duergar's way of fading (`[creature.fades]`).
fn fading(w: &World, id: ActorId) -> crate::content::Fading {
    (w.content().creature(w.state.actors[&id].creature).fades).expect("it fades")
}

/// The far room's duergar faded, put so directly: no time passes.
fn faded() -> (World, ActorId) {
    let mut w = world_with(ROOM, 255);
    let duergar = first_of(&w, "duergar_warrior");
    let way = fading(&w, duergar);
    w.fade(duergar, way, &mut Vec::new());
    (w, duergar)
}

#[test]
fn a_duergar_out_of_sight_fades_at_its_turn() {
    let mut w = world_with(ROOM, 255);
    let duergar = first_of(&w, "duergar_warrior");
    assert!(!compute(&mut w).shows(duergar), "out of sight");
    run(&mut w, "wait");
    assert!(has(&w, duergar, "invisible"));
}

#[test]
fn a_duergar_that_fades_takes_its_cooldown() {
    let mut w = world_with(ROOM, 255);
    let duergar = first_of(&w, "duergar_warrior");
    run(&mut w, "wait");
    assert!(has(&w, duergar, "invisibility"));
}

#[test]
fn a_fades_cooldown_lasts_its_cooldown() {
    let (w, duergar) = faded();
    let way = fading(&w, duergar);
    let effect = w.state.actors[&duergar].effects.get(way.spent).copied();
    let lasts = u64::from(effect.expect("the cooldown").severity)
        * u64::from(w.content().status(way.spent).eases.expect("it eases"));
    assert_eq!(lasts, u64::from(way.cooldown));
}

#[test]
fn with_its_cooldown_on_a_duergar_does_not_fade_again() {
    let (mut w, duergar) = faded();
    let invisible = status(&w, "invisible");
    w.edit_actor(duergar).expect("it").effects.remove(invisible);
    run(&mut w, "wait");
    assert!(!has(&w, duergar, "invisible"));
}

#[test]
fn a_duergar_fades_and_fights_in_the_same_turn_and_is_said_to() {
    let (mut w, duergar) = room_with('d', Pos::new(2, 1), 255);
    let from = w.messages().len();
    run(&mut w, "wait");
    let now: Vec<String> = (w.messages().iter().skip(from))
        .map(|m| m.display())
        .collect();
    assert!(
        now.iter()
            .any(|m| m == "The duergar warrior fades from sight."),
        "{now:?}"
    );
    assert!(has(&w, duergar, "invisible"));
    // It went on to strike: something swings at the player in the same turn.
    let struck = now.iter().any(|m| m.starts_with("Something "));
    assert!(struck, "{now:?}");
}

#[test]
fn a_silenced_duergar_still_fades() {
    // Fading is no spell: Silenced denies spoken spells only (the spell components design §4).
    let mut w = world_with(ROOM, 255);
    let duergar = first_of(&w, "duergar_warrior");
    afflict(&mut w, duergar, "silenced");
    run(&mut w, "wait");
    assert!(has(&w, duergar, "silenced") && has(&w, duergar, "invisible"));
}

#[test]
fn you_can_see_it_again_as_it_ends() {
    let (mut w, duergar) = room_with('d', Pos::new(6, 2), 255);
    hold(&mut w, duergar);
    afflict(&mut w, duergar, "invisible");
    let spent = status(&w, "invisibility");
    let content = w.content.clone();
    (w.state.actors.get_mut(&duergar).expect("it"))
        .edit(&content)
        .effects
        .add(spent, content.status(spent), 100, None);
    run(&mut w, "wait");
    hold(&mut w, duergar);
    w.rest_until(
        w.time() + crate::time::Duration::minutes(3),
        &mut Vec::new(),
    );
    assert!(
        said(&w)
            .iter()
            .any(|m| m == "You can see the duergar warrior again."),
        "{:?}",
        said(&w)
    );
}

// ---- the rest ------------------------------------------------------------------------------

#[test]
fn the_stalker_hunts_the_player_out_of_its_sight() {
    let (mut w, stalker) = room_with('i', Pos::new(18, 2), 255);
    let player = w.state.player;
    let far = |w: &World| {
        w.state.actors[&stalker]
            .pos
            .chebyshev(w.state.actors[&player].pos)
    };
    let start = far(&w);
    run(&mut w, "wait*6");
    assert!(far(&w) < start, "it comes: {} from {start}", far(&w));
}

#[test]
fn the_dev_afflict_gives_the_player_invisibility() {
    let (mut w, _) = room_with('d', Pos::new(18, 5), 255);
    run(&mut w, "afflict:invisible");
    let player = w.state.player;
    assert!(has(&w, player, "invisible"));
    assert!(said(&w).iter().any(|m| m == "You fade from sight."));
}

// ---- creature sight -------------------------------------------------------------------------

/// The room with a creature of type `id` (in place of a duergar warrior) on `at`.
fn room_with_type(id: &str, at: Pos) -> (World, ActorId) {
    let (mut w, them) = room_with('d', at, 255);
    let creature = w.content().creature_id(id).expect(id);
    w.edit_actor(them).expect("it").creature = creature;
    (w, them)
}

#[test]
fn an_invisible_player_is_seen_only_by_seeing_or_eyeless_eyes() {
    let (mut w, kobold) = room_with_type("kobold", Pos::new(6, 1));
    let player = w.state.player;
    assert_eq!(w.look_for_hostile(kobold).map(|t| t.0), Some(player));
    assert!(w.sees_now(kobold, player));
    afflict(&mut w, player, "invisible");
    assert_eq!(w.look_for_hostile(kobold), None);
    assert!(!w.sees_now(kobold, player));
    assert!(w.unaware(kobold, player), "so its blow surprises");
    // Seeing, it sees them.
    afflict(&mut w, kobold, "seeing");
    assert_eq!(w.look_for_hostile(kobold).map(|t| t.0), Some(player));
    assert!(w.sees_now(kobold, player));
    // The eyeless were never fooled.
    let (mut w, pudding) = room_with_type("black_pudding", Pos::new(4, 1));
    let player = w.state.player;
    afflict(&mut w, player, "invisible");
    assert_eq!(w.look_for_hostile(pudding).map(|t| t.0), Some(player));
}

#[test]
fn a_creature_hears_the_invisible_player_and_strikes_at_where_they_stand() {
    let (mut w, kobold) = room_with_type("kobold", Pos::new(5, 2));
    let player = w.state.player;
    afflict(&mut w, player, "invisible");
    w.state.actors.get_mut(&player).expect("the player").hp = 1000;
    // Footsteps it hears; then it comes to look, and strikes at the cell.
    let events = events(&mut w, "move:E wait*6");
    assert!(!attacks(&events, kobold, player).is_empty(), "{events:?}");
    let them = &w.state.actors[&kobold];
    assert_eq!(them.mind.last_seen, None, "it never sees them");
    assert_eq!(them.pos.chebyshev(w.player_pos()), 1);
}

#[test]
fn a_creatures_blow_at_one_it_does_not_see_is_at_minus_four() {
    let (mut w, kobold) = room_with_type("kobold", Pos::new(2, 1));
    let player = w.state.player;
    let profile = w.state.actors[&kobold].melee(&w.content);
    let seen = w.at_the_unseen(kobold, player, profile.clone());
    assert_eq!(seen.to_hit, profile.to_hit);
    afflict(&mut w, player, "invisible");
    let unseen = w.at_the_unseen(kobold, player, profile.clone());
    assert_eq!(
        unseen.to_hit,
        profile.to_hit + w.content().tuning().unseen.to_hit
    );
}
