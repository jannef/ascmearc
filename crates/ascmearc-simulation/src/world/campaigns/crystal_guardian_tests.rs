//! Ysella the Binder's quest, "The crystal guardian" (`campaigns/ascmearc/data/quests/
//! ysella.toml`, `world/people/lure.rs`): asked, she opens the crystal portal beside her into Meyn Bew;
//! the guardian waits in the crystal hollow on its fourth floor, follows the player up every stair
//! and out through the portal, and in Gimmwīc she binds it: at peace for good, its glowing status
//! on it, it walks to Kerensa's Stones and stays, and Jewelcraft's checks in the town go better.
//! Killed unbound, it forms again in the hollow. The load checks of a lure quest; a replay.

use crate::content::StairsDir;
use crate::test_support::{run as act, scene, spoken};
use crate::world::*;
use std::sync::LazyLock;

const QUEST: &str = "crystal_guardian";
/// Ysella the Binder, in the garden.
const YSELLA: Pos = Pos::new(67, 19);
/// The crystal portal beside her, hidden until the quest is given.
const PORTAL: Pos = Pos::new(68, 18);
/// The corner of Kerensa's Stones the guardian keeps once bound.
const POST: Pos = Pos::new(67, 4);
const BOTTOM: &str = "meynbew:4";

/// Built-in content with nobody hungering.
static CONTENT: LazyLock<Arc<Content>> = LazyLock::new(|| scene("").without_hunger().content());

fn town() -> World {
    World::new(CONTENT.clone(), "gimmwic", None).expect("a run in Gimmwīc")
}

/// What the player has been told, and what is still to be told this turn.
fn said(world: &World) -> Vec<String> {
    (world.messages().iter().map(|m| m.text.clone()))
        .chain(spoken(world, &world.action.news))
        .collect()
}

fn heard(world: &World, start: &str) -> bool {
    said(world).iter().any(|m| m.starts_with(start))
}

fn put_player(world: &mut World, at: Pos) {
    let id = world.state.player;
    world.state.actors.get_mut(&id).expect("player").pos = at;
    world.perceive(&mut Vec::new());
}

fn stage(world: &World) -> Option<Stage> {
    world.state.quests.record(QUEST).map(|r| r.stage)
}

/// Every crystal guardian in the run.
fn guardians(world: &World) -> Vec<&Actor> {
    let content = world.content();
    (world.state.actors.values())
        .filter(|a| content.creature(a.creature).id == "crystal_guardian")
        .collect()
}

fn guardian(world: &World) -> ActorId {
    let all = guardians(world);
    assert_eq!(all.len(), 1, "one guardian");
    all[0].id
}

/// The quest given beside Ysella: the portal is open.
fn given() -> World {
    let mut w = town();
    put_player(&mut w, Pos::new(66, 19));
    act(&mut w, &format!("ask:E:quest-{QUEST}"));
    w
}

/// The cell of level `level`'s staircase going `dir`.
fn stairs(world: &World, level: &str, dir: StairsDir) -> Pos {
    (world.state.levels[level].record.stairs.iter())
        .find(|s| s.dir == dir)
        .map(|s| s.pos)
        .expect("stairs")
}

/// Creature `id` stands beside the player, who stands on a staircase, and has seen them.
fn beside_player(world: &mut World, id: ActorId) {
    let here = world.state.current_level.clone();
    let at = world.player_pos();
    let cell = world
        .free_cell_within(&here, at, 1, |_| true)
        .expect("room beside the player");
    world.cross_to(id, &here, cell);
    let a = world.state.actors.get_mut(&id).expect("the guardian");
    a.mind.last_seen = Some(at);
    // It has looked and noticed the player (`notice.rs`).
    crate::test_support::noticed(world);
    world.perceive(&mut Vec::new());
}

#[test]
fn asking_opens_the_portal_beside_her() {
    let mut w = town();
    let floor = w.state.levels["gimmwic"].terrain[PORTAL];
    assert_eq!(
        w.content().terrain(floor).id,
        "floor",
        "hidden: plain floor"
    );
    assert!(w.state.levels["gimmwic"].stairs_at(PORTAL).is_none());
    put_player(&mut w, Pos::new(66, 19));
    assert_eq!(w.state.actors[&w.state.player].pos.chebyshev(YSELLA), 1);
    act(&mut w, &format!("ask:E:quest-{QUEST}"));
    assert_eq!(stage(&w), Some(Stage::Active));
    let level = &w.state.levels["gimmwic"];
    assert_eq!(
        w.content().terrain(level.terrain[PORTAL]).id,
        "crystal_portal"
    );
    let link = level.stairs_at(PORTAL).expect("a way in");
    assert_eq!(link.to.as_deref(), Some("meynbew:1"));
    assert!(heard(&w, "Ysella sings one long note."), "{:?}", said(&w));
    assert!(guardians(&w).is_empty(), "made only when its floor is");
    // Through the portal, and back out on it.
    put_player(&mut w, PORTAL);
    act(&mut w, "descend");
    assert_eq!(w.state.current_level, "meynbew:1");
    let up = stairs(&w, "meynbew:1", StairsDir::Up);
    assert_eq!(w.player_pos(), up);
    act(&mut w, "ascend");
    assert_eq!(w.state.current_level, "gimmwic");
    assert_eq!(w.player_pos(), PORTAL);
}

