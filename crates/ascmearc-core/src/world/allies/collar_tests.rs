//! The collar (`collar.rs`): the hand-over and its price, the old
//! one on the floor, the refusals, the amulet's magic on the beast, the pile on its death, what
//! the player is shown, and a save and a replay.

use crate::ability::{Ability, Unavailable};
use crate::action::{Action, parse_actions};
use crate::content::Content;
use crate::geom::{Dir, Pos};
use crate::magic::{Affix, Magic, Rarity};
use crate::object::Stack;
use crate::replay::Replay;
use crate::test_support::{CONTENT as BUILTIN, run, said};
use crate::world::combat::fight::Harm;
use crate::world::*;
use std::sync::Arc;

/// A kitted run of `spec` in the courtyard.
fn kitted(spec: &str) -> World {
    let picks = vec!["keen_ears".into(), "lean".into(), "healthy".into()];
    let spec = (spec.parse::<crate::character::CharacterSpec>())
        .expect("a character")
        .with_talents(picks);
    World::start_run(
        BUILTIN.clone(),
        "courtyard",
        Some(7),
        Some(&spec),
        None,
        true,
    )
    .expect("world")
}

/// A kitted ranger's run, its beast beside them.
fn ranger() -> World {
    let w = kitted("human,male,ranger");
    assert!(way(&w).is_some(), "the beast starts beside the player");
    w
}

fn way(w: &World) -> Option<Dir> {
    (allies_beside(&w.state).into_iter())
        .find(|(_, a)| a.companion().is_some())
        .map(|(d, _)| d)
}

fn plain(id: &str) -> Stack {
    Stack::one(BUILTIN.object_id(id).expect(id))
}

/// An amulet of warmth: it resists the cold.
fn warm() -> Stack {
    let magic = Magic {
        rarity: Rarity::Magic,
        level: 8,
        affixes: vec![Affix {
            id: "of_warmth".into(),
            tier: 6,
            value: 30,
        }],
        name: None,
        identified: false,
        carried: 0,
        curse_known: false,
        unique: None,
    };
    let object = BUILTIN.object_id("gold_amulet").expect("gold_amulet");
    (magic.check(BUILTIN.object(object), &BUILTIN)).expect("a valid item");
    Stack::with_magic(object, 1, magic)
}

/// Puts `stack` in the player's pack; its position.
fn carry(w: &mut World, stack: Stack) -> usize {
    let pack = w.state.inventory_mut();
    pack.push(stack);
    pack.len() - 1
}

fn beast(w: &World) -> &Actor {
    &w.state.actors[&w.companion().expect("a companion")]
}

fn name(w: &World) -> String {
    beast(w).companion().expect("data").name.clone()
}

/// What the beast has in its neck slot, by object id.
fn collar(w: &World) -> Option<String> {
    let neck = BUILTIN.slot_id("neck").expect("neck");
    let a = beast(w);
    let on = a.equipment().get(neck)?;
    Some(BUILTIN.object(a.inventory[on].object).id.clone())
}

/// How long putting an amulet on takes the same character.
fn wearing() -> crate::time::Duration {
    let mut w = ranger();
    let item = carry(&mut w, plain("jade_amulet"));
    let time = w.time();
    run(&mut w, &format!("equip:neck:{item}"));
    w.time().since(time)
}

fn give(item: usize) -> Action {
    Action::Give { item, ally: None }
}

#[test]
fn giving_fastens_one_on_the_beast_at_a_wears_price() {
    let mut w = ranger();
    let before = w.state.player().inventory.len();
    let item = carry(&mut w, plain("jade_amulet"));
    let time = w.time();
    w.apply(&give(item));
    assert_eq!(collar(&w).as_deref(), Some("jade_amulet"));
    assert_eq!(w.state.player().inventory.len(), before, "out of the pack");
    assert_eq!(w.time().since(time), wearing(), "a wear's time");
    let line = format!("You fasten the jade amulet about {}'s neck.", name(&w));
    assert!(said(&w).contains(&line), "{:?}", said(&w));
}

#[test]
fn only_one_of_a_stack_goes_and_the_way_may_be_named() {
    let mut w = ranger();
    let mut two = plain("jade_amulet");
    two.count = 2;
    let item = carry(&mut w, two);
    let dir = way(&w).expect("beside");
    let wrong = (Dir::ALL.into_iter()).find(|d| *d != dir).expect("a way");
    w.apply(&Action::Give {
        item,
        ally: Some(wrong),
    });
    assert_eq!(collar(&w), None, "nobody that way");
    w.apply(&Action::Give {
        item,
        ally: Some(dir),
    });
    assert_eq!(collar(&w).as_deref(), Some("jade_amulet"));
    assert_eq!(w.state.player().inventory[item].count, 1);
    assert_eq!(beast(&w).inventory.len(), 1);
    assert_eq!(beast(&w).inventory[0].count, 1);
}

