//! Status effects as buffs, hexes, and cooldowns (#227): their combat
//! fields join attacks and Defence, `cost` slows every action, `blocks` refuses actions and greys
//! out abilities, `follows` begins a status as another ends, and all of it saves and replays.

use crate::ability::{Ability, OwnAbility, Unavailable};
use crate::action::parse_actions;
use crate::burden::Burden;
use crate::combat::{Category, Defence, Profile};
use crate::content::{ContentFiles, StatusId};
use crate::equipment;
use crate::replay::Replay;
use crate::stats::Stat;
use crate::status::Effect;
use crate::test_support::{run, said as messages};
use crate::world::*;

/// Statuses for the tests, after the built-in ones: a buff, a hex, a slow, two that block, and
/// one that wears off or is cured, followed by a cooldown.
const STATUSES: &str = r#"
[[status]]
id = "heartened"
name = "Heartened"
max = 1
eases = 300
combat = { to_hit = 1, damage = 2, dodge = 1, parry = 3, deflection = 4 }

[[status]]
id = "hexed"
name = "Hexed"
seen = "hexed"
max = 1
eases = 60
combat = { to_hit = -2 }

[[status]]
id = "slowed"
name = "Slowed"
max = 1
eases = 60
cost = 150

[[status]]
id = "queasy"
name = "Queasy"
max = 1
eases = 60
blocks = ["drink"]

[[status]]
id = "fumbling"
name = "Fumbling"
max = 1
eases = 60
blocks = ["melee", "read"]

[[status]]
id = "restless"
name = "Restless"
max = 1
eases = 60
blocks = ["hold_back"]

[[status]]
id = "warded"
name = "Warded"
max = 1
eases = 120
cured_by = ["bandage"]
follows = "winded"
"#;

/// A room to oneself.
const ALONE: &str = "#######\n#@....#\n#.....#\n#######\n";
/// A giant rat next to the player.
const NEXT_TO_RAT: &str = "#######\n#@r...#\n#.....#\n#######\n";

/// The built-in content with the test statuses, a level "buffs" on `map` (fully lit), and a
/// scenario "buffs" that starts there.
fn files(map: &str) -> ContentFiles {
    let mut files = ContentFiles::builtin();
    let statuses = format!("{}{STATUSES}", built_in_statuses(&files));
    files.replace_table("status", &statuses);
    files.insert(
        "levels/buffs.toml",
        &format!(
            "name = \"Buffs\"\nambient = [255, 255, 255, 0]\nmap = '''\n{map}'''\n[legend]\n\
             \"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
             \"r\" = {{ terrain = \"floor\", creature = \"rat\" }}\n"
        ),
    );
    files.insert(
        "scenarios/buffs.toml",
        "name = \"Buffs\"\nstart_level = \"buffs\"\n",
    );
    files
}

/// The text of `data/status/` in `files`.
fn built_in_statuses(files: &ContentFiles) -> String {
    let text = files.table_text("status");
    text.to_string()
}

fn world(map: &str) -> World {
    let content = Content::load(&files(map)).expect("test content is valid");
    World::new(Arc::new(content), "buffs", None).expect("world")
}

fn status(w: &World, id: &str) -> StatusId {
    w.content().status_id(id).expect(id)
}

fn effect(w: &World, actor: ActorId, id: &str) -> Option<Effect> {
    let status = status(w, id);
    (w.state.actors.get(&actor)).and_then(|a| a.effects.get(status).copied())
}

fn afflict(w: &mut World, actor: ActorId, id: &str, by: Option<ActorId>) -> Vec<Event> {
    let status = status(w, id);
    let mut events = Vec::new();
    w.afflict(actor, status, 1, by, &mut events);
    events
}

fn last_message(w: &World) -> String {
    messages(w).last().cloned().unwrap_or_default()
}

