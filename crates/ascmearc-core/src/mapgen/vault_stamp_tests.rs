//! Every shared dungeon vault stamps soundly: its doors lead out, and what its monster pools give
//! is checked as stamped (sleepers asleep, every carried key opening its lock and reachable
//! without it, and patrols walking their route turned with the vault). A vault added to
//! `assets/vaults/` joins the tests by being there.
//!
//! [`every_shared_vault_stamps_on_every_generator_that_hosts_it`] forces each vault, alone, onto
//! every kind of floor that stamps random vaults (#3260); the sweep checks the stamps real
//! branches make on a few dozen seeds, turned as the draw turns them, and asks nothing of which
//! vaults it meets (the owner, 2026-12-07: a "met in N seeds" bound is statistical, and dropped).
//! That every turn of every vault, its patrols' routes included, is a valid vault:
//! `content/vault_turn_tests.rs`.

use super::vault_turn_tests::{reached, stamps};
use super::*;
use crate::content::{ContentFiles, GeneratorKind, Growth, Outline, Stance, Turn};
use crate::test_support::CONTENT;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::ops::RangeInclusive;

/// A rooms branch and a cave branch of the first campaign (both in a release build too), each of
/// dangers 6 to 9.
const BRANCHES: [&str; 2] = ["banfeld", "wulfeshol"];
const DANGERS: RangeInclusive<u8> = 6..=9;
/// The sweep's seeds.
const SEEDS: u64 = 40;
/// Deeper floors for a vault whose `danger` keeps it off some of [`BRANCHES`]': the endless
/// branch's rooms floors (its danger is its depth) and Fyrdelf's mines floors, each of dangers 9 to 16.
const DEEP: [(&str, RangeInclusive<u32>); 2] = [("grundleas", 9..=16), ("fyrdelf", 5..=12)];
/// Fewer seeds there: eight floors a seed, and only the deep vaults looked for.
const DEEP_SEEDS: u64 = 8;

/// The vaults these tests stamp: every dungeon vault of no campaign that a floor may draw at
/// random (a lair, the Pits' warden's hall, is stamped only where its branch names it).
fn shared() -> Vec<&'static Vault> {
    let shared: Vec<&Vault> = (CONTENT.vaults().iter())
        .filter(|v| !v.is_outdoor() && v.campaign.is_none() && !v.pinned)
        .collect();
    assert!(shared.len() >= 25, "{}", shared.len());
    shared
}

/// Stamps every shared vault on [`BRANCHES`]' floors for [`SEEDS`] seeds and the deep ones on
/// [`DEEP`]'s for [`DEEP_SEEDS`], checking each stamp found.
#[test]
fn shared_dungeon_vaults_stamp_soundly_on_a_few_dozen_seeds() {
    let shared = shared();
    let deep: Vec<&Vault> = (shared.iter().copied())
        .filter(|v| !DANGERS.clone().all(|d| v.suits(d)) && (9..=16).any(|d| v.suits(d)))
        .collect();
    let floors = (BRANCHES.iter()).map(|b| {
        (
            *b,
            1..=CONTENT.dungeon(b).expect("branch").depth,
            SEEDS,
            &shared,
        )
    });
    let deeper = (DEEP.iter()).map(|(b, d)| (*b, d.clone(), DEEP_SEEDS, &deep));
    for (branch, depths, seeds, vaults) in floors.chain(deeper) {
        for seed in 1..=seeds {
            for depth in depths.clone() {
                let level_id = format!("{branch}:{depth}");
                let Ok(level) = generate(&CONTENT, ("ascmearc", seed), &level_id, None) else {
                    continue;
                };
                // The danger the floor's pools draw at, which a vault's `danger` asks (#1073).
                let danger = (CONTENT.spawning(&level_id)).map_or(0, |(rule, at, _)| {
                    rule.at(at, Visit::default().player_level)
                });
                for vault in vaults.iter() {
                    if lies(&level, vault).is_empty() {
                        continue;
                    }
                    let what = format!("{} {level_id} seed {seed}", vault.id());
                    assert!(vault.suits(danger), "{what} at danger {danger}");
                    if let Err(e) = check_stamps(&level, vault) {
                        panic!("{what}: {e}");
                    }
                }
            }
        }
    }
}

