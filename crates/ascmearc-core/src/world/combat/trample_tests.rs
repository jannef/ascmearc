//! Trample (the stages design §4.3–§4.6, #3217; `world/combat/trample.rs`): raging with Kinbane,
//! a kill beside the player, or a drive, may carry them into the cell left, and a cleave goes on
//! from there: the chain with Cleave and Great cleave, what stops a step, and its draw.

use crate::character::CharacterSpec;
use crate::combat::{SURE_HIT, roll_natural};
use crate::content::ContentFiles;
use crate::test_support::{blow_label, run};
use crate::world::combat::gather::Gathered;
use crate::world::*;

/// A foe that falls to any blow and never stirs; an ox that stands a hard blow.
const CREATURES: &str = r##"
[[creature]]
id = "wt_foe"
name = "foe"
glyph = "f"
fg = "#806040"
weight = 30000
faction = "vermin"
base_hp = 1
natural = { defence = 0, protection = 0, name = "skin" }

[[creature]]
id = "wt_ox"
name = "ox"
glyph = "o"
fg = "#806040"
weight = 300000
faction = "vermin"
base_hp = 1000
natural = { defence = 0, protection = 0, name = "hide" }
"##;

/// A guard that turns all but every blow by the Parry.
const GUARDED: &str = "[[status]]\nid = \"wt_guarded\"\nname = \"Guarded\"\nmax = 1\neases = 600\n\
                       combat = { parry = 30 }\n";

/// The content with `map` (`@` the player, `f` a foe, `o` the ox, `.` floor), lit; Kinbane's
/// trample takes at most `steps` steps an attack when given, else its own.
fn content(map: &str, steps: Option<u16>) -> Arc<Content> {
    let mut files = ContentFiles::builtin();
    files.insert("data/creatures/zz_wt_trample.toml", CREATURES);
    files.insert("data/status/zz_wt_trample.toml", GUARDED);
    if let Some(steps) = steps {
        files.edit_table("profane", |text| capped(text, steps));
    }
    files.insert(
        "levels/wt_line.toml",
        &format!(
            "name = \"Line\"\nambient = [255, 255, 255, 0]\nmap = '''\n{map}'''\n[legend]\n\
             \"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
             \"f\" = {{ terrain = \"floor\", creature = \"wt_foe\" }}\n\
             \"o\" = {{ terrain = \"floor\", creature = \"wt_ox\" }}\n"
        ),
    );
    files.insert(
        "scenarios/wt_line.toml",
        "name = \"Line\"\nstart_level = \"wt_line\"\n",
    );
    Arc::new(Content::load(&files).expect("test content is valid"))
}

/// `text` with every trample effect's `steps` set to `steps`.
fn capped(text: &str, steps: u16) -> String {
    let lines = text.lines().map(|line| {
        let Some(at) = line
            .find("steps = ")
            .filter(|_| line.contains("\"trample\""))
        else {
            return line.to_string();
        };
        let (head, tail) = line.split_at(at + "steps = ".len());
        let digits = tail.chars().take_while(char::is_ascii_digit).count();
        format!("{head}{steps}{}", &tail[digits..])
    });
    lines.collect::<Vec<_>>().join("\n")
}

/// A human berserker on `map`, every score 14, who holds Kinbane if `kinbane` and the talents
/// `talents`, raging if `raging`; nobody else ever acts of their own.
fn berserker(
    map: &str,
    steps: Option<u16>,
    kinbane: bool,
    talents: &[&str],
    raging: bool,
) -> World {
    let spec: CharacterSpec = "human,berserker".parse().expect("a character");
    let spec = spec.with_talents(vec!["keen_ears".into(), "lean".into(), "pious".into()]);
    let content = content(map, steps);
    let mut w = World::start_run(content.clone(), "wt_line", Some(7), Some(&spec), None, true)
        .expect("world");
    // Born under no sign, so a sign's gifts leave the rules as the tests set them.
    crate::test_support::born_under(&mut w, None);
    w.edit_player().stats = crate::stats::Stats::new(
        crate::stats::PerStat::splat(14),
        crate::stats::PerStat::splat(40),
    );
    let max = w.state.player().max_hp();
    w.player_mut().hp = max;
    if kinbane {
        w.player_takes("fury_hearted", None);
    }
    for talent in talents {
        w.player_takes(talent, None);
    }
    let player = w.player_id();
    for actor in w.state.actors.values_mut() {
        if actor.id != player {
            actor.energy = -1_000_000_000;
        }
    }
    if raging {
        run(&mut w, "use:rage");
        let status = w.content().status_id("raging").expect("raging");
        assert!(w.state.player().effects.has(status), "raging");
    }
    w
}

