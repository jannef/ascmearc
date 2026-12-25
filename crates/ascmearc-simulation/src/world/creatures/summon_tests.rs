//! Summoning (`summon.rs`): a summoner that sees a hostile calls forth
//! creatures of its side around itself, within its dice, its mana, its cooldown, and its cap;
//! Silence stops it; what comes is a creature like any other.

use crate::test_support::{
    Scene, afflict, builtin, first_of, replays_and_saves, run, said, scene, severity, status,
};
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

fn necromancer() -> World {
    hall(RAISES, 100, HALL).world()
}

fn summoner(w: &World) -> &Actor {
    &w.state.actors[&first_of(w, "summon_summoner")]
}

fn summoned(w: &World) -> Vec<&Actor> {
    let by = Some(summoner(w).id);
    let all = w.state.actors.values();
    all.filter(|a| a.rare().summoner == by).collect()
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
    let id = summoner(&w).id;
    let player = w.player_pos();
    assert!(w.summons_at(id, player));
    w.creature_summons(id, &mut Vec::new());
    // 30 s at 6 s a degree.
    let degrees = severity(&w, id, "summoning").expect("its cooldown");
    assert_eq!(degrees, 5);
    let first = summoned(&w).len();
    // It eases as time passes, a degree or none a turn.
    for _ in 0..2 * degrees {
        if severity(&w, id, "summoning").is_none() {
            break;
        }
        assert_eq!(summoned(&w).len(), first, "none in the meantime");
        assert!(!w.summons_at(id, player));
        run(&mut w, "wait");
    }
    assert!(w.summons_at(id, player), "over");
}

#[test]
fn without_the_mana_it_summons_nothing() {
    let mut w = hall(RAISES, 7, HALL).world();
    run(&mut w, "wait*10");
    assert!(summoned(&w).is_empty());
}

#[test]
fn a_summoning_brings_its_roll_but_never_more_than_its_most_alive() {
    for (rolled, live, most, come) in [
        (3, 0, 4, 3),
        (0, 0, 4, 1),
        (-2, 0, 4, 1),
        (3, 2, 4, 2),
        (3, 4, 4, 0),
        (3, 5, 4, 0),
    ] {
        let what = format!("{rolled} rolled, {live} of {most}");
        assert_eq!(super::summon::how_many(rolled, live, most), come, "{what}");
    }
}

#[test]
fn it_summons_up_to_its_most_alive() {
    let summon = "creatures = [\"summon_bones\"]\ncount = \"3\"\ncooldown = 6\nmana = 1\nmost = 4";
    let mut w = hall(summon, 100, HALL).world();
    let (id, player) = (summoner(&w).id, w.player_pos());
    let cooldown = status(&w, "summoning");
    for (alive, may) in [(3, true), (4, false), (4, false)] {
        w.creature_summons(id, &mut Vec::new());
        assert_eq!(summoned(&w).len(), alive);
        // Its cooldown off, everything else as it would summon.
        w.edit_actor(id).expect("it").effects.remove(cooldown);
        assert_eq!(w.summons_at(id, player), may, "{alive} alive");
    }
}

#[test]
fn silence_stops_it() {
    let mut w = necromancer();
    let id = summoner(&w).id;
    afflict(&mut w, id, "hush", 1);
    run(&mut w, "wait*3");
    assert!(summoned(&w).is_empty());
}

#[test]
fn walls_and_crowding_leave_fewer_cells() {
    // Boxed in: two cells in sight of the necromancer, a rat on one; then none.
    let map = "##########\n#@..#rN.##\n##########\n";
    let summon = "creatures = [\"summon_bones\"]\ncount = \"3\"\ncooldown = 30\nmana = 8";
    let mut w = (hall(summon, 100, map).legend('r', "creature = \"rat\"")).world();
    let id = summoner(&w).id;
    assert_eq!(w.summon_cells(id, 2), [Pos::new(7, 1)]);
    w.creature_summons(id, &mut Vec::new());
    let came: Vec<Pos> = summoned(&w).iter().map(|a| a.pos).collect();
    assert_eq!(came, [Pos::new(7, 1)], "one of the three");
    assert!(w.summon_cells(id, 2).is_empty());
}

