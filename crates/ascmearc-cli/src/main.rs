// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! `ascmearc-cli`: drive the simulation without a window.
//!
//! ```text
//! ascmearc-cli dump --scenario showcase --actions "move:N move:N" --layers view,fov
//! ascmearc-cli dump --scenario showcase --character dwarf,warrior --name Brakka --layers stats
//! ascmearc-cli dump --character dwarf,warrior --talents healthy,lean --layers talents
//! ascmearc-cli replay --create --scenario showcase --actions "move:N wait" -o run.json
//! ascmearc-cli replay --verify run.json [--explain]
//! ascmearc-cli save brakka-1.sav > brakka-1.json
//! ascmearc-cli gen --level depths:3 --seed ascmearc
//! ascmearc-cli gen --level local:25,20 --edge "E:way@17,W:road@30"
//! ascmearc-cli dump --mod mods/pride_month --scenario ceaptun --layers view
//! ascmearc-cli content > content.txt
//! ascmearc-cli sweep --seeds 3 --branches depths,fyrdelf
//! ascmearc-cli sweep --time --seeds 5 --areas 300
//! ascmearc-cli loot --source chest --level 12 --rolls 2000 --talents treasure_hunter
//! ```

// Linked only to pin dependency features (crates/workspace-hack); named here so the
// `unused_dependencies` lint knows it is meant.
use workspace_hack as _;

mod sweep;

use ascmearc_assets::mods::{self, Mod};
use ascmearc_simulation::action::parse_actions;
use ascmearc_simulation::character::CharacterSpec;
use ascmearc_simulation::content::{Content, data_line};
use ascmearc_simulation::dump;
use ascmearc_simulation::geom::Dir;
use ascmearc_simulation::magic::loot::Finder;
use ascmearc_simulation::mapgen;
use ascmearc_simulation::messages::english_msg;
use ascmearc_simulation::probe;
use ascmearc_simulation::replay::{Replay, ReplayError};
use ascmearc_simulation::rng::parse_seed;
use ascmearc_simulation::talent::TalentMods;
use ascmearc_simulation::world::{Departed, Fallen};
use ascmearc_simulation::{Action, World};
use clap::{Args, Parser, Subcommand, ValueEnum};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

#[derive(Debug, Parser)]
#[command(version, about)]
struct Cli {
    /// Read content (`data/`, `levels/`, `scenarios/`, `vaults/`) from this directory instead of
    /// the built-in copy.
    #[arg(long, global = true)]
    content_dir: Option<PathBuf>,

    /// Lay the mod in this folder over the content (repeatable: in order, the last one wins;
    /// docs/dev/mods.md). Replays record the mods and play only with the same ones.
    #[arg(long = "mod", value_name = "DIR", global = true)]
    mods: Vec<PathBuf>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Print the state of a scenario after applying actions.
    Dump(DumpArgs),
    /// Create or verify a replay file.
    Replay(ReplayArgs),
    /// Print a save file of this version as JSON (its header's fields and its state), to read a
    /// save by eye (dev only).
    Save(SaveArgs),
    /// Print a generated level (dev-only ground truth) without playing to it.
    Gen(GenArgs),
    /// Print the whole loaded content (its `Debug`), to diff a refactor against `main`.
    Content,
    /// Generate every branch level for some seeds and print one line about each: what stands
    /// and lies on it, and a hash of the whole level (dev-only ground truth).
    Sweep(sweep::SweepArgs),
    /// Roll one loot source many times and print what it found: bases, rarities, affixes, and
    /// uniques, counted (dev-only ground truth).
    Loot(LootArgs),
}

#[derive(Debug, Args)]
struct LootArgs {
    /// The loot source, a row of `data/loot_sources.toml` (`chest`, `drop`, `floor`, ...).
    #[arg(long, default_value = "chest")]
    source: String,
    /// The item level (danger) found at.
    #[arg(long)]
    level: u8,
    /// How many times the source is rolled.
    #[arg(long, default_value_t = 1000)]
    rolls: u32,
    /// The seed of the rolls' streams: a number, or a word that is hashed.
    #[arg(long, value_parser = parse_seed, default_value = "1")]
    seed: u64,
    /// The finder's talents, by id, separated by commas (`treasure_hunter,hoard_sense`).
    #[arg(long)]
    talents: Option<String>,
}

