//! Steorratorr, Master Sigeric's tower (#1787; docs/design/wizard-tower.md, slice C3): its hidden
//! cell on the plain by Grægsæ, marked as Master Ordgar gives his quarrel; the plain whose tower
//! is the ground floor; the five generated trap floors and the hand-made top with the wizard; his
//! side of the quarrel (the offer on the first arrival, joining, refusing), his pay (Spellcraft
//! and Enchanting, a ring of his making, gold) and his parting; his corpse's Spellcraft; his
//! household, which never strays; and two short replays, up his last stair to his side and to
//! his refusal.

use crate::action::{Action, Event, Meal, parse_actions};
use crate::content::{ContentFiles, Stance};
use crate::object::Stack;
use crate::replay::Replay;
use crate::test_support::{builtin, run as act, texts};
use crate::world::people::quarrel::Side;
use crate::world::*;
use std::sync::LazyLock;

/// Master Ordgar at his reading table, on Drȳtorr's top floor.
const ORDGAR: Pos = Pos::new(27, 11);
/// Where the player comes onto the plain: the track from the south.
const ARRIVAL: Pos = Pos::new(35, 27);
/// The plain's `<`, inside the tower: the stair through every floor starts here.
const STAIR: Pos = Pos::new(53, 7);
/// The top's `>`, where the stair through the tower ends.
const TOP_STAIR: Pos = Pos::new(16, 21);
/// Master Sigeric in his workshop, on the top floor.
const SIGERIC: Pos = Pos::new(41, 11);
/// His own made things: in no other population, never strays.
const HOUSEHOLD: [&str; 3] = ["brass_peacock", "quicksilver_hound", "gilded_likeness"];
const QUARREL: &str = "the_wizards_quarrel";
const BRANCH: &str = "steorratorr_tower";

/// Built-in content with nobody hungering, and nobody met on the way.
static CONTENT: LazyLock<Arc<Content>> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    files.remove("data/hunger.toml");
    files.remove_encounter_tables();
    Arc::new(Content::load(&files).expect("builtin content"))
});

fn put_player(world: &mut World, at: Pos) {
    let id = world.state.player;
    world.state.actors.get_mut(&id).expect("player").pos = at;
    world.perceive(&mut Vec::new());
}

fn heard(world: &World, start: &str) -> bool {
    texts(world).iter().any(|m| m.starts_with(start))
}

fn stage(world: &World, quest: &str) -> Option<Stage> {
    world.state.quests.record(quest).map(|r| r.stage)
}

fn carried(world: &World, object: &str) -> u32 {
    let object = world.content().object_id(object).expect("an object");
    crate::world::people::shop::count_of(&world.state().player().inventory, object)
}

/// The player's topics with whoever stands at `at` on the current level.
fn topics(world: &World, at: Pos) -> Vec<String> {
    let level = world.state.current_level.clone();
    let id = (world.state.actor_at(&level, at))
        .expect("someone there")
        .id;
    (world.topics(id).into_iter()).map(|t| t.id).collect()
}

fn tower() -> &'static crate::content::Tower {
    let def = CONTENT.dungeon(BRANCH).expect("Steorratorr's floors");
    def.tower.as_ref().expect("a tower")
}

/// Where wizard `npc` stands in the quarrel, `None` while not met.
fn side(world: &World, npc: &str) -> Option<Side> {
    world.quests().record(QUARREL)?.sides.get(npc).copied()
}

/// The actor of unique character `npc`, on any level, while they live.
fn wizard_alive(world: &World, npc: &str) -> Option<ActorId> {
    (world.state.actors.values())
        .find(|a| a.rare().npc.as_deref() == Some(npc))
        .map(|a| a.id)
}

fn hostile(world: &World, npc: &str) -> bool {
    let id = wizard_alive(world, npc).expect("the wizard");
    world.stance(world.state.player, id) == Stance::Hostile
}

fn trained(world: &World, skill: &str) -> Option<u16> {
    let id = world.content().skill_id(skill).expect("a skill");
    world.state.player().skills.value(id)
}

/// A run in Holtwīc with Ordgar's quarrel given on his top floor: the rowan handed in already.
fn quarrel_given() -> World {
    let mut w = World::new(CONTENT.clone(), "holtwic", None).expect("a run");
    act(
        &mut w,
        "quest_done:taken_under_the_hill quest_done:rowan_for_the_wizard",
    );
    w.travel("drytorr_top", Some(ORDGAR.step(Dir::W)))
        .expect("Drȳtorr's top");
    put_player(&mut w, ORDGAR.step(Dir::W));
    act(&mut w, &format!("ask:E:quest-{QUARREL}"));
    assert_eq!(stage(&w, QUARREL), Some(Stage::Active), "{:?}", texts(&w));
    w
}