#[test]
fn a_pool_by_tag_leaves_out_uniques_and_the_summoner() {
    let summon = "tag = \"summon_dead\"\nlevels = [1, 20]\ncount = \"1\"\ncooldown = 30\nmana = 8";
    let w = hall(summon, 100, HALL).world();
    let c = w.content();
    let me = c.creature_id("summon_summoner").expect("summoner");
    let me = c.creature(me);
    let pool = (me.summon.as_ref().expect("a summon")).pool(c, me, None);
    assert_eq!(pool, [c.creature_id("summon_bones").expect("bones")]);
}

/// A tag calls the templated creatures of its levels that some place lists, and no other: as the
/// dead they are, not as the people they were.
#[test]
fn a_pool_by_tag_calls_the_templated_creatures_that_live_there() {
    let called = |tag: &str| {
        let summon = format!("tag = \"{tag}\"\nlevels = [1, 9]\ncount = \"1\"\ncooldown = 30");
        let branch = "[[dungeon]]\nid = \"mound\"\nname = \"Mound\"\ndepth = 1\n\
             [dungeon.level]\ngenerator = { kind = \"voronoi\" }\nsize = [80, 21]\n\
             danger = 3\npopulation = [\"kobold+zombie\"]\n";
        let w = (hall(&summon, 100, HALL).file("data/dungeons/mound.toml", branch)).world();
        let c = w.content();
        let me = c.creature(c.creature_id("summon_summoner").expect("summoner"));
        let pool = me.summon.as_ref().expect("a summon").pool(c, me, None);
        let made = pool.iter().filter(|&&k| c.creature(k).layered.is_some());
        made.map(|&k| c.creature(k).id.clone()).collect::<Vec<_>>()
    };
    assert_eq!(called("undead"), ["kobold+zombie"]);
    // Those with a calling are of their people wherever they are.
    let kobolds = called("kobold");
    assert!(!kobolds.is_empty() && !kobolds.contains(&"kobold+zombie".to_string()));
}

#[test]
fn a_breeder_brings_one_of_its_own_kind() {
    let summon = "creatures = [\"summon_summoner\"]\ncount = \"1\"\ncooldown = 30";
    let mut w = hall(summon, 100, HALL).world();
    let id = summoner(&w).id;
    w.creature_summons(id, &mut Vec::new());
    let came = summoned(&w);
    assert_eq!(came.len(), 1);
    assert_eq!(came[0].creature, w.state.actors[&id].creature);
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
fn summoning_replays_and_saves() {
    let (w, _) = replays_and_saves(necromancer(), "wait*20");
    assert!(!summoned(&w).is_empty());
}

#[test]
fn a_summoned_creature_the_player_kills_pays_its_experience() {
    let mut w = necromancer();
    w.creature_summons(summoner(&w).id, &mut Vec::new());
    let victim = summoned(&w)[0].id;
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
    let came = |seen: &[CreatureId]| super::summon::counted_arg(&content, seen.iter().copied());
    let say = |msg: Msg| english_of(&content, &msg);
    for (seen, line) in [
        (&[kobold][..], "A kobold appears!"),
        (&[kobold, kobold], "2 kobolds appear!"),
        (&[kobold, goblin, goblin], "A kobold and 2 goblins appear!"),
        (&[goblin, kobold, goblin], "2 goblins and a kobold appear!"),
    ] {
        let what = came(seen).expect("came");
        assert_eq!(say(Msg::new(creatures::APPEAR).role("what", what)), line);
    }
    assert_eq!(came(&[]), None, "none came");
    let crawl = Msg::new(creatures::CRAWL_OUT)
        .role("from", creature(content.creature(wormhost)))
        .role("what", came(&[kobold; 3]).expect("came"));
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