/// Where a run starts and which actions it applies.
#[derive(Debug, Args)]
struct RunArgs {
    /// Scenario to start (ignored when `--replay` is given).
    #[arg(long, default_value = "showcase")]
    scenario: String,
    /// Run seed: a number, or a word that is hashed; defaults to the scenario's seed (ignored
    /// when `--replay` is given).
    #[arg(long, value_parser = parse_seed)]
    seed: Option<u64>,
    /// The character to start as, RACE,CLASS (e.g. `dwarf,warrior`); defaults to
    /// the scenario's (ignored when `--replay` is given).
    #[arg(long)]
    character: Option<CharacterSpec>,
    /// The character's name (up to 20 characters); defaults to the scenario's for its own
    /// character, else one of the race's names picked from the seed (ignored when `--replay` is
    /// given).
    #[arg(long)]
    name: Option<String>,
    /// The talents picked at creation, by id, separated by commas (`hardy,weapon_focus:long_blades`,
    /// a choice after a colon); defaults to the character's Random picks. Like `--character`, it
    /// starts the run with the character's kit (ignored when `--replay` is given).
    #[arg(long)]
    talents: Option<String>,
    /// The dead of past runs, as the game's graveyard file gives a run them, the most recent
    /// first: `NAME:RACE[:CLASS][:stone]` separated by commas (`Brakka:dwarf:stone,
    /// Tamsin:elf:bard`), `stone` for one turned to stone. Statues are named from the
    /// petrified, Līctūn's graves from the rest; out of the state hash.
    #[arg(long)]
    fallen: Option<String>,
    /// Those who left by an ending, as the game's graveyard file gives a run them, the most
    /// recent first: `NAME:RACE:CLASS:ENDING[:SCORE]` separated by commas
    /// (`Osk:halfling:rogue:the_cart_road`). A loss stands on burial grounds' plinths, a victory
    /// on Cēaptūn's pedestals (by SCORE, none below every score); out of the state hash.
    #[arg(long)]
    departed: Option<String>,
    /// Actions as text, e.g. "move:E move:SE wait open:E close:W kick:N descend ascend pickup:ab
    /// drop:a chat:E ask:E:rooms".
    #[arg(long)]
    actions: Option<String>,
}

