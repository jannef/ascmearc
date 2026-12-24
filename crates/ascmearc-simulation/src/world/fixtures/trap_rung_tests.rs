//! A trap's damage by the level's danger (`[trap.grows]` in `data/traps.toml`,
//! `content::TrapGrows`): each trap's rungs by danger band; a level without a danger, and
//! every level below the first rung, the base; the base never kills a level-1 character at full
//! hit points; a door's and a chest's trap read the same rungs.

use crate::character::CharacterSpec;
use crate::content::TrapEffect;
use crate::dice::Roll;
use crate::test_support::{Scene, refused_files, scene};
use crate::world::*;

/// A lit hall: the player beside the west wall, a trapped closed door east of them.
const HALL: &str = "\
##########
#@d......#
#........#
##########
";

/// Builtin content with the hall at `danger` (none at 0), its player of 1000 hit points without
/// a character (a run with one gives its own).
fn rungs(danger: u8) -> Scene {
    let header = if danger == 0 {
        String::new()
    } else {
        format!("danger = {danger}\npopulation = [\"canoloth\"]\nspawn = {{ chance = 0 }}\n")
    };
    scene(HALL)
        .level("ambient = [200, 200, 200, 0]")
        .level(&header)
        .legend('d', "terrain = \"door_closed\", trap = \"fireball\"")
}

/// A trap reads the last rung at or below the danger, and below the first its base.
#[test]
fn a_trap_does_the_damage_of_the_last_rung_its_danger_reaches() {
    let pit = "\n[[trap]]\nid = \"odd\"\nname = \"odd trap\"\nfg = \"#ffffff\"\nkind = \"pit\"\n\
               damage = \"1d4\"\ndamage_type = \"bludgeoning\"\n\
               [trap.grows]\ndamage = \"danger 3 2d4, 10 3d6\"\n";
    let traps = super::trap_tests::traps_with(pit);
    let content = scene("").file("data/traps.toml", &traps).content();
    let def = content.trap(content.trap_id("odd").expect("trap"));
    let roll = |text: &str| text.parse::<Roll>().expect("a roll");
    for (danger, want) in [
        (0, "1d4"),
        (2, "1d4"),
        (3, "2d4"),
        (9, "2d4"),
        (10, "3d6"),
        (99, "3d6"),
    ] {
        assert_eq!(def.damage_at(danger), Some(roll(want)), "danger {danger}");
    }
}

/// A trap (here a door's; every trap goes off through `spring_trap`) deals its rung at the
/// level's danger: on a deep level always more than the base can, without a danger never more.
#[test]
fn a_sprung_trap_reads_the_levels_danger() {
    for danger in [0, 30] {
        let mut w = rungs(danger).world();
        assert_eq!(w.danger(w.state.current().id()), danger);
        let def = w
            .content()
            .trap(w.content().trap_id("fireball").expect("trap"));
        let base = def.effect.damage().expect("a base");
        let rung = def.damage_at(danger).expect("a rung");
        assert_eq!(danger > 0, rung.min() > base.max(), "the premise");
        let full = w.state.player().hp;
        w.apply(&Action::Open(Dir::E));
        let lost = full - w.state.player().hp;
        assert!(
            (rung.min()..=rung.max()).contains(&lost),
            "{danger}: {lost}"
        );
    }
}

/// The most trap `def` can do in one going off at `danger`: its roll's best, doubled by a
/// critical for those that roll to hit.
fn worst(def: &crate::content::TrapDef, danger: u8) -> i32 {
    let best = def.damage_at(danger).map_or(0, |d| d.max());
    match def.effect {
        TrapEffect::Shot { attack, .. } | TrapEffect::Strike { attack } => {
            best * i32::from(attack.crit)
        }
        _ => best,
    }
}

/// The lowest rung cannot kill a level-1 character at full hit points (the owner: "we
/// can't make them too dead right away"): no trap's worst there, critical included, reaches the
/// fewest hit points any race and class starts with.
#[test]
fn the_lowest_rung_never_kills_a_fresh_character() {
    let content = rungs(0).content();
    let mut fewest = i32::MAX;
    for race in content.races().offered() {
        for class in content.classes() {
            let spec = format!("{},{}", race.id, class.id);
            let spec: CharacterSpec = spec.parse().expect("a character");
            let w = World::start_run(content.clone(), "scene", None, Some(&spec), None, true);
            let w = w.expect("a run");
            assert_eq!(w.player_level(), 1);
            fewest = fewest.min(w.state.player().max_hp());
        }
    }
    // A rigged trap (`data/rigs.toml`) lies only where its rigger set it, known to them.
    let laid = |t: &&crate::content::TrapDef| !t.id.starts_with("rigged_");
    let mut harmful = 0;
    for def in content.trap_defs().iter().filter(laid) {
        let worst = worst(def, 0);
        assert!(worst < fewest, "the {}: {worst} of {fewest}", def.id);
        harmful += u32::from(worst > 0);
    }
    assert!(harmful > 0);
}

/// A malformed `[trap.grows]` is refused at load, saying what is wrong.
#[test]
fn bad_rungs_are_refused() {
    let odd = |(grows, kind): (&str, &str)| {
        let extra = match kind {
            "alarm" => "kind = \"alarm\"\nnoise = { sound = \"bell\", loudness = 300 }\n",
            _ => "kind = \"pit\"\ndamage = \"1d4\"\ndamage_type = \"bludgeoning\"\n",
        };
        super::trap_tests::traps_with(&format!(
            "\n[[trap]]\nid = \"odd\"\nname = \"odd trap\"\nfg = \"#ffffff\"\n{extra}\
             [trap.grows]\ndamage = \"{grows}\"\n"
        ))
    };
    let rows = [
        (("3 1d6", "pit"), "`danger`, then rungs"),
        (("danger 3 1d6, 3 2d6", "pit"), "dangers rise strictly"),
        (("danger 0 1d6", "pit"), "1 to 99"),
        (("danger 100 1d6", "pit"), "1 to 99"),
        (("danger 3 1d6-2", "pit"), "can roll below 0"),
        (("danger 3 1x6", "pit"), "bad roll"),
        (("danger 3 1d6", "alarm"), "for a trap that does damage"),
    ];
    refused_files(&rows.map(|(row, message)| ("data/traps.toml", odd(row), message)));
}