/// From the highest trap floor's `<`, up to the top; the arrival's events.
fn arrive_on_top(w: &mut World) -> Vec<Event> {
    let (_, up) = tower().stairs_at(5).expect("the highest floor's stairs");
    w.travel(&format!("{BRANCH}:5"), Some(up))
        .expect("the floor");
    put_player(w, up);
    let out = w.apply(&Action::Ascend);
    assert_eq!(w.state.current_level, "steorratorr_top", "{:?}", texts(w));
    out.events
}

/// Whether `events` open the dialogue screen on Sigeric's offer.
fn offered(events: &[Event]) -> bool {
    let side = format!("side-{QUARREL}");
    events
        .iter()
        .any(|e| matches!(e, Event::Talked(c) if c.topics.iter().any(|t| t.id == side)))
}

/// Steorratorr's cell on the overworld, hidden until the quarrel marks it.
fn tower_cell() -> Pos {
    let (at, _) = CONTENT
        .hidden_location("ascmearc", "steorratorr")
        .expect("Steorratorr");
    at
}

#[test]
fn unrevealed_the_towers_cell_is_seen_and_leads_nowhere() {
    let mut w = World::new(CONTENT.clone(), "ascmearc", None).expect("the Ascmearc");
    put_player(&mut w, tower_cell().step(Dir::W));
    assert!(w.perception().is_visible(tower_cell()));
    assert_eq!(w.perception().leads_to(tower_cell()), None);
}

#[test]
fn ordgar_marks_the_tower_as_he_gives_the_quarrel() {
    let w = quarrel_given();
    assert!(w.state.revealed.contains("steorratorr"));
}

#[test]
fn ordgar_tells_of_the_three_as_he_gives_the_quarrel() {
    let w = quarrel_given();
    assert!(heard(&w, "Master Ordgar says: \"There are three of us"));
}

/// The cell revealed, the player on it and descending.
fn descended_on_the_cell() -> World {
    let mut w = World::new(CONTENT.clone(), "ascmearc", None).expect("the Ascmearc");
    act(&mut w, "reveal:steorratorr");
    put_player(&mut w, tower_cell());
    act(&mut w, "descend");
    w
}

#[test]
fn revealed_descending_on_the_cell_comes_down_in_its_square() {
    let w = descended_on_the_cell();
    let cell = tower_cell();
    assert_eq!(w.perception().level_id(), crate::content::SURFACE);
    assert_eq!(
        crate::chunk::Chunk::of(w.player_pos()),
        crate::chunk::Chunk::new(cell.x, cell.y)
    );
}

#[test]
fn arriving_on_the_plain_says_what_it_is() {
    let w = descended_on_the_cell();
    assert!(heard(&w, "A green plain running down to the grey sea"));
}

/// On the plain, the player on its `<` inside the tower, climbing.
fn climbed_from_the_plain() -> World {
    let mut w = World::new(CONTENT.clone(), "steorratorr", None).expect("the plain");
    put_player(&mut w, STAIR);
    act(&mut w, "ascend");
    w
}

#[test]
fn up_the_plains_stair_is_the_first_trap_floor() {
    let w = climbed_from_the_plain();
    assert_eq!(w.perception().level_id(), "steorratorr_tower:1");
}

#[test]
fn the_first_trap_floor_is_named_as_the_towers_second() {
    let w = climbed_from_the_plain();
    assert_eq!(crate::test_support::level_name(&w), "Steorratorr 2");
}

#[test]
fn up_anywhere_else_on_the_plain_leaves_for_its_cell() {
    let mut w = descended_on_the_cell();
    let arrival = crate::test_support::placed_cell(&w, "steorratorr", ARRIVAL);
    put_player(&mut w, arrival);
    act(&mut w, "ascend");
    assert_eq!(
        (w.perception().level_id(), w.player_pos()),
        ("ascmearc", tower_cell())
    );
}

/// Before the quarrel, up his last stair; the arrival's events.
fn arrived_before_the_quarrel() -> (World, Vec<Event>) {
    let mut w = World::new(CONTENT.clone(), "holtwic", None).expect("a run");
    let events = arrive_on_top(&mut w);
    (w, events)
}

#[test]
fn before_the_quarrel_he_offers_nothing_on_arrival() {
    let (_, events) = arrived_before_the_quarrel();
    assert!(!offered(&events));
}

