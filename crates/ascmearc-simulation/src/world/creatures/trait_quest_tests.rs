//! Kill quests after a creature tag: the player's kills of any
//! type carrying it count, on every level summed; one bled to death of the player's wound
//! counts, one killed by a trap or another creature does not; an actor's `faction_override`
//! changes nothing; the objective names the tag's types; `what` renames the noun.

use crate::content::{ContentFiles, TrapId};
use crate::test_support::{first_of, run, scene, status as status_id, times_said};
use crate::world::combat::fight::Harm;
use crate::world::*;

const QUESTS: &str = r#"
[[quest]]
id = "cull"
name = "Kobold cull"
giver = "shopkeeper"
type = "kill"
target = "trait:kobold"
count = 150
offer = "Kobolds."
accept = "Good."
reminder = "Kobolds."
done = "Thanks."

[[quest]]
id = "arena_cull"
name = "Arena cull"
giver = "shopkeeper"
type = "kill"
target = "trait:kobold"
count = 3
level = "arena"
offer = "Kobolds in the arena."
accept = "Good."
reminder = "Kobolds."
done = "Thanks."
"#;

/// Two boggarts by name and a thief of another sort.
const BOGGARTS: &str = r##"
[[creature]]
id = "boggart"
name = "boggart"
glyph = "b"
fg = "#808080"
weight = 30000
traits = ["boggart"]

[[creature]]
id = "boggart_thief"
name = "boggart thief"
glyph = "b"
fg = "#808080"
weight = 30000
traits = ["boggart"]
"##;

/// The arena (kobolds, a kobold archer and shaman, giant rats), with both quests above active.
fn arena() -> World {
    arena_with(QUESTS)
}

fn arena_with(quests: &str) -> World {
    let content = scene("")
        .file("data/quests/tag_test.toml", quests)
        .file("data/traits/boggart.toml", "[[trait]]\nid = \"boggart\"\n")
        .file("data/creatures/boggarts.toml", BOGGARTS)
        .content();
    let mut w = World::new(content, "arena", None).expect("run");
    w.state.quests = crate::test_support::quests(
        r#"{"records": {"cull": {"stage": "active"}, "arena_cull": {"stage": "active"}}}"#,
    );
    w.state.quests.rebuild(&w.content);
    w
}

/// Kills actor `id` outright by `harm`.
fn kill(w: &mut World, id: ActorId, harm: Harm) {
    assert!(w.hurt(id, 10_000, harm, &mut Vec::new()), "it died");
}

/// Quest `id`'s progress, as the log has it.
fn status(w: &World, id: &str) -> String {
    let quests = crate::test_support::quest_log(w);
    let quest = quests.iter().find(|q| q.id == id).expect("logged");
    quest.status.clone()
}

#[test]
fn every_member_counts_and_levels_sum() {
    let mut w = arena();
    let player = w.player_id();
    for creature in ["kobold", "kobold_archer", "kobold_shaman"] {
        let id = first_of(&w, creature);
        kill(&mut w, id, Harm::Actor(player));
    }
    // A rat is no kobold.
    let rat = first_of(&w, "rat");
    kill(&mut w, rat, Harm::Actor(player));
    assert_eq!(status(&w, "cull"), "3 / 150 killed.");
    // Kills on another level add to them; the quest that names the arena leaves them out.
    let kobold = w.content().creature_id("kobold").expect("kobold");
    w.tally_kill(kobold, "hub");
    w.tally_kill(kobold, "hub");
    assert_eq!(status(&w, "cull"), "5 / 150 killed.");
    assert_eq!(status(&w, "arena_cull"), "Return to the shopkeeper.");
}

#[test]
fn the_objective_names_the_tag_and_its_types() {
    let boggarts = QUESTS.replace("trait:kobold", "trait:boggart");
    let renamed = boggarts.replace("count = 150\n", "count = 150\nwhat = \"pests\"\n");
    for (quests, id, objective) in [
        (
            &boggarts,
            "cull",
            "150 boggarts: boggarts and boggart thieves.",
        ),
        (&renamed, "cull", "150 pests: boggarts and boggart thieves."),
        (
            &boggarts,
            "arena_cull",
            "3 boggarts in the Arena: boggarts and boggart thieves.",
        ),
    ] {
        let log = crate::test_support::quest_log(&arena_with(quests));
        let quest = log.iter().find(|q| q.id == id).expect("logged");
        let whole = format!("The shopkeeper wants you to kill {objective}");
        assert_eq!(quest.objective, whole);
    }
}

#[test]
fn a_member_bled_to_death_counts_and_is_said() {
    let renamed = QUESTS.replace("count = 150\n", "count = 150\nwhat = \"scalies\"\n");
    for (quests, noun) in [(QUESTS, "kobolds"), (&renamed, "scalies")] {
        let mut w = arena_with(quests);
        let (player, kobold) = (w.player_id(), first_of(&w, "kobold"));
        w.state.actors.get_mut(&kobold).expect("kobold").hp = 1;
        let bleeding = status_id(&w, "bleeding");
        w.afflict(kobold, bleeding, 5, Some(player), &mut Vec::new());
        run(&mut w, "wait*2");
        assert!(!w.state.actors.contains_key(&kobold), "it bled to death");
        assert_eq!(status(&w, "cull"), "1 / 150 killed.");
        let line = format!("Quest updated: 1 / 150 {noun}.");
        assert_eq!(times_said(&w, &line), 1);
    }
}

