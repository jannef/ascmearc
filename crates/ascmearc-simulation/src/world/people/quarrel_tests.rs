//! The wizards' quarrel (`quarrel.rs`) on the showcase's test quarrel (`--scenario
//! quarrel`): the scholar gives it in the quarrel hall, the storm-caller (west stair) and the maker
//! (east stair) offer their sides on their tops. Every path of the design's §10.3: the offer once,
//! refusing, taking a side, the tops made in either order, attacking, the owner's full path, the
//! all-dead case, the already-trained skills, both partings, and the hoard.

use super::quarrel::{PartingChoice, Side};
use crate::action::{Action, Event, parse_actions};
use crate::content::Stance;
use crate::geom::{Dir, Pos};
use crate::replay::Replay;
use crate::test_support::{Rolled, plain_marks, rig_blow, run, texts, world};
use crate::world::*;

const QUEST: &str = "quarrel";
/// The hall's stairs up: the storm-caller's (west) and the maker's (east).
const STORM: Pos = Pos { x: 2, y: 2 };
const STAR: Pos = Pos { x: 8, y: 2 };
/// A top's stair down.
const DOWN: Pos = Pos { x: 3, y: 3 };

/// The quarrel scenario with the quest given.
fn given() -> World {
    let mut w = world("quarrel");
    run(&mut w, "ask:E:quest-quarrel");
    assert_eq!(stage(&w), Some(Stage::Active), "{:?}", texts(&w));
    w
}

fn stage(w: &World) -> Option<Stage> {
    w.quests().record(QUEST).map(|r| r.stage)
}

fn side(w: &World, npc: &str) -> Option<Side> {
    w.quests().record(QUEST)?.sides.get(npc).copied()
}

/// The actor of unique character `npc`, on any level.
fn wizard(w: &World, npc: &str) -> Option<ActorId> {
    (w.state.actors.values())
        .find(|a| a.rare().npc.as_deref() == Some(npc))
        .map(|a| a.id)
}

fn hostile(w: &World, npc: &str) -> bool {
    let id = wizard(w, npc).expect("the wizard");
    w.stance(w.state.player, id) == Stance::Hostile
}

/// Puts the player on `at` of the current level (no time passes) and perceives.
fn put(w: &mut World, at: Pos) {
    let id = w.state.player;
    w.state.actors.get_mut(&id).expect("player").pos = at;
    w.perceive(&mut Vec::new());
}

/// From the hall, climbs the stair at `stair`; the arrival's events.
fn climb(w: &mut World, stair: Pos) -> Vec<Event> {
    assert_eq!(w.state.current_level, "quarrel_hall");
    put(w, stair);
    let out = w.apply(&Action::Ascend);
    assert_ne!(w.state.current_level, "quarrel_hall", "{:?}", texts(w));
    out.events
}

/// From a top, back down to the hall.
fn down(w: &mut World) {
    put(w, DOWN);
    w.apply(&Action::Descend);
    assert_eq!(w.state.current_level, "quarrel_hall", "{:?}", texts(w));
}

/// Whether `events` open the dialogue screen with the side topics.
fn offered(events: &[Event]) -> bool {
    events.iter().any(|e| {
        matches!(e, Event::Talked(c) if c.topics.iter().any(|t| t.id == "side-quarrel")
            && c.topics.iter().any(|t| t.id == "refuse-quarrel"))
    })
}

/// Puts the player beside wizard `npc` on the current level; the way to them.
fn beside(w: &mut World, npc: &str) -> Dir {
    let id = wizard(w, npc).expect("the wizard");
    let at = w.state.actors[&id].pos;
    let level = w.state.current_level.clone();
    let content = w.content().clone();
    let free = Dir::ALL.iter().map(|&d| at.step(d)).find(|&p| {
        let walkable =
            (w.state.current().terrain.get(p)).is_some_and(|&t| content.terrain(t).walkable);
        walkable
            && w.state
                .actor_at(&level, p)
                .is_none_or(|a| a.id == w.state.player)
    });
    put(w, free.expect("a free cell beside them"));
    Dir::toward(w.player_pos(), at).expect("beside")
}

/// Asks wizard `npc` (beside the player) about `topic`.
fn ask(w: &mut World, npc: &str, topic: &str) -> Outcome {
    let dir = beside(w, npc);
    w.apply(&Action::Ask {
        dir,
        topic: topic.into(),
    })
}