#[derive(Debug, Args)]
struct DumpArgs {
    #[command(flatten)]
    run: RunArgs,
    /// Start from the end state of this replay (verified) instead of a fresh scenario;
    /// `--actions` are applied after it.
    #[arg(long)]
    replay: Option<PathBuf>,
    #[arg(long, value_enum, default_value_t = Format::Ascii)]
    format: Format,
    /// Comma-separated layers: view, fov, memory, light (brightness digit 0-9 per visible cell),
    /// sound (heard sounds over the view: f footsteps, o/c a door opening/closing; upper case
    /// when loud), inventory (what the player carries and weighs), equipment (what they wear
    /// and wield), stats (the player's race, class, and scores), skills (the player's
    /// trained skills and their values), weapon_skills (the player's weapon skills: rank and
    /// progress toward the next), schools (the schools of magic and the caster styles: rank and
    /// progress), talents (the player's talents with their choices),
    /// abilities (the player's abilities in the abilities menu's
    /// order: what each asks for, or why it cannot be used now), quests (the player's quest
    /// log: what each asks and how far it
    /// has got), truth (dev-only ground truth), actors (dev-only: every actor on the level with
    /// its weight, what it carries, its weapon skills with marks, its stats as score/potential,
    /// and its trained skills with their marks), progress (dev-only: the level-up choices due,
    /// the talents the player may take now, and the first kills that paid), rooms (dev-only: the level's special rooms,
    /// their plain ground marked with their effect's letter, then one line per room), ice
    /// (dev-only: the temperature and the ice on the level's water, its thickness in cm: 0-9,
    /// a-z for 10-35, # beyond).
    #[arg(long, default_value = "view")]
    layers: String,
    /// With `--format json`, include the full world state.
    #[arg(long)]
    state: bool,
    /// The language the messages and the quest log are said in, by code (a folder under
    /// `assets/lang/`); English for what it lacks.
    #[arg(long, default_value = "en")]
    lang: String,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum Format {
    Ascii,
    Json,
}

#[derive(Debug, Args)]
struct SaveArgs {
    /// The save file (`saves/<id>.sav`, or a snapshot).
    file: PathBuf,
}

#[derive(Debug, Args)]
struct ReplayArgs {
    /// Verify the state hash after every step of this replay file.
    #[arg(long, value_name = "FILE", conflicts_with = "create")]
    verify: Option<PathBuf>,
    /// With `--verify`: play a twin saved and loaded after every step too, and at the first
    /// step where it differs name the parts of the state that differ.
    #[arg(long, requires = "verify")]
    explain: bool,
    /// Record a new replay from `--scenario`, `--seed`, `--character`, and `--actions`.
    #[arg(long, requires = "output")]
    create: bool,
    #[command(flatten)]
    run: RunArgs,
    /// Where `--create` writes the replay.
    #[arg(short, long)]
    output: Option<PathBuf>,
}

#[derive(Debug, Args)]
struct GenArgs {
    /// A level of a dungeon branch, e.g. `depths:3`, or a local area of the overworld, e.g.
    /// `local:49,23`.
    #[arg(long)]
    level: String,
    /// Run seed: a number, or a word that is hashed.
    #[arg(long, value_parser = parse_seed, default_value = "1")]
    seed: u64,
    /// The campaign whose overworld a local area is of.
    #[arg(long, default_value = "showcase")]
    campaign: String,
    /// A local area's ports instead of the routers' on the sides named, e.g.
    /// `E:way@17,W:road@30,N:stream@40x2`: a side (N, E, S, W), a kind (`road`, `way`, `stream`),
    /// and the offset of its first cell along the side (from its west or north end); a stream may
    /// add its width, one to three cells (`x2`; one if not given).
    #[arg(long)]
    edge: Option<String>,
}

/// Parses `gen --edge`: comma-separated `SIDE:KIND@OFFSET`, a stream's with `xWIDTH` after.
fn parse_edges(text: &str) -> Result<Vec<mapgen::local::Port>, String> {
    let mut ports = Vec::new();
    for item in text.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let bad = || format!("bad port `{item}`: want SIDE:KIND@OFFSET, e.g. E:way@17");
        let (side, rest) = item.split_once(':').ok_or_else(bad)?;
        let (kind, at) = rest.split_once('@').ok_or_else(bad)?;
        let side: Dir = side.parse().map_err(|_| bad())?;
        if !matches!(side, Dir::N | Dir::E | Dir::S | Dir::W) {
            return Err(format!("bad port `{item}`: a side is N, E, S, or W"));
        }
        let kind = mapgen::local::PortKind::parse(kind)
            .ok_or_else(|| format!("bad port `{item}`: a kind is `road`, `way`, or `stream`"))?;
        let (at, width) = match at.split_once('x') {
            Some((at, width)) if kind == mapgen::local::PortKind::Stream => {
                let width: i32 = width.parse().map_err(|_| bad())?;
                if !(1..=3).contains(&width) {
                    return Err(format!("bad port `{item}`: a stream is 1 to 3 cells wide"));
                }
                (at, width)
            }
            Some(_) => return Err(format!("bad port `{item}`: only a stream has a width")),
            None => (at, kind.width()),
        };
        let at = at.parse().map_err(|_| bad())?;
        ports.push(mapgen::local::Port {
            side,
            kind,
            at,
            width,
        });
    }
    Ok(ports)
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("ascmearc-cli: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<(), String> {
    let content = load_content(cli.content_dir.as_deref(), &cli.mods)?;
    match cli.command {
        Command::Dump(args) => dump_command(content, args),
        Command::Replay(args) => replay_command(content, args),
        Command::Save(args) => save_command(&args.file),
        Command::Gen(args) => gen_command(&content, &args),
        Command::Content => {
            println!("{content:#?}");
            Ok(())
        }
        Command::Sweep(args) => sweep::command(&content, &args),
        Command::Loot(args) => loot_command(&content, &args),
    }
}

/// The content: `--content-dir`'s or the built-in copy, with each `--mod` laid over it.
fn load_content(dir: Option<&Path>, mod_dirs: &[PathBuf]) -> Result<Arc<Content>, String> {
    let files = match dir {
        Some(dir) => ascmearc_assets::from_dir(dir)
            .map_err(|e| format!("cannot read content from {}: {e}", dir.display()))?,
        None => ascmearc_assets::files(),
    };
    let mods = (mod_dirs.iter())
        .map(|dir| Mod::read(dir))
        .collect::<Result<Vec<_>, _>>()?;
    let mods: Vec<&Mod> = mods.iter().collect();
    for (path, ids) in mods::clashes(&mods) {
        eprintln!(
            "note: {path} is in the mods {}: the last one's is used",
            ids.join(", ")
        );
    }
    mods::load(files, &mods).map(Arc::new)
}

fn read_replay(path: &Path) -> Result<Replay, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    Replay::from_json(&text).map_err(|e| format!("{}: {e}", path.display()))
}

