//! The Ascmearc's dungeons as a run meets them: a floor of each as a snapshot, the ways in from the
//! overworld and back out, and which vaults and branches a branch and a vault may name. What every
//! floor keeps is `floors_tests.rs`'s.

use super::tests::describe;
use super::*;
use crate::content::SURFACE;
use crate::test_support::{CONTENT, refused, refused_files};
use crate::test_support::{level_name, replays_and_saves, run, scene, stand_at};
use crate::world::World;

/// A run of the Ascmearc on which nobody hungers or is met on the way.
fn ascmearc() -> World {
    let calm = scene("").without_hunger().without_encounters();
    calm.world_of("ascmearc")
}

/// The first floors of two dungeons and the bottoms of the four lairs of the wanted, each with its
/// criminal's vault.
#[test]
fn floors_snapshot() {
    for (branch, depth) in [
        ("cealdhlaw", 1),
        ("fyrdelf", 1),
        ("wyrtholm", 4),
        ("wulfeshol", 4),
        ("banfeld", 4),
        ("brocenburg", 4),
    ] {
        let id = format!("{branch}:{depth}");
        let floor = generate(&CONTENT, ("ascmearc", 1), &id, Some("ascmearc")).expect("generates");
        insta::assert_snapshot!(format!("{branch}_seed_1_depth_{depth}"), describe(&floor));
    }
}

/// From the overworld, a hidden way once it is revealed, to the branch's floor; and the way back
/// comes out where it went in. One run goes to them all: a
/// place come to before never takes another's arrival.
#[test]
fn every_way_in_leads_to_its_dungeon_and_back() {
    let map = CONTENT.overworld_of("ascmearc").expect("the overworld");
    let known = (map.stairs.iter()).map(|s| (s.pos, s.to.as_deref(), String::new()));
    let hidden =
        (map.hidden.iter()).map(|(p, h)| (*p, h.to.as_deref(), format!("reveal:{} ", h.id)));
    let (mut w, mut ways) = (ascmearc(), 0);
    for (at, to, reveal) in known.chain(hidden) {
        let Some(to) = to.filter(|to| CONTENT.branch_level(to).is_some()) else {
            continue;
        };
        stand_at(&mut w, at);
        run(&mut w, &format!("{reveal}descend levelup:auto"));
        assert_eq!(w.state().here().id, to);
        assert_eq!(Some(level_name(&w)), CONTENT.level_display_name(to));
        // Out onto the land over it, but for a castle's gate, which stands on it, and to the map
        // from there.
        if w.state().current_level != SURFACE {
            run(&mut w, "ascend");
        }
        if w.state().current_level == SURFACE {
            // Whoever is about in the wild there would refuse the quick leave.
            crate::test_support::alone(&mut w);
            run(&mut w, "ascend");
        }
        assert_eq!(w.perception().level_id(), "ascmearc", "{to}");
        assert_eq!(w.player_pos(), at, "{to}");
        ways += 1;
    }
    assert!(ways > 6, "{ways}");
}

#[test]
fn a_trip_through_a_hidden_way_and_back_replays_and_saves() {
    let trip = "travel:wulfeshol:1 ascend reveal:wulfeshol descend ascend ascend";
    let calm = scene("").without_hunger().without_encounters();
    let run = calm.with_a_hidden_stair().world_of("ascmearc");
    let (w, _) = replays_and_saves(run, trip);
    assert_eq!(w.perception().level_id(), "ascmearc");
}

#[test]
fn the_starter_cave_is_in_sight_from_the_start_on_the_pass() {
    let (cave, _) = (CONTENT
        .overworld_of("ascmearc")
        .expect("the overworld")
        .stairs
        .iter())
    .map(|s| (s.pos, s.to.as_deref()))
    .find(|(_, to)| *to == Some("lytelscraef:0"))
    .expect("its way in");
    assert!(ascmearc().perception().is_visible(cave));
}

/// However a way up's first floor is first reached, its `<` climbs out to its entrance.
#[test]
fn a_way_up_leads_from_the_deep_out_to_the_overworld() {
    for from in [Some("utgang:0"), Some("utgang:2"), None] {
        let top = generate(&CONTENT, ("ascmearc", 1), "utgang:1", from).expect("generates");
        let up = top.stairs.iter().find(|s| s.dir == StairsDir::Up);
        let to = up.and_then(|s| s.to.as_deref());
        assert_eq!(to, Some("utgang:0"), "{from:?}");
    }
}

#[test]
fn below_names_a_level_of_another_bounded_branch() {
    // Its own, no such level, an endless branch's, another campaign's.
    for bad in ["utgang:2", "fyrdelf:13", "deathwic:1", "depths:3"] {
        let named = format!("below = \"{bad}\"");
        refused(&[("dungeons", "below = \"fyrdelf:12\"", &named, "`below")]);
    }
}

const DEPTHS: &str = "campaigns/showcase/data/dungeons/showcase.toml";

#[test]
fn a_branch_level_names_vaults_of_its_own_campaign() {
    let hoard = "vaults = [\"drakes_hoard\"]";
    let ours = "from = 8\nvaults = [\"foremans_cabin\"]\n";
    refused(&[
        (
            "dungeons",
            hoard,
            "vaults = [\"nowhere\"]",
            "unknown vault `nowhere`",
        ),
        (
            "dungeons",
            hoard,
            "vaults = [\"stone_circle\"]",
            "is outdoor",
        ),
        (DEPTHS, "from = 8\n", ours, "is ascmearc's"),
    ]);
    // A shared one is anyone's.
    let shared = "from = 8\nvaults = [\"shrine\"]\n";
    let content = scene("").edit(DEPTHS, "from = 8\n", shared).content();
    assert!(content.vault("shrine").is_some_and(|v| v.pinned));
}

#[test]
fn a_vaults_dungeons_are_its_own_campaigns_branches() {
    let vault = |dungeons: &str| {
        format!("name = \"V\"\ndungeons = [{dungeons}]\nmap = '''\n###\n#.#\n#+#\n'''\n")
    };
    let ours = "campaigns/ascmearc/vaults/v.toml";
    let both = vault("\"cealdhlaw\", \"cealdhlaw:6\"");
    assert!(scene("").file(ours, &both).load().is_ok());
    let unknown = "unknown branch or branch level";
    refused_files(&[
        (ours, vault("\"nowhere\""), &format!("{unknown} `nowhere`")),
        (
            ours,
            vault("\"cealdhlaw:7\""),
            &format!("{unknown} `cealdhlaw:7`"),
        ),
        (ours, vault("\"depths\""), "`depths` is showcase's"),
        (
            "vaults/v.toml",
            vault("\"cealdhlaw\""),
            "`cealdhlaw` is ascmearc's",
        ),
        ("levels/l.toml", vault("\"cealdhlaw\""), "only a vault"),
    ]);
}