/// Wizard `npc`, on the current level, is killed by the player ([`super::slain::slain`]): the
/// quarrel's rules are of the death, not of the fight.
fn kill(w: &mut World, npc: &str) {
    let id = wizard(w, npc).expect("the wizard");
    super::slain::slain(w, id);
    assert!(wizard(w, npc).is_none(), "{npc} is dead");
}

fn trained(w: &World, skill: &str) -> Option<crate::skills::Trained> {
    let id = w.content().skill_id(skill).expect("skill");
    w.state.player().skills.get(id)
}

/// The objects carried by wizard `npc`, by id.
fn carried_by(w: &World, npc: &str) -> Vec<String> {
    let id = wizard(w, npc).expect("the wizard");
    (w.state.actors[&id].inventory.iter())
        .map(|s| w.content().object(s.object).id.clone())
        .collect()
}

/// The objects lying on the current level, by id.
fn on_floor(w: &World) -> Vec<String> {
    (w.state.current().objects.values())
        .flatten()
        .map(|s| w.content().object(s.object).id.clone())
        .collect()
}

fn said(w: &World, text: &str) -> bool {
    texts(w).iter().any(|m| m.contains(text))
}

/// Watches every actor of the run but `seen` (`actors.rs`'s probe).
fn watch_all_but(w: &World, seen: &[ActorId]) {
    let others = (w.state.actors.keys().copied()).filter(|id| !seen.contains(id));
    crate::world::turn::actors::probe::watch(others.collect());
}

/// The wizards' sides are set on them by npc id, never by reading the whole map.
#[test]
fn the_wizards_are_found_by_their_npc_ids_alone() {
    let mut w = given();
    let scholar = wizard(&w, "scholar").expect("the scholar");
    watch_all_but(&w, &[scholar]);
    w.sync_wizards();
    assert_eq!(crate::world::turn::actors::probe::touched(), 0);
}

/// A rival met on her top is found by her npc id, never among everyone in focus: a rat
/// beside the player there is not read (her offer sets every wizard's side, the scholar's too,
/// by their ids).
#[test]
fn a_rival_arrived_at_is_found_by_her_npc_id_alone() {
    let mut w = given();
    w.travel("quarrel_storm", None).expect("up");
    let rat = crate::content::CreatureSpawn {
        creature: w.content().creature_id("rat").expect("a rat"),
        faction: None,
        alignment: None,
        npc: None,
        pos: w.player_pos(),
        route: Vec::new(),
        carry: Vec::new(),
        equipment: Default::default(),
        rolls_gear: false,
        asleep: true,
        status: Vec::new(),
    };
    let (content, level) = (w.content.clone(), w.state.current_level.clone());
    let rat = crate::world::levels::travel::make_creature(&mut w.state, &content, &level, &rat);
    crate::world::turn::actors::probe::watch([rat].into());
    let mut events = Vec::new();
    w.quarrel_arrives(&mut events);
    assert!(offered(&events), "{:?}", texts(&w));
    assert_eq!(crate::world::turn::actors::probe::touched(), 0);
}

#[test]
fn a_rival_offers_her_side_on_the_first_arrival_only() {
    let mut w = given();
    let events = climb(&mut w, STORM);
    assert!(offered(&events), "the screen opens on her offer");
    assert!(said(&w, "Here is a better offer"));
    assert_eq!(side(&w, "stormcaller"), Some(Side::Offered));
    assert!(!hostile(&w, "stormcaller"));
    // Chatting again shows the topics again; closing the screen leaves them.
    let dir = beside(&mut w, "stormcaller");
    let topics = w.topics(wizard(&w, "stormcaller").expect("her"));
    let her = crate::lang::Phrase::id("speaker:showcase.stormcaller").proper(true);
    assert!(
        topics
            .iter()
            .any(|t| t.name == TopicName::Side(her.clone()))
    );
    assert!(
        topics
            .iter()
            .any(|t| t.name == TopicName::Refuse(her.clone()))
    );
    w.apply(&Action::Chat(dir));
    down(&mut w);
    let again = climb(&mut w, STORM);
    assert!(!offered(&again), "she offers once");
    assert_eq!(side(&w, "stormcaller"), Some(Side::Offered));
}

