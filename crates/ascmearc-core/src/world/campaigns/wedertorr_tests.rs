//! Wedertorr, Mistress Ælfswīð's tower (#1786; docs/design/wizard-tower.md, slice C2): its hidden
//! cell on Hlāwdūn, marked as Master Ordgar gives his quarrel; the down whose tower is the ground
//! floor; the three generated trap floors and the hand-made top with the wizard; her side of the
//! quarrel (the offer on the first arrival, joining, refusing), her pay (Spellcraft and
//! Concentration, a wand, gold) and her parting; her corpse's Spellcraft; her household, which
//! never strays; and a short replay up her last stair, siding with her.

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
/// Where the player comes onto the down: the track from the south.
const ARRIVAL: Pos = Pos::new(35, 27);
/// The down's `<`, inside the tower: the stair through every floor starts here.
const STAIR: Pos = Pos::new(17, 7);
/// The top's `>`, where the stair through the tower ends.
const TOP_STAIR: Pos = Pos::new(54, 21);
/// Mistress Ælfswīð in her workroom, on the top floor.
const AELFSWITH: Pos = Pos::new(47, 13);
/// Her own made and bound things: in no other population, never strays.
const HOUSEHOLD: [&str; 3] = ["galvanic_homunculus", "bound_squall", "storm_gargoyle"];
const QUARREL: &str = "the_wizards_quarrel";
const BRANCH: &str = "wedertorr_tower";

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
    let def = CONTENT.dungeon(BRANCH).expect("Wedertorr's floors");
    def.tower.as_ref().expect("a tower")
}

/// Where wizard `npc` stands in the quarrel, `None` while not met.
fn side(world: &World, npc: &str) -> Option<Side> {
    world.quests().record(QUARREL)?.sides.get(npc).copied()
}

/// The actor of unique character `npc`, on any level.
fn wizard(world: &World, npc: &str) -> ActorId {
    (world.state.actors.values())
        .find(|a| a.rare().npc.as_deref() == Some(npc))
        .map(|a| a.id)
        .expect("the wizard")
}

fn hostile(world: &World, npc: &str) -> bool {
    world.stance(world.state.player, wizard(world, npc)) == Stance::Hostile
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
    let (_, up) = tower().stairs_at(3).expect("the highest floor's stairs");
    w.travel(&format!("{BRANCH}:3"), Some(up))
        .expect("the floor");
    put_player(w, up);
    let out = w.apply(&Action::Ascend);
    assert_eq!(w.state.current_level, "wedertorr_top", "{:?}", texts(w));
    out.events
}

/// Whether `events` open the dialogue screen on Ælfswīð's offer.
fn offered(events: &[Event]) -> bool {
    let side = format!("side-{QUARREL}");
    events
        .iter()
        .any(|e| matches!(e, Event::Talked(c) if c.topics.iter().any(|t| t.id == side)))
}

/// Wedertorr's cell on the overworld, hidden until the quarrel marks it.
fn tower_cell() -> Pos {
    let (at, _) = CONTENT
        .hidden_location("ascmearc", "wedertorr")
        .expect("Wedertorr");
    at
}

#[test]
fn unrevealed_the_towers_cell_is_seen_and_leads_nowhere() {
    let mut w = World::new(CONTENT.clone(), "ascmearc", None).expect("the Ascmearc");
    put_player(&mut w, tower_cell().step(Dir::S));
    assert!(w.perception().is_visible(tower_cell()));
    assert_eq!(w.perception().leads_to(tower_cell()), None);
}

#[test]
fn ordgar_marks_the_tower_as_he_gives_the_quarrel() {
    let w = quarrel_given();
    assert!(
        w.state.revealed.contains("wedertorr"),
        "the tower is marked"
    );
}