fn parse_run_actions(args: &RunArgs) -> Result<Vec<Action>, String> {
    parse_actions(args.actions.as_deref().unwrap_or("")).map_err(|e| format!("--actions: {e}"))
}

/// A fresh run of `--scenario` with `--seed`, `--character`, and `--name`: a character chosen
/// with `--character` or `--name` starts with its kit, the scenario's own with the scenario's
/// pack.
fn start(content: Arc<Content>, args: &RunArgs) -> Result<World, String> {
    let kit = args.character.is_some() || args.name.is_some() || args.talents.is_some();
    if let Some(spec) = &args.character {
        spec.check_open(&content)?;
    }
    let talents = args
        .talents
        .as_deref()
        .map(ascmearc_simulation::world::parse_talents);
    let character = match &talents {
        Some(talents) => ascmearc_simulation::world::chosen_with_talents(
            &content,
            &args.scenario,
            args.character.as_ref(),
            talents,
        ),
        None => args.character.clone(),
    };
    let mut world = World::start_run(
        content,
        &args.scenario,
        args.seed,
        character.as_ref(),
        args.name.as_deref(),
        kit,
    )
    .map_err(|e| format!("cannot start scenario `{}`: {e}", args.scenario))?;
    let departed = departed(args, world.content());
    world.set_graveyard(fallen(args), departed);
    Ok(world)
}

/// `--fallen`'s dead, the most recent first: `Brakka:dwarf` each, a class after the race
/// (`Brakka:dwarf:warrior`), and `:stone` last for one turned to stone (who died "Turned to
/// stone"; the rest die untold).
fn fallen(args: &RunArgs) -> Vec<Fallen> {
    let text = args.fallen.as_deref().unwrap_or("");
    (text.split(',').map(str::trim).filter(|s| !s.is_empty()))
        .map(|entry| {
            let mut parts: Vec<&str> = entry.split(':').map(str::trim).collect();
            let petrified = parts.len() > 2 && parts.last() == Some(&"stone");
            if petrified {
                parts.pop();
            }
            let part = |i: usize| parts.get(i).copied().unwrap_or("").to_string();
            let death = if petrified { "Turned to stone" } else { "" };
            Fallen {
                name: part(0),
                race: part(1),
                class: part(2),
                petrified,
                death: death.to_string(),
            }
        })
        .collect()
}

/// `--departed`'s, the most recent first: `Osk:halfling:rogue:the_cart_road[:970]` each, with the
/// ending row's `record` in English, as the game gives it in the language shown.
fn departed(args: &RunArgs, content: &Content) -> Vec<Departed> {
    let text = args.departed.as_deref().unwrap_or("");
    (text.split(',').map(str::trim).filter(|s| !s.is_empty()))
        .map(|entry| {
            let parts: Vec<&str> = entry.split(':').map(str::trim).collect();
            let part = |i: usize| parts.get(i).copied().unwrap_or("").to_string();
            let record = (content.ending(&part(3)))
                .map(|row| english_msg(content, &data_line::said(row.line("record"))))
                .unwrap_or_default();
            Departed {
                name: part(0),
                race: part(1),
                class: part(2),
                ending: part(3),
                record,
                score: part(4).parse().ok(),
            }
        })
        .collect()
}