#[test]
fn before_the_quarrel_master_sigeric_talks_of_his_tower() {
    let (mut w, _) = arrived_before_the_quarrel();
    put_player(&mut w, SIGERIC.step(Dir::W));
    act(&mut w, "chat:E");
    assert!(
        heard(&w, "Master Sigeric says: \"You have climbed a long way"),
        "{:?}",
        texts(&w)
    );
}

#[test]
fn on_the_first_arrival_with_the_quarrel_his_offer_opens_the_dialogue() {
    let mut w = quarrel_given();
    let events = arrive_on_top(&mut w);
    assert!(offered(&events), "{:?}", texts(&w));
}

#[test]
fn on_the_first_arrival_with_the_quarrel_he_says_his_offer() {
    let mut w = quarrel_given();
    arrive_on_top(&mut w);
    assert!(heard(&w, "Master Sigeric says: \"Ordgar's errand-runner"));
}

#[test]
fn on_the_first_arrival_with_the_quarrel_his_side_stands_offered() {
    let mut w = quarrel_given();
    arrive_on_top(&mut w);
    assert_eq!(side(&w, "sigeric"), Some(Side::Offered));
}

#[test]
fn offered_his_topics_lead_with_his_side_and_its_refusal() {
    let mut w = quarrel_given();
    arrive_on_top(&mut w);
    put_player(&mut w, SIGERIC.step(Dir::W));
    assert_eq!(
        topics(&w, SIGERIC)[..2],
        [format!("side-{QUARREL}"), format!("refuse-{QUARREL}")]
    );
}

/// His side taken on the first arrival, beside him.
fn sided() -> World {
    let mut w = quarrel_given();
    arrive_on_top(&mut w);
    put_player(&mut w, SIGERIC.step(Dir::W));
    act(&mut w, &format!("ask:E:side-{QUARREL}"));
    w
}

#[test]
fn taking_his_side_allies_him() {
    let w = sided();
    assert_eq!(side(&w, "sigeric"), Some(Side::Allied), "{:#?}", texts(&w));
}

#[test]
fn taking_his_side_leaves_him_at_peace() {
    let w = sided();
    assert!(!hostile(&w, "sigeric"));
}

#[test]
fn taking_his_side_turns_the_giver_at_once() {
    let w = sided();
    assert_eq!(side(&w, "ordgar"), Some(Side::Hostile));
    assert!(hostile(&w, "ordgar"));
}

#[test]
fn taking_his_side_turns_the_wizard_not_met_still_to_offer() {
    let w = sided();
    assert_eq!(side(&w, "aelfswith"), Some(Side::Turned));
}

#[test]
fn taking_his_side_is_told() {
    let w = sided();
    assert!(heard(&w, "Master Sigeric says: \"Wise, and gracious"));
    assert!(
        heard(
            &w,
            "Master Sigeric is with you now. Master Ordgar and Mistress Ælfswīð will have heard."
        ),
        "{:?}",
        texts(&w)
    );
}

#[test]
fn his_offer_comes_once() {
    let mut w = sided();
    let (_, up) = tower().stairs_at(5).expect("stairs");
    put_player(&mut w, TOP_STAIR);
    act(&mut w, "descend");
    put_player(&mut w, up);
    let out = w.apply(&Action::Ascend);
    assert!(!offered(&out.events));
}

/// His reward in the quarrel's data.
fn his_reward() -> &'static crate::content::Reward {
    let def = CONTENT.quest(CONTENT.quest_id(QUARREL).expect("the quarrel"));
    let taker = (def.quarrel.takers.iter())
        .find(|t| t.npc == "sigeric")
        .expect("his taker");
    &taker.reward
}

/// Wizard `npc` killed by the player on their top floor `top`, as their blow would kill them
/// (`people/slain.rs`: the death and every hook a kill runs, without the fight).
fn killed_on_top(w: &mut World, npc: &str, top: &str) {
    w.travel(top, None).expect("their top");
    let id = wizard_alive(w, npc).expect("the wizard");
    crate::world::people::slain::slain(w, id);
    assert!(wizard_alive(w, npc).is_none(), "{npc} is dead");
}

/// His side taken, the other two wizards killed on their top floors, and the player back
/// beside him.
fn two_dead() -> World {
    let mut w = sided();
    killed_on_top(&mut w, "ordgar", "drytorr_top");
    killed_on_top(&mut w, "aelfswith", "wedertorr_top");
    let by = SIGERIC.step(Dir::W);
    w.travel("steorratorr_top", Some(by)).expect("his top");
    put_player(&mut w, by);
    // The kills' experience spent, as a player would before talking.
    act(&mut w, "levelup:auto");
    w
}

