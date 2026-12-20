//! What outlives a forgotten floor (`forgotten.rs`, #2667): a quest's objects wherever they lie
//! turn up at the campaign's lost and found, an escort catches up, a wanted unique counts as
//! slain; the rest goes with the floor.

use crate::chest::Chest;
use crate::content::CreatureSpawn;
use crate::object::Stack;
use crate::test_support::{CONTENT, run, said};
use crate::world::*;

const BRANCH: &str = "grundleas";

fn floor(depth: u32) -> String {
    format!("{BRANCH}:{depth}")
}

fn start(seed: u64) -> World {
    World::new(CONTENT.clone(), BRANCH, Some(seed)).expect("world")
}

/// The player arrives on floor `depth` directly, as if by a staircase: the floors left are
/// forgotten.
fn jump(world: &mut World, depth: u32) {
    world.travel(&floor(depth), None).expect("travel");
    world.forget_floors(&[Event::LevelChanged {
        from: String::new(),
        to: floor(depth),
    }]);
}

/// The Ascmearc's lost and found: the altar step in Cēaptūn's Mynster.
fn altar_step() -> Pos {
    let lost = (CONTENT.campaign("ascmearc"))
        .and_then(|c| c.lost_and_found.as_ref())
        .expect("the Ascmearc has a lost and found");
    assert_eq!(lost.level, "ceaptun");
    (CONTENT.level("ceaptun").expect("Cēaptūn").places.iter())
        .find(|(_, p)| p.name == lost.at)
        .map(|(&at, _)| at)
        .expect("the altar step")
}

fn letters(stacks: &[Stack]) -> u32 {
    let letter = CONTENT.object_id("sealed_letter").expect("the letter");
    (stacks.iter())
        .filter(|s| s.object == letter)
        .map(|s| s.count)
        .sum()
}

/// A creature of type `name` made on the current level at the walkable cell farthest from the
/// player, speaking as `npc` if given.
fn far_away(w: &mut World, name: &str, npc: Option<&str>) -> ActorId {
    let me = w.player_pos();
    let here = w.state.current_level.clone();
    let pos = (w.state.current().terrain.iter())
        .filter(|(p, t)| CONTENT.terrain(**t).walkable && w.state.actor_at(&here, *p).is_none())
        .map(|(p, _)| p)
        .max_by_key(|p| p.chebyshev(me))
        .expect("a far cell");
    let spawn = CreatureSpawn {
        creature: CONTENT.creature_id(name).expect("a creature type"),
        faction: None,
        alignment: None,
        npc: npc.map(str::to_string),
        pos,
        route: Vec::new(),
        carry: Vec::new(),
        equipment: Default::default(),
        rolls_gear: false,
        asleep: false,
        status: Vec::new(),
    };
    super::travel::make_creature(&mut w.state, &CONTENT, &here, &spawn)
}

#[test]
fn a_dropped_letter_waits_for_the_temple_and_turns_up_on_the_altar_step() {
    // The issue's reproduction: the letter dropped on a floor of Grundlēas, the floor left.
    let mut w = start(1);
    run(&mut w, "wish:sealed_letter quest_given:gnome_letter drop:b");
    assert_eq!(letters(w.state.current().objects_at(w.player_pos())), 1);
    jump(&mut w, 2);
    assert!(
        !w.state.levels.contains_key(&floor(1)),
        "the floor is forgotten"
    );
    assert!(
        said(&w)
            .iter()
            .any(|m| m.contains("will turn up again, somewhere holy")),
        "{:?}",
        said(&w)
    );
    // Cēaptūn is not made yet: the letter waits.
    assert!(!w.state.levels.contains_key("ceaptun"));
    assert_eq!(letters(&w.state.lost), 1);
    // Made, the letter lies on the altar step.
    w.travel("ceaptun", None).expect("Cēaptūn");
    assert!(w.state.lost.is_empty());
    assert_eq!(
        letters(w.state.levels["ceaptun"].objects_at(altar_step())),
        1
    );
    w.state.check().expect("consistent");
}

