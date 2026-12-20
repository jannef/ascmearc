//! Summoning (`summon.rs`): a summoner that sees a hostile calls forth
//! creatures of its side around itself, within its dice, its mana, its cooldown, and its cap;
//! Silence stops it; what comes is a creature like any other.

use crate::test_support::{Scene, builtin, run, said, scene};
use crate::world::*;

const FACTIONS: &str = r##"
[[faction]]
id = "summon_cult"
name = "cultists"
hostile = ["player"]

[[faction]]
id = "summon_undead"
name = "undead"
hostile = ["player"]
"##;

const STATUS: &str = r##"
[[status]]
id = "hush"
name = "Silenced"
max = 1
eases = 600
blocks = ["cast"]
"##;

/// `{summon}` is the summoner's `[creature.summon]` body, `{mana}` its mana.
const CREATURES: &str = r##"
[[creature]]
id = "summon_bones"
name = "skeleton"
glyph = "s"
fg = "#e0e0d0"
weight = 20000
faction = "summon_undead"
traits = ["summon_dead"]
level = 3
xp = 25
speed = 100

[[creature]]
id = "summon_lord"
name = "skeleton lord"
glyph = "S"
fg = "#e0e0d0"
weight = 20000
faction = "summon_undead"
traits = ["summon_dead"]
level = 9
unique = true

[[creature]]
id = "summon_summoner"
name = "necromancer"
glyph = "N"
fg = "#7ab05a"
weight = 70000
faction = "summon_cult"
traits = ["summoner"]
sight = 20
base_hp = 1000
mana = {mana}
[creature.summon]
{summon}
"##;

/// A long lit hall: the player at the west end, the necromancer six cells east.
const HALL: &str = "##########\n#@.....N.#\n#........#\n#........#\n##########\n";

/// A lit hall of `map`, `N` the necromancer of `mana` with summon `summon`.
fn hall(summon: &str, mana: u16, map: &str) -> Scene {
    let creatures = CREATURES
        .replace("{summon}", summon)
        .replace("{mana}", &mana.to_string());
    (scene(map).legend('N', "creature = \"summon_summoner\""))
        .file("data/factions/summon.toml", FACTIONS)
        .file("data/status/zz-summon.toml", STATUS)
        .file(
            "data/traits/zz_summon_dead.toml",
            "[[trait]]\nid = \"summon_dead\"\n",
        )
        .file("data/creatures/summon.toml", &creatures)
        .without_hunger()
}

const RAISES: &str =
    "creatures = [\"summon_bones\"]\ncount = \"1d3\"\ncooldown = 30\nmana = 8\nverb = \"raises\"";

fn world_with(summon: &str, mana: u16, map: &str) -> World {
    hall(summon, mana, map).world()
}

fn necromancer() -> World {
    world_with(RAISES, 100, HALL)
}

fn summoner(w: &World) -> &Actor {
    first_of(w, "summon_summoner")
}

/// The first actor of creature type `kind`.
fn first_of<'w>(w: &'w World, kind: &str) -> &'w Actor {
    let id = w.content().creature_id(kind).expect("a type");
    (w.state.actors.values())
        .find(|a| a.creature == id)
        .expect("the summoner")
}

fn summoned(w: &World) -> Vec<&Actor> {
    summoned_by(w, summoner(w).id)
}

fn summoned_by(w: &World, by: ActorId) -> Vec<&Actor> {
    (w.state.actors.values())
        .filter(|a| a.rare().summoner == Some(by))
        .collect()
}

