//! Every hand-made level's ways out are reached on foot from where it is entered (#2674): the
//! generated levels go through `mapgen/connect.rs`'s check, and this is the hand-made ones'. A
//! level is flooded from its [`arrival`] as a teleport's flood passes cells ([`walk_from`]:
//! walkable ground and every door, closed, locked, or secret, since a locked door kicks open
//! and a secret one is searched for), and each of its stairs, its start, its burial ground's way
//! down, each hidden location a quest reveals, and, where its edge leads somewhere, a cell of
//! its edge must be in the flood. So no level the game ships cuts the player off from a way on
//! (spec 01: while the character lives, the victory stays reachable).

use super::landing::{arrival, walk_from};
use crate::content::{Content, ContentFiles, LevelTemplate};
use crate::geom::{Dir, Pos};
use crate::test_support::builtin;
use crate::time::GameTime;
use crate::world::LevelState;

#[test]
fn every_hand_made_level_s_ways_out_are_reached_from_its_arrival() {
    let content = builtin();
    let mut cut = Vec::new();
    let mut levels = 0;
    for template in content.levels() {
        levels += 1;
        cut.extend(cut_off(&content, template));
    }
    assert!(levels > 50, "the hand-made levels are all here: {levels}");
    assert!(cut.is_empty(), "cut off: {cut:#?}");
}

/// The check finds a level whose stairs down lie past a wall, and passes doors, locked and
/// secret ones too.
#[test]
fn stairs_walled_off_are_found_and_doors_are_no_wall() {
    let mut files = ContentFiles::builtin();
    let level = |map: &str| {
        format!(
            "name = \"Test\"\nmap = '''\n{map}'''\n[legend]\n\
             \"<\" = \"stairs_up\"\n\">\" = \"stairs_down\"\n\
             \"L\" = {{ terrain = \"door_closed\", lock = \"pantry\" }}\n\
             \"S\" = {{ terrain = \"door_closed\", secret = true }}\n"
        )
    };
    files.insert("levels/test_walled.toml", &level("#####\n#<#>#\n#####\n"));
    files.insert(
        "levels/test_doors.toml",
        &level("#######\n#<L.S>#\n#######\n"),
    );
    let content = Content::load(&files).expect("fixture content is valid");
    let cut = cut_off(&content, content.level("test_walled").expect("level"));
    assert_eq!(cut.len(), 1, "{cut:?}");
    assert!(cut[0].contains("Down"), "{cut:?}");
    assert_eq!(
        cut_off(&content, content.level("test_doors").expect("level")),
        Vec::<String>::new()
    );
}

/// What of `template`'s ways out is not reached from its arrival (module docs), said.
fn cut_off(content: &Content, template: &LevelTemplate) -> Vec<String> {
    let mut cut = Vec::new();
    {
        let level = LevelState::from_template(template, content, ("", GameTime::EPOCH));
        let Some(from) = arrival(&level) else {
            cut.push(format!("{}: no arrival", template.id));
            return cut;
        };
        let reach = walk_from(&level, content, from);
        let reached = |p: Pos| reach.get(p) == Some(&true);
        // A hidden location may show as ground no one walks on (a hillside) until revealed:
        // it is reached when a cell beside it is.
        let beside = |p: Pos| reached(p) || Dir::ALL.iter().any(|&d| reached(p.step(d)));
        let mut ways: Vec<(Pos, String, bool)> = (level.record.stairs.iter())
            .map(|s| (s.pos, format!("stairs {:?} to {:?}", s.dir, s.to), false))
            .collect();
        ways.extend(level.start.map(|p| (p, "the start".to_string(), false)));
        if let Some(stairs) = (template.burial.as_ref()).and_then(|b| b.stairs.as_ref()) {
            ways.push((stairs.pos, "the burial ground's way down".into(), false));
        }
        for (&p, hidden) in &level.hidden {
            ways.push((p, format!("hidden location {}", hidden.id), true));
        }
        for (p, what, near) in ways {
            let ok = if near { beside(p) } else { reached(p) };
            if !ok {
                cut.push(format!("{}: {what} at {p:?}, from {from:?}", template.id));
            }
        }
        if let Some(exit) = &level.exit {
            let (w, h) = (level.terrain.width(), level.terrain.height());
            let edge = (level.terrain.iter())
                .map(|(p, _)| p)
                .any(|p| (p.x == 0 || p.y == 0 || p.x == w - 1 || p.y == h - 1) && reached(p));
            if !edge {
                cut.push(format!(
                    "{}: no edge to {} from {from:?}",
                    template.id, exit.to
                ));
            }
        }
    }
    cut
}
