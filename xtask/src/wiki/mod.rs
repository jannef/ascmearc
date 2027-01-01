//! `cargo xtask wiki [--build | --check-links]`: the player wiki's generated tables.
//!
//! The wiki (`wiki/`, built with mdBook) is written by hand except for facts that live in data
//! or in a few constants of the rules. Those are written to `wiki/src/generated/*.md` from the
//! built-in content, and the pages pull them in with `{{#include generated/NAME.md}}`, so they
//! cannot drift. Output is deterministic. The generated files are not committed (CI and the
//! release workflow run this before `mdbook build wiki`); `--build` also runs `mdbook build wiki`,
//! and `--check-links` builds and then checks every link and anchor in the book (`links`).
//!
//! Layout: one module per wiki topic (`calendar`, `terrain`, `combat`, ...), each a set of
//! `pub(super) fn table(content: &Content) -> String` named with its file in the module's own
//! `TABLES` list; `util` holds the helpers two or more of them share. [`TOPICS`] lists the
//! modules' `TABLES`, one line per module.

mod abilities;
mod actions;
mod alignment;
mod allies;
mod altars;
mod animated;
mod background;
mod bodies;
mod burden;
mod calendar;
mod character;
mod chests;
mod class_guide;
mod combat;
mod companions;
mod craving;
mod creatures;
mod damage;
mod dialogue;
mod digging;
mod doors;
mod drops;
mod dungeons;
mod encounters;
mod ending;
#[cfg(test)]
mod examples;
mod experience;
mod faiths;
mod familiars;
mod fire;
mod gear_condition;
mod gems;
mod guild;
mod healing;
mod hearing;
mod herbs;
mod horoscope;
mod hunger;
mod install;
mod kits;
mod lands;
mod learning;
mod links;
mod loot_sources;
mod magic;
mod mana;
mod materials;
mod mimics;
mod miscast;
mod moons;
mod oaths;
mod objects;
mod offerings;
mod order;
mod outcomes;
mod overworld;
mod piety;
mod potions;
mod prayer;
mod profane;
mod purses;
mod recipes;
mod resources;
mod rooms;
mod scenarios;
mod schools;
mod scrolls;
mod searching;
mod services;
mod sight;
mod skills;
mod sky_events;
mod spells;
mod stains;
mod stats;
mod surprise;
mod swimming;
mod talents;
mod temperature;
mod templates;
mod terrain;
mod traps;
mod uniques;
pub(crate) mod util;
mod vision;
mod weapon_abilities;
mod weapon_skills;
mod weather;

use crate::workspace_root;
use ascmearc_simulation::content::Content;
use std::path::PathBuf;
use std::process::Command;

/// What to do with the generated files.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Write,
    Build,
    /// Build, then check every link in the built book.
    CheckLinks,
}

pub fn parse_mode(args: &[String]) -> Result<Mode, String> {
    match args {
        [] => Ok(Mode::Write),
        [a] if a == "--build" => Ok(Mode::Build),
        [a] if a == "--check-links" => Ok(Mode::CheckLinks),
        _ => Err("usage: cargo xtask wiki [--build | --check-links]".into()),
    }
}

fn generated_dir() -> PathBuf {
    workspace_root().join("wiki/src/generated")
}

pub fn run(mode: Mode) -> Result<(), String> {
    let content = ascmearc_assets::content().map_err(|e| format!("cannot load content: {e}"))?;
    let files = generate(&content);
    let dir = generated_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for (name, text) in &files {
        let path = dir.join(name);
        std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    println!("wiki: wrote {} files to {}", files.len(), dir.display());
    if mode != Mode::Write {
        build_book()?;
    }
    if mode == Mode::CheckLinks {
        let wiki = workspace_root().join("wiki");
        links::check(&wiki.join("src"), &wiki.join("book"))?;
    }
    Ok(())
}

fn build_book() -> Result<(), String> {
    let status = Command::new("mdbook")
        .current_dir(workspace_root())
        .args(["build", "wiki"])
        .status()
        .map_err(|e| {
            format!("cannot run mdbook ({e}); install it with `cargo install mdbook --locked`")
        })?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("mdbook exited with {status}"))
    }
}