#[test]
fn what_it_wore_falls_on_its_cell() {
    let mut w = ranger();
    let item = carry(&mut w, plain("jade_amulet"));
    w.apply(&give(item));
    let item = carry(&mut w, plain("bone_amulet"));
    w.apply(&give(item));
    assert_eq!(collar(&w).as_deref(), Some("bone_amulet"));
    let a = beast(&w);
    assert_eq!(a.inventory.len(), 1, "it carries the one it wears");
    let jade = BUILTIN.object_id("jade_amulet").expect("jade");
    assert!(
        (w.state.current().objects_at(a.pos).iter()).any(|s| s.object == jade),
        "the old one lies under it"
    );
    let line = format!("{}'s jade amulet falls to the floor.", name(&w));
    assert!(said(&w).contains(&line), "{:?}", said(&w));
}

#[test]
fn what_the_player_wears_comes_off_first_and_pays_for_it() {
    let mut w = ranger();
    let item = carry(&mut w, plain("jade_amulet"));
    run(&mut w, &format!("equip:neck:{item}"));
    let neck = BUILTIN.slot_id("neck").expect("neck");
    assert_eq!(w.state.player().equipment().get(neck), Some(item));
    let time = w.time();
    w.apply(&give(item));
    assert_eq!(w.state.player().equipment().get(neck), None);
    assert_eq!(collar(&w).as_deref(), Some("jade_amulet"));
    assert!(w.time().since(time) > wearing(), "the taking off too");
}

#[test]
fn the_refusals_take_no_time() {
    let mut w = ranger();
    let sword = carry(&mut w, plain("long_sword"));
    let time = w.time();
    w.apply(&give(sword));
    assert_eq!(collar(&w), None);
    let line = format!("{} has no use for that.", name(&w));
    assert!(said(&w).contains(&line), "{:?}", said(&w));
    w.apply(&give(999));
    assert!(said(&w).contains(&"You carry no such thing.".to_string()));
    // In the retinue it stands on no cell of the level.
    let id = w.companion().expect("a companion");
    let actor = w.state.actors.get_mut(&id).expect("the beast");
    actor
        .rare_held_mut()
        .and_then(|r| r.ally.as_mut())
        .expect("an ally")
        .retinue = true;
    let amulet = carry(&mut w, plain("jade_amulet"));
    w.apply(&give(amulet));
    assert_eq!(collar(&w), None);
    let line = format!("{} is not beside you.", name(&w));
    assert!(said(&w).contains(&line), "{:?}", said(&w));
    assert_eq!(w.time(), time);
}

/// A kitted witch's run, her familiar beside her.
fn witch() -> World {
    let mut w = kitted("human,female,witch");
    w.give_familiar();
    w
}

#[test]
fn a_familiar_wears_a_collar_as_a_companion_does() {
    let mut w = witch();
    assert!(
        (w.perception().abilities().iter())
            .any(|a| a.ability == Ability::Give && a.unavailable.is_none()),
        "listed, the familiar beside her"
    );
    let id = w.familiar().expect("a familiar");
    let amulet = carry(&mut w, plain("jade_amulet"));
    let time = w.time();
    w.apply(&give(amulet));
    assert_eq!(w.time().since(time), wearing());
    let familiar = &w.state.actors[&id];
    let slot = w.content.slot_id("neck").expect("the neck slot");
    let on = familiar.equipment().get(slot).expect("worn");
    let worn = w.content.object(familiar.inventory[on].object);
    assert_eq!(worn.id, "jade_amulet");
    let name = familiar.kept().expect("kept").name.clone();
    let line = format!("You fasten the jade amulet about {name}'s neck.");
    assert!(said(&w).contains(&line), "{:?}", said(&w));
    // The dumps show it, by the familiar's own layer.
    let layers = crate::dump::parse_layers("familiar").unwrap();
    let dump = crate::dump::ascii(&w, &layers);
    assert!(dump.contains("wearing a jade amulet"), "{dump}");
    assert_eq!(
        crate::dump::json(&w, &[], false)["familiar"]["wears"],
        "a jade amulet"
    );
    // With her familiar away, the row is greyed, and the rules name it.
    let actor = w.state.actors.get_mut(&id).expect("the familiar");
    actor
        .rare_held_mut()
        .and_then(|r| r.ally.as_mut())
        .expect("an ally")
        .retinue = true;
    actor.pos = Pos::new(0, 0);
    *w.perception = Perception::compute(&w.state, &w.content, &mut w.lights);
    let row = (w.perception().abilities().into_iter())
        .find(|a| a.ability == Ability::Give)
        .expect("listed");
    assert_eq!(row.unavailable, Some(Unavailable::NotBeside));
}