#[test]
fn what_a_thief_carries_or_wears_a_chest_and_a_statue_hold_all_come_off() {
    let mut w = start(2);
    let content = w.content.clone();
    w.travel("ceaptun", None).expect("Cēaptūn, made first");
    jump(&mut w, 1);
    let letter = CONTENT.object_id("sealed_letter").expect("the letter");
    let dagger = CONTENT.object_id("dagger").expect("a dagger");
    // A thief carrying a letter (its pack holds what it wears too).
    let thief = far_away(&mut w, "kobold", None);
    let a = w.state.actors.get_mut(&thief).expect("the thief");
    a.edit(&content)
        .inventory
        .push(Stack::one(dagger), &content);
    a.edit(&content)
        .inventory
        .push(Stack::one(letter), &content);
    // One in a shut chest, one in a statue, one on the ground, each beside something ordinary.
    let level = w.state.levels.get_mut(&floor(1)).expect("the floor");
    let (c, s, g) = (Pos::new(1, 1), Pos::new(2, 1), Pos::new(3, 1));
    level.chests.insert(
        c,
        Chest {
            level: 1,
            holds: vec![Stack::one(dagger), Stack::one(letter)],
        },
    );
    level.statues.insert(
        s,
        Statue {
            of: CONTENT.creature_id("kobold").expect("kobold"),
            holds: vec![Stack::one(letter), Stack::one(dagger)],
            name: None,
        },
    );
    level.set_pile(g, vec![Stack::one(dagger), Stack::one(letter)]);
    let before = w.state.levels["ceaptun"].objects_at(altar_step()).to_vec();
    jump(&mut w, 2);
    let pile = w.state.levels["ceaptun"].objects_at(altar_step());
    assert_eq!(letters(pile) - letters(&before), 4, "{pile:?}");
    assert!(
        !pile.iter().any(|s| s.object == dagger),
        "nothing else is saved"
    );
    assert!(!w.state.actors.contains_key(&thief), "the thief is gone");
    w.state.check().expect("consistent");
}

#[test]
fn a_campaign_without_a_lost_and_found_drops_them_at_the_players_feet() {
    let mut files = crate::content::ContentFiles::builtin();
    // The Ascmearc's own, without `lost_and_found`.
    let text = "id = \"ascmearc\"\nname = \"The Ascmearc\"\nstart = \"ascmearc\"\n";
    files.insert("campaigns/ascmearc/campaign.toml", text);
    let content = std::sync::Arc::new(Content::load(&files).expect("content"));
    let mut w = World::new(content, BRANCH, Some(3)).expect("world");
    run(&mut w, "wish:sealed_letter drop:b");
    jump(&mut w, 2);
    assert_eq!(letters(w.state.current().objects_at(w.player_pos())), 1);
    assert!(said(&w).iter().any(|m| m.contains("at your feet")));
}

#[test]
fn an_escort_left_on_a_forgotten_floor_catches_up() {
    let mut w = start(4);
    run(&mut w, "quest_given:taken_under_the_hill");
    let quest = CONTENT
        .quest_id("taken_under_the_hill")
        .expect("the escort quest");
    assert!(w.state.quests.is_active(CONTENT.quest(quest)));
    // Joined, then told to hold far from the stairs.
    let girl = far_away(&mut w, "cottar", Some("aelfrun"));
    let at = w.state.actors[&girl].pos;
    let player = w.state.player;
    w.state.actors.set_ally(
        &w.content,
        girl,
        Some(Ally {
            master: player,
            source: AllySource::Escort {
                quest: "taken_under_the_hill".into(),
                faction: None,
            },
            order: Order::Stay { at },
            retinue: false,
            until: None,
            rooted: false,
        }),
    );
    jump(&mut w, 2);
    let a = &w.state.actors[&girl];
    assert_eq!(a.level, floor(2), "she crossed");
    assert!(a.pos.chebyshev(w.player_pos()) <= 2, "beside the player");
    assert_eq!(a.rare().ally.as_ref().map(|x| x.order), Some(Order::Follow));
    assert!(
        w.state.quests.is_active(CONTENT.quest(quest)),
        "the quest goes on"
    );
    assert!(said(&w).iter().any(|m| m.contains("catches up with you")));
    assert!(!said(&w).iter().any(|m| m.contains("will not see")));
    w.state.check().expect("consistent");
}

#[test]
fn a_wanted_unique_on_a_forgotten_floor_counts_as_slain() {
    let mut w = start(5);
    let sallow = far_away(&mut w, "sallow", None);
    assert!(super::forgotten::wanted(
        w.view(),
        w.state.actors[&sallow].creature
    ));
    jump(&mut w, 2);
    assert!(!w.state.actors.contains_key(&sallow));
    assert!(
        w.state.quests.slain().any(|s| s == "sallow"),
        "counted slain"
    );
    assert!(
        w.state.progress.uniques.contains("sallow"),
        "and never made again"
    );
}

/// A run reads its own campaign's content and the shared, never another campaign's (#3636): a
/// unique only the showcase's kill quest names is not wanted in a run of the Ascmearc, so it may
/// come again.
#[test]
fn another_campaigns_kill_quest_wants_no_unique() {
    let mut files = crate::content::ContentFiles::builtin();
    files.insert(
        "campaigns/showcase/data/quests/far.toml",
        "[[quest]]\nid = \"far\"\nname = \"Far\"\ngiver = \"gardener\"\ntype = \"kill\"\n\
         target = \"demilich\"\noffer = \"O.\"\naccept = \"A.\"\nreminder = \"R.\"\ndone = \"D.\"\n",
    );
    let content = std::sync::Arc::new(crate::content::Content::load(&files).expect("loads"));
    let mut w = World::new(content, BRANCH, Some(5)).expect("world");
    far_away(&mut w, "demilich", None);
    jump(&mut w, 2);
    assert!(!w.state.quests.slain().any(|s| s == "demilich"));
    assert!(!w.state.progress.uniques.contains("demilich"));
}