/// [`two_dead`], and the quarrel handed in to him.
fn handed_in() -> World {
    let mut w = two_dead();
    act(&mut w, &format!("ask:E:quest-{QUARREL}"));
    w
}

#[test]
fn the_other_two_dead_his_hand_in_comes_first() {
    let w = two_dead();
    assert_eq!(topics(&w, SIGERIC)[0], format!("quest-{QUARREL}"));
}

#[test]
fn handed_in_the_quarrel_is_done() {
    let w = handed_in();
    assert_eq!(stage(&w, QUARREL), Some(Stage::Done), "{:?}", texts(&w));
}

#[test]
fn handed_in_he_tells_of_his_pay() {
    let w = handed_in();
    assert!(heard(&w, "Master Sigeric says: \"Two of us gone"));
    assert!(heard(&w, "Sigeric shows you a spell as a made thing"));
    assert!(heard(&w, "He sets a plain ring in your hand"));
}

#[test]
fn he_teaches_the_skills_of_his_reward() {
    let before = two_dead();
    let after = handed_in();
    for taught in &his_reward().skills {
        let id = taught.skill;
        let had = |w: &World| w.state.player().skills.value(id);
        assert_eq!(had(&before), None, "untrained before");
        assert!(had(&after).is_some(), "taught");
    }
}

#[test]
fn he_pays_his_rewards_gold_and_items() {
    let before = two_dead();
    let after = handed_in();
    let reward = his_reward();
    assert_eq!(
        carried(&after, "gold_coin"),
        carried(&before, "gold_coin") + reward.gold
    );
    assert_eq!(carried(&after, "gold_ring"), 1, "Sigeric's Star");
}

#[test]
fn he_pays_his_rewards_experience() {
    let before = two_dead();
    let after = handed_in();
    assert_eq!(
        after.state.experience,
        before.state.experience + his_reward().xp
    );
}

#[test]
fn handed_in_his_parting_pends_in_his_words() {
    let w = handed_in();
    let parting = w.perception().parting().expect("the parting pends");
    assert_eq!(
        parting.who,
        crate::lang::Phrase::id("speaker:ascmearc.sigeric").proper(true)
    );
    assert!(parting.text.starts_with("And so we part"));
}

#[test]
fn leaving_at_his_parting_parts_in_peace() {
    let mut w = handed_in();
    act(&mut w, "levelup:auto parting:leave");
    assert!(heard(&w, "You take your leave of Master Sigeric."));
    assert!(w.perception().parting().is_none() && !hostile(&w, "sigeric"));
}

#[test]
fn refusing_him_turns_him_alone() {
    let mut w = quarrel_given();
    arrive_on_top(&mut w);
    put_player(&mut w, SIGERIC.step(Dir::W));
    act(&mut w, &format!("ask:E:refuse-{QUARREL}"));
    assert_eq!(side(&w, "sigeric"), Some(Side::Hostile));
    assert!(heard(
        &w,
        "Master Sigeric says: \"A pity. I had such hopes for you."
    ));
    assert!(hostile(&w, "sigeric") && !hostile(&w, "ordgar"));
    assert!(!(topics(&w, SIGERIC).iter()).any(|t| t.ends_with(QUARREL)));
}

#[test]
fn his_corpse_teaches_spellcraft_and_decipher_script() {
    let content = builtin();
    let creature = content.creature(content.creature_id("sigeric").expect("Sigeric"));
    let gift = |skill: &str| {
        (creature.on_eat.as_ref())
            .and_then(|e| e.skills.get(skill).copied())
            .map(|g| g.gives)
    };
    let mut w = World::new(content.clone(), "steorratorr", None).expect("the plain");
    assert_eq!(
        (trained(&w, "spellcraft"), trained(&w, "decipher_script")),
        (None, None)
    );
    let corpse = content.object_id("sigeric_corpse").expect("his corpse");
    let here = w.player_pos();
    let now = w.time();
    w.state
        .current_mut()
        .set_pile(here, vec![Stack::corpse(corpse, now)]);
    let player = w.state.player;
    w.state
        .actors
        .get_mut(&player)
        .expect("player")
        .rare_mut()
        .satiation = Some(crate::hunger::Satiation::new(1000));
    w.apply(&Action::Eat(Meal::Floor(0)));
    assert_eq!(
        trained(&w, "spellcraft"),
        gift("spellcraft"),
        "{:?}",
        texts(&w)
    );
    assert!(heard(&w, "Something stirs behind your eyes"));
    assert_eq!(trained(&w, "decipher_script"), gift("decipher_script"));
}