#[test]
fn a_member_killed_by_a_trap_or_another_does_not_count() {
    let mut w = arena();
    let kobold = first_of(&w, "kobold");
    kill(&mut w, kobold, Harm::Trap(TrapId(0)));
    let (archer, rat) = (first_of(&w, "kobold_archer"), first_of(&w, "rat"));
    kill(&mut w, archer, Harm::Actor(rat));
    // A status no one dealt (a poison of its own, say).
    let (shaman, when) = (first_of(&w, "kobold_shaman"), w.state.time);
    kill(
        &mut w,
        shaman,
        Harm::Status {
            of: None,
            by: None,
            when,
        },
    );
    assert_eq!(status(&w, "cull"), "0 / 150 killed.");
    assert_eq!(w.quests().kills().count(), 0, "nothing tallied");
}

/// A unique of the sort counts by its death at any hand, but toward a quest that names a place
/// only as the others do: killed there, by the player.
#[test]
fn a_unique_member_counts_toward_a_place_only_when_killed_there() {
    let quests = QUESTS.replace("trait:kobold", "trait:undead");
    let mut w = arena_with(&quests);
    // Dead, no matter where or of what.
    w.state.quests.slay("demilich");
    assert_eq!(status(&w, "cull"), "1 / 150 killed.");
    assert_eq!(status(&w, "arena_cull"), "0 / 3 killed.");
    // Killed by the player in the arena.
    let (player, lich) = (w.player_id(), first_of(&w, "kobold"));
    let demilich = w.content().creature_id("demilich").expect("demilich");
    w.edit_actor(lich).expect("it").creature = demilich;
    kill(&mut w, lich, Harm::Actor(player));
    assert_eq!(status(&w, "cull"), "1 / 150 killed.");
    assert_eq!(status(&w, "arena_cull"), "1 / 3 killed.");
}

#[test]
fn a_faction_override_changes_no_tag() {
    let mut w = arena();
    let player = w.player_id();
    let factions = w.content().factions();
    let (merchants, kobolds) = (
        factions.id("merchants").expect("merchants"),
        factions.id("kobolds").expect("kobolds"),
    );
    // A kobold gone over to the merchants is a kobold still; a rat gone over to the kobolds
    // is no kobold.
    let (kobold, rat) = (first_of(&w, "kobold"), first_of(&w, "rat"));
    w.state
        .actors
        .get_mut(&kobold)
        .expect("kobold")
        .rare_mut()
        .faction_override = Some(merchants);
    w.state
        .actors
        .get_mut(&rat)
        .expect("rat")
        .rare_mut()
        .faction_override = Some(kobolds);
    kill(&mut w, kobold, Harm::Actor(player));
    kill(&mut w, rat, Harm::Actor(player));
    assert_eq!(status(&w, "cull"), "1 / 150 killed.");
}

#[test]
fn tag_targets_are_checked_at_load() {
    let load = |files: &ContentFiles| Content::load(files).map(|_| ()).map_err(|e| e.to_string());
    let first_quest = || {
        let first = QUESTS.split("\n[[quest]]").nth(1).expect("the first");
        format!("[[quest]]{first}")
    };
    let with_quest = |target: &str, count: u32| {
        let quest = first_quest()
            .replace("trait:kobold", target)
            .replace("count = 150", &format!("count = {count}"));
        load(&scene("").file("data/quests/tag_test.toml", &quest).files())
    };
    assert_eq!(with_quest("trait:goblin", 999), Ok(()));
    assert_eq!(with_quest("trait:marsh-thing", 5), Ok(()));
    let error = with_quest("trait:elf", 5).expect_err("refused");
    assert!(error.contains("trait `elf`: no creature has it"), "{error}");
    let error = with_quest("trait:Goblin", 5).expect_err("refused");
    assert!(
        error.contains("trait `Goblin`: no creature has it"),
        "{error}"
    );
    // A tag only another campaign's creatures carry: the hermit is the showcase's, so an
    // Ascmearc quest may not ask for it.
    let quest = first_quest().replace("trait:kobold", "trait:hermit");
    let error = load(
        &scene("")
            .edit(
                "creatures",
                "name = \"old hermit\"\ntraits = [\"sapient\", \"breathing\"]\n",
                "name = \"old hermit\"\ntraits = [\"sapient\", \"breathing\", \"hermit\"]\n",
            )
            .file("data/traits/hermit.toml", "[[trait]]\nid = \"hermit\"\n")
            .file("campaigns/ascmearc/data/quests/tag_test.toml", &quest)
            .files(),
    )
    .expect_err("refused");
    assert!(
        error.contains("trait `hermit`: only creatures of campaign `showcase` have it"),
        "{error}"
    );
}