/// The quest given, and the player through the portal and on the bottom floor.
fn at_the_bottom() -> World {
    let mut w = given();
    put_player(&mut w, PORTAL);
    act(&mut w, "descend");
    w.travel(BOTTOM, None).expect("the bottom");
    w
}

#[test]
fn the_guardian_waits_beside_the_crystal_hollow() {
    let w = at_the_bottom();
    let g = guardian(&w);
    let hollow = (w.state.levels[BOTTOM].places.iter())
        .find(|(_, p)| p.name == "the crystal hollow")
        .map(|(&at, _)| at)
        .expect("the hollow");
    assert_eq!(w.state.actors[&g].level, BOTTOM);
    assert!(w.state.actors[&g].pos.chebyshev(hollow) <= 1, "on its bed");
}

/// On floor `from` of Meyn Bew (made, the guardian on the bottom), the player on its `<` with the
/// guardian beside them, aware of them, climbing.
fn climbed_with_it(from: u32) -> (World, ActorId) {
    let mut w = at_the_bottom();
    let g = guardian(&w);
    let level = format!("meynbew:{from}");
    if w.state.current_level != level {
        w.travel(&level, None).expect("the floor");
    }
    let up = stairs(&w, &level, StairsDir::Up);
    put_player(&mut w, up);
    beside_player(&mut w, g);
    // The levels each first arrival's XP gave are taken first.
    act(&mut w, "levelup:auto ascend");
    (w, g)
}

#[test]
fn beside_the_player_up_a_stair_it_comes_up_with_them() {
    let (w, g) = climbed_with_it(4);
    assert_eq!(w.state.current_level, "meynbew:3");
    let a = &w.state.actors[&g];
    assert_eq!(a.level, "meynbew:3");
    assert_eq!(a.pos.chebyshev(w.player_pos()), 1, "beside the player");
}

#[test]
fn beside_the_player_through_the_portal_it_comes_out_with_them() {
    let (w, g) = climbed_with_it(1);
    assert_eq!(w.state.current_level, "gimmwic");
    assert_eq!(w.state.actors[&g].level, "gimmwic");
}

#[test]
fn its_following_is_told() {
    let (w, _) = climbed_with_it(4);
    assert!(
        heard(&w, "The crystal guardian follows you"),
        "{:?}",
        said(&w)
    );
}

#[test]
fn brought_home_the_quest_is_done() {
    let (w, _) = climbed_with_it(1);
    assert_eq!(stage(&w), Some(Stage::Done));
}

#[test]
fn brought_home_it_is_bound() {
    let (w, g) = climbed_with_it(1);
    let bound = w
        .content()
        .status_id("bound")
        .expect("the binding's status");
    assert!(w.state.actors[&g].effects.has(bound));
}

#[test]
fn bound_it_is_at_peace_with_the_player() {
    let (w, g) = climbed_with_it(1);
    let content = w.content().clone();
    let a = &w.state.actors[&g];
    assert_ne!(
        stance_between(&w.state, &content, w.state.player(), a),
        Stance::Hostile
    );
}

#[test]
fn the_binding_is_told() {
    let (w, _) = climbed_with_it(1);
    for line in [
        "Ysella lifts her hands",
        "Ysella the Binder says: \"There. Bound",
        "Quest complete: The crystal guardian.",
    ] {
        assert!(heard(&w, line), "{line}: {:?}", said(&w));
    }
}

#[test]
fn bound_its_post_is_kerensas_stones() {
    let (w, g) = climbed_with_it(1);
    assert_eq!(w.state.actors[&g].mind.post, Some(POST));
}

/// It walks to its post and stays there (the passing of time is the subject; the reward's
/// level's picks made first: until they are, every other action is refused).
#[test]
fn bound_it_walks_to_its_post_and_stays() {
    let (mut w, g) = climbed_with_it(1);
    act(&mut w, "levelup:auto wait*150");
    assert_eq!(w.state.actors[&g].pos, POST);
    act(&mut w, "wait*50");
    assert_eq!(
        (w.state.actors[&g].level.as_str(), w.state.actors[&g].pos),
        ("gimmwic", POST)
    );
}