/// The cell revealed, the player on it and descending.
fn descended_on_the_cell() -> World {
    let mut w = World::new(CONTENT.clone(), "ascmearc", None).expect("the Ascmearc");
    act(&mut w, "reveal:wedertorr");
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
fn arriving_on_the_down_says_what_it_is() {
    let w = descended_on_the_cell();
    assert!(heard(&w, "The bare top of a down"));
}

/// On the down, the player on its `<` inside the tower, climbing.
fn climbed_from_the_down() -> World {
    let mut w = World::new(CONTENT.clone(), "wedertorr", None).expect("the down");
    put_player(&mut w, STAIR);
    act(&mut w, "ascend");
    w
}

#[test]
fn up_the_downs_stair_is_the_first_trap_floor() {
    let w = climbed_from_the_down();
    assert_eq!(w.perception().level_id(), "wedertorr_tower:1");
}

#[test]
fn the_first_trap_floor_is_named_as_the_towers_second() {
    let w = climbed_from_the_down();
    assert_eq!(crate::test_support::level_name(&w), "Wedertorr 2");
}

#[test]
fn up_anywhere_else_on_the_down_leaves_for_its_cell() {
    let mut w = descended_on_the_cell();
    let arrival = crate::test_support::placed_cell(&w, "wedertorr", ARRIVAL);
    put_player(&mut w, arrival);
    act(&mut w, "ascend");
    assert_eq!(
        (w.perception().level_id(), w.player_pos()),
        ("ascmearc", tower_cell())
    );
}

/// Before the quarrel, up her last stair; the arrival's events.
fn arrived_before_the_quarrel() -> (World, Vec<Event>) {
    let mut w = World::new(CONTENT.clone(), "holtwic", None).expect("a run");
    let events = arrive_on_top(&mut w);
    (w, events)
}

#[test]
fn before_the_quarrel_she_offers_nothing_on_arrival() {
    let (_, events) = arrived_before_the_quarrel();
    assert!(!offered(&events));
}

#[test]
fn before_the_quarrel_mistress_aelfswith_talks_of_her_tower() {
    let (mut w, _) = arrived_before_the_quarrel();
    put_player(&mut w, AELFSWITH.step(Dir::W));
    act(&mut w, "chat:E");
    assert!(
        heard(&w, "Mistress Ælfswīð says: \"Shut the door."),
        "{:?}",
        texts(&w)
    );
}

#[test]
fn on_the_first_arrival_with_the_quarrel_her_offer_opens_the_dialogue() {
    let mut w = quarrel_given();
    let events = arrive_on_top(&mut w);
    assert!(offered(&events), "{:?}", texts(&w));
}

#[test]
fn on_the_first_arrival_with_the_quarrel_she_says_her_offer() {
    let mut w = quarrel_given();
    arrive_on_top(&mut w);
    assert!(heard(&w, "Mistress Ælfswīð says: \"Ordgar sent you."));
}

#[test]
fn on_the_first_arrival_with_the_quarrel_her_side_stands_offered() {
    let mut w = quarrel_given();
    arrive_on_top(&mut w);
    assert_eq!(side(&w, "aelfswith"), Some(Side::Offered));
}

#[test]
fn offered_her_topics_lead_with_her_side_and_its_refusal() {
    let mut w = quarrel_given();
    arrive_on_top(&mut w);
    put_player(&mut w, AELFSWITH.step(Dir::W));
    assert_eq!(
        topics(&w, AELFSWITH)[..2],
        [format!("side-{QUARREL}"), format!("refuse-{QUARREL}")]
    );
}

/// Her side taken on the first arrival, beside her.
fn sided() -> World {
    let mut w = quarrel_given();
    arrive_on_top(&mut w);
    put_player(&mut w, AELFSWITH.step(Dir::W));
    act(&mut w, &format!("ask:E:side-{QUARREL}"));
    w
}

#[test]
fn taking_her_side_allies_her() {
    let w = sided();
    assert_eq!(
        side(&w, "aelfswith"),
        Some(Side::Allied),
        "{:#?}",
        texts(&w)
    );
}

#[test]
fn taking_her_side_leaves_her_at_peace() {
    let w = sided();
    assert!(!hostile(&w, "aelfswith"));
}

#[test]
fn taking_her_side_turns_ordgar_at_once() {
    let w = sided();
    assert_eq!(side(&w, "ordgar"), Some(Side::Hostile));
    assert!(hostile(&w, "ordgar"));
}

/// Sigeric, not met, turned and still to offer (#1787).
#[test]
fn taking_her_side_turns_the_wizard_not_met_still_to_offer() {
    let w = sided();
    assert_eq!(side(&w, "sigeric"), Some(Side::Turned));
}

#[test]
fn taking_her_side_is_told() {
    let w = sided();
    assert!(heard(&w, "Mistress Ælfswīð says: \"Good. Quick, too."));
    assert!(
        heard(
            &w,
            "Mistress Ælfswīð is with you now. Master Ordgar and Master Sigeric will have heard."
        ),
        "{:?}",
        texts(&w)
    );
}

#[test]
fn her_offer_comes_once() {
    let mut w = sided();
    let (_, up) = tower().stairs_at(3).expect("stairs");
    put_player(&mut w, TOP_STAIR);
    act(&mut w, "descend");
    put_player(&mut w, up);
    let out = w.apply(&Action::Ascend);
    assert!(!offered(&out.events));
}

#[test]
fn refusing_her_turns_her_alone() {
    let mut w = quarrel_given();
    arrive_on_top(&mut w);
    put_player(&mut w, AELFSWITH.step(Dir::W));
    act(&mut w, &format!("ask:E:refuse-{QUARREL}"));
    assert_eq!(side(&w, "aelfswith"), Some(Side::Hostile));
    assert!(heard(
        &w,
        "Mistress Ælfswīð says: \"Then you're weather, and I deal with weather.\""
    ));
    assert!(hostile(&w, "aelfswith") && !hostile(&w, "ordgar"));
    assert!(!(topics(&w, AELFSWITH).iter()).any(|t| t.ends_with(QUARREL)));
}

/// Her reward in the quarrel's data.
fn her_reward() -> &'static crate::content::Reward {
    let def = CONTENT.quest(CONTENT.quest_id(QUARREL).expect("the quarrel"));
    let taker = (def.quarrel.takers.iter())
        .find(|t| t.npc == "aelfswith")
        .expect("her taker");
    &taker.reward
}