/// The depth of the one floor of each [`hosts`] branch that stamps a random vault: the deal puts
/// a branch's only random vault in the phase of every fourth floor (`spaced_vaults`).
const HOST_DEPTH: u32 = 4;
/// The seeds tried for a floor that stamps the vault, as many as `test_support::rig_level` tries:
/// the vault is the floor's only one and its chance is forced, so only where it lands is drawn.
/// A rooms floor's first spot always fits; a cave's eight tries need rock the cave left, which a
/// ring's narrow band seldom keeps for the largest vaults (#3261: those take tens of seeds, most
/// cases none to three; [`CANNOT_HOST`] for the one left out).
const HOST_SEEDS: u64 = 500;

/// Every shared vault on every kind of generated floor that stamps random vaults ([`hosts`]),
/// at the least and the most danger of 1 to 16 it suits: each case a branch of its own in
/// content where that vault is the only one and the floor must stamp one. It stamps, its doors
/// lead out, and its finds and pools hold.
#[test]
fn every_shared_vault_stamps_on_every_generator_that_hosts_it() {
    let hosts = hosts();
    let mut failed = Vec::new();
    for vault in shared() {
        let suited: Vec<u8> = (1..=16).filter(|d| vault.suits(*d)).collect();
        let dangers: BTreeSet<u8> = (suited.first().into_iter().chain(suited.last()))
            .copied()
            .collect();
        assert!(
            !dangers.is_empty(),
            "{}: suits no danger of 1 to 16",
            vault.id()
        );
        let cases: Vec<(&Host, u8)> = (hosts.iter())
            .filter(|h| h.takes(vault))
            .flat_map(|h| dangers.iter().map(move |d| (h, *d)))
            .collect();
        let content = alone(vault, &cases);
        let mine = (content.vaults().iter())
            .find(|v| v.id() == vault.id())
            .expect("the vault");
        for (host, danger) in &cases {
            let level_id = format!("{}:{HOST_DEPTH}", host.branch(*danger));
            let found = (content.spawning(&level_id)).map(|(rule, at, _)| rule.at(at, 0));
            assert_eq!(found, Some(*danger), "{level_id}");
            if let Err(e) = stamped_soundly(&content, mine, &level_id) {
                let generator = &host.generator;
                failed.push(format!(
                    "`{}` on {{ {generator} }} at danger {danger}: {e}",
                    vault.id()
                ));
            }
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

/// A kind of floor that stamps random vaults: its `generator` table with the vault forced, and
/// the size of a real floor of its kind.
struct Host {
    /// Its place in [`hosts`], which names its branches.
    n: usize,
    generator: String,
    size: (i32, i32),
}

impl Host {
    /// The id of its branch of `danger`: the same whichever cases a vault leaves out, so no
    /// other case's floor moves.
    fn branch(&self, danger: u8) -> String {
        format!("host_{}_{danger}", self.n)
    }

    /// Whether this floor may draw `vault`: a passage stamps only vaults with one entrance (two
    /// would open a second route; `tunnels/passage.rs`); and not a pair of [`CANNOT_HOST`].
    fn takes(&self, vault: &Vault) -> bool {
        let known = (CANNOT_HOST.iter()).any(|(id, floor, _)| {
            *id == vault.id() && floor.iter().all(|f| self.generator.contains(f))
        });
        !known && (!self.generator.starts_with("kind = \"passage\"") || vault.entrances.len() == 1)
    }
}

/// The pairs left out, each with its issue: `(vault, what its floor's generator table says,
/// issue)`. A cave in a ring takes the rock of the ring's band, so it all but never keeps an
/// untouched box for the Watchmen (20 × 8) with its ring of rock (#3261).
const CANNOT_HOST: [(&str, &[&str], &str); 1] = [("watchmen", &["ring = 100"], "#3261")];

/// Every kind of floor that stamps random vaults, read from `data/generators.toml`: each kind
/// whose table gives `vault_chance` (forced to 100, a second vault to none) or `random_vaults`
/// (forced to one), a caves floor in each way it grows and each outline it may grow inside. A new
/// kind that stamps random vaults joins by its table; a new way of growing or a new outline does
/// not compile here until it is listed.
fn hosts() -> Vec<Host> {
    let text = include_str!("../../../../assets/data/generators.toml");
    let table: toml::Table = toml::from_str(text).expect("generators.toml");
    let mut hosts = Vec::new();
    for (kind, params) in &table {
        let Some(params) = params.as_table() else {
            continue;
        };
        let forced = if params.contains_key("vault_chance") {
            let none = params.contains_key("second_vault_chance");
            let second = if none {
                ", second_vault_chance = 0"
            } else {
                ""
            };
            format!("vault_chance = 100{second}")
        } else if params.contains_key("random_vaults") {
            "random_vaults = [1, 1]".to_string()
        } else {
            continue;
        };
        let size = (CONTENT.dungeons().flat_map(|d| d.plans()))
            .find(|p| kind_name(p.generator.kind()) == *kind)
            .map(|p| (p.width, p.height))
            .unwrap_or_else(|| panic!("no branch's floor is a {kind} floor"));
        let growths: Vec<String> = match params.get("growth") {
            Some(_) => (GROWTHS.iter())
                .map(|g| format!(", growth = \"{}\"", growth_name(*g)))
                .collect(),
            None => vec![String::new()],
        };
        let outlines: Vec<String> = match params.get("outline") {
            Some(o) => outlines(o.clone().try_into().expect("an outline")),
            None => vec![String::new()],
        };
        for growth in &growths {
            for outline in &outlines {
                let generator = format!("kind = \"{kind}\", {forced}{growth}{outline}");
                let n = hosts.len();
                hosts.push(Host { n, generator, size });
            }
        }
    }
    hosts
}

/// The ways a cave grows ([`Growth`]).
const GROWTHS: [Growth; 2] = [Growth::Automata, Growth::Branching];

fn growth_name(growth: Growth) -> &'static str {
    match growth {
        Growth::Automata => "automata",
        Growth::Branching => "branching",
    }
}

/// `outline` with each of its shapes forced in turn (box, round, ring), as a branch gives the
/// table (whole).
fn outlines(outline: Outline) -> Vec<String> {
    let Outline {
        boxed: _,
        round: _,
        ring: _,
        hole,
    } = outline;
    [(100, 0, 0), (0, 100, 0), (0, 0, 100)]
        .iter()
        .map(|(b, r, g)| {
            format!(", outline = {{ box = {b}, round = {r}, ring = {g}, hole = {hole} }}")
        })
        .collect()
}

/// A generator kind as `generators.toml` names its table.
fn kind_name(kind: GeneratorKind) -> String {
    format!("{kind:?}").to_lowercase()
}

/// The builtin content with `vault` its only shared vault, and a branch ([`Host::branch`]) for
/// each case of `cases`: [`HOST_DEPTH`] floors of the host's generator and size, of the case's danger.
fn alone(vault: &Vault, cases: &[(&Host, u8)]) -> Content {
    let mut files = ContentFiles::builtin();
    let others: Vec<String> = (files.paths())
        .filter(|p| p.starts_with("vaults/") && p.ends_with(".toml"))
        .filter(|p| !p.ends_with(&format!("/{}.toml", vault.id())))
        .map(str::to_string)
        .collect();
    for path in others {
        // A lair stays where its branch names it.
        let named = (CONTENT.vaults().iter())
            .any(|v| v.pinned && path.ends_with(&format!("/{}.toml", v.id())));
        if !named {
            files.remove(&path);
        }
    }
    let mut dungeons = include_str!("../../../../assets/data/dungeons.toml").to_string();
    for (host, danger) in cases {
        let (w, h) = host.size;
        dungeons += &format!(
            "\n[[dungeon]]\nid = \"{}\"\nname = \"Host\"\ndepth = {HOST_DEPTH}\n[dungeon.level]\n\
             generator = {{ {} }}\nsize = [{w}, {h}]\ndanger = {{ base = {danger}, per_depth = 0 }}\n\
             population = [\"kobold\", \"rat\"]\npopulation_count = 10\n",
            host.branch(*danger),
            host.generator
        );
    }
    files.insert("data/dungeons.toml", &dungeons);
    Content::load(&files).unwrap_or_else(|e| panic!("{}: {}", vault.id(), e.message))
}

/// The first of [`HOST_SEEDS`] seeds whose floor `level_id` stamps `vault`, checked; or why
/// none did.
fn stamped_soundly(content: &Content, vault: &Vault, level_id: &str) -> Result<(), String> {
    let mut last = String::from("never stamped");
    for seed in 0..HOST_SEEDS {
        let level = match generate(content, ("ascmearc", seed), level_id, None) {
            Ok(level) => level,
            Err(e) => {
                last = format!("seed {seed}: {e:?}");
                continue;
            }
        };
        if lies(&level, vault).is_empty() {
            continue;
        }
        return check_stamps(&level, vault).map_err(|e| format!("seed {seed}: {e}"));
    }
    Err(format!("{last} in {HOST_SEEDS} seeds"))
}

/// Checks every place `vault` lies stamped on `level`: its doors lead out and its known traps are
/// known; and of the ways round that match the terrain there (a symmetric map matches more than
/// one), one, the way it was stamped, has what it placed and its pools gave hold for it.
fn check_stamps(level: &LevelTemplate, vault: &Vault) -> Result<(), String> {
    let found = lies(level, vault);
    let reach = reached(level);
    for (at, turn) in &found {
        check_doors_and_traps(level, &reach, vault, *at, *turn);
    }
    let at_cells: BTreeSet<Pos> = found.iter().map(|(at, _)| *at).collect();
    for at in at_cells {
        let turns = found.iter().filter(|(a, _)| *a == at).map(|(_, t)| *t);
        let checked: Vec<_> = turns
            .map(|t| {
                check_finds(level, vault, at, t)?;
                check_pools(level, vault, at, t)
            })
            .collect();
        if !checked.iter().any(Result::is_ok) {
            return Err(format!("{at}: {checked:?}"));
        }
    }
    Ok(())
}

/// Every way `vault` lies stamped on `level` ([`stamps`]) with its placed piles ([`piles_hold`]).
fn lies(level: &LevelTemplate, vault: &Vault) -> Vec<(Pos, Turn)> {
    (stamps(level, vault).into_iter())
        .filter(|(at, turn)| piles_hold(level, vault, *at, *turn))
        .collect()
}

/// Whether the vault's placed piles lie where it puts them, stamped `turn` round at `at`: with
/// its terrain, what tells a vault that is a plain room in a plain shape (the Wyrm's Bed) from an
/// ordinary room of the floor.
fn piles_hold(level: &LevelTemplate, vault: &Vault, at: Pos, turn: Turn) -> bool {
    let turned = vault.turned(turn);
    (turned.template.objects.iter()).all(|(p, pile)| {
        let here = level.objects.get(&Pos::new(at.x + p.x, at.y + p.y));
        here.is_some_and(|h| pile.iter().all(|s| h.iter().any(|t| t.object == s.object)))
    })
}

/// The vault's entrances lead out to the stairs, and its known traps are known.
fn check_doors_and_traps(
    level: &LevelTemplate,
    reach: &BTreeSet<Pos>,
    vault: &Vault,
    at: Pos,
    turn: Turn,
) {
    let fireball = CONTENT.trap_id("fireball").expect("the trap");
    let turned = vault.turned(turn);
    let shift = |p: Pos| Pos::new(at.x + p.x, at.y + p.y);
    for (door, _) in &turned.entrances {
        let door = shift(*door);
        assert!(reach.contains(&door), "{}: {door}", vault.id());
    }
    // The Spiteful Coffer's trap is known, as on a floor (the catalogue's unchecked point,
    // docs/design/generic-vaults.md A3).
    for (p, trap) in &turned.template.traps {
        let stamped = level.traps.get(&shift(*p));
        if trap.known {
            assert!(stamped.is_some_and(|t| t.known), "{}", vault.id());
        }
        if vault.id() == "spiteful_coffer" {
            assert_eq!(stamped.map(|t| t.kind), Some(fireball));
            assert!(level.chests.contains_key(&shift(*p)), "on the chest");
        }
    }
}

/// The finds a vault names lie where it puts them, stamped `turn` round at `at`: the Reliquary's
/// rune a lightning bolt with its find on it, the Delving's pick-axe at its way in, the Sealed
/// Barrow's lead key inside it (that it opens the door: [`check_pools`]), the Counting-house's
/// tripwire under its coin, and the Well-house's finds in its water; and its named places with it.
fn check_finds(level: &LevelTemplate, vault: &Vault, at: Pos, turn: Turn) -> Result<(), String> {
    let turned = vault.turned(turn);
    let shift = |p: Pos| Pos::new(at.x + p.x, at.y + p.y);
    let inside = |p: &Pos| {
        let q = Pos::new(p.x - at.x, p.y - at.y);
        q.x >= 0 && q.y >= 0 && turned.template.terrain.get(q).is_some()
    };
    let lies_inside = |object| {
        (level.objects.iter()).any(|(p, pile)| inside(p) && pile.iter().any(|s| s.object == object))
    };
    match vault.id() {
        "reliquary" => {
            let lightning = CONTENT.trap_id("lightning_bolt").expect("the trap");
            for p in turned.template.traps.keys() {
                if level.traps.get(&shift(*p)).map(|t| t.kind) != Some(lightning) {
                    return Err(format!("{}: no lightning rune", shift(*p)));
                }
                if !level.objects.contains_key(&shift(*p)) {
                    return Err(format!("{}: no find on the rune", shift(*p)));
                }
            }
        }
        "delving" if !lies_inside(CONTENT.object_id("pick_axe").expect("the pick")) => {
            return Err("no pick-axe".into());
        }
        "sealed_barrow" if !lies_inside(CONTENT.object_id("lead_key").expect("the key")) => {
            return Err("no lead key".into());
        }
        // The Counting-house's tripwire lies under a pile of its coin.
        "counting_house" => {
            let alarm = CONTENT.trap_id("alarm").expect("the trap");
            for p in turned.template.traps.keys() {
                if level.traps.get(&shift(*p)).map(|t| t.kind) != Some(alarm) {
                    return Err(format!("{}: no tripwire", shift(*p)));
                }
                if !level.objects.contains_key(&shift(*p)) {
                    return Err(format!("{}: no coin on the tripwire", shift(*p)));
                }
            }
        }
        // The Well-house's finds lie in its water, wadeable, not deep.
        "well_house" => {
            let water = CONTENT.terrain_id("water").expect("the terrain");
            for (p, _) in &turned.template.loot {
                if level.terrain.get(shift(*p)) != Some(&water) {
                    return Err(format!("{}: a find out of the water", shift(*p)));
                }
                if !level.objects.contains_key(&shift(*p)) {
                    return Err(format!("{}: no find in the water", shift(*p)));
                }
            }
        }
        _ => {}
    }
    // Named places come with the vault (the Four Fonts' doors say their elements).
    for (p, place) in &turned.template.places {
        if level.places.get(&shift(*p)) != Some(place) {
            return Err(format!("{}: not the place {place:?}", shift(*p)));
        }
    }
    Ok(())
}

/// What the vault's pools gave, stamped `turn` round at `at`: each draw with the pool's statuses
/// and route (the route walkable and back where it began), and every lock of the vault with a key
/// that opens it, lying or carried, reached from an entrance without passing a lock. The routes
/// walked, or why not.
fn check_pools(
    level: &LevelTemplate,
    vault: &Vault,
    at: Pos,
    turn: Turn,
) -> Result<Vec<Vec<Dir>>, String> {
    let turned = vault.turned(turn);
    let template = &turned.template;
    let shift = |p: Pos| Pos::new(at.x + p.x, at.y + p.y);
    let mut walked = Vec::new();
    for pool in &template.monsters {
        let cells: BTreeSet<Pos> = pool.cells.iter().map(|p| shift(*p)).collect();
        for spawn in (level.creatures.iter()).filter(|c| cells.contains(&c.pos)) {
            if spawn.status != pool.status {
                return Err(format!("{}: status {:?}", spawn.pos, spawn.status));
            }
            if pool.route.is_empty() {
                continue;
            }
            if spawn.route != pool.route {
                return Err(format!("{}: route {:?}", spawn.pos, spawn.route));
            }
            let mut p = spawn.pos;
            for dir in &spawn.route {
                p = p.step(*dir);
                let walkable = level
                    .terrain
                    .get(p)
                    .is_some_and(|t| CONTENT.terrain(*t).walkable);
                if !walkable {
                    return Err(format!("{}: the patrol leaves the floor at {p}", spawn.pos));
                }
            }
            if p != spawn.pos {
                return Err(format!("{}: the patrol ends at {p}", spawn.pos));
            }
            walked.push(spawn.route.clone());
        }
    }
    // A door's lock; a chest's wants no key (README rule 12).
    let door = |p: &Pos| {
        level
            .terrain
            .get(*p)
            .is_some_and(|t| CONTENT.terrain(*t).is_closed_door())
    };
    let locks: BTreeMap<Pos, &Lock> = (template.locks.iter())
        .map(|(p, l)| (shift(*p), l))
        .filter(|(p, _)| door(p))
        .collect();
    let inside = |p: Pos| {
        let q = Pos::new(p.x - at.x, p.y - at.y);
        q.x >= 0 && q.y >= 0 && template.terrain.get(q).is_some()
    };
    // Within the vault, from its entrances, through anything walkable or a door but a locked one.
    let mut open: BTreeSet<Pos> = (turned.entrances.iter()).map(|(p, _)| shift(*p)).collect();
    let mut queue: VecDeque<Pos> = open.iter().copied().collect();
    while let Some(p) = queue.pop_front() {
        for dir in Dir::ALL {
            let q = p.step(dir);
            let passable = level.terrain.get(q).is_some_and(|t| {
                let def = CONTENT.terrain(*t);
                def.walkable || def.is_closed_door() || def.is_open_door()
            });
            if inside(q) && passable && !locks.contains_key(&q) && open.insert(q) {
                queue.push_back(q);
            }
        }
    }
    for lock in locks.values() {
        let opens =
            |s: &Stack| (CONTENT.object(s.object).key.as_ref()).is_some_and(|k| k.opens(lock));
        let lying =
            (level.objects.iter()).any(|(p, pile)| open.contains(p) && pile.iter().any(opens));
        let carried =
            (level.creatures.iter()).any(|c| open.contains(&c.pos) && c.carry.iter().any(opens));
        if !(lying || carried) {
            return Err(format!("no key reached for the lock {:?}", lock.id));
        }
    }
    // A pool's carried key opens a lock of its vault.
    for pool in &template.monsters {
        for stack in &pool.carry {
            let key = CONTENT.object(stack.object).key.as_ref();
            if !key.is_some_and(|k| locks.values().any(|l| k.opens(l))) {
                return Err(format!(
                    "a pool carries {stack:?}, which opens no lock of the vault"
                ));
            }
        }
    }
    Ok(walked)
}

/// Old Enemies' two halls fight each other with no help from the player: a faction's `hostile`
/// list binds both sides (`content/faction.rs`), and the AI's target is the nearest hostile in
/// sight of either side (`World::nearest_hostile_in_sight`), so a devil needs no `demon` line of
/// its own to strike back (the catalogue's unchecked point, docs/design/generic-vaults.md E1).
#[test]
fn old_enemies_halls_are_hostile_both_ways() {
    let drawn = |tag| (CONTENT.tagged(tag)).filter(|&c| CONTENT.may_stray(c));
    let demons: Vec<_> = drawn("demon").collect();
    let devils: Vec<_> = drawn("devil").collect();
    assert!(!demons.is_empty() && !devils.is_empty());
    for &demon in &demons {
        for &devil in &devils {
            assert_eq!(CONTENT.stance(devil, demon), Stance::Hostile);
            assert_eq!(CONTENT.stance(demon, devil), Stance::Hostile);
        }
    }
}