/// A witch trained in Handle animal in a nook, a calm hound north of her, jade amulets carried:
/// the content does the training, so a replay starts as the run does.
fn tamer() -> World {
    let mut files = crate::content::ContentFiles::builtin();
    let class = "data/classes/10-witch.toml";
    let witch = include_str!("../../../../../assets/data/classes/10-witch.toml");
    let trained = witch
        .replacen("handle_animal = { chance = 25, dice = \"2d4\" }, ", "", 1)
        .replacen(
            "skills = { heal",
            "skills = { handle_animal = \"+100\", heal",
            1,
        );
    assert_ne!(trained, witch);
    files.insert(class, &trained);
    files.insert("levels/nook.toml", LEVEL);
    files.insert("scenarios/nook.toml", SCENARIO);
    let content = Arc::new(Content::load(&files).expect("test content is valid"));
    World::new(content, "nook", Some(7)).expect("world")
}

const LEVEL: &str = "name = \"Nook\"\nambient = [255, 255, 255, 0]\nmap = '''\n#####\n##b##\n#.@.#\n#...#\n#####\n'''\n\
         [legend]\n\".\" = \"floor\"\n\"#\" = \"wall\"\n\
         \"@\" = { terrain = \"floor\", spawn = \"player\" }\n\
         \"b\" = { terrain = \"floor\", creature = \"hound\" }\n";
const SCENARIO: &str = "name = \"Nook\"\nstart_level = \"nook\"\n\
         character = { race = \"human\", gender = \"female\", class = \"witch\" }\n\
         carry = [\"jade_amulet*3\", \"dried_meat*3\"]\n";

/// The witch who has tamed the nook's hound (Snel) with her familiar Tibb beside her: the
/// world, the two, the ways to each, and the stack of jade amulets.
struct Two {
    w: World,
    tibb: ActorId,
    snel: ActorId,
    to_tibb: Dir,
    to_snel: Dir,
    stack: usize,
}

fn two_beside() -> Two {
    let mut w = tamer();
    w.give_familiar();
    let tibb = w.familiar().expect("her familiar");
    w.apply(&Action::Tame(Dir::N));
    let snel = w.companion().expect("tamed");
    let ways = allies_beside(&w.state);
    let toward = |id| ways.iter().find(|(_, a)| a.id == id).map(|(d, _)| *d);
    let (to_tibb, to_snel) = (toward(tibb).expect("beside"), toward(snel).expect("beside"));
    let jade = BUILTIN.object_id("jade_amulet").expect("jade");
    let stack = (w.state.player().inventory.iter())
        .position(|s| s.object == jade)
        .expect("carried");
    Two {
        w,
        tibb,
        snel,
        to_tibb,
        to_snel,
        stack,
    }
}

fn wears(w: &World, id: ActorId) -> bool {
    let slot = w.content.slot_id("neck").expect("the neck slot");
    w.state.actors[&id].equipment().get(slot).is_some()
}

#[test]
fn with_two_beasts_beside_the_game_asks_which() {
    let t = two_beside();
    assert_eq!(t.w.perception().kept_beside().len(), 2);
}

#[test]
fn a_gift_given_the_familiars_way_goes_to_the_familiar() {
    let mut t = two_beside();
    t.w.apply(&Action::Give {
        item: t.stack,
        ally: Some(t.to_tibb),
    });
    assert!(
        wears(&t.w, t.tibb) && !wears(&t.w, t.snel),
        "{:?}",
        said(&t.w)
    );
}

#[test]
fn a_gift_given_the_companions_way_goes_to_the_companion() {
    let mut t = two_beside();
    t.w.apply(&Action::Give {
        item: t.stack,
        ally: Some(t.to_snel),
    });
    assert!(
        wears(&t.w, t.snel) && !wears(&t.w, t.tibb),
        "{:?}",
        said(&t.w)
    );
}

#[test]
fn a_way_with_no_beast_of_hers_is_refused_with_no_time() {
    let mut t = two_beside();
    let nobody = (Dir::ALL.into_iter()).find(|d| ![t.to_tibb, t.to_snel].contains(d));
    let (time, count) = (t.w.time(), t.w.state.player().inventory[t.stack].count);
    t.w.apply(&Action::Give {
        item: t.stack,
        ally: nobody,
    });
    assert_eq!(t.w.time(), time);
    assert_eq!(t.w.state.player().inventory[t.stack].count, count);
    assert!(said(&t.w).contains(&"No beast of yours stands that way.".to_string()));
}