#[test]
fn no_offer_is_made_before_the_quest_is_given() {
    let mut w = world("quarrel");
    let events = climb(&mut w, STORM);
    assert!(!offered(&events));
    assert_eq!(side(&w, "stormcaller"), None);
    assert!(w.topics(wizard(&w, "stormcaller").expect("her")).is_empty());
}

#[test]
fn refusing_turns_her_alone_and_ends_the_offer() {
    let mut w = given();
    climb(&mut w, STORM);
    ask(&mut w, "stormcaller", "refuse-quarrel");
    assert!(said(&w, "Then you're weather"));
    assert_eq!(side(&w, "stormcaller"), Some(Side::Hostile));
    assert!(hostile(&w, "stormcaller"));
    assert_eq!(side(&w, "scholar"), None, "the giver is still the ally");
    assert!(!hostile(&w, "scholar"));
    assert!(w.topics(wizard(&w, "stormcaller").expect("her")).is_empty());
    // Asked again, she is in no mood to talk.
    ask(&mut w, "stormcaller", "side-quarrel");
    assert!(said(&w, "is in no mood to talk"));
    assert_eq!(side(&w, "stormcaller"), Some(Side::Hostile));
}

#[test]
fn taking_a_side_turns_every_other_wizard_at_once() {
    let mut w = given();
    climb(&mut w, STORM);
    ask(&mut w, "stormcaller", "side-quarrel");
    assert_eq!(side(&w, "stormcaller"), Some(Side::Allied));
    assert_eq!(side(&w, "scholar"), Some(Side::Hostile));
    assert_eq!(side(&w, "maker"), Some(Side::Turned), "not met yet: turned");
    assert!(said(
        &w,
        "Mistress Stormwell is with you now. Master Bookhold and Master Brasswright will have heard."
    ));
    // The giver, on a level already made, turns at once, there.
    let scholar = wizard(&w, "scholar").expect("him");
    let feud = w.content().factions().id("feuding_wizards");
    assert_eq!(w.state.actors[&scholar].rare().faction_override, feud);
    assert!(hostile(&w, "scholar"));
    // The maker's top is made now, its wizard hostile, yet he parleys first.
    assert!(wizard(&w, "maker").is_none());
    down(&mut w);
    let events = climb(&mut w, STAR);
    assert!(offered(&events), "a turned wizard still offers");
    assert_eq!(side(&w, "maker"), Some(Side::Offered));
    assert!(!hostile(&w, "maker"));
}

#[test]
fn a_rival_met_and_left_undecided_turns_for_good_when_another_is_taken() {
    // The maker's top made first: met, left without an answer.
    let mut w = given();
    climb(&mut w, STAR);
    assert_eq!(side(&w, "maker"), Some(Side::Offered));
    down(&mut w);
    climb(&mut w, STORM);
    ask(&mut w, "stormcaller", "side-quarrel");
    assert_eq!(
        side(&w, "maker"),
        Some(Side::Hostile),
        "decided: no second parley"
    );
    assert!(hostile(&w, "maker"));
    down(&mut w);
    let events = climb(&mut w, STAR);
    assert!(!offered(&events));
    assert!(hostile(&w, "maker"));
}

/// The quarrel given, a dagger carried, and thrown at the scholar, the throw rigged to come to
/// `rolled`.
fn dagger_thrown_at_the_scholar(rolled: Rolled) -> World {
    let mut w = given();
    let dagger = w.content().object_id("dagger").expect("dagger");
    let content = w.content().clone();
    w.edit_player()
        .inventory
        .add(crate::object::Stack::one(dagger), &content);
    let item = (w.state.player().inventory.iter())
        .position(|s| s.object == dagger)
        .expect("the dagger");
    let scholar = wizard(&w, "scholar").expect("him");
    let at = w.state.actors[&scholar].pos;
    let player = w.state.player;
    rig_blow(&mut w, (player, scholar), rolled);
    w.apply(&Action::Throw { item, at });
    w
}

#[test]
fn attacking_a_wizard_decides_against_the_player() {
    let w = dagger_thrown_at_the_scholar(Rolled::Hit);
    assert!(said(&w, "Master Bookhold"), "{:?}", texts(&w));
    assert_eq!(side(&w, "scholar"), Some(Side::Hostile));
}

#[test]
fn a_wizard_missed_fights_the_player() {
    let w = dagger_thrown_at_the_scholar(Rolled::Miss);
    assert_eq!(side(&w, "scholar"), Some(Side::Hostile));
    assert!(hostile(&w, "scholar"));
}