#[test]
fn left_behind_it_stays_and_nothing_is_bound() {
    let mut w = given();
    put_player(&mut w, PORTAL);
    act(&mut w, "descend");
    w.travel(BOTTOM, None).expect("the bottom");
    let g = guardian(&w);
    let up = stairs(&w, BOTTOM, StairsDir::Up);
    put_player(&mut w, up);
    // The levels each first arrival's XP gave are taken first.
    act(&mut w, "levelup:auto ascend");
    assert_eq!(w.state.actors[&g].level, BOTTOM, "not beside the player");
    // Brought up by the dev action and out through the portal.
    w.travel("meynbew:1", None).expect("the first floor");
    let up = stairs(&w, "meynbew:1", StairsDir::Up);
    put_player(&mut w, up);
    act(&mut w, &format!("levelup:auto lure:{QUEST} ascend"));
    assert_eq!(w.state.current_level, "gimmwic");
    assert_eq!(stage(&w), Some(Stage::Done));
    assert_eq!(guardians(&w).len(), 1, "the same one, never a second");
}

#[test]
fn killed_unbound_it_forms_again_in_the_hollow() {
    let mut w = given();
    put_player(&mut w, PORTAL);
    act(&mut w, "descend");
    w.travel(BOTTOM, None).expect("the bottom");
    let g = guardian(&w);
    let now = w.state.time;
    let player = w.state.player;
    w.dies(g, Some(player), None, now, &mut Vec::new());
    assert!(guardians(&w).is_empty());
    assert!(
        heard(&w, "The crystal guardian bursts into shards."),
        "{:?}",
        said(&w)
    );
    assert_eq!(stage(&w), Some(Stage::Active), "nothing fails");
    w.travel("meynbew:3", None).expect("up");
    assert!(guardians(&w).is_empty(), "not until the player comes back");
    w.travel(BOTTOM, None).expect("down again");
    let again = guardian(&w);
    assert_ne!(again, g);
    assert_eq!(w.state.actors[&again].level, BOTTOM);
    assert!(
        heard(&w, "Somewhere on this floor, crystal rings"),
        "{:?}",
        said(&w)
    );
}

fn skill(w: &World, id: &str) -> crate::skills::SkillId {
    w.content().skill_id(id).expect("the skill")
}

/// The gold ring's recipe: a ring made rather than cut or set.
fn ring(w: &World) -> &crate::content::RecipeDef {
    let content = w.content();
    content.recipe(content.recipes().id("gold_ring").expect("the ring"))
}

/// The quest given beside Ysella, the guardian lured onto the portal floor's `<` beside the
/// player, unbound.
fn lured() -> World {
    let mut w = given();
    put_player(&mut w, PORTAL);
    act(&mut w, "descend");
    let up = stairs(&w, "meynbew:1", StairsDir::Up);
    put_player(&mut w, up);
    act(&mut w, &format!("lure:{QUEST}"));
    w
}

/// [`lured`], then up through the portal: bound in the town, the reward's level's picks made.
fn bound() -> World {
    let mut w = lured();
    act(&mut w, "ascend levelup:auto");
    assert_eq!(stage(&w), Some(Stage::Done), "the premise");
    w
}

/// The binding's boon to Jewelcraft, its premise that the binding gives one.
fn boon(w: &World) -> i32 {
    let b = w.binding_boon(skill(w, "jewelcraft"));
    assert!(b > 0, "the premise: a boon");
    b
}

#[test]
fn before_the_binding_jewelcraft_has_no_boon() {
    let w = given();
    assert_eq!(w.binding_boon(skill(&w, "jewelcraft")), 0);
}

#[test]
fn lured_but_unbound_jewelcraft_has_no_boon() {
    let w = lured();
    assert_eq!(w.binding_boon(skill(&w, "jewelcraft")), 0);
}

#[test]
fn bound_in_the_town_the_boon_is_jewelcrafts_alone() {
    let w = bound();
    boon(&w);
    assert_eq!(w.binding_boon(skill(&w, "metalcraft")), 0);
}

#[test]
fn bound_a_rings_check_takes_the_boon() {
    let unbound = given();
    let w = bound();
    assert_eq!(
        w.craft_modifier(ring(&w)),
        unbound.craft_modifier(ring(&unbound)) + boon(&w)
    );
}