/// His household lives only in his tower: in no other branch's population nor stray list, and
/// never a stray anywhere.
#[test]
fn his_household_never_leaves_the_tower() {
    for id in HOUSEHOLD {
        let c = CONTENT.creature_id(id).expect(id);
        assert!(!CONTENT.may_stray(c), "{id} strays");
        for def in CONTENT.dungeons() {
            let Some(s) = def.spawning.as_ref() else {
                continue;
            };
            assert_eq!(
                s.population.contains(&c),
                def.id == BRANCH,
                "{id} in {}",
                def.id
            );
            assert!(!s.generic.contains(&c), "{id} strays into {}", def.id);
        }
    }
}

/// The ring of his making is a unique, placed by his reward and by nothing else.
#[test]
fn his_ring_is_a_unique_of_his_reward() {
    let star = CONTENT.unique("sigerics_star").expect("Sigeric's Star");
    let def = CONTENT.quest(CONTENT.quest_id(QUARREL).expect("the quarrel"));
    let taker = (def.quarrel.takers.iter())
        .find(|t| t.npc == "sigeric")
        .expect("his taker");
    let ring = (taker.reward.items.iter())
        .find(|s| s.magic().and_then(|m| m.unique.as_deref()) == Some("sigerics_star"))
        .expect("the ring in his pay");
    assert_eq!(*ring, star.stack);
}

/// The dev action `travel:ID` moves the player to a level at once, with no time passing.
#[test]
fn travel_moves_the_player_to_a_level() {
    let mut w = World::new(CONTENT.clone(), "steorratorr", None).expect("the plain");
    let now = w.time();
    act(&mut w, "travel:steorratorr_top");
    assert_eq!(
        (w.perception().level_id(), w.player_pos(), w.time()),
        ("steorratorr_top", TOP_STAIR, now)
    );
    assert!(heard(&w, "You are on the Top of Steorratorr (dev)."));
    act(&mut w, "travel:steorratorr_top travel:no_such_level");
    assert!(heard(&w, "You are on `steorratorr_top` already."));
    assert!(heard(
        &w,
        "You cannot go there: unknown level `no_such_level`."
    ));
}

/// Applies `actions`, each recorded.
fn play(w: &mut World, replay: &mut Replay, actions: &str) {
    for action in parse_actions(actions).expect("actions") {
        w.apply(&action);
        replay.push(&action, w);
    }
}

/// Checks that `replay` runs to `w`'s state, and prints its actions when `env` is set (for
/// `cargo dev-cli replay --create`).
fn verifies(w: &World, replay: &Replay, env: &str) {
    if std::env::var_os(env).is_some() {
        let words: Vec<String> = (replay.steps.iter())
            .map(|s| s.action.to_string())
            .collect();
        println!("ACTIONS {}", words.join(" "));
    }
    let verified = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(w.content().clone())
        .expect("the replay verifies");
    assert_eq!(verified.state_hash(), w.state_hash());
}

/// Both replays, to the end of `answer` (`side` or `refuse`): on the plain with the quarrel
/// given (`quest_given`, as Ordgar would give it), put on his highest trap floor's `<` and up it
/// to his offer, then beside him and his offer answered; every action recorded. The built-in
/// content whole, so `cargo dev-cli replay --create --scenario steorratorr` runs the same actions.
fn answered(answer: &str) -> (World, Replay) {
    let mut w = World::new(builtin(), "steorratorr", None).expect("the plain");
    let mut replay = Replay::new(&w);
    let (_, up) = tower().stairs_at(5).expect("stairs");
    let by = SIGERIC.step(Dir::W);
    play(
        &mut w,
        &mut replay,
        &format!(
            "quest_done:taken_under_the_hill quest_done:rowan_for_the_wizard \
             quest_given:{QUARREL} travel:{BRANCH}:5 levelup:auto goto:{},{} ascend \
             levelup:auto goto:{},{} ask:E:{answer}-{QUARREL}",
            up.x, up.y, by.x, by.y
        ),
    );
    (w, replay)
}

#[test]
fn siding_with_him_replays_exactly() {
    let (w, replay) = answered("side");
    assert_eq!(side(&w, "sigeric"), Some(Side::Allied), "{:#?}", texts(&w));
    verifies(&w, &replay, "STEORRATORR_ACTIONS");
}

#[test]
fn refusing_him_replays_exactly() {
    let (w, replay) = answered("refuse");
    assert_eq!(side(&w, "sigeric"), Some(Side::Hostile), "{:#?}", texts(&w));
    verifies(&w, &replay, "STEORRATORR_REFUSE_ACTIONS");
}