fn dump_command(content: Arc<Content>, args: DumpArgs) -> Result<(), String> {
    let layers = dump::parse_layers(&args.layers)?;
    if !content.has_language(&args.lang) {
        let known: Vec<&str> = content.languages().map(|l| l.code()).collect();
        let known = known.join(", ");
        return Err(format!("unknown language `{}` (known: {known})", args.lang));
    }
    let actions = parse_run_actions(&args.run)?;
    let mut world = match &args.replay {
        // Given the dead first, so the graves' ways down are open as the run had them; the
        // hashes leave them out.
        Some(path) => {
            let replay = read_replay(path)?;
            replay.check_mods(&content).map_err(|e| e.to_string())?;
            let mut start = replay.start(content).map_err(|e| e.to_string())?;
            let departed = departed(&args.run, start.content());
            start.set_graveyard(fallen(&args.run), departed);
            match replay.play_from(start) {
                (world, None) => world,
                (_, Some(divergence)) => {
                    return Err(ReplayError::Diverged(divergence).to_string());
                }
            }
        }
        None => start(content, &args.run)?,
    };
    for action in &actions {
        world.apply(action);
    }
    match args.format {
        Format::Ascii => print!("{}", dump::ascii_in(&world, &layers, &args.lang)),
        Format::Json => {
            let value = dump::json_in(&world, &layers, args.state, &args.lang);
            let text = serde_json::to_string_pretty(&value).map_err(|e| e.to_string())?;
            println!("{text}");
        }
    }
    Ok(())
}

/// Prints the save in `path` as JSON.
fn save_command(path: &Path) -> Result<(), String> {
    let bytes = std::fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let json = ascmearc_simulation::save::to_json(&bytes)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    println!("{json}");
    Ok(())
}

fn replay_command(content: Arc<Content>, args: ReplayArgs) -> Result<(), String> {
    if let Some(path) = &args.verify {
        let replay = read_replay(path)?;
        // Not pinned: another build's replay is played until its hashes diverge.
        if let Some(note) = replay.build_note(&content) {
            eprintln!("warning: {}: {note}", path.display());
        }
        if args.explain {
            let start = replay.start(content.clone()).map_err(|e| e.to_string())?;
            if let Some((step, parts)) = replay.save_divergence(start) {
                return Err(format!(
                    "{}: saved and loaded, step {step} (`{}`) differs in {}",
                    path.display(),
                    replay.steps[step].action,
                    parts.join(", ")
                ));
            }
        }
        replay.run(content).map_err(|e| e.to_string())?;
        println!(
            "{}: ok, {} steps verified",
            path.display(),
            replay.steps.len()
        );
        return Ok(());
    }
    let (true, Some(output)) = (args.create, &args.output) else {
        return Err("expected --verify FILE or --create -o FILE".into());
    };
    let actions = parse_run_actions(&args.run)?;
    let mut world = start(content, &args.run)?;
    let mut replay = Replay::new(&world);
    for action in &actions {
        world.apply(action);
        replay.push(action, &world);
    }
    std::fs::write(output, replay.to_json())
        .map_err(|e| format!("cannot write {}: {e}", output.display()))?;
    println!(
        "{}: recorded {} steps",
        output.display(),
        replay.steps.len()
    );
    Ok(())
}