/// One generated table: its text from the content.
type Table = fn(&Content) -> String;

/// Every topic's tables: one line per module that has a `TABLES` list, alphabetically like the
/// `mod` lines. A new table goes into its module's `TABLES` and touches nothing here; a new
/// module adds its `mod` line and one line here.
const TOPICS: &[&[(&str, Table)]] = &[
    abilities::TABLES,
    actions::TABLES,
    alignment::TABLES,
    allies::TABLES,
    altars::TABLES,
    animated::TABLES,
    background::TABLES,
    bodies::TABLES,
    burden::TABLES,
    calendar::TABLES,
    character::TABLES,
    chests::TABLES,
    class_guide::TABLES,
    combat::TABLES,
    companions::TABLES,
    craving::TABLES,
    creatures::TABLES,
    damage::TABLES,
    dialogue::TABLES,
    digging::TABLES,
    doors::TABLES,
    drops::TABLES,
    dungeons::TABLES,
    encounters::TABLES,
    ending::TABLES,
    experience::TABLES,
    faiths::TABLES,
    familiars::TABLES,
    fire::TABLES,
    gear_condition::TABLES,
    gems::TABLES,
    guild::TABLES,
    healing::TABLES,
    hearing::TABLES,
    herbs::TABLES,
    horoscope::TABLES,
    hunger::TABLES,
    install::TABLES,
    kits::TABLES,
    learning::TABLES,
    loot_sources::TABLES,
    magic::TABLES,
    lands::TABLES,
    mana::TABLES,
    materials::TABLES,
    mimics::TABLES,
    miscast::TABLES,
    moons::TABLES,
    oaths::TABLES,
    objects::TABLES,
    offerings::TABLES,
    outcomes::TABLES,
    overworld::TABLES,
    piety::TABLES,
    potions::TABLES,
    prayer::TABLES,
    profane::TABLES,
    purses::TABLES,
    recipes::TABLES,
    resources::TABLES,
    rooms::TABLES,
    scenarios::TABLES,
    schools::TABLES,
    scrolls::TABLES,
    searching::TABLES,
    services::TABLES,
    sight::TABLES,
    skills::TABLES,
    sky_events::TABLES,
    spells::TABLES,
    stains::TABLES,
    stats::TABLES,
    surprise::TABLES,
    swimming::TABLES,
    talents::TABLES,
    temperature::TABLES,
    templates::TABLES,
    terrain::TABLES,
    traps::TABLES,
    uniques::TABLES,
    vision::TABLES,
    weapon_abilities::TABLES,
    weapon_skills::TABLES,
    weather::TABLES,
];