/// The giant rat's id.
fn rat(w: &World) -> ActorId {
    let rat = w.content().creature_id("rat").expect("rat");
    (w.state.actors.values())
        .find(|a| a.creature == rat)
        .map(|a| a.id)
        .expect("a rat")
}

/// The player beside the rat: its melee and defence before and after it is Heartened.
fn heartened() -> (World, (Profile, Defence), (Profile, Defence)) {
    let mut w = world(NEXT_TO_RAT);
    let content = w.content().clone();
    let player = w.player_id();
    let me = |w: &World| w.state.actors[&player].clone();
    let before = (
        me(&w).melee(&content),
        me(&w).defence(&content, Burden::Unburdened, None),
    );
    afflict(&mut w, player, "heartened", Some(player));
    let after = (
        me(&w).melee(&content),
        me(&w).defence(&content, Burden::Unburdened, None),
    );
    (w, before, after)
}

#[test]
fn heartened_adds_to_hit_and_damage_as_a_stance_does() {
    let (_, (melee, _), (buffed, _)) = heartened();
    assert_eq!(
        (buffed.to_hit, buffed.bonus),
        (melee.to_hit + 1, melee.bonus + 2)
    );
}

#[test]
fn heartened_adds_to_dodge() {
    let (_, (_, defence), (_, guarded)) = heartened();
    assert_eq!(
        guarded.bonus(Category::Dodge),
        defence.bonus(Category::Dodge) + 1
    );
}

#[test]
fn a_status_with_deflection_raises_deflection() {
    let (_, (_, defence), (_, guarded)) = heartened();
    assert_eq!(
        guarded.bonus(Category::Deflection),
        defence.bonus(Category::Deflection) + 4
    );
}

#[test]
fn of_parry_the_highest_counts() {
    let (_, (_, defence), (_, guarded)) = heartened();
    assert_eq!(
        guarded.bonus(Category::Parry),
        defence.bonus(Category::Parry).max(3)
    );
}

/// On top of the stance: both count.
#[test]
fn a_buff_counts_on_top_of_the_stance() {
    let (mut w, _, (_, guarded)) = heartened();
    let content = w.content().clone();
    run(&mut w, "stance:aggressive");
    let stanced = w.state.player().defence(&content, Burden::Unburdened, None);
    let aggressive = content.stance_def(crate::content::CombatStance::Aggressive);
    assert_eq!(
        stanced.bonus(Category::Dodge),
        guarded.bonus(Category::Dodge) + aggressive.dodge
    );
}

/// A hex is a status on a creature: its bite misses more.
#[test]
fn a_hex_on_a_creature_lowers_its_bite_to_hit() {
    let mut w = world(NEXT_TO_RAT);
    let content = w.content().clone();
    let (player, rat) = (w.player_id(), rat(&w));
    let bite = w.state.actors[&rat].melee(&content);
    afflict(&mut w, rat, "hexed", Some(player));
    assert_eq!(w.state.actors[&rat].melee(&content).to_hit, bite.to_hit - 2);
}

/// It shows by its `seen` word, as any status does.
#[test]
fn a_hex_shows_in_look_mode() {
    let mut w = world(NEXT_TO_RAT);
    let (player, rat) = (w.player_id(), rat(&w));
    afflict(&mut w, rat, "hexed", Some(player));
    run(&mut w, "wait");
    let hexed = status(&w, "hexed");
    assert!(w.perception().effects_of(rat).any(|s| s == hexed));
}

/// Worn off, nothing is left of it.
#[test]
fn a_buff_worn_off_leaves_nothing() {
    let mut calm = world(ALONE);
    let content = calm.content().clone();
    let alone = calm.player_id();
    let plain = calm.state.actors[&alone].melee(&content);
    afflict(&mut calm, alone, "heartened", None);
    run(&mut calm, "wait*51");
    assert_eq!(effect(&calm, alone, "heartened"), None);
    assert_eq!(calm.state.actors[&alone].melee(&content), plain);
}

