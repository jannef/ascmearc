//! Every shared dungeon vault stamps soundly: its doors lead out, and what its monster pools give
//! is checked as stamped (sleepers asleep, every carried key opening its lock and reachable
//! without it, and patrols walking their route turned with the vault). A vault added to
//! `assets/vaults/` joins the tests by being there.
//!
//! [`every_shared_vault_stamps_on_every_generator_that_hosts_it`] forces each vault, alone, onto
//! every kind of floor that stamps random vaults.
//! That every turn of every vault, its patrols' routes included, is a valid vault:
//! `content/vault_turn_tests.rs`.

use super::vault_turn_tests::reached;
use super::*;
use crate::content::{ContentFiles, GeneratorKind, Stance, Turn, validate_route};
use crate::test_support::{CONTENT, any_way, drawings, stamps};
use ascmearc_floors::search;
use std::collections::{BTreeMap, BTreeSet};

/// The vaults these tests stamp: every dungeon vault of no campaign that a floor may draw at
/// random (a lair, the Pits' warden's hall, is stamped only where its branch names it).
fn shared() -> Vec<&'static Vault> {
    let shared: Vec<&Vault> = (CONTENT.vaults().iter())
        .filter(|v| !v.is_outdoor() && v.campaign.is_none() && !v.pinned)
        .collect();
    assert!(shared.len() >= 25, "{}", shared.len());
    shared
}

/// The depth of the one floor of each [`hosts`] branch that stamps a random vault: the deal puts
/// a branch's only random vault in the phase of every fourth floor (`spaced_vaults`).
const HOST_DEPTH: u32 = 4;
/// The seeds tried for a floor that stamps the vault, as many as `test_support::rig_level` tries:
/// the vault is the floor's only one and its chance is forced, so only where it lands is drawn.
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
}

/// Every kind of floor that stamps random vaults, read from `data/generators.toml`: each kind
/// whose table gives `vault_chance` (forced to 100, a second vault to none). A new kind that stamps
/// random vaults joins by its table.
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
        } else {
            continue;
        };
        let size = (CONTENT.dungeons().flat_map(|d| d.plans()))
            .find(|p| p.map.is_none() && kind_name(p.generator.kind()) == *kind)
            .map(|p| (p.width, p.height))
            .unwrap_or_else(|| panic!("no branch's floor is a {kind} floor"));
        let generator = format!("kind = \"{kind}\", {forced}");
        let n = hosts.len();
        hosts.push(Host { n, generator, size });
    }
    hosts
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
        // A type a draw at the danger gives.
        let folk = if *danger < 9 { "rat" } else { "ogre" };
        dungeons += &format!(
            "\n[[dungeon]]\nid = \"{}\"\nname = \"Host\"\ndepth = {HOST_DEPTH}\n[dungeon.level]\n\
             generator = {{ {} }}\nsize = [{w}, {h}]\ndanger = {{ base = {danger}, per_depth = 0 }}\n\
             population = [\"{folk}\"]\npopulation_count = 10\n",
            host.branch(*danger),
            host.generator
        );
    }
    files.insert("data/dungeons.toml", &dungeons);
    Content::load(&files).unwrap_or_else(|e| panic!("{}: {}", vault.id(), e.message))
}

/// The first of [`HOST_SEEDS`] seeds whose floor `level_id` stamps `vault`, checked; or why
/// none did. A floor that fails to generate fails the case (as in `rig_level`): a later seed
/// that stamps must not hide it.
fn stamped_soundly(content: &Content, vault: &Vault, level_id: &str) -> Result<(), String> {
    let rooms = drawings(vault);
    for seed in 0..HOST_SEEDS {
        let level = generate(content, ("ascmearc", seed), level_id, None)
            .map_err(|e| format!("seed {seed}: {e:?}"))?;
        // The largest first: a small one may lie in a larger.
        let mut rooms = rooms.iter().rev();
        if let Some(vault) = rooms.find(|v| !lies(&level, v).is_empty()) {
            return check_stamps(&level, vault).map_err(|e| format!("seed {seed}: {e}"));
        }
    }
    Err(format!("never stamped in {HOST_SEEDS} seeds"))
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
    reach: &Grid<bool>,
    vault: &Vault,
    at: Pos,
    turn: Turn,
) {
    let fireball = CONTENT.trap_id("fireball").expect("the trap");
    let turned = vault.turned(turn);
    let shift = |p: Pos| Pos::new(at.x + p.x, at.y + p.y);
    for (door, _) in &turned.entrances {
        let door = shift(*door);
        assert!(reach[door], "{}: {door}", vault.id());
    }
    // The Spiteful Coffer's trap is known, as on a floor (the catalogue's unchecked point).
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
/// and route, which it can walk; every door the vault locks with a key that opens it, lying or
/// carried, reached from an entrance without passing a lock; and every key a pool carries opens
/// one of them.
fn check_pools(level: &LevelTemplate, vault: &Vault, at: Pos, turn: Turn) -> Result<(), String> {
    let turned = vault.turned(turn);
    let template = &turned.template;
    let shift = |p: Pos| Pos::new(at.x + p.x, at.y + p.y);
    for pool in &template.monsters {
        let cells: BTreeSet<Pos> = pool.cells.iter().map(|p| shift(*p)).collect();
        for spawn in (level.creatures.iter()).filter(|c| cells.contains(&c.pos)) {
            if spawn.status != pool.status {
                return Err(format!("{}: status {:?}", spawn.pos, spawn.status));
            }
            if !pool.route.is_empty() && spawn.route != pool.route {
                return Err(format!("{}: route {:?}", spawn.pos, spawn.route));
            }
            validate_route(level, &CONTENT, spawn)?;
        }
    }
    // A door's lock; a chest's wants no key (README rule 12).
    let door = |p: &Pos| CONTENT.terrain(level.terrain[*p]).is_closed_door();
    let locks: BTreeMap<Pos, &Lock> = (template.locks.iter())
        .map(|(p, l)| (shift(*p), l))
        .filter(|(p, _)| door(p))
        .collect();
    let inside = |p: Pos| template.terrain.in_bounds(Pos::new(p.x - at.x, p.y - at.y));
    let (w, h) = (level.terrain.width(), level.terrain.height());
    let entrances = turned.entrances.iter().map(|(p, _)| shift(*p));
    let open = search::reach(w, h, entrances, |p| {
        inside(p) && any_way(level, p) && !locks.contains_key(&p)
    });
    if let Some(lock) = (locks.values()).find(|l| !level.has_key_for(&CONTENT, l, |p| open[p])) {
        return Err(format!("no key reached for the lock {:?}", lock.id));
    }
    let opens_one = |stack: &Stack| {
        let key = CONTENT.object(stack.object).key.as_ref();
        key.is_some_and(|k| locks.values().any(|l| k.opens(l)))
    };
    let idle = (template.monsters.iter().flat_map(|m| &m.carry)).find(|s| !opens_one(s));
    idle.map_or(Ok(()), |s| {
        Err(format!(
            "a pool carries {s:?}, which opens no lock of the vault"
        ))
    })
}

/// Old Enemies' two halls fight each other with no help from the player: a faction's `hostile`
/// list binds both sides (`content/faction.rs`), and the AI's target is the nearest hostile in
/// sight of either side (`World::look_for_hostile`), so a devil needs no `demon` line of
/// its own to strike back (the catalogue's unchecked point).
#[test]
fn old_enemies_halls_are_hostile_both_ways() {
    let drawn = |tag| (CONTENT.kinds_tagged(tag)).filter(|&c| CONTENT.may_stray(c));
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