/// Wizard `npc` killed by the player on their top floor `top`, as their blow would kill them
/// (`people/slain.rs`: the death and every hook a kill runs, without the fight).
fn killed_on_top(w: &mut World, npc: &str, top: &str) {
    w.travel(top, None).expect("their top");
    let id = wizard(w, npc);
    crate::world::people::slain::slain(w, id);
    let alive = (w.state.actors.values()).any(|a| a.rare().npc.as_deref() == Some(npc));
    assert!(!alive, "{npc} is dead");
}

/// Her side taken on the first arrival, the other two wizards killed on their top floors, and
/// the player back beside her.
fn two_dead() -> World {
    let mut w = sided();
    killed_on_top(&mut w, "ordgar", "drytorr_top");
    killed_on_top(&mut w, "sigeric", "steorratorr_top");
    let by = AELFSWITH.step(Dir::W);
    w.travel("wedertorr_top", Some(by)).expect("her top");
    put_player(&mut w, by);
    // The kills' experience spent, as a player would before talking.
    act(&mut w, "levelup:auto");
    w
}

/// [`two_dead`], and the quarrel handed in to her.
fn handed_in() -> World {
    let mut w = two_dead();
    act(&mut w, &format!("ask:E:quest-{QUARREL}"));
    w
}

#[test]
fn the_other_two_dead_her_hand_in_comes_first() {
    let w = two_dead();
    assert_eq!(topics(&w, AELFSWITH)[0], format!("quest-{QUARREL}"));
}

#[test]
fn handed_in_the_quarrel_is_done() {
    let w = handed_in();
    assert_eq!(stage(&w, QUARREL), Some(Stage::Done), "{:?}", texts(&w));
}

#[test]
fn handed_in_she_tells_of_her_pay() {
    let w = handed_in();
    assert!(heard(
        &w,
        "Mistress Ælfswīð says: \"Two down, and I'm still standing."
    ));
    assert!(heard(&w, "Ælfswīð shows you the shape of a spell"));
    assert!(heard(&w, "She sends you out onto the balcony in a squall"));
}

#[test]
fn she_teaches_the_skills_of_her_reward() {
    let before = two_dead();
    let after = handed_in();
    for taught in &her_reward().skills {
        let id = taught.skill;
        let had = |w: &World| w.state.player().skills.value(id);
        assert_eq!(had(&before), None, "untrained before");
        assert!(had(&after).is_some(), "taught");
    }
}

#[test]
fn she_pays_her_rewards_gold_and_items() {
    let before = two_dead();
    let after = handed_in();
    assert_eq!(
        carried(&after, "gold_coin"),
        carried(&before, "gold_coin") + her_reward().gold
    );
    assert_eq!(carried(&after, "wand_of_lightning_bolt"), 1);
}