#[test]
fn a_slowing_status_makes_every_action_dearer_while_it_lasts() {
    let mut w = world(ALONE);
    let player = w.player_id();
    let wait = w.price_of(player, ActionKind::Wait);
    let content = w.content().clone();
    let floor = content.terrain(content.terrain_id("floor").expect("floor"));
    let step = w.step_price(player, floor, false);
    afflict(&mut w, player, "slowed", None);
    assert_eq!(w.price_of(player, ActionKind::Wait), wait * 3 / 2);
    assert_eq!(w.step_price(player, floor, false), step * 3 / 2);
    // A turn takes half again as long: 9 seconds instead of 6.
    let before = w.state.time;
    run(&mut w, "wait");
    assert_eq!(w.state.time.since(before), Duration::seconds(9));
    // Worn off after a minute: back to normal.
    run(&mut w, "wait*7");
    assert_eq!(effect(&w, player, "slowed"), None);
    assert_eq!(w.price_of(player, ActionKind::Wait), wait);
    // Creatures too.
    let mut w = world(NEXT_TO_RAT);
    let rat = rat(&w);
    let wait = w.price_of(rat, ActionKind::Wait);
    afflict(&mut w, rat, "slowed", None);
    assert_eq!(w.price_of(rat, ActionKind::Wait), wait * 3 / 2);
}

#[test]
fn blocked_actions_are_refused_and_abilities_that_cost_them_greyed_out() {
    let mut w = world(NEXT_TO_RAT);
    let rat = rat(&w);
    run(&mut w, "afflict:fumbling");
    // Moving into the hostile rat is an attack: refused, no time, nothing done.
    let rat_hp = w.state.actors[&rat].hp;
    let (turn, time) = (w.state.turn, w.state.time);
    let out = w.apply(&Action::Move(Dir::E));
    assert!(!out.took_turn);
    assert_eq!(last_message(&w), "You cannot fight while fumbling.");
    assert_eq!(
        (w.state.turn, w.state.time, w.state.actors[&rat].hp),
        (turn, time, rat_hp)
    );
    let out = run(&mut w, "read:a").remove(0);
    assert!(!out.took_turn);
    assert_eq!(last_message(&w), "You cannot read while fumbling.");
    // Anything else goes on: a step.
    assert!(w.apply(&Action::Move(Dir::S)).took_turn);
    assert_eq!(w.state.player().pos, Pos::new(1, 2));
    // With a shield to bash with, the shield bash is greyed out while it lasts, and refused.
    let mut w = world(ALONE);
    let player = w.player_id();
    let content = w.content().clone();
    let buckler = content.object_id("buckler").expect("a buckler");
    let me = w.state.actors.get_mut(&player).expect("the player");
    me.edit(&content)
        .inventory
        .push(crate::object::Stack::new(buckler, 1), &content);
    let item = me.inventory.len() - 1;
    let slot = equipment::free_slot(&content, me.equipment(), buckler).expect("a hand");
    me.edit(&content).inventory.put_on(
        &equipment::slots_taken(&content, buckler, slot),
        item,
        &content,
    );
    run(&mut w, "afflict:fumbling");
    let fumbling = status(&w, "fumbling");
    let bash = |w: &World| {
        (w.perception().abilities().into_iter())
            .find(|a| a.ability == Ability::ShieldBash)
            .expect("everyone can bash")
    };
    assert_eq!(
        bash(&w),
        OwnAbility {
            ability: Ability::ShieldBash,
            source: crate::ability::Source::WeaponSkill,
            unavailable: Some(Unavailable::While(fumbling)),
        }
    );
    let why = Unavailable::While(fumbling);
    assert_eq!(
        crate::test_support::english_of(&content, &why.reason(&content)),
        "you are fumbling"
    );
    assert_eq!(why.id(&content), "while:fumbling");
    assert!(!w.apply(&Action::Bash(Dir::E)).took_turn);
    assert_eq!(last_message(&w), "You cannot fight while fumbling.");
    // Worn off, the bash is back.
    run(&mut w, "wait*10");
    assert_eq!(effect(&w, player, "fumbling"), None);
    // With nobody beside to bash (#1327).
    let none = Unavailable::NoTarget(crate::beside::Target::Foe);
    assert_eq!(bash(&w).unavailable, Some(none));
}