/// Raging with Kinbane, holding `talents`.
fn raging(map: &str, talents: &[&str]) -> World {
    berserker(map, None, true, talents, true)
}

/// Who stands at (`x`, `y`).
fn at(w: &World, x: i32, y: i32) -> ActorId {
    let level = &w.state.current().record.id;
    w.state.actor_at(level, Pos::new(x, y)).expect("someone").id
}

fn alive(w: &World, id: ActorId) -> bool {
    w.state.actors.contains_key(&id)
}

/// Rigs the run seed so that the player's next blow at each of `hits` is a sure hit (a natural
/// roll of [`SURE_HIT`] or more) and their next trample draws come out as `steps` says, each made
/// or failed by the effect's own chance.
fn rig(w: &mut World, hits: &[ActorId], steps: &[bool]) {
    let player = w.player_id();
    let chance =
        (w.state.player().talent_mods(w.content()).martial.trample).map_or(0, |t| t.chance);
    let labels: Vec<String> = hits.iter().map(|&t| blow_label(w, player, t)).collect();
    let trample = format!("fury/trample/{}", w.state.actors.key(player));
    let state = w.state_mut();
    let second = state.time.seconds();
    let seed = (0..5_000_000u64)
        .find(|&seed| {
            (labels.iter())
                .all(|l| roll_natural(&mut state.draws.peek(seed, second, l)) >= SURE_HIT)
                && (steps.iter().enumerate()).all(|(i, &made)| {
                    let ahead = u32::try_from(i).expect("few steps");
                    state
                        .draws
                        .peek_ahead(seed, second, &trample, ahead)
                        .chance(chance)
                        == made
                })
        })
        .expect("a seed rigs the blows and the steps");
    w.reseed(seed);
}

/// A line of three foes east of the player.
const LINE: &str = "#######\n#.....#\n#@fff.#\n#.....#\n#######\n";

#[test]
fn a_kill_tramples_into_the_fallens_cell() {
    let mut w = raging("#####\n#@f.#\n#####\n", &[]);
    let foe = at(&w, 2, 1);
    rig(&mut w, &[foe], &[true]);
    w.apply(&Action::Move(Dir::E));
    assert!(!alive(&w, foe), "the foe fell");
    assert_eq!(w.player_pos(), Pos::new(2, 1), "stepped into its cell");
    assert!(crate::test_support::said_text(
        &w,
        "You surge into the gap."
    ));
}

#[test]
fn the_chain_goes_through_three_foes_with_great_cleave() {
    let mut w = raging(LINE, &["cleave", "great_cleave"]);
    let foes = [at(&w, 2, 2), at(&w, 3, 2), at(&w, 4, 2)];
    rig(&mut w, &foes, &[true, true, true]);
    w.apply(&Action::Move(Dir::E));
    assert!(foes.iter().all(|&f| !alive(&w, f)), "all three fell");
    assert_eq!(w.player_pos(), Pos::new(4, 2), "where the third stood");
}

#[test]
fn with_cleave_the_chain_is_two_kills() {
    let mut w = raging(LINE, &["cleave"]);
    let foes = [at(&w, 2, 2), at(&w, 3, 2), at(&w, 4, 2)];
    rig(&mut w, &foes[..2], &[true, true]);
    w.apply(&Action::Move(Dir::E));
    assert!(!alive(&w, foes[0]) && !alive(&w, foes[1]), "two fell");
    assert!(alive(&w, foes[2]), "the third untouched");
    assert_eq!(w.player_pos(), Pos::new(3, 2), "two steps");
}

#[test]
fn without_a_cleave_a_kill_is_one_step() {
    let mut w = raging(LINE, &[]);
    let foes = [at(&w, 2, 2), at(&w, 3, 2), at(&w, 4, 2)];
    rig(&mut w, &foes[..1], &[true]);
    w.apply(&Action::Move(Dir::E));
    assert!(!alive(&w, foes[0]));
    assert!(alive(&w, foes[1]) && alive(&w, foes[2]), "no chain");
    assert_eq!(w.player_pos(), Pos::new(2, 2), "one step");
}

#[test]
fn the_cleave_after_a_trample_turns_from_the_step() {
    // Beside the fallen's cell: one onward (east) and one north-east of it. Clockwise from the
    // north the north-eastern one would come first; from the step's way, the one onward does.
    let mut w = raging("######\n#..f.#\n#@ff.#\n#....#\n######\n", &["cleave"]);
    let (first, onward, north_east) = (at(&w, 2, 2), at(&w, 3, 2), at(&w, 3, 1));
    // The first step made, the second (after the cleave's kill) failed.
    rig(&mut w, &[first, onward], &[true, false]);
    w.apply(&Action::Move(Dir::E));
    assert_eq!(w.player_pos(), Pos::new(2, 2), "trampled");
    assert!(!alive(&w, onward), "the one onward cleaved");
    assert!(alive(&w, north_east), "the one north-east spared");
}