/// Prints the level's name, stairs, special rooms, traps (hidden ones too), secret doors, and map
/// (`*` marks a light placed on floor, `&` a locked door, `S` a secret door, `^` a trap; the
/// walkable cells of a special room show its effect's letter). On a branch's first level the up staircase leads nowhere here: it
/// depends on where the player came from.
fn gen_command(content: &Content, args: &GenArgs) -> Result<(), String> {
    let at = (args.campaign.as_str(), args.seed);
    let (made, effort) = match &args.edge {
        Some(edges) => {
            let edges = parse_edges(edges)?;
            mapgen::generate_local_with_ports(content, at, &args.level, &edges)
        }
        None => mapgen::generate_measured(content, at, &args.level, Finder::NONE),
    };
    let level = made.map_err(|e| format!("cannot generate `{}`: {e}", args.level))?;
    println!(
        "{} ({}, {}x{}, seed {})",
        level.name,
        level.id,
        level.terrain.width(),
        level.terrain.height(),
        args.seed
    );
    for stairs in &level.stairs {
        let to = stairs.to.as_deref().unwrap_or("nowhere");
        println!("stairs {:?} at {} -> {to}", stairs.dir, stairs.pos);
    }
    // A layer boss's lair hides the way down until the boss dies; a hidden way's far end
    // (Lytelscræf 2's end of the Skeul Hir) until its quest reveals it.
    for (p, hidden) in &level.hidden {
        let to = hidden.to.as_deref().unwrap_or("nowhere");
        let opens = match content.creature_id(&hidden.id) {
            Some(_) => format!("opens when {} dies", hidden.id),
            None => format!("opens when `{}` is revealed", hidden.id),
        };
        println!("hidden stairs at {p} -> {to} ({opens})");
    }
    let ports = match &args.edge {
        Some(edges) => {
            let asked = parse_edges(edges)?;
            let routed = mapgen::local::ports(content, at, &args.level);
            let named = |side: Dir| asked.iter().any(|p| p.side == side);
            let mut all: Vec<_> = routed.into_iter().filter(|p| !named(p.side)).collect();
            all.extend(asked);
            all
        }
        None => mapgen::local::ports(content, at, &args.level),
    };
    for port in ports {
        println!(
            "port {} {} at {}, {} wide",
            port.side,
            port.kind.id(),
            port.at,
            port.width
        );
    }
    if let Some(id) = level.pervading {
        println!("pervading {}", content.room_effect(id).name);
    }
    for room in &level.rooms {
        let effect = content.room_effect(room.effect);
        let breach = (room.breach).map_or(String::new(), |b| format!(", breach {b}"));
        println!(
            "special room {} ({}) at {}-{}{breach}",
            effect.name, effect.mark, room.min, room.max
        );
    }
    for (p, trap) in &level.traps {
        println!("{} at {p}", content.trap(trap.kind).name);
    }
    for (p, secret) in &level.secrets {
        println!("secret door at {p} (difficulty {})", secret.difficulty);
    }
    if let Some(plan) = &effort.plan {
        print_graph(plan);
    }
    print_seals(content, &level);
    print!("{}", mapgen::ascii_with_rooms(&level, content));
    Ok(())
}

/// A generated level's room graph (`mapgen/graph.rs`): each room's role (and the kind's own name
/// for it, a castle room's role), its first cell, its size, the depth the kind counted it at (a
/// castle's), and its region on a floor with seals, then its links.
fn print_graph(plan: &mapgen::graph::Plan) {
    println!(
        "room graph: {} rooms, {} links",
        plan.rooms.len(),
        plan.links.len()
    );
    for (i, room) in plan.rooms.iter().enumerate() {
        let first = room
            .cells
            .first()
            .map_or("-".to_string(), |p| p.to_string());
        let region = room
            .region
            .map_or(String::new(), |r| format!(", region {r}"));
        let size = room.cells.len();
        let label = (room.label.as_ref()).map_or(String::new(), |l| format!(" ({l})"));
        let depth = (room.depth).map_or(String::new(), |d| format!(", depth {d}"));
        println!(
            "  room {i}: {:?}{label} at {first}, {size} cells{depth}{region}",
            room.role
        );
    }
    for link in &plan.links {
        println!(
            "  link {} - {} at {} ({:?})",
            link.room, link.corridor, link.at, link.opening
        );
    }
}

/// A generated level's seals in the order they open: each gate's mark, cell, and inner side,
/// and its stone's cell.
fn print_seals(content: &Content, level: &ascmearc_simulation::content::LevelTemplate) {
    let seals = &level.seals;
    for (n, mark) in content.seals().marks.iter().enumerate() {
        let gates: Vec<String> = (seals.gates.iter())
            .filter(|(_, g)| g.mark == mark.id)
            .map(|(p, g)| format!("{p} (opens from {:?})", g.inner))
            .collect();
        let stones: Vec<String> = (seals.stones.iter())
            .filter(|(_, s)| s.mark == mark.id)
            .map(|(p, _)| p.to_string())
            .collect();
        if gates.is_empty() && stones.is_empty() {
            continue;
        }
        println!(
            "seal {}: {}, gate {}, stone {}",
            n + 1,
            mark.id,
            gates.join(", "),
            stones.join(", ")
        );
    }
}