#[test]
fn a_summoner_calls_forth_its_kind_around_it_on_its_side() {
    let mut w = necromancer();
    let mana = summoner(&w).mana;
    run(&mut w, "wait");
    let came = summoned(&w);
    assert!((1..=3).contains(&came.len()), "{} came", came.len());
    let me = summoner(&w);
    let cult = w.content().factions().id("summon_cult");
    for a in &came {
        assert!(a.pos.chebyshev(me.pos) <= 2, "within its spread");
        assert_eq!(a.faction(w.content()), cult, "of the summoner's side");
        assert_eq!(w.content().creature(a.creature).id, "summon_bones");
    }
    assert_eq!(me.mana, mana - 8, "it paid");
    let status = w.content().status_id("summoning").expect("status");
    // 30 s of cooldown at 6 s a degree: five, a degree of which may have eased since.
    let left = me.effects.get(status).map_or(0, |e| e.severity);
    assert!((4..=5).contains(&left), "{left} degrees");
    let said = said(&w);
    let n = came.len();
    let what = if n == 1 {
        "a skeleton".to_string()
    } else {
        format!("{n} skeletons")
    };
    let line = format!("The necromancer raises {what}!");
    assert!(said.contains(&line), "{said:?}");
}

#[test]
fn the_cooldown_holds_it_back_until_it_eases() {
    let mut w = necromancer();
    run(&mut w, "wait");
    let first = summoned(&w).len();
    let start = w.time();
    // While the cooldown lasts, nothing more comes; once it is over, more do.
    let mut more_at = None;
    for _ in 0..200 {
        run(&mut w, "wait");
        if summoned(&w).len() > first {
            more_at = Some(w.time());
            break;
        }
    }
    let at = more_at.expect("it summoned again");
    assert!(
        at.since(start).as_seconds() >= 30 - 6,
        "not before its cooldown ran out"
    );
}

#[test]
fn without_the_mana_it_summons_nothing() {
    let mut w = world_with(RAISES, 7, HALL);
    run(&mut w, "wait*10");
    assert!(summoned(&w).is_empty());
}

#[test]
fn it_never_has_more_than_its_most_alive() {
    let summon = "creatures = [\"summon_bones\"]\ncount = \"3\"\ncooldown = 6\nmana = 1\nmost = 4";
    let mut w = world_with(summon, 100, HALL);
    run(&mut w, "wait");
    assert_eq!(summoned(&w).len(), 3);
    run(&mut w, "wait*40");
    assert_eq!(summoned(&w).len(), 4, "capped at `most`");
}

#[test]
fn silence_stops_it() {
    let mut w = necromancer();
    let id = summoner(&w).id;
    let hush = w.content().status_id("hush").expect("hush");
    let mut events = Vec::new();
    w.afflict(id, hush, 1, None, &mut events);
    run(&mut w, "wait*3");
    assert!(summoned(&w).is_empty());
}

#[test]
fn walls_and_crowding_leave_fewer_cells() {
    // Boxed in: the necromancer has one free cell beside it (west), the rest wall.
    let map = "##########\n#@.....N##\n#######.##\n##########\n";
    let summon = "creatures = [\"summon_bones\"]\ncount = \"3\"\ncooldown = 30\nmana = 8";
    let mut w = world_with(summon, 100, map);
    run(&mut w, "wait");
    let came = summoned(&w);
    let me = summoner(&w).pos;
    assert!(!came.is_empty());
    for a in &came {
        assert!(a.pos.chebyshev(me) <= 2);
        assert!(w.state.current().is_walkable(w.content(), a.pos));
    }
}

#[test]
fn a_pool_by_tag_leaves_out_uniques_and_the_summoner() {
    let summon = "tag = \"summon_dead\"\nlevels = [1, 20]\ncount = \"1\"\ncooldown = 30\nmana = 8";
    let w = world_with(summon, 100, HALL);
    let c = w.content();
    let me = c.creature_id("summon_summoner").expect("summoner");
    let pool = &c.creature(me).summon.as_ref().expect("a summon").pool;
    assert_eq!(pool, &vec![c.creature_id("summon_bones").expect("bones")]);
}

#[test]
fn a_summoner_with_an_empty_pool_is_refused() {
    let summon = "tag = \"summon_dead\"\nlevels = [50, 60]\ncount = \"1\"\ncooldown = 30\nmana = 8";
    let err = hall(summon, 10, HALL).refusal();
    assert!(err.contains("no creature fits"), "{err}");
    let summon = "creatures = [\"nobody\"]\ncount = \"1\"\ncooldown = 30\nmana = 8";
    let err = hall(summon, 10, HALL).refusal();
    assert!(err.contains("unknown creature `nobody`"), "{err}");
}