#[test]
fn she_pays_her_rewards_experience() {
    let before = two_dead();
    let after = handed_in();
    assert_eq!(
        after.state.experience,
        before.state.experience + her_reward().xp
    );
}

#[test]
fn handed_in_her_parting_pends_in_her_words() {
    let w = handed_in();
    let parting = w.perception().parting().expect("the parting pends");
    assert_eq!(
        parting.who,
        crate::lang::Phrase::id("speaker:ascmearc.aelfswith").proper(true)
    );
    assert!(parting.text.starts_with("That's the end of it."));
}

#[test]
fn betraying_her_at_the_parting_turns_her() {
    let mut w = handed_in();
    act(&mut w, "levelup:auto parting:betray");
    assert!(hostile(&w, "aelfswith"));
}

#[test]
fn betraying_her_at_the_parting_is_answered_in_her_words() {
    let mut w = handed_in();
    act(&mut w, "levelup:auto parting:betray");
    assert!(
        heard(&w, "Mistress Ælfswīð says: \"I wondered when you'd try."),
        "{:#?}",
        texts(&w)
    );
}

#[test]
fn her_corpse_teaches_spellcraft_and_decipher_script() {
    let content = builtin();
    let creature = content.creature(content.creature_id("aelfswith").expect("Ælfswīð"));
    let gift = |skill: &str| {
        (creature.on_eat.as_ref())
            .and_then(|e| e.skills.get(skill).copied())
            .map(|g| g.gives)
    };
    let mut w = World::new(content.clone(), "wedertorr", None).expect("the down");
    assert_eq!(
        (trained(&w, "spellcraft"), trained(&w, "decipher_script")),
        (None, None)
    );
    let corpse = content.object_id("aelfswith_corpse").expect("her corpse");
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
    // The scenario's character reads no old hands: she learns them too.
    assert_eq!(trained(&w, "decipher_script"), gift("decipher_script"));
}

/// Her household lives only in her tower: in no other branch's population nor stray list, and
/// never a stray anywhere.
#[test]
fn her_household_never_leaves_the_tower() {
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

/// The dev action `quest_given:ID` gives a quest with no words, as its giver would: the quarrel
/// active and Wedertorr marked, with nobody asked.
#[test]
fn quest_given_gives_the_quarrel_and_marks_the_tower() {
    let mut w = World::new(CONTENT.clone(), "wedertorr", None).expect("the down");
    act(&mut w, &format!("quest_given:{QUARREL}"));
    assert_eq!(stage(&w, QUARREL), Some(Stage::Active));
    assert!(w.state.revealed.contains("wedertorr"));
    assert!(heard(&w, "The wizards' quarrel is given."));
    act(&mut w, "quest_given:no_such_quest");
    assert!(heard(&w, "There is no quest `no_such_quest`."));
}

/// The replay: on the down with the quarrel given (`quest_given`, as Ordgar would give it), put on
/// her highest trap floor's `<` and up it to her offer, then beside her and her offer taken. The
/// built-in content whole, so `cargo dev-cli replay --create --scenario wedertorr` runs the same
/// actions.
#[test]
fn siding_with_her_replays_exactly() {
    let content = builtin();
    let mut w = World::new(content.clone(), "wedertorr", None).expect("the down");
    let mut replay = Replay::new(&w);
    let (_, up) = tower().stairs_at(3).expect("stairs");
    let by = AELFSWITH.step(Dir::W);
    let actions = format!(
        "quest_done:taken_under_the_hill quest_done:rowan_for_the_wizard \
         quest_given:{QUARREL} travel:{BRANCH}:3 levelup:auto goto:{},{} ascend levelup:auto \
         goto:{},{} ask:E:side-{QUARREL}",
        up.x, up.y, by.x, by.y
    );
    for action in parse_actions(&actions).expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    assert_eq!(
        side(&w, "aelfswith"),
        Some(Side::Allied),
        "{:#?}",
        texts(&w)
    );
    if std::env::var_os("WEDERTORR_ACTIONS").is_some() {
        let words: Vec<String> = (replay.steps.iter())
            .map(|s| s.action.to_string())
            .collect();
        println!("ACTIONS {}", words.join(" "));
    }
    let verified = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(content.clone())
        .expect("the replay verifies");
    assert_eq!(verified.state_hash(), w.state_hash());
}