#[test]
fn bound_every_jewelcraft_check_takes_the_boon() {
    let dex = crate::stats::Stat::Dexterity;
    let unbound = given();
    let w = bound();
    assert_eq!(
        w.craft_check(dex, skill(&w, "jewelcraft")),
        unbound.craft_check(dex, skill(&unbound, "jewelcraft")) + boon(&w)
    );
}

#[test]
fn bound_enchantings_check_takes_no_boon() {
    let will = crate::stats::Stat::Willpower;
    let unbound = given();
    let w = bound();
    assert_eq!(
        w.craft_check(will, skill(&w, "enchanting")),
        unbound.craft_check(will, skill(&unbound, "enchanting"))
    );
}

#[test]
fn bound_but_away_from_the_town_jewelcraft_has_no_boon() {
    let mut w = bound();
    put_player(&mut w, PORTAL);
    act(&mut w, "descend");
    assert_eq!(w.state.current_level, "meynbew:1");
    assert_eq!(w.binding_boon(skill(&w, "jewelcraft")), 0);
}

/// [`bound`], and the guardian killed in the town.
fn bound_and_killed() -> World {
    let mut w = bound();
    let g = guardian(&w);
    let now = w.state.time;
    w.dies(g, None, None, now, &mut Vec::new());
    w
}

#[test]
fn bound_and_killed_jewelcraft_has_no_boon() {
    let w = bound_and_killed();
    assert_eq!(w.binding_boon(skill(&w, "jewelcraft")), 0);
}

#[test]
fn bound_and_killed_the_quest_stays_done() {
    let w = bound_and_killed();
    assert_eq!(stage(&w), Some(Stage::Done));
}

#[test]
fn bound_and_killed_it_does_not_shatter() {
    let w = bound_and_killed();
    assert!(
        !heard(&w, "The crystal guardian bursts"),
        "bound, no shatters line"
    );
}

#[test]
fn kerensa_and_ysella_speak_of_it_once_it_is_bound() {
    let content = CONTENT.clone();
    for npc in ["kerensa", "ysella"] {
        let d = (content.dialogues().iter())
            .find(|d| matches!(&d.speaker, crate::content::Speaker::Npc(n) if n == npc))
            .expect("a dialogue");
        assert!(d.after.iter().any(|a| a.quest == QUEST), "{npc}");
        for line in d.after.iter().flat_map(|a| &a.lines) {
            let line = line.written();
            assert!(line.chars().count() <= 72, "{npc}: {line}");
        }
    }
}

#[test]
fn a_lure_quest_is_checked_as_it_loads() {
    let quest = |extra: &str| {
        format!(
            "[[quest]]\nid = \"lure_test\"\nname = \"L\"\ngiver = \"ysella\"\ntype = \"lure\"\n\
             offer = \"o\"\nreminder = \"r\"\ndone = \"d\"\n{extra}"
        )
    };
    let binding = "[quest.binding]\nstatus = \"bound\"\nfaction = \"peaceful\"\npost = [67, 4]\n\
                   words = [\"w\"]\n";
    let good = format!(
        "target = \"crystal_guardian\"\nlevel = \"gimmwic\"\n\
         waits = {{ level = \"meynbew:4\", at = \"the crystal hollow\" }}\n{binding}"
    );
    let load = |text: &str| {
        scene("")
            .file("campaigns/ascmearc/data/quests/zz_test.toml", text)
            .load()
            .map(|_| ())
            .map_err(|e| e.to_string())
    };
    load(&quest(&good)).expect("a good one loads");
    for (bad, why) in [
        (
            good.replace("crystal_guardian", "earth_elemental"),
            "no unique",
        ),
        (good.replace("[67, 4]", "[0, 0]"), "no walkable cell"),
        (good.replace("\"bound\"", "\"bleeding\""), "eases away"),
        (
            good.replace("\"gimmwic\"", "\"meynbew:2\""),
            "no hand-made level",
        ),
        (
            good.replace(
                "level = \"meynbew:4\"",
                "creature = \"kobold\", level = \"meynbew:4\"",
            ),
            "has no `creature`",
        ),
        (good.replace(&binding.to_string(), ""), "needs `binding`"),
    ] {
        let err = load(&quest(&bad)).expect_err(why);
        assert!(err.contains(why), "{why}: {err}");
    }
}

#[test]
fn in_a_sheeps_body_it_is_still_the_guardian() {
    let mut w = at_the_bottom();
    let g = guardian(&w);
    crate::test_support::sheep(&mut w, g);
    w.lure_places(BOTTOM);
    assert!(guardians(&w).is_empty(), "no second one made");
    // Led home, it is bound.
    w.travel("gimmwic", None).expect("home");
    beside_player(&mut w, g);
    w.lure_home(&mut Vec::new());
    assert_eq!(stage(&w), Some(Stage::Done));
}