/// What a finder with `talents` (ids, a choice after a colon ignored) brings to their finds.
fn finder(content: &Content, talents: Option<&str>) -> Result<Finder, String> {
    let book = content.talents();
    let mut effects = Vec::new();
    for id in ascmearc_simulation::world::parse_talents(talents.unwrap_or("")) {
        let id = id.split(':').next().unwrap_or_default();
        let talent = book
            .id(id)
            .ok_or_else(|| format!("unknown talent `{id}`"))?;
        effects.extend(book.get(talent).effects.iter().cloned());
    }
    Ok(Finder::of(&TalentMods::of(content, effects)))
}

fn loot_command(content: &Content, args: &LootArgs) -> Result<(), String> {
    let origin = probe::origin(&args.source)?;
    let finder = finder(content, args.talents.as_deref())?;
    let text = probe::loot(
        content,
        (origin, args.level),
        args.rolls,
        &finder,
        args.seed,
    );
    print!("{text}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_definition_is_valid() {
        use clap::CommandFactory;
        Cli::command().debug_assert();
    }

    #[test]
    fn seeds_are_numbers_or_words() {
        let seed = |text: &str| {
            let cli =
                Cli::try_parse_from(["ascmearc-cli", "dump", "--seed", text]).expect("parses");
            let Command::Dump(args) = cli.command else {
                panic!("expected dump");
            };
            args.run.seed
        };
        assert_eq!(seed("42"), Some(42));
        assert_eq!(seed("ascmearc"), parse_seed("ascmearc").ok());
        assert_ne!(seed("ascmearc"), seed("Ascmearc"));
        assert!(Cli::try_parse_from(["ascmearc-cli", "dump", "--seed", ""]).is_err());
    }

    #[test]
    fn characters_are_race_class() {
        let run = |args: &[&str]| {
            let cli = Cli::try_parse_from([&["ascmearc-cli", "dump"], args].concat())?;
            let Command::Dump(args) = cli.command else {
                panic!("expected dump");
            };
            Ok::<_, clap::Error>(args.run)
        };
        let args = run(&["--character", "dwarf,warrior"]).expect("parses");
        let content = load_content(None, &[]).expect("content");
        let world = start(content.clone(), &args).expect("starts");
        assert_eq!(
            world.character().map(|c| c.spec.to_string()).as_deref(),
            Some("dwarf,warrior")
        );
        assert!(run(&["--character", "dwarf,female,warrior"]).is_err());
        let orc = run(&["--character", "orc,warrior"]).expect("parses");
        let err = start(content.clone(), &orc).expect_err("refused");
        assert!(err.contains("unknown race `orc`"), "{err}");
        // A class closed to the race is refused; a hidden one is not.
        let drow = run(&["--character", "drow,paladin"]).expect("parses");
        let err = start(content.clone(), &drow).expect_err("refused");
        assert!(err.contains("a drow cannot be a paladin"), "{err}");
        let folk = run(&["--character", "human,merchant"]).expect("parses");
        assert!(start(content.clone(), &folk).is_ok());
        // `--talents` names the creation picks, of the scenario's own character without one.
        let picks = &[
            "--character",
            "dwarf,warrior",
            "--talents",
            "sworn_foe:kobold,healthy,lean",
        ];
        let world = start(content.clone(), &run(picks).expect("parses")).expect("starts");
        let spec = &world.character().expect("a character").spec;
        assert_eq!(spec.talents, ["sworn_foe:kobold", "healthy", "lean"]);
        // The showcase's Tamsin is human: three (Versatile's one more).
        let own = run(&["--talents", "healthy,lean,pious"]).expect("parses");
        let world = start(content.clone(), &own).expect("starts");
        assert!(world.started_with_kit());
        let bad = run(&["--character", "dwarf,warrior", "--talents", "healthy"]);
        let err = start(content, &bad.expect("parses")).expect_err("too few");
        // A dwarf takes three: Old grudges' free Sworn foe besides everyone's two.
        assert!(err.contains("takes 3 at creation"), "{err}");
    }

    /// CI's release configuration looks for these words when it asks for the test world.
    #[test]
    fn a_scenario_that_is_not_there_is_refused_as_unknown() {
        let cli = Cli::try_parse_from(["ascmearc-cli", "dump", "--scenario", "nowhere"]);
        let Command::Dump(args) = cli.expect("parses").command else {
            panic!("expected dump");
        };
        let content = load_content(None, &[]).expect("content");
        let refused = start(content, &args.run).expect_err("refused");
        assert!(refused.contains("unknown scenario"), "{refused}");
    }

    /// `--mod` lays the example mod over the content, and its replay plays only with it.
    #[test]
    fn mods_are_laid_and_recorded() {
        let pride = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mods/pride_month");
        let content = load_content(None, std::slice::from_ref(&pride)).expect("loads");
        assert_eq!(content.mods()[0].id, "pride_month");
        let cli = Cli::try_parse_from(["ascmearc-cli", "dump", "--mod", "a", "--mod", "b"]);
        assert_eq!(cli.expect("parses").mods, [PathBuf::from("a"), "b".into()]);
        let err = load_content(None, &[pride.join("campaigns")]).expect_err("no mod.toml");
        assert!(err.contains("mod.toml"), "{err}");
    }

    fn sweep_args(branches: &str) -> sweep::SweepArgs {
        sweep::SweepArgs {
            seeds: 1,
            branches: Some(branches.into()),
            endless_depth: 1,
            areas: 1,
            talents: Some("treasure_hunter".into()),
            time: false,
            area_size: None,
        }
    }

    #[test]
    fn the_sweep_runs_on_a_branch() {
        let content = load_content(None, &[]).expect("content");
        assert!(sweep::command(&content, &sweep_args("depths")).is_ok());
    }

    #[test]
    fn the_sweep_refuses_an_unknown_branch() {
        let content = load_content(None, &[]).expect("content");
        assert!(sweep::command(&content, &sweep_args("nowhere")).is_err());
    }

    fn loot_args(talents: Option<&str>) -> LootArgs {
        LootArgs {
            source: "drop".into(),
            level: 5,
            rolls: 10,
            seed: 1,
            talents: talents.map(Into::into),
        }
    }

    #[test]
    fn the_loot_probe_runs() {
        let content = load_content(None, &[]).expect("content");
        assert!(loot_command(&content, &loot_args(None)).is_ok());
    }

    #[test]
    fn the_loot_probe_refuses_an_unknown_talent() {
        let content = load_content(None, &[]).expect("content");
        assert!(loot_command(&content, &loot_args(Some("no_such_talent"))).is_err());
    }

    #[test]
    fn a_talent_named_for_the_probes_finds_with_it() {
        let content = load_content(None, &[]).expect("content");
        let lucky = finder(&content, Some("treasure_hunter")).expect("a talent");
        assert_ne!(lucky, Finder::NONE);
    }

    fn gen_args(level: &str, edge: Option<&str>) -> GenArgs {
        GenArgs {
            level: level.into(),
            seed: 1,
            campaign: "showcase".into(),
            edge: edge.map(Into::into),
        }
    }

    #[test]
    fn gen_prints_a_generated_floor() {
        let content = load_content(None, &[]).expect("content");
        assert!(gen_command(&content, &gen_args("depths:2", None)).is_ok());
    }

    #[test]
    fn gen_prints_a_local_area() {
        let content = load_content(None, &[]).expect("content");
        assert!(gen_command(&content, &gen_args("local:49,23", None)).is_ok());
    }

    #[test]
    fn gen_prints_a_local_area_with_the_edges_asked() {
        let content = load_content(None, &[]).expect("content");
        let asked = gen_args("local:49,23", Some("E:way@17,W:road@20"));
        assert!(gen_command(&content, &asked).is_ok());
    }

    #[test]
    fn gen_refuses_a_malformed_edge() {
        for bad in [
            "E:way",
            "Q:way@3",
            "NE:way@3",
            "E:river@3",
            "E:way@3x2",
            "E:stream@3x4",
        ] {
            assert!(parse_edges(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_streams_edge_is_as_wide_as_it_says_or_one() {
        let streams = parse_edges("N:stream@40x2,S:stream@9").expect("streams");
        let widths: Vec<i32> = streams.iter().map(|p| p.width).collect();
        assert_eq!(widths, [2, 1]);
    }

    #[test]
    fn gen_refuses_a_level_that_is_not_generated() {
        let content = load_content(None, &[]).expect("content");
        assert!(gen_command(&content, &gen_args("hub", None)).is_err());
    }
}