#[test]
fn a_potion_is_a_drink() {
    let mut w = world(ALONE);
    run(&mut w, "wish:potion_of_healing afflict:queasy");
    let (turn, time) = (w.state.turn, w.state.time);
    let out = run(&mut w, "eat:a").remove(0);
    assert!(!out.took_turn);
    assert_eq!(last_message(&w), "You cannot drink while queasy.");
    assert_eq!((w.state.turn, w.state.time), (turn, time));
}

#[test]
fn a_meal_is_still_eating() {
    let mut w = world(ALONE);
    run(&mut w, "wish:bread afflict:queasy");
    let out = run(&mut w, "eat:a").remove(0);
    assert!(out.took_turn);
    assert!(!messages(&w).iter().any(|m| m.starts_with("You cannot")));
}

#[test]
fn the_built_in_rage_raises_and_lowers_scores_blocks_reading_and_is_followed_by_exhaustion() {
    let mut w = world(ALONE);
    let content = w.content().clone();
    let player = w.player_id();
    let scores = |w: &World| w.state.actors[&player].effective_stats();
    let calm = scores(&w);
    let lasting = w.state.player().lasting_max_hp(&content);
    // Raging comes of the Rage resource, not of `afflict`.
    run(&mut w, "afflict:raging");
    assert_eq!(
        last_message(&w),
        "`raging` comes of a resource: try `resource:rage`."
    );
    run(&mut w, "resource:rage");
    assert!(messages(&w).contains(&"You fly into a rage!".to_string()));
    let raging = scores(&w);
    for (stat, by) in [
        (Stat::Strength, 2),
        (Stat::Toughness, 2),
        (Stat::Intelligence, -2),
    ] {
        assert_eq!(
            i32::from(raging.score(stat)),
            i32::from(calm.score(stat)) + by
        );
    }
    // Tougher, it can take more hit points, healed up to them in time.
    let max = w.state.player().max_hp();
    assert!(max > lasting);
    w.state.actors.get_mut(&player).expect("player").hp = max;
    run(&mut w, "read:a");
    assert_eq!(last_message(&w), "You cannot read while raging.");
    // Its twelve points of rage gone, a point a base turn, the rage ends, and exhaustion
    // follows at that moment.
    run(&mut w, "wait*11");
    assert!(effect(&w, player, "raging").is_some());
    run(&mut w, "wait");
    assert_eq!(effect(&w, player, "raging"), None);
    let exhausted = effect(&w, player, "exhausted").expect("exhausted");
    assert_eq!((exhausted.severity, exhausted.wear), (1, 0));
    let said = messages(&w);
    let at = (said.iter().position(|m| m == "Your rage subsides.")).expect("the end is said");
    assert_eq!(said[at + 1], "You are exhausted.");
    assert_eq!(
        i32::from(scores(&w).score(Stat::Strength)),
        i32::from(calm.score(Stat::Strength)) - 1
    );
    // The hit points the rage gave go with it.
    assert_eq!(w.state.player().hp, lasting);
    // Reading again, and two and a half minutes later the exhaustion passes too.
    run(&mut w, "read:a");
    assert_ne!(last_message(&w), "You cannot read while raging.");
    run(&mut w, "wait*23");
    assert!(effect(&w, player, "exhausted").is_some(), "not yet");
    run(&mut w, "wait*2");
    assert_eq!(effect(&w, player, "exhausted"), None);
    assert_eq!(scores(&w), calm);
}