#[test]
fn the_chain_ends_at_the_cap() {
    // A cap of one step: the cleaves still kill, but the player steps no farther.
    let mut w = berserker(LINE, Some(1), true, &["cleave", "great_cleave"], true);
    let foes = [at(&w, 2, 2), at(&w, 3, 2), at(&w, 4, 2)];
    rig(&mut w, &foes[..2], &[true]);
    w.apply(&Action::Move(Dir::E));
    assert!(
        !alive(&w, foes[0]) && !alive(&w, foes[1]),
        "the cleave killed past the cap"
    );
    assert_eq!(w.player_pos(), Pos::new(2, 2), "one step, the cap");
    assert!(
        alive(&w, foes[2]),
        "out of reach of the cell the cap left them on"
    );
}

#[test]
fn a_failed_draw_stays_put() {
    // The step fails: the cleave turns from where the player still stands, to the foe south-east
    // of them, not the one beyond the fallen.
    let mut w = raging("######\n#@ff.#\n#.f..#\n######\n", &["cleave"]);
    let (first, beyond, south_east) = (at(&w, 2, 1), at(&w, 3, 1), at(&w, 2, 2));
    // Both steps fail: after the blow's kill and after the cleave's.
    rig(&mut w, &[first, south_east], &[false, false]);
    w.apply(&Action::Move(Dir::E));
    assert!(!alive(&w, first));
    assert_eq!(w.player_pos(), Pos::new(1, 1), "stayed put");
    assert!(!alive(&w, south_east), "cleaved from where they stand");
    assert!(alive(&w, beyond));
}

#[test]
fn a_blocked_cell_stops_the_step() {
    // The foe stood in deep water: no step into it, whatever the draw.
    let mut w = raging("#####\n#@f.#\n#####\n", &[]);
    let foe = at(&w, 2, 1);
    let water = w.content().terrain_id("deep_water").expect("deep water");
    w.set_terrain(Pos::new(2, 1), water);
    rig(&mut w, &[foe], &[true]);
    w.apply(&Action::Move(Dir::E));
    assert!(!alive(&w, foe));
    assert_eq!(w.player_pos(), Pos::new(1, 1));
}

/// A pit under the foe east of the player, `known` to them or not.
fn pit_under_foe(w: &mut World, known: bool) -> Pos {
    let content = w.content().clone();
    let kind = content.trap_id("pit").expect("a pit");
    let at = Pos::new(2, 1);
    let trap = crate::content::Trap::new(kind, content.trap(kind), known, None);
    w.state.current_mut().traps.insert(at, trap);
    at
}

#[test]
fn a_known_trap_stops_the_step() {
    let mut w = raging("#####\n#@f.#\n#####\n", &[]);
    let foe = at(&w, 2, 1);
    pit_under_foe(&mut w, true);
    rig(&mut w, &[foe], &[true]);
    w.apply(&Action::Move(Dir::E));
    assert!(!alive(&w, foe));
    assert_eq!(w.player_pos(), Pos::new(1, 1));
}

#[test]
fn a_hidden_trap_is_stepped_on() {
    let mut w = raging("#####\n#@f.#\n#####\n", &[]);
    let foe = at(&w, 2, 1);
    let pit = pit_under_foe(&mut w, false);
    rig(&mut w, &[foe], &[true]);
    w.apply(&Action::Move(Dir::E));
    assert_eq!(w.player_pos(), pit, "stepped in");
    let trap = w.state.current().traps.get(&pit).expect("the pit");
    assert!(trap.known, "it went off under them");
}

/// The player wears Lēohtfōt at full momentum, bare-handed: their next blow hit drives its foe
/// back.
fn at_full_tilt(w: &mut World) {
    let content = w.content().clone();
    let boots = content.unique("leohtfot").expect("Lēohtfōt").stack.clone();
    let feet = content.slot_id("feet").expect("the feet");
    let me = w.player_mut();
    me.edit(&content)
        .inventory
        .set_stacks(vec![boots], &content);
    me.edit(&content)
        .inventory
        .set_equipment(Default::default(), &content);
    me.edit(&content).inventory.put_on(&[feet], 0, &content);
    me.rare_mut().gathered = Some(Gathered::Momentum(1));
    let (_, max, _) = w
        .state
        .player()
        .momentum(&content)
        .expect("the boots' momentum");
    w.player_mut().rare_mut().gathered = Some(Gathered::Momentum(max));
}