/// The owner's path, up to the maker's offer: the storm-caller's side taken, the
/// scholar killed, and the maker met on his top.
fn sided_with_the_stormcaller_at_the_maker() -> World {
    let mut w = given();
    climb(&mut w, STORM);
    ask(&mut w, "stormcaller", "side-quarrel");
    down(&mut w);
    kill(&mut w, "scholar");
    climb(&mut w, STAR);
    w
}

/// The owner's path on: the maker's side taken, back to the storm-caller's top, and she is
/// killed.
fn sided_with_the_maker_and_the_stormcaller_killed() -> World {
    let mut w = sided_with_the_stormcaller_at_the_maker();
    ask(&mut w, "maker", "side-quarrel");
    down(&mut w);
    climb(&mut w, STORM);
    kill(&mut w, "stormcaller");
    w
}

/// The owner's path handed in: back on the maker's top, the quest asked about.
fn handed_in_to_the_maker() -> World {
    let mut w = sided_with_the_maker_and_the_stormcaller_killed();
    down(&mut w);
    climb(&mut w, STAR);
    ask(&mut w, "maker", "quest-quarrel");
    w
}

#[test]
fn siding_with_a_turned_wizard_turns_the_one_sided_with_before() {
    let mut w = sided_with_the_stormcaller_at_the_maker();
    ask(&mut w, "maker", "side-quarrel");
    assert_eq!(side(&w, "maker"), Some(Side::Allied));
    assert_eq!(side(&w, "stormcaller"), Some(Side::Hostile));
    assert!(said(
        &w,
        "Master Brasswright is with you now. Mistress Stormwell will have heard."
    ));
    assert!(hostile(&w, "stormcaller"));
}

#[test]
fn with_both_rivals_dead_the_quest_returns_to_the_last_ally() {
    let w = sided_with_the_maker_and_the_stormcaller_killed();
    assert!(said(
        &w,
        "Quest updated: 2 / 2 wizards. Return to Master Brasswright."
    ));
}

#[test]
fn the_last_ally_takes_it_in() {
    let w = handed_in_to_the_maker();
    assert_eq!(stage(&w), Some(Stage::Done));
    assert!(said(
        &w,
        "Splendid. Now, allow me to teach you something worth knowing."
    ));
}

#[test]
fn the_last_ally_teaches_spellcraft_and_his_own_skill() {
    let w = handed_in_to_the_maker();
    assert!(trained(&w, "spellcraft").is_some());
    assert!(trained(&w, "enchanting").is_some(), "the maker's own");
    let before = sided_with_the_maker_and_the_stormcaller_killed();
    let stormcallers = "concentration";
    assert_eq!(trained(&w, stormcallers), trained(&before, stormcallers));
}

#[test]
fn the_winner_carries_the_hoard() {
    let w = handed_in_to_the_maker();
    let hoard = carried_by(&w, "maker");
    assert!(hoard.iter().any(|o| o == "gold_coin"), "{hoard:?}");
    assert!(
        hoard.iter().any(|o| o.starts_with("grimoire_of_")),
        "{hoard:?}"
    );
    assert_eq!(
        hoard.len(),
        3,
        "gold, one rare item, one grimoire: {hoard:?}"
    );
}

#[test]
fn the_winners_parting_offers_leave_or_betray() {
    let w = handed_in_to_the_maker();
    let view = w.perception().parting().expect("the parting");
    assert_eq!(
        view.who,
        crate::lang::Phrase::id("speaker:showcase.maker").proper(true)
    );
    assert_eq!(view.choices, [PartingChoice::Leave, PartingChoice::Betray]);
}

/// The quest refused twice and both rivals killed; back in the hall.
fn refused_and_won() -> World {
    let mut w = given();
    climb(&mut w, STORM);
    ask(&mut w, "stormcaller", "refuse-quarrel");
    kill(&mut w, "stormcaller");
    down(&mut w);
    climb(&mut w, STAR);
    ask(&mut w, "maker", "refuse-quarrel");
    kill(&mut w, "maker");
    down(&mut w);
    w
}

/// [`refused_and_won`], handed in to the scholar.
fn handed_in_to_the_giver() -> World {
    let mut w = refused_and_won();
    ask(&mut w, "scholar", "quest-quarrel");
    w
}