/// `action` by a restless player (a status that blocks `hold_back`): refused, taking no time.
fn refused_holding_back(action: &str) {
    let mut w = world(ALONE);
    run(&mut w, "afflict:restless");
    let time = w.state.time;
    let out = run(&mut w, action).remove(0);
    assert!(!out.took_turn);
    assert_eq!(w.state.time, time);
    assert_eq!(last_message(&w), "You cannot hold back while restless.");
}

#[test]
fn a_status_blocking_hold_back_refuses_shield_wall() {
    refused_holding_back("use:shield_wall");
}

#[test]
fn a_status_blocking_hold_back_refuses_vigour() {
    refused_holding_back("use:vigour");
}

#[test]
fn raging_still_war_cries() {
    let mut w = world(ALONE);
    w.player_takes("war_cry", None);
    run(&mut w, "resource:rage");
    let out = run(&mut w, "use:war_cry").remove(0);
    assert!(out.took_turn, "{}", last_message(&w));
}

#[test]
fn whoever_caused_a_status_causes_what_follows_it_and_a_cure_ends_it_too() {
    let mut w = world(ALONE);
    let player = w.player_id();
    afflict(&mut w, player, "warded", Some(player));
    run(&mut w, "wait*19");
    assert!(effect(&w, player, "winded").is_none(), "not yet");
    run(&mut w, "wait");
    assert_eq!(effect(&w, player, "warded"), None);
    let winded = effect(&w, player, "winded").expect("winded");
    assert_eq!((winded.by, winded.wear), (Some(player), 0));
    assert_eq!(last_message(&w), "You are winded.");
    // Cured, a status is followed all the same: its end, then what follows.
    let mut w = world(ALONE);
    afflict(&mut w, player, "warded", None);
    let mut events = Vec::new();
    assert!(w.cure(player, "bandage", &mut events));
    let (warded, winded) = (status(&w, "warded"), status(&w, "winded"));
    assert_eq!(
        events,
        [
            Event::Status {
                actor: player,
                status: warded,
                began: false
            },
            Event::Status {
                actor: player,
                status: winded,
                began: true
            },
        ]
    );
    assert!(effect(&w, player, "winded").is_some());
}

#[test]
fn buffs_save_and_replay_exactly() {
    let content = Arc::new(Content::load(&files(ALONE)).expect("content"));
    let mut w = World::new(content.clone(), "buffs", None).expect("world");
    let mut replay = Replay::new(&w);
    for action in
        parse_actions("afflict:warded afflict:slowed wait*3 read:a afflict:fumbling move:E wait*30")
            .expect("actions")
    {
        w.apply(&action);
        replay.push(&action, &w);
    }
    assert!(effect(&w, w.player_id(), "winded").is_some());
    let verified = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(content)
        .expect("the replay verifies");
    assert_eq!(verified.state_hash(), w.state_hash());
    let bytes = crate::save::encode(&w);
    let loaded = crate::save::decode(&bytes, w.content().clone()).expect("loads");
    assert_eq!(loaded.state(), w.state());
}

#[test]
fn nothing_may_follow_into_or_out_of_the_status_diseases_show_as() {
    let mut files = files(ALONE);
    let statuses = built_in_statuses(&files);
    let into = format!(
        "{statuses}[[status]]\nid = \"feverish\"\nname = \"Feverish\"\nmax = 1\neases = 60\n\
         follows = \"diseased\"\n"
    );
    let out = statuses.replace(
        "id = \"diseased\"\nname = \"Diseased\"\n",
        "id = \"diseased\"\nname = \"Diseased\"\nfollows = \"winded\"\ncured_by = [\"x\"]\n",
    );
    assert_ne!(
        out, statuses,
        "the built-in Diseased is where the test expects it"
    );
    for (text, why) in [
        (into, "status `feverish`: follows `diseased`"),
        (out, "`cured_by`, or `follows`"),
    ] {
        files.replace_table("status", &text);
        let e = Content::load(&files).unwrap_err();
        assert!(e.message.contains(why), "{why}: {}", e.message);
    }
}