#[test]
fn the_summoned_and_who_called_them_survive_a_save() {
    let mut w = necromancer();
    run(&mut w, "wait");
    let bytes = crate::save::encode(&w);
    let loaded = crate::save::decode(&bytes, w.content().clone()).expect("loads");
    assert_eq!(summoned(&loaded).len(), summoned(&w).len());
    assert_eq!(loaded.state_hash(), w.state_hash());
}

#[test]
fn summoning_is_deterministic() {
    let mut a = necromancer();
    let mut b = necromancer();
    run(&mut a, "wait*20");
    run(&mut b, "wait*20");
    assert_eq!(a.state_hash(), b.state_hash());
}

/// The shipped summoners, in the showcase's summoning hall: the goblin wizard calls forth its
/// kind, and a kill of what it called pays experience.
/// The summoning hall with its goblin wizard having summoned once, put to it directly; the
/// wizard.
fn the_wizard_summoned() -> (World, ActorId) {
    let mut w = World::new(builtin(), "summoners", None).expect("the summoning hall");
    let wizard = first_of(&w, "goblin_wizard").id;
    w.creature_summons(wizard, &mut Vec::new());
    (w, wizard)
}

#[test]
fn the_goblin_wizard_calls_forth_goblins() {
    let (w, wizard) = the_wizard_summoned();
    let came = summoned_by(&w, wizard);
    let goblins = w.content().factions().id("goblins");
    assert!(!came.is_empty() && came.iter().all(|a| a.faction(w.content()) == goblins));
}

#[test]
fn a_summoned_goblin_the_player_kills_pays_its_experience() {
    let (mut w, wizard) = the_wizard_summoned();
    let victim = summoned_by(&w, wizard)[0].id;
    let (player, now, xp) = (w.state.player, w.state.time, w.state.experience);
    w.dies(victim, Some(player), None, now, &mut Vec::new());
    assert!(w.state.experience > xp);
}

/// Creatures that came (`summon.rs::counted_arg`) read as the strings did, their verb agreeing
/// with how many came, as does an animated thing's component breaking.
#[test]
fn creatures_that_came_are_said_counted_and_agree_their_verb() {
    use crate::content::CreatureId;
    use crate::lang::{Msg, Phrase};
    use crate::msg::creatures;
    use crate::test_support::english_of;
    use crate::world::combat::fight::creature;
    let content = builtin();
    let id = |name: &str| content.creature_id(name).expect(name);
    let (kobold, goblin, wormhost) = (id("kobold"), id("goblin"), id("wormhost"));
    let came = |seen: &[(CreatureId, u32)]| super::summon::counted_arg(&content, seen);
    let say = |msg: Msg| english_of(&content, &msg);
    let appear = |seen: &[(CreatureId, u32)]| {
        say(Msg::new(creatures::APPEAR).role("what", came(seen).expect("came")))
    };
    assert_eq!(appear(&[(kobold, 1)]), "A kobold appears!");
    assert_eq!(appear(&[(kobold, 2)]), "2 kobolds appear!");
    assert_eq!(
        appear(&[(kobold, 1), (goblin, 2)]),
        "A kobold and 2 goblins appear!"
    );
    assert_eq!(came(&[]), None, "none came");
    let crawl = Msg::new(creatures::CRAWL_OUT)
        .role("from", creature(content.creature(wormhost)))
        .role("what", came(&[(kobold, 3)]).expect("came"));
    assert_eq!(say(crawl), "3 kobolds crawl out of the wormhost!");
    let summons = Msg::new(creatures::SUMMONS)
        .role("who", creature(content.creature(kobold)))
        .role("verb", crate::msg::creatures::VERB_SUMMONS)
        .role("what", crate::world::turn::phrase::something());
    assert_eq!(say(summons), "The kobold summons something!");
    let broke = |n| {
        let what = Phrase::id("object:dagger").count(n);
        say(Msg::new(creatures::BREAKS_APART).role("what", what))
    };
    assert_eq!(broke(1), "The dagger breaks apart.");
    assert_eq!(broke(3), "The 3 daggers break apart.");
}