#[test]
fn refusing_every_offer_completes_with_the_giver() {
    let w = handed_in_to_the_giver();
    assert_eq!(stage(&w), Some(Stage::Done), "{:?}", texts(&w));
    assert!(said(&w, "Two of us, and I am still talking."));
}

#[test]
fn the_giver_teaches_spellcraft_and_his_own_skill() {
    let w = handed_in_to_the_giver();
    assert!(trained(&w, "spellcraft").is_some());
    assert!(
        trained(&w, "decipher_script").is_some(),
        "the scholar's own"
    );
    assert!(trained(&w, "enchanting").is_none(), "the maker's");
}

#[test]
fn the_givers_parting_is_the_quests_own_words() {
    let w = handed_in_to_the_giver();
    let view = w.perception().parting().expect("the parting");
    assert!(view.text.starts_with("Well. That is the end of it"));
}

#[test]
fn a_skill_already_trained_gets_its_marks_instead() {
    let mut w = refused_and_won();
    // Marks counted once, so the count is the reward's (no race's draw).
    plain_marks(&mut w);
    let spellcraft = w.content().skill_id("spellcraft").expect("skill");
    w.edit_player().skills.add(spellcraft, 20);
    // The reward's marks, given as any marks are (they may roll the skill at once).
    let def = w
        .content()
        .quest(w.content().quest_id(QUEST).expect("the quest"));
    let scholar = (def.quarrel.takers.iter())
        .find(|t| t.npc == "scholar")
        .expect("the scholar takes it in");
    let marks = (scholar.reward.skills.iter())
        .find(|s| s.skill == spellcraft)
        .expect("spellcraft is a reward")
        .marks;
    let mut expected = w.clone();
    expected.mark_skill(spellcraft, marks);
    ask(&mut w, "scholar", "quest-quarrel");
    assert!(said(&w, "You learn more of spellcraft."), "{:?}", texts(&w));
    assert_eq!(trained(&w, "spellcraft"), trained(&expected, "spellcraft"));
}

#[test]
fn with_every_wizard_dead_nobody_pays() {
    let mut w = refused_and_won();
    kill(&mut w, "scholar");
    assert_eq!(stage(&w), Some(Stage::Active), "it stays in the log");
    assert!(w.perception().parting().is_none());
    assert!(trained(&w, "spellcraft").is_none());
}

/// The maker paid, the parting pending, on his top: his side taken first, the scholar killed,
/// and the storm-caller, turned but met for the first time, refused and killed.
fn paid_by_the_maker() -> World {
    let mut w = given();
    climb(&mut w, STAR);
    ask(&mut w, "maker", "side-quarrel");
    down(&mut w);
    kill(&mut w, "scholar");
    assert!(offered(&climb(&mut w, STORM)));
    ask(&mut w, "stormcaller", "refuse-quarrel");
    kill(&mut w, "stormcaller");
    down(&mut w);
    climb(&mut w, STAR);
    ask(&mut w, "maker", "quest-quarrel");
    assert!(w.perception().parting().is_some());
    // The level the experience gave is spent first (the level-up screen asks before the dialog).
    w.apply(&Action::LevelUpAuto);
    w
}

#[test]
fn the_parting_must_be_answered_first() {
    let mut w = paid_by_the_maker();
    let at = w.player_pos();
    w.apply(&Action::Wait);
    assert!(said(&w, "You must answer first."), "{:?}", texts(&w));
    assert_eq!(w.player_pos(), at);
    assert!(w.perception().parting().is_some());
}

#[test]
fn leaving_parts_on_good_terms() {
    let mut w = paid_by_the_maker();
    w.apply(&Action::Parting(PartingChoice::Leave));
    assert!(said(&w, "You take your leave of Master Brasswright."));
    assert!(w.perception().parting().is_none());
    assert!(w.quests().record(QUEST).expect("record").parted);
    assert!(!hostile(&w, "maker"));
    assert_eq!(side(&w, "maker"), Some(Side::Allied));
}

#[test]
fn after_leaving_there_is_nothing_to_decide() {
    let mut w = paid_by_the_maker();
    w.apply(&Action::Parting(PartingChoice::Leave));
    w.apply(&Action::Parting(PartingChoice::Betray));
    assert!(said(&w, "There is nothing to decide."));
    assert!(!hostile(&w, "maker"));
}