/// The generated files: name and text, in a fixed order (the topics', in [`TOPICS`] order).
fn generate(content: &Content) -> Vec<(String, String)> {
    let mut files: Vec<(String, String)> = (TOPICS.iter().copied().flatten())
        .map(|(name, table)| (name.to_string(), table(content)))
        .collect();
    for (_, text) in &mut files {
        *text = format!(
            "<!-- Generated by `cargo xtask wiki` from the game's data. Do not edit. -->\n\n{text}"
        );
    }
    files
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::LazyLock;

    /// Every generated file, by its name, made once for the tests that read it.
    static GENERATED: LazyLock<Vec<(String, String)>> = LazyLock::new(|| generate(util::builtin()));

    /// `text` with links to wiki pages as their text (`[Spears](weapon-skills.md#...)` is
    /// `Spears`), as a reader reads it.
    pub(super) fn unlink(text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(open) = rest.find('[') {
            out.push_str(&rest[..open]);
            let after = &rest[open + 1..];
            let link = after.find("](").and_then(|mid| {
                let target_end = after[mid + 2..].find(')')? + mid + 2;
                let (name, target) = (&after[..mid], &after[mid + 2..target_end]);
                let wiki = target.contains(".md") && !target.contains(' ') && !name.contains('[');
                wiki.then_some((name, target_end + 1))
            });
            match link {
                Some((name, len)) => {
                    out.push_str(name);
                    rest = &after[len..];
                }
                None => {
                    out.push('[');
                    rest = after;
                }
            }
        }
        out.push_str(rest);
        out
    }

    /// Each class's page includes its level table once, by its anchor, so a class's prose sits
    /// in its one page.
    #[test]
    fn every_class_page_includes_its_table_once() {
        let content = util::builtin();
        let table = talents::class_levels(content);
        let overview = std::fs::read_to_string(workspace_root().join("wiki/src/classes.md"))
            .expect("classes.md");
        assert!(!overview.contains("{{#include generated/class-levels.md"));
        for class in content.classes() {
            let name = character::class_page(&class.id);
            let page = std::fs::read_to_string(workspace_root().join("wiki/src").join(&name))
                .unwrap_or_else(|_| panic!("{name}"));
            let anchored = table.contains(&format!("<!-- ANCHOR: {} -->", class.id));
            let include = format!("{{{{#include generated/class-levels.md:{}}}}}", class.id);
            assert_eq!(
                page.matches(&include).count(),
                usize::from(anchored),
                "{name}"
            );
            assert_eq!(
                page.matches("{{#include generated/class-levels.md").count(),
                1
            );
            // The template: the card first, then How to play, then the levels.
            let card = format!("{{{{#include generated/class-card.md:{}}}}}", class.id);
            assert_eq!(page.matches(&card).count(), 1, "{name}");
            let at = |s: &str| page.find(s).unwrap_or_else(|| panic!("{name}: {s}"));
            assert!(at(&card) < at("## How to play"), "{name}");
            assert!(at("## How to play") < at("## Levels"), "{name}");
            assert!(at("## Levels") < at(&include), "{name}");
        }
    }

    /// Only a status with a light (data/status/) says it sheds one.
    #[test]
    fn only_statuses_with_a_light_shed_one() {
        let content = util::builtin();
        let table = healing::status_effects(content);
        let rows = (table.lines()).filter(|l| l.starts_with("| <a id="));
        assert_eq!(rows.count(), content.status_defs().len());
        for def in content.status_defs() {
            // The tables group the statuses: each row found by its anchor.
            let start = format!(
                "| {} |",
                util::anchored(util::Term::Status, &def.id, &def.name)
            );
            let row = (table.lines())
                .find(|l| l.starts_with(&start))
                .unwrap_or_else(|| panic!("no row {start}"));
            assert_eq!(
                row.contains("shed light"),
                def.light.is_some(),
                "{}",
                def.id
            );
        }
    }

    /// Rows that define a term carry the anchor prose links to (`wiki/TERMS.md`).
    #[test]
    fn rows_have_anchors() {
        let files = &*GENERATED;
        let text = |name: &str| &files.iter().find(|(n, _)| n == name).expect("file").1;
        assert!(text("traps.md").contains("| <a id=\"trap-pit\"></a>Pit `^` |"));
        assert!(text("status-effects.md").contains("| <a id=\"status-bleeding\"></a>Bleeding |"));
        assert!(text("potions.md").contains("<a id=\"potion-of-healing\"></a>Potion of healing"));
        assert!(text("stats.md").contains("| <a id=\"stat-strength\"></a>Strength |"));
        assert!(
            text("weapon-abilities.md").contains("[Spears](weapon-skills.md#weapon-skill-spears)")
        );
    }

    /// Dēaþwīc has no last level: its row of odds holds for all, and its entrance, the one part of
    /// it that is always the same, has its own numbers.
    #[test]
    fn an_endless_branch_s_entrance_is_told_and_its_levels_have_no_last() {
        let files = &*GENERATED;
        let text = |name: &str| &files.iter().find(|(n, _)| n == name).expect("file").1;
        let odds = text("branch-odds.md");
        assert!(
            odds.contains("| Dēaþwīc, the entrance and every level under it |"),
            "{odds}"
        );
        let floors = text("dungeon-floors.md");
        let crag = "| Dēaþwīc | voronoi (the entrance) | 56×21 | 1 | strays alone |";
        assert!(floors.contains(crag), "{floors}");
        let places = text("dungeons.md");
        assert!(
            places.contains("; the entrance 30 per 1000 walkable cells, 5 to 12 |"),
            "{places}"
        );
    }

    /// What systems have affixes: every affix a row.
    #[test]
    fn the_systems_table_has_every_affix() {
        let content = util::builtin();
        let table = magic::systems(content);
        let rows = table.lines().filter(|l| l.starts_with("| ")).count() - 1;
        assert_eq!(rows, content.affixes().all().len(), "{table}");
    }

    /// The numbers the game keeps to itself are stated exactly: creatures, stats, speed,
    /// hearing, combat, diseases, and corpses.
    #[test]
    fn the_story_tables_list_every_line() {
        // Every line of every chapter of a story in the Ascmearc in its chapter's table, its
        // effects exact; the tiers' odds as the data has them.
        let content = util::builtin();
        let files = &*GENERATED;
        let text = |name: &str| {
            let file = format!("background-{name}.md");
            (files.iter().find(|(n, _)| *n == file))
                .unwrap_or_else(|| panic!("{file}"))
                .1
                .clone()
        };
        let b = content.view("ascmearc");
        for chapter in b.chapters() {
            let table = text(&chapter.id);
            for line in &chapter.lines {
                assert!(table.contains(&util::table_text(&line.text)), "{}", line.id);
            }
        }
        // The epilogue's chapters too.
        for chapter in b.epilogue() {
            let file = format!("epilogue-{}.md", chapter.id);
            let table = &(files.iter().find(|(n, _)| *n == file))
                .unwrap_or_else(|| panic!("{file}"))
                .1;
            for line in &chapter.lines {
                assert!(table.contains(&util::table_text(&line.text)), "{}", line.id);
            }
        }
        // Per kind, only the chapters that hold a sentence of it: the errand's are all
        // common, and a fateful roll in a chapter without a fateful sentence draws a rare one.
        let tiers = text("tiers");
        assert!(
            tiers.contains("| Uncommon | 12% | 64% | 0.96 | +1 to +3 | yes |"),
            "{tiers}"
        );
        assert!(
            tiers.contains("| Rare | 3% | 23.2% | 0.26 | +3 to +5 | no |"),
            "{tiers}"
        );
        assert!(
            tiers.contains("| Fateful | 0.5% | 2% | 0.02 | +5 to +8 | no |"),
            "{tiers}"
        );
        assert!(text("childhood").contains("[Strength](stats.md#stat-strength) +1 (worth +2)"));
        assert!(
            text("parents")
                .contains("| with [Family wealth](talents-origins.md#talent-family-wealth) |")
        );
        assert!(!text("road").contains("the Hall"), "never the test world's");
    }

    /// The topics' `TABLES` lists name each generated file once: two modules claiming one name
    /// would overwrite each other's table.
    #[test]
    fn every_file_name_is_registered_once() {
        let mut names: Vec<&str> = TOPICS.iter().copied().flatten().map(|t| t.0).collect();
        let count = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(
            names.len(),
            count,
            "a generated file name is in two TABLES lists"
        );
    }

    /// The lists of what flies, what swims, and what no web catches name templated creatures.
    #[test]
    fn the_trait_lists_name_templated_creatures() {
        let mut files = ascmearc_assets::files();
        let level = "campaigns/ascmearc/levels/drytorr.toml";
        let (_, text) = (files.under("campaigns/ascmearc/levels").into_iter())
            .find(|(path, _)| path.ends_with("drytorr.toml"))
            .expect("drytorr");
        let placed = "population = [\"bat+zombie\", \"toad+zombie\", ";
        let text = text.replacen("population = [", placed, 1);
        files.insert(level, &text);
        let content = Content::load(&files).expect("the fixture loads");
        let name = |id| &content.creature(content.creature_id(id).expect(id)).name;
        let (bat, toad) = (name("bat+zombie"), name("toad+zombie"));
        assert!(weather::fliers(&content).contains(bat));
        assert!(terrain::webs(&content).contains(bat));
        assert!(swimming::swim_rules(&content).contains(toad));
    }

    #[test]
    fn tables_are_deterministic() {
        assert_eq!(*GENERATED, generate(util::builtin()));
    }
}