#[test]
fn a_drive_tramples_and_ends_the_chain() {
    // Bare-handed at full tilt in Lēohtfōt: the ox is driven a cell back and the player takes
    // the cell; the foe beside that cell is not cleaved (a drive kills nothing).
    let mut w = raging(
        "######\n#@o..#\n#..f.#\n######\n",
        &["cleave", "great_cleave"],
    );
    let (ox, foe) = (at(&w, 2, 1), at(&w, 3, 2));
    at_full_tilt(&mut w);
    rig(&mut w, &[ox], &[true]);
    w.apply(&Action::Move(Dir::E));
    assert!(alive(&w, ox), "the ox stands");
    assert_eq!(w.state.actors[&ox].pos, Pos::new(3, 1), "driven back");
    assert_eq!(w.player_pos(), Pos::new(2, 1), "into the cell it left");
    assert!(alive(&w, foe), "no cleave after a drive");
}

#[test]
fn a_trample_in_a_creatures_turn_pays_the_pit_climb() {
    // The player steps up beside the ox; its blow is parried, and the riposte at full tilt
    // drives it off the hidden pit it stood on: the player tramples into it in the ox's turn,
    // and pays the climb out before they act again.
    let mut w = raging("#####\n#.o.#\n#@..#\n#####\n", &[]);
    let (player, ox) = (w.player_id(), at(&w, 2, 1));
    let pit = pit_under_foe(&mut w, false);
    at_full_tilt(&mut w);
    w.player_mut().rare_mut().free_blows.riposte = true;
    let guarded = w.content().status_id("wt_guarded").expect("guarded");
    w.afflict(player, guarded, 1, None, &mut Vec::new());
    w.state.actors.get_mut(&ox).expect("the ox").energy = 0;
    let step = |w: &mut World| w.apply(&Action::Move(Dir::N));
    crate::test_support::rig_trial(&mut w, step, |w, _| w.player_pos() == pit);
    let (before, speed) = (w.state.player().energy, w.state.player().speed());
    let price = w.step_price_at(player, Pos::new(1, 1), false);
    let climb = w.price_of(player, ActionKind::Wait);
    let out = w.apply(&Action::Move(Dir::N));
    assert_eq!(w.player_pos(), pit, "trampled in");
    let gained = i64::from(speed) * i64::try_from(out.elapsed.as_seconds()).expect("seconds");
    assert_eq!(w.state.player().energy, before - price - climb + gained);
}

#[test]
fn blind_fury_chains_into_an_ally() {
    let mut w = raging("######\n#....#\n#@f..#\n#....#\n######\n", &["cleave"]);
    let foe = at(&w, 2, 2);
    run(&mut w, "ally:wt_foe");
    let ally = (w.state.actors.values())
        .find(|a| a.rare().ally.is_some())
        .expect("an ally")
        .id;
    w.state.actors.set_pos(ally, Pos::new(3, 2));
    w.state.actors.get_mut(&ally).expect("the ally").energy = -1_000_000_000;
    w.perceive(&mut Vec::new());
    rig(&mut w, &[foe, ally], &[true, true]);
    w.apply(&Action::Move(Dir::E));
    assert!(!alive(&w, foe) && !alive(&w, ally), "the ally cleaved down");
    assert_eq!(w.player_pos(), Pos::new(3, 2), "and trampled over");
}

#[test]
fn no_trample_when_calm() {
    let mut w = berserker("#####\n#@f.#\n#####\n", None, true, &[], false);
    let foe = at(&w, 2, 1);
    rig(&mut w, &[foe], &[]);
    w.apply(&Action::Move(Dir::E));
    assert!(!alive(&w, foe));
    assert_eq!(w.player_pos(), Pos::new(1, 1));
}

#[test]
fn no_trample_without_kinbane() {
    let mut w = berserker("#####\n#@f.#\n#####\n", None, false, &[], true);
    let foe = at(&w, 2, 1);
    rig(&mut w, &[foe], &[]);
    w.apply(&Action::Move(Dir::E));
    assert!(!alive(&w, foe));
    assert_eq!(w.player_pos(), Pos::new(1, 1));
}

#[test]
fn the_chain_is_the_same_on_replay() {
    let chain = || {
        let mut w = raging(LINE, &["cleave", "great_cleave"]);
        let foes = [at(&w, 2, 2), at(&w, 3, 2), at(&w, 4, 2)];
        w.reseed(3217);
        w.apply(&Action::Move(Dir::E));
        let fallen: Vec<bool> = foes.iter().map(|&f| alive(&w, f)).collect();
        (w.player_pos(), fallen)
    };
    assert_eq!(chain(), chain());
}