#[test]
fn betraying_the_winner_turns_him() {
    let mut w = paid_by_the_maker();
    w.apply(&Action::Parting(PartingChoice::Betray));
    assert!(said(&w, "Master Brasswright says: \"Ah. I did wonder"));
    assert_eq!(side(&w, "maker"), Some(Side::Hostile));
    assert!(hostile(&w, "maker"));
    assert!(w.perception().parting().is_none());
}

#[test]
fn the_betrayed_winners_hoard_drops_where_he_dies() {
    let mut w = paid_by_the_maker();
    let hoard = carried_by(&w, "maker");
    w.apply(&Action::Parting(PartingChoice::Betray));
    kill(&mut w, "maker");
    let floor = on_floor(&w);
    for o in &hoard {
        assert!(floor.contains(o), "{o} dropped: {floor:?}");
    }
}

#[test]
fn the_skills_taught_stay_when_the_winner_is_betrayed_and_killed() {
    let mut w = paid_by_the_maker();
    let taught = trained(&w, "enchanting");
    assert!(taught.is_some());
    w.apply(&Action::Parting(PartingChoice::Betray));
    kill(&mut w, "maker");
    assert_eq!(trained(&w, "enchanting"), taught);
}

#[test]
fn a_wizard_killed_before_anyone_wins_carries_no_hoard() {
    let mut w = given();
    climb(&mut w, STORM);
    ask(&mut w, "stormcaller", "refuse-quarrel");
    assert!(carried_by(&w, "stormcaller").is_empty());
    kill(&mut w, "stormcaller");
    let floor = on_floor(&w);
    assert!(
        !floor.iter().any(|o| o.starts_with("grimoire_of_")),
        "{floor:?}"
    );
    assert!(!floor.iter().any(|o| o == "gold_coin"), "{floor:?}");
}

/// By action text alone: the quest, the climb, a side taken, back down.
const SIDED: &str = "ask:E:quest-quarrel goto:2,2 ascend move:N ask:N:side-quarrel move:S descend";

#[test]
fn the_quarrel_replays_exactly() {
    let mut w = world("quarrel");
    let mut replay = Replay::new(&w);
    for action in parse_actions(SIDED).expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    assert_eq!(
        side(&w, "stormcaller"),
        Some(Side::Allied),
        "{:?}",
        texts(&w)
    );
    let verified = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(w.content().clone())
        .expect("the replay verifies");
    assert_eq!(verified.state_hash(), w.state_hash());
}

#[test]
fn the_quarrel_survives_a_save() {
    let mut w = world("quarrel");
    run(&mut w, SIDED);
    assert_eq!(side(&w, "stormcaller"), Some(Side::Allied));
    let bytes = crate::save::encode(&w);
    let loaded = crate::save::decode(&bytes, w.content().clone()).expect("loads");
    assert_eq!(loaded.state(), w.state());
}

#[test]
fn a_pending_parting_survives_a_save() {
    let w = paid_by_the_maker();
    let bytes = crate::save::encode(&w);
    let loaded = crate::save::decode(&bytes, w.content().clone()).expect("loads");
    assert!(loaded.perception().parting().is_some());
    assert_eq!(loaded.perception().parting(), w.perception().parting());
}

#[test]
fn a_wizard_dead_at_any_hand_is_one_of_the_two() {
    let mut w = given();
    climb(&mut w, STAR);
    let maker = wizard(&w, "maker").expect("the maker");
    w.dies(maker, None, None, w.state.time, &mut Vec::new());
    down(&mut w);
    climb(&mut w, STORM);
    ask(&mut w, "stormcaller", "refuse-quarrel");
    kill(&mut w, "stormcaller");
    down(&mut w);
    ask(&mut w, "scholar", "quest-quarrel");
    assert_eq!(stage(&w), Some(Stage::Done), "{:?}", texts(&w));
}

#[test]
fn joining_one_decides_the_others_and_turns_those_not_met() {
    use Side::{Allied, Hostile, Offered, Turned};
    let any = [
        None,
        Some(Offered),
        Some(Allied),
        Some(Hostile),
        Some(Turned),
    ];
    for was in any {
        assert_eq!(Side::after_join(true, false, was), Allied, "{was:?}");
        assert_eq!(Side::after_join(false, true, was), Hostile, "{was:?}");
    }
    let rival = any.map(|was| Side::after_join(false, false, was));
    assert_eq!(rival, [Turned, Hostile, Hostile, Hostile, Turned]);
}