#[test]
fn a_tame_and_gifts_replay() {
    let mut w = tamer();
    let content = w.content().clone();
    let mut replay = Replay::new(&w);
    let mut act = |w: &mut World, action: Action| {
        w.apply(&action);
        replay.push(&action, w);
    };
    act(&mut w, Action::Tame(Dir::N));
    let jade = BUILTIN.object_id("jade_amulet").expect("jade");
    let stack = (w.state.player().inventory.iter())
        .position(|s| s.object == jade)
        .expect("carried");
    let ways: Vec<Dir> = allies_beside(&w.state)
        .into_iter()
        .map(|(d, _)| d)
        .collect();
    for dir in ways {
        act(
            &mut w,
            Action::Give {
                item: stack,
                ally: Some(dir),
            },
        );
    }
    let replay = Replay::from_json(&replay.to_json()).expect("parses");
    let (played, divergence) = replay.play(content).expect("plays");
    assert!(divergence.is_none(), "{divergence:?}");
    assert_eq!(played.state_hash(), w.state_hash());
}

#[test]
fn a_character_with_no_companion_is_refused_and_has_no_give() {
    let mut w = kitted("human,male,warrior");
    assert!(
        (w.perception().abilities().iter()).all(|a| a.ability != Ability::Give),
        "not listed"
    );
    let item = carry(&mut w, plain("jade_amulet"));
    let time = w.time();
    w.apply(&give(item));
    assert_eq!(w.time(), time);
    assert_eq!(w.state.player().inventory.len(), item + 1);
}

#[test]
fn its_magic_works_on_the_beast_and_identifies_nothing() {
    let mut w = ranger();
    let id = w.companion().expect("a companion");
    let cold = Some(BUILTIN.damage_type_id("cold").expect("cold"));
    assert_eq!(w.resistances_of(id).get(cold), 0);
    let item = carry(&mut w, warm());
    w.apply(&give(item));
    assert_eq!(w.resistances_of(id).get(cold), 30);
    let worn = &beast(&w).inventory[0];
    assert!(
        !w.lore().knows(worn),
        "wearing it on the beast teaches nothing"
    );
}

#[test]
fn on_its_death_the_collar_is_in_the_pile() {
    let mut w = ranger();
    let item = carry(&mut w, plain("jade_amulet"));
    w.apply(&give(item));
    let id = w.companion().expect("a companion");
    let at: Pos = beast(&w).pos;
    let player = w.player_id();
    assert!(w.hurt(id, 10_000, Harm::Actor(player), &mut Vec::new()));
    assert!(w.companion().is_none());
    let jade = BUILTIN.object_id("jade_amulet").expect("jade");
    assert!((w.state.current().objects_at(at).iter()).any(|s| s.object == jade));
}

#[test]
fn the_menu_and_the_dumps_show_it() {
    let mut w = ranger();
    let row = |w: &World| {
        (w.perception().abilities().into_iter())
            .find(|a| a.ability == Ability::Give)
            .expect("Give is listed")
    };
    assert_eq!(row(&w).unavailable, None);
    let layers = crate::dump::parse_layers("companion").unwrap();
    assert!(!crate::dump::ascii(&w, &layers).contains("wearing"));
    assert!(crate::dump::json(&w, &[], false)["companion"]["wears"].is_null());
    let item = carry(&mut w, plain("jade_amulet"));
    w.apply(&give(item));
    assert!(
        crate::dump::ascii(&w, &layers).contains("wearing a jade amulet"),
        "{}",
        crate::dump::ascii(&w, &layers)
    );
    assert_eq!(
        crate::dump::json(&w, &[], false)["companion"]["wears"],
        "a jade amulet"
    );
    let id = w.companion().expect("a companion");
    assert!(
        (w.perception().gear(id))
            .any(|g| g.stack.object == BUILTIN.object_id("jade_amulet").unwrap()),
        "look mode's gear sees it"
    );
    // Out of reach: listed, greyed out.
    let actor = w.state.actors.get_mut(&id).expect("the beast");
    actor
        .rare_held_mut()
        .and_then(|r| r.ally.as_mut())
        .expect("an ally")
        .retinue = true;
    run(&mut w, "wait");
    assert_eq!(row(&w).unavailable, Some(Unavailable::NotBeside));
}

#[test]
fn the_collar_survives_a_save() {
    let mut w = ranger();
    let item = carry(&mut w, plain("jade_amulet"));
    w.apply(&give(item));
    let bytes = crate::save::encode(&w);
    let loaded = crate::save::decode(&bytes, BUILTIN.clone()).expect("loads");
    assert_eq!(collar(&loaded).as_deref(), Some("jade_amulet"));
    assert_eq!(loaded.state_hash(), w.state_hash());
}

#[test]
fn give_replays_the_same_way() {
    let mut w = ranger();
    let mut replay = Replay::new(&w);
    // Refused without a neck's thing in the pack, and said the same way every time.
    for action in parse_actions("give:a wait give:a:E").expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    let replay = Replay::from_json(&replay.to_json()).expect("parses");
    let (_, diverged) = replay.play(BUILTIN.clone()).expect("plays");
    assert!(diverged.is_none());
}
