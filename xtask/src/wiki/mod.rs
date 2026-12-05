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
mod crafting;
mod craving;
mod creatures;
mod crystals;
mod damage;
mod dialogue;
mod digging;
mod doors;
mod drops;
mod dungeons;
mod enchanting;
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
mod mining;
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
mod spells;
mod stains;
mod stats;
mod surprise;
mod swimming;
mod talents;
mod temper;
mod temperature;
mod terrain;
mod traps;
mod uniques;
mod util;
mod vision;
mod weapon_abilities;
mod weapon_skills;
mod weather;

use crate::workspace_root;
use ascmearc_core::content::Content;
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
/// module adds its `mod` line and one line here (#2274).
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
    crafting::TABLES,
    craving::TABLES,
    creatures::TABLES,
    crystals::TABLES,
    damage::TABLES,
    dialogue::TABLES,
    digging::TABLES,
    doors::TABLES,
    drops::TABLES,
    dungeons::TABLES,
    enchanting::TABLES,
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
    mining::TABLES,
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
    spells::TABLES,
    stains::TABLES,
    stats::TABLES,
    surprise::TABLES,
    swimming::TABLES,
    talents::TABLES,
    temper::TABLES,
    temperature::TABLES,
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

    /// The generated files without their rows' anchors (`<a id="trap-pit"></a>Pit` is `Pit`) and
    /// with links to wiki pages as their text (`[Spears](weapon-skills.md#weapon-skill-spears)` is
    /// `Spears`), so the assertions read the tables as a reader does; `rows_have_anchors` checks
    /// the anchors and links.
    fn plain(content: &Content) -> Vec<(String, String)> {
        (generate(content).into_iter())
            .map(|(name, text)| (name, unlink(&strip_anchors(&text))))
            .collect()
    }

    fn strip_anchors(text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(at) = rest.find("<a id=\"") {
            out.push_str(&rest[..at]);
            let end = rest[at..].find("</a>").map_or(rest.len(), |e| at + e + 4);
            rest = &rest[end..];
        }
        out.push_str(rest);
        out
    }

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
    /// in its one page (#1171: the paladin and the bard had two sections; #1540: a page each).
    #[test]
    fn every_class_page_includes_its_table_once() {
        let content = ascmearc_assets::content().expect("content loads");
        let table = talents::class_levels(&content);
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
            // The template (#1536): the card first, then How to play, then the levels.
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
        let content = ascmearc_assets::content().expect("content loads");
        let table = healing::status_effects(&content);
        let rows = (table.lines()).filter(|l| l.starts_with("| <a id="));
        assert_eq!(rows.count(), content.status_defs().len());
        for def in content.status_defs() {
            // The tables group the statuses (#1558): each row found by its anchor.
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
        let content = ascmearc_assets::content().expect("content loads");
        let files = generate(&content);
        let text = |name: &str| &files.iter().find(|(n, _)| n == name).expect("file").1;
        assert!(text("traps.md").contains("| <a id=\"trap-pit\"></a>Pit `^` |"));
        assert!(text("status-effects.md").contains("| <a id=\"status-bleeding\"></a>Bleeding |"));
        assert!(text("potions.md").contains("<a id=\"potion-of-healing\"></a>Potion of healing"));
        assert!(text("stats.md").contains("| <a id=\"stat-strength\"></a>Strength |"));
        assert!(
            text("weapon-abilities.md").contains("[Spears](weapon-skills.md#weapon-skill-spears)")
        );
    }

    /// The line of `page` that starts with `start` must contain every fragment: a row that lists
    /// creatures is checked by the parts that stay, so a new creature edits no assertion (#473).
    fn row_has(page: &str, start: &str, fragments: &[&str]) {
        let line = page
            .lines()
            .find(|line| line.starts_with(start))
            .unwrap_or_else(|| panic!("no row {start:?} in {page}"));
        for fragment in fragments {
            assert!(line.contains(fragment), "{fragment:?} in {line}");
        }
    }

    /// The system effects (docs/design/affixes-systems.md) have their words and tier forms in
    /// the affix tables: the shipped files (#635), every tier on its ladder.
    #[test]
    fn system_affixes_have_words_in_the_tables() {
        let content = ascmearc_assets::content().expect("content loads");
        let prefixes = magic::prefixes(&content);
        let suffixes = magic::suffixes(&content);
        for row in [
            "| Tireless | maximum stamina | stamina | body armour, gloves, boots, rings, amulets | \
             1: +1 · 6: +1–2 · 12: +2 · 18: +2–3 · 24: +3 · 30: +3–4 · 36: +4 · 40: +4–5 | 60 |",
            "| Delving | digs faster | digging | body armour, gloves, tools | 2: 10–15% less time · \
             4: 14–19% less time · 8: 17–22% less time · 12: 21–26% less time · \
             16: 24–29% less time · 20: 28–33% less time · 24: 31–36% less time · \
             28: 35–40% less time · 32: 38–43% less time · 36: 42–47% less time · \
             40: 45–50% less time | 60 |",
            "| Mage-wrought | this armour's spell cost surcharge is lower, in points | \
             spell armour | body armour, helmets, shields | 2: 4 points less · 8: 7 points less · \
             14: 10 points less · 20: 13 points less · 26: 16 points less · 32: 20 points less · \
             40: 28 points less | 50 |",
            "| Heavy | adds dice of damage | extra damage | weapons, missile weapons, ammunition | \
             1: 1d2–1d3 · 4: 1d3–1d4 · 8: 1d4–1d5 · 12: 1d4–1d6 · 16: 1d5–1d6 · 20: 1d6–1d7 · \
             24: 1d6–1d8 · 28: 1d8–1d10 · 32: 1d12 · 36: 2d8 · 40: 2d10 | 100 |",
        ] {
            assert!(prefixes.contains(row), "{row}\nin\n{prefixes}");
        }
        for row in [
            "| of Thrift | every mana cost is lower | mana cost | helmets, cloaks, rings, amulets | \
             2: 4–5% less · 8: 6–7% less · 14: 8–9% less · 20: 10–11% less · 26: 12–13% less · \
             32: 14–16% less · 40: 18–22% less | 60 |",
            "| of Ease | weapon feats cost less stamina | stamina cost | weapons, missile weapons, \
             shields, gloves | 3: 1 less · 16: 1–2 less · 30: 2 less | 40 |",
            "| of Sustenance | hunger comes slower | hunger | body armour, cloaks, rings, amulets | \
             2: 8–10% slower · 4: 10–13% slower · 8: 12–15% slower · 12: 15–18% slower · \
             16: 17–20% slower · 20: 19–23% slower · 24: 21–25% slower · 28: 23–28% slower · \
             32: 26–30% slower · 36: 28–33% slower · 40: 30–35% slower | 60 |",
        ] {
            assert!(suffixes.contains(row), "{row}\nin\n{suffixes}");
        }
    }

    /// What systems have affixes (#637): every affix a row, with its system and the talents read
    /// beside it, named as the game names them.
    #[test]
    fn the_systems_table_has_every_affix() {
        let content = ascmearc_assets::content().expect("content loads");
        let table = magic::systems(&content);
        let rows = table.lines().filter(|l| l.starts_with("| ")).count() - 1;
        assert_eq!(rows, content.affixes().all().len(), "{table}");
        row_has(
            &table,
            "| of Thrift |",
            &["suffix", "Mana", "Frugal caster"],
        );
        row_has(&table, "| Tireless |", &["prefix", "Stamina", "Deep lungs"]);
        row_has(&table, "| of Fury |", &["Resources", "maximum rage"]);
        row_has(&table, "| Delving |", &["Digging", "Tunneler"]);
        row_has(&table, "| of the Eagle |", &["Skills", "Spot (a skill)"]);
    }

    /// The numbers the game keeps to itself are stated exactly (#264): creatures, stats, speed,
    /// hearing, combat, diseases, and corpses.
    #[test]
    fn the_story_tables_list_every_line() {
        // Every line of every chapter of a story in the Ascmearc in its chapter's table, its
        // effects exact; the tiers' odds as the data has them.
        let content = ascmearc_assets::content().expect("content loads");
        let files = generate(&content);
        let text = |name: &str| {
            let file = format!("background-{name}.md");
            (files.iter().find(|(n, _)| *n == file))
                .unwrap_or_else(|| panic!("{file}"))
                .1
                .clone()
        };
        let b = content.background().expect("stories");
        for chapter in b.chapters_for("ascmearc") {
            let table = text(&chapter.id);
            for line in &chapter.lines {
                assert!(table.contains(&format!("| `{}` |", line.id)), "{}", line.id);
            }
        }
        // The epilogue's chapters too.
        for chapter in b.epilogue_for("ascmearc") {
            let file = format!("epilogue-{}.md", chapter.id);
            let table = &(files.iter().find(|(n, _)| *n == file))
                .unwrap_or_else(|| panic!("{file}"))
                .1;
            for line in &chapter.lines {
                assert!(table.contains(&format!("| `{}` |", line.id)), "{}", line.id);
            }
        }
        // Per kind, only the chapters that hold a sentence of it (#2773): the errand's are all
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

    #[test]
    fn hidden_numbers_are_exact() {
        let content = ascmearc_assets::content().expect("content loads");
        let files = plain(&content);
        let text = |name: &str| &files.iter().find(|(n, _)| n == name).expect("file").1;
        let has = |name: &str, row: &str| {
            assert!(
                text(name).contains(row),
                "{row}\nin {name}:\n{}",
                text(name)
            );
        };
        // Creatures: stats with modifiers, Defence with its parts, attacks read through the
        // rules (the rat's Dexterity, the beetle's shell), speed, senses (the deer's listen
        // skill lowers its hearing from 5), and carrying limits.
        has(
            "creature-stats.md",
            "| Giant rat | 10 (+0) | 17 (+3) | 5 (\u{2212}3) | 1 (\u{2212}5) | 12 (+1) | \
             4 (\u{2212}3) |",
        );
        has("creature-levels.md", "| Giant rat | 1 | 5 | Common | - |");
        has("creature-levels.md", "| Deer | 1 | 2 |");
        // Rarity (#373): each type's tier, and the tiers' factors.
        has(
            "creature-levels.md",
            "| Kobold shaman | 4 | 40 | Very rare |",
        );
        row_has(
            text("creature-rarities.md"),
            "| Very rare | 10% | ",
            &["bog hag", "cinder elemental"],
        );
        has("creature-levels.md", "| Listen 30 |");
        has(
            "creature-defences.md",
            "| Giant rat | 5 | 13 (Dexterity +3) | - | - |",
        );
        has(
            "creature-defences.md",
            "| Cave beetle | 6 | 11 (Natural +1) | 3 (shell) | acid 50%, poison 25% |",
        );
        has(
            "creature-attacks.md",
            "| Giant rat | up close | bite | 1d4 piercing | +0 | 22–24 ×2 | 5 seconds | 1% filth \
             fever (unless resisted) |",
        );
        has(
            "creature-attacks.md",
            "| Kobold | up close | fists | 1d3\u{2212}1 bludgeoning | \u{2212}1 |",
        );
        has(
            "creature-senses.md",
            "| Cave bat | 2000 (3 seconds) | 8 cells, Darkvision | +4 | silent |",
        );
        has("creature-size.md", "| Cave bat | 500 g | Small |");
        has(
            "creature-senses.md",
            "| Deer | 1300 (4.6 seconds) | 12 cells, Normal | +5 | 50 |",
        );
        // The companion's nose and the growth table through the rules.
        has(
            "creature-senses.md",
            "| Hound | 1200 (5 seconds) | 10 cells, Low-light | \u{2212}4 | 40 |",
        );
        has("creature-size.md", "| yes, nose 6 cells |");
        has("companion-starts.md", "| Human | hound (1), boar (2) |");
        has("companion-growth.md", "| hound | 1 | 5 hp,");
        has(
            "familiar-starts.md",
            "| Human | cat (1), toad (1), hare (1) |",
        );
        has("familiar-growth.md", "| cat | 1 |");
        assert!(!text("creature-senses.md").contains("| You"));
        // Speed: yours first, then the quickest.
        assert!(
            text("speeds.md").contains(
                "|---|---:|---:|\n| You, whatever your race | 1000 | 6 seconds |\n| Cave bat | \
                 2000 | 3 seconds |"
            ),
            "{}",
            text("speeds.md")
        );
        // Stats: every score's modifier, the races' potentials, and what reads them.
        for row in [
            "| 1 | \u{2212}5 |",
            "| 10–11 | +0 |",
            "| 18–19 | +4 |",
            "| 40 | +15 |",
        ] {
            has("stat-modifiers.md", row);
        }
        has("potentials.md", "| Human | 24–26 | 24–26 |");
        has(
            "potentials.md",
            "| Half-orc | 40 | 38 | 40 | 12 | 15 | 12 |",
        );
        has("race-growth.md", "| Human | ×1.5 all | ×1.25 all | ×1.25 |");
        has(
            "race-growth.md",
            "| Half-orc | ×2.5 St, Dx, To; else ×1 | ×1.25 all | ×1.25 |",
        );
        has(
            "race-growth.md",
            "| Half-elf | ×1.5 In, Wi, Pr; else ×1 | ×1 | ×1 |",
        );
        has("race-growth.md", "| Dwarf | ×1 | ×1 | ×1 |");
        has("potentials.md", "| Dwarf | 17 | 13 | 19 |");
        has(
            "stat-uses.md",
            "| Presence | shop prices: 3% in your favour for each point",
        );
        has("stat-uses.md", "checks against brain fever");
        // Stat training: the price by score and past the potential, the odds, the pace.
        has(
            "stat-prices.md",
            "| 14 | 160 | 320 | 640 | 1120 | 1760 | 2560 | 3520 | 75 |",
        );
        has("stat-odds.md", "| the price | 50% |");
        has("stat-odds.md", "| under a quarter | 0% |");
        has("stat-pace.md", "| 1 | 49 | 62 | 80 | 198 |");
        // The deeds that cost marks, and the drop by score.
        has(
            "stat-losses.md",
            "| Toughness | each hit point lost to starvation | a mark, 50 % of the time |",
        );
        has(
            "stat-losses.md",
            "| Presence | being caught stealing | 20 marks |",
        );
        has("stat-losses.md", "| 14 | 75 | −19 |");
        // Hearing: loudness where made and how far it carries, how sound fades, what muffles,
        // the check, and its chances (the design's §5.1 examples).
        has(
            "noises.md",
            "| Your step onto normal ground | footsteps | 60 | 5 cells (4 diagonally) |",
        );
        has(
            "noises.md",
            "| An alarm trap going off | a bell ring | 300 | 29 cells (21 diagonally) |",
        );
        has("hearing-check.md", "| 10 or more | loud | its cell |");
        has(
            "hearing-chances.md",
            "| Untrained (60) | 100% (68.8%) | 95.8% (38.2%) |",
        );
        has("noises.md", "| Kicking a door | banging | 100 |");
        has("sound-travel.md", "loses 10 loudness for every cell");
        has("sound-travel.md", "farther than 30 cells");
        has("muffling.md", "| Closed door | 30 | 3 more cells |");
        // Combat: the soak, the parts of the to-hit, how hurt creatures look, regeneration.
        has("protection.md", "| 3 | 2–3 | 2.5 |");
        has("protection.md", "| 20 | 10–20 | 15 |");
        has(
            "to-hit.md",
            "main hand \u{2212}4, off hand \u{2212}8 to hit",
        );
        has(
            "to-hit.md",
            "| A weapon not made for throwing | - | - | \u{2212}4 to hit |",
        );
        has("health.md", "| Lightly wounded | 41–59 | 9–11 |");
        has("health.md", "| Nearly dead | 1–10 | 1–2 |");
        has("regeneration.md", "max(60, 360 − 12 × Toughness)");
        // Diseases: each check's difficulty and odds by score (an average 10 as in the
        // diseases table), and what fresh corpses do.
        has(
            "disease-checks.md",
            "| Filth fever | Toughness | 13 | 31.2% | 38.2% | 45.8% | 54.2% |",
        );
        has(
            "corpse-effects.md",
            "| Cave beetle corpse | 60 Toughness marks | \"Crunchy.\" |",
        );
        has(
            "corpse-effects.md",
            "| Deer corpse | +1000 nutrition; heals 1d6 hit points |",
        );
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

    #[test]
    fn tables_are_deterministic_and_list_the_data() {
        let content = ascmearc_assets::content().expect("content loads");
        let files = plain(&content);
        assert_eq!(generate(&content), generate(&content));
        let text = |name: &str| &files.iter().find(|(n, _)| n == name).expect("file").1;
        assert!(text("calendar.md").contains("| 4 | Rainmoon | Wood |"));
        let traps = text("traps.md");
        assert!(
            traps.contains("| Fireball trap `^` | A blast 2 cells around it"),
            "{traps}"
        );
        assert!(
            traps.contains("| 1d4 fire | once | Explosion, very loud (150) |"),
            "{traps}"
        );
        assert!(traps.contains("| Pit `^` |") && !traps.contains("to_hit"));
        let by_danger = text("trap-damage.md");
        assert!(
            by_danger.contains("| Trap | 0–2 | 3–5 | 6–9 | 10–14 | 15–21 | 22–29 | 30+ |")
                && by_danger.contains(
                    "| [Fireball trap](#trap-fireball) | 1d4 fire | 2d4 fire | 2d6 fire | \
                     3d6 fire | 4d6 fire | 6d6 fire | 8d6 fire |"
                ),
            "{by_danger}"
        );
        let scrolls = text("scrolls.md");
        assert!(
            scrolls.contains("| Scroll of fireball `?` | Casts Fireball a rung up its ladder"),
            "{scrolls}"
        );
        assert!(
            scrolls.contains(
                "| 6d6 fire | 10 cells | Explosion, very loud (150) | item level 6, frequency 20 | 200 gold |"
            ),
            "{scrolls}"
        );
        assert!(
            scrolls
                .contains("| Scroll of lightning `?` | Casts Lightning bolt 2 rungs up its ladder"),
            "{scrolls}"
        );
        assert!(
            scrolls.contains("| 8d6 electricity | 8 cells |"),
            "{scrolls}"
        );
        assert!(
            scrolls.contains("| Scroll of identify `?` | Casts Identify at its base"),
            "{scrolls}"
        );
        assert!(scrolls.contains("| an item you carry |"), "{scrolls}");
        assert!(
            scrolls.contains("| Scroll of light `?` | Casts Light at its base"),
            "{scrolls}"
        );
        let potions = text("potions.md");
        assert!(
            potions.contains(
                "| Potion of healing `!` | heal | 2d8 hit points back at once, never past your \
                 maximum; ends Bleeding | spills uselessly; range 3 | red (`#c83c3c`) | 15 Toughness | item \
                 level 1, frequency 60 | 40 gold |"
            ),
            "{potions}"
        );
        assert!(
            potions.contains("| Murky draught `!` | harm | 2 degrees of Poisoned"),
            "{potions}"
        );
        assert!(
            potions.contains("| shatters into Drowse (rung 0): radius 1, Drowsy 2; range 6 |"),
            "{potions}"
        );
        assert!(
            text("lights.md")
                .contains("| You, while Lit | 6 cells | visible | 235, 235, 250, 0 | 236 |")
        );
        assert!(!text("lights.md").contains("Spell circle"));
        assert!(text("status-effects.md").contains("You shed light 6 cells around you"));
        assert!(
            text("moons.md").contains(
                "| Moon | 30 days | standard | about 17% of full light | 1 Frostmere, Year 1 |"
            ),
            "{}",
            text("moons.md")
        );
        assert!(
            text("overworld-sight.md").contains("| Night, a full moon high in the sky | 4 cells |")
        );
        assert!(
            text("overworld-sight.md").contains("| Night, a half moon high in the sky | 3 cells |")
        );
        assert!(
            text("vision.md")
                .contains("| Darkvision | 40 of 255 (15.7% of full light) | 5 cells |")
        );
        assert!(text("terrain-overworld.md").contains("| Road | `·` | 20 minutes |"));
        assert!(text("terrain-local.md").contains("| Still water | `~` | yes | no | 12 seconds |"));
        assert!(text("terrain-local.md").contains("| 12 seconds | very loud, 200% |"));
        assert!(text("terrain-local.md").contains("muffles sound by 30"));
        assert!(
            text("terrain-local.md")
                .contains("kicked in, it breaks and is gone to the ground it stood on")
        );
        assert!(
            text("doors.md").contains("| Closed door | 30 | 10% | 20% | 30% | 33% |"),
            "{}",
            text("doors.md")
        );
        assert!(text("keys.md").contains("| Skeleton key | `(` | every lock |"));
        assert!(text("keys.md").contains("| Iron key | `(` | locks named `pantry` |"));
        let picking = text("lock-picking.md");
        assert!(
            picking.contains("| A lock of the usual difficulty | 14 | 45.8% | 61.8% |"),
            "{picking}"
        );
        assert!(
            picking.contains("| Usual, on the Depths 8 (danger 8) | 21 |"),
            "{picking}"
        );
        assert!(
            text("footsteps.md")
                .contains("| Very loud, 200% | Still water, running water, shallow water |")
        );
        let rooms = text("special-rooms.md");
        for row in [
            "| Shadowed room | \"The light seems to drain away here.\" | All light is drained to \
             30% of what it would be. |",
            "| Echoing hall | \"Your footsteps echo loudly.\" | Every noise made in it is twice as \
             loud, and so carries farther. |",
            "| Hushed chamber | \"A deep hush fills this room.\" | Every noise made in it is two \
             fifths as loud. |",
            "| Sanctuary | \"You feel at peace here.\" | A faint warm glow lights it. Wounds heal \
             three times as fast. Mana comes back three times as fast. Creatures hostile to you \
             do not step in. |",
            "| Flooded room | \"The floor here is flooded.\" | Its floor is shallow water. |",
        ] {
            assert!(rooms.contains(row), "{row}\n{rooms}");
        }
        assert!(text("footsteps.md").contains("grass"));
        assert!(text("objects.md").contains(
            "| Dagger | `)` | melee weapons | steel | 450 g | 30 gold | no | Main hand or off hand |"
        ));
        // Objects of several parts list them all, the main one first; names show the gems and
        // precious metals.
        let objects = text("objects.md");
        assert!(
            objects.contains("| Long sword | `)` | melee weapons | steel blade, leather grip |")
        );
        assert!(
            objects
                .contains("| Gold and ruby amulet | `\"` | amulets | gold chain, ruby setting |")
        );
        assert!(text("materials.md").contains("| Ruby (precious) | - | `#d3213b` | 100% | ×1 |"));
        assert!(!text("material-arms.md").contains("| Ruby |"));
        assert!(text("material-wear.md").contains("| Ruby | 100% | 100% | 100% |"));
        assert!(text("material-work.md").contains(
            "| Ruby | +4 | +0 | gold and ruby amulets, loose gems, and items set with one |"
        ));
        // Material stock (#1332, #1349): the form word, the unit, and the profession by group
        // or by the material's own row.
        let pieces = text("pieces.md");
        assert!(pieces.contains(
            "| Steel | metal | steel ingot | 1 | 500 g | 1 gold | Metalcraft (Strength) |"
        ));
        assert!(pieces.contains(
            "| Amber | resin | lump of amber | 1 | 200 g | 3 gold | Jewelcraft (Dexterity) |"
        ));
        assert!(pieces.contains(
            "| Leather | hide | leather hide | 8 | 1.4 kg | 8 gold | Woodcraft (Dexterity) |"
        ));
        assert!(pieces.contains("| Flint | stone | block of flint | 1 |"));
        assert!(pieces.contains("| Fur | hide | fur pelt | 8 |"));
        // Crafting (#1333): who works what, the work, the salvage odds.
        assert!(
            text("crafting-groups.md").contains("| Gems | loose gems | Jewelcraft | Dexterity |")
        );
        assert!(text("salvage.md").contains("Salvaging takes 600 seconds (10 minutes)."));
        // Materials (#193, #194): their properties on steel's scale, how often they are found,
        // what each item may be made of, and a long sword and chain mail in each metal.
        assert!(text("materials.md").contains("| Bronze | metal | `#cd7f32` | 112% | ×0.8 |"));
        assert!(text("material-arms.md").contains("| Bronze | +0 / −1 | 80% | 100% |"));
        assert!(text("material-wear.md").contains("| Bronze | 40% | 80% | 80% |"));
        assert!(
            text("material-work.md")
                .contains("| Bronze | −1 | +0 | bronze keys, minster reliquaries |")
        );
        assert!(text("material-finds.md").contains(
            "| Steel | 1 | 300 (common) | +60 | 20 (rare) | +15 | good | good | good | good |"
        ));
        assert!(text("material-finds.md").contains(
            "| Tin | 1 | 300 (common) | −20 | 200 (common) | −15 | odd | poor | good | good |"
        ));
        // #1191: a long sword is steel nine times in ten at depth 1; orcs favour bone.
        assert!(text("material-finds.md").contains(
            "| Mithril | 20 | 10 (very rare) | +8 | 5 (very rare), from level 24 | +3 |"
        ));
        assert!(text("material-odds.md").contains("| Long sword | 1 | 90% |"));
        assert!(text("material-tribes.md").contains("| Orcs | bone 55%, iron 15% |"));
        let construction = text("construction.md");
        assert!(construction.contains("| Long sword | steel | any metal, dragonbone |"));
        assert!(construction.contains("| Gold ring | gold | any material |"));
        assert!(!construction.contains("| Rock |"));
        assert!(text("variants.md").contains("| Bronze | 2 kg | +0 / −1 | 1d9 | 65 gold |"));
        // #1444: adamantium rolls a die more, doubles a shield's Defence, steel armour's PV.
        let fighting = text("fighting-metals.md");
        assert!(
            fighting.contains("| Long sword | 1d9 | 2d9+1 |"),
            "{fighting}"
        );
        assert!(fighting.contains("| Suit of plate armour | Protection 6 | Protection 12 |"));
        assert!(fighting.contains("| Tower shield | Defence 3 | Defence 6 |"));
        // Gems: their worth and how often they are found, the sizes and cuts, and ornaments.
        assert!(text("gems.md").contains("| Diamond | `#e8f4ff` | 400 gold | 1.9% |"));
        assert!(text("gem-sizes.md").contains("| Small (plain) | ×1 | 1 g | 33.3% |"));
        assert!(text("gem-cuts.md").contains("| Uncut (never set in an item) | ×0.25 | 45% |"));
        let ornaments = text("ornaments.md");
        assert!(ornaments.contains("| Rings | as its setting, in its gem's colour | 35% |"));
        assert!(ornaments.contains("as their tip instead: ironwood staves, quarterstaves."));
        assert!(text("objects.md").contains("| Gem | `*` | gems | its gem | 1–4 g | its gem's |"));
        // Fighting styles: their configurations, values, and the classes' starting ones.
        let styles = text("styles.md");
        for row in [
            "| Duelist | A one-handed weapon, the other hand empty | any | melee |",
            "| Great Weapon | A two-handed weapon | any but staves | melee |",
            "| Staff Fighter | A two-handed weapon | Staves | melee |",
            "| Marksman | Shooting a missile weapon | Bows, Crossbows, Slings | missile |",
        ] {
            assert!(styles.contains(row), "{row}\n{styles}");
        }
        let benefits = text("style-benefits.md");
        assert!(benefits.contains("main hand strikes at **−4** to hit and the off hand at **−8**"));
        assert!(
            benefits.contains("| 10 | - | −3 | −7 |")
                && benefits.contains("| 90 | +2 | none | none |")
        );
        assert!(
            benefits.contains("| 80 | +6 | +1 roll | 15% less |"),
            "{benefits}"
        );
        assert!(text("classes.md").contains("| Twin Blades 10 or Duelist 10 |"));
        // Weapon abilities: the weapon skills' and the styles' apart, exactly.
        let weapon = text("weapon-abilities.md");
        assert!(
            weapon.contains(
                "| Deep cut | Daggers and knives, Short blades, Long blades, Great blades | 50 |"
            ),
            "{weapon}"
        );
        assert!(!weapon.contains("| Rend |"));
        let style = text("style-abilities.md");
        assert!(
            style.contains("| Rend | Twin Blades | 40 | triggered |"),
            "{style}"
        );
        assert!(style.contains("| Pinned on the one you struck, 1d3 degrees (one roll) |"));
        assert!(style.contains("Staggered on your attacker, 1 degree"));
        // The caster styles are the schools page's (where a spell is cast from).
        assert!(!style.contains("Spell guard") && !styles.contains("Sniper"));
        let casters = text("caster-style-benefits.md");
        assert!(
            casters.contains("| 50 | +2 | +2 | 1 wider | +1 cell |")
                && casters.contains("| 40 | +2 | - | - | +1 |"),
            "{casters}"
        );
        let caster_abilities = text("caster-style-abilities.md");
        assert!(
            caster_abilities.contains("| Spell guard | Battle caster | 40 | triggered |")
                && !caster_abilities.contains("Sniper"),
            "{caster_abilities}"
        );
        assert!(
            !text("weapon-skills.md").contains("Duelist"),
            "styles have their own tables"
        );
        assert!(text("objects.md").contains(
            "| Arrow | `/` | missiles | iron head, wood shaft | 30 g | 1 gold | yes | Missiles |"
        ));
        assert!(text("objects.md").contains("| Left ring or right ring |"));
        assert!(text("objects.md").contains("| Main hand (both hands) |"));
        assert!(
            text("objects.md")
                .contains("| Apple | `%` | food | plant matter | 150 g | 1 gold | yes | - |")
        );
        assert!(
            text("objects.md").contains("| Rock | `*` | miscellaneous | stone | 800 g | nothing |")
        );
        let shops = text("shops.md");
        assert!(
            shops.contains(
                "| Armourer | Grimbold's Armoury | shields, body armour, helmets, cloaks, gloves, and \
                 boots | shields, body armour, helmets, cloaks, gloves, boots, and materials | 130% of the \
                 worth | 40% of the worth |"
            ),
            "{shops}"
        );
        let equipment = text("equipment.md");
        assert!(
            equipment.contains("| `a` | Head | Leather cap, iron helm, great helm | 6 seconds |"),
            "{equipment}"
        );
        assert!(equipment.contains(
            "| `c` | Body | Padded coat, leather jerkin, studded leather jerkin, chain mail shirt, \
             suit of scale mail, suit of banded mail, suit of plate armour, suit of full plate, \
             patched smock, reed kilt,"
        ));
        // Weapons by skill, then value, then name (the staves last among the melee skills).
        // Shields fit either hand (two-shield fighting, #611), after the weapons.
        assert!(equipment.contains(
            ", quarterstaff (both hands), ironwood staff (both hands), buckler, small shield, \
             large shield, tower shield |"
        ));
        assert!(equipment.contains(
            "| `f` | Off hand | Knife, stiletto, dagger, short sword, hand axe, buckler, "
        ));
        assert!(equipment.contains(
            "| `k`, an aristocrat's `n` | Missile weapon | Short bow (shoots arrows), long war bow (shoots arrows), \
             composite bow (shoots arrows), crossbow (shoots crossbow bolts), heavy crossbow \
             (shoots crossbow bolts), sling (shoots sling stones), wand of burning hands, wand of \
             magic missile, wand of drowse, wand of scorching ray, wand of web, wand of shatter, wand of bind, wand of fireball, \
             wand of lightning bolt, rod of terror, rod of digging, rod of sleep, rod of teleport \
             other, any other weapon, and anything made for throwing |"
        ));
        assert!(equipment.contains(
            "| `l`, an aristocrat's `o` | Missiles | Brittle arrow, brittle bolt, sling stone, arrow, crossbow bolt, \
             flaming arrow | 6 seconds |"
        ));
        let fletching = text("fletching.md");
        assert!(
            fletching.contains("| Time | 10 minutes | 5 minutes |"),
            "{fletching}"
        );
        assert!(
            fletching
                .contains("| Made, up to 3 short | half the count, rounded up | 2 times that |"),
            "{fletching}"
        );
        assert!(equipment.contains(
            "| `m`, an aristocrat's `p` | Tool | Long-stemmed pipe, lantern, pick-axe, mattock | 6 seconds |"
        ));
        let digging = text("digging.md");
        assert!(
            digging.contains(
                "| Wall | Glyph | Hardness | With a pick-axe | With a mattock | A fireball breaks \
                 it | Becomes |"
            ),
            "{digging}"
        );
        assert!(
            digging.contains("| Stone wall | `#` | 600 | 6 minutes | 4 minutes | yes | rubble |")
        );
        assert!(
            digging.contains("| Granite | `#` | 3000 | 30 minutes | 20 minutes | no | rubble |")
        );
        let strength = text("digging-strength.md");
        assert!(strength.contains("| 18 |"), "{strength}");
        assert!(strength.contains("With a pick-axe, at a normal pace."));
        let launchers = text("launchers.md");
        assert!(
            launchers.contains(
                "| Long war bow | 1d8+2 | 22–24 | ×3 | 14 | 15 cells | Brittle arrows, arrows, flaming arrows | 6.6 \
                 seconds |"
            ),
            "{launchers}"
        );
        // A crossbow's shot and reload, 1000 and 1000; a heavy crossbow's windlass, 1500 more.
        assert!(
            launchers.contains("| 12 seconds (reloading) |")
                && launchers.contains("| 15 seconds (reloading) |"),
            "{launchers}"
        );
        let ammunition = text("ammunition.md");
        assert!(
            ammunition.contains(
                "| Flaming arrow | Short bow, long war bow, composite bow | never | burns as a \
                 burning arrow for 1 minute, lighting 5 cells around |"
            ),
            "{ammunition}"
        );
        assert!(ammunition.contains("| Arrow | Short bow, long war bow, composite bow | 30% |"));
        assert!(ammunition.contains("| Dagger | 1d4 | 20–24 | ×2 | 5 cells | never |"));
        assert!(ammunition.contains("| Rock | 1d3 |"));
        let actions = text("actions.md");
        assert!(
            actions.contains(
                "| Wielding something, or putting it away: Main hand, off hand, third hand, tail | 1000 | 6 seconds |"
            ),
            "{actions}"
        );
        assert!(
            actions
                .contains("| Putting something on, or taking it off: Body | 3000 | 18 seconds |")
        );
        let abilities = text("abilities.md");
        assert!(
            abilities.contains(
                "| Shield bash | Weapon skills | everyone (usable with a shield in hand) | a \
                 direction | Strike someone next to you with the shield you hold. | 6 seconds |"
            ),
            "{abilities}"
        );
        assert!(
            abilities.contains(
                "| Steal | Skills | everyone trained in Steal | a direction | Lift a purse or a \
                 trinket from someone next to you who is not hostile; caught, they turn on you. | \
                 6 seconds |"
            ),
            "{abilities}"
        );
        assert!(
            abilities.contains(
                "| Pick lock | Skills | everyone trained in Open lock | a direction | Open a \
                 locked door next to you without its key. | 12 seconds |"
            ),
            "{abilities}"
        );
        assert!(
            abilities.contains(
                "| Disarm a trap | Skills | everyone trained in Disable device | a direction | Take \
                 apart a trap you know of next to you; a clumsy try sets it off. | 12 seconds |"
            ),
            "{abilities}"
        );
        assert!(!abilities.contains("| Disable device |"), "{abilities}");
        // Stepping past a known trap: 2d12 + dodge + 2 against the trap's difficulty (#2582): an
        // arrow trap (14) at dodge 0 is 89 of 144, at +2 108, at +4 123.
        let avoid = text("trap-avoid.md");
        assert!(
            avoid.contains("| Arrow trap | 14 | 61.8% | 75% | 85.4% |"),
            "{avoid}"
        );
        assert!(
            avoid.contains("| Teleport trap | 18 | 31.2% | 45.8% | 61.8% |"),
            "{avoid}"
        );
        // Disarming: an arrow trap (14) at Dexterity 10 is 66 of 144 rolls, set off by 36 (a
        // natural 9 or less); at Dexterity 14 (+2) 89 and 21; with Disable device 100 (+8 more)
        // all but a natural 2 or 3 (short of 14), and never set off.
        let disarm = text("trap-disarm.md");
        assert!(
            disarm.contains(
                "| Arrow trap | 14 | 45.8% disarmed, 25% set off | 61.8% disarmed, 14.6% set off | \
                 97.9% disarmed, 0% set off |"
            ),
            "{disarm}"
        );
        assert!(text("materials.md").contains("| Steel | metal | `#a8b0b8` | 100% | ×1 |"));
        assert!(text("material-arms.md").contains("| Steel | +0 / +0 | 100% | 100% |"));
        assert!(text("material-wear.md").contains("| Steel | 20% | 10% | 95% |"));
        assert!(
            text("material-work.md").contains(
                "| Steel | +0 | +0 | knives, stilettos, daggers, short swords, scimitars,"
            )
        );
        assert!(text("pack.md").contains("| Your own weight | 70 kg |"));
        let burden = text("burden.md");
        for row in [
            "| Unburdened | up to a third of your limit | 6 seconds (as usual) | all of it | as \
             loud as ever |",
            "| Burdened | up to two thirds | 7.5 seconds (×1.25) | at most +3 | ×1.25 as loud |",
            "| Strained | up to your limit | 9 seconds (×1.5) | at most +1 | ×1.5 as loud |",
            "| Overloaded | more than your limit | 9 seconds (×1.5); you cannot move | nothing | - |",
        ] {
            assert!(burden.contains(row), "{row} in {burden}");
        }
        let races = text("burden-races.md");
        assert!(races.contains("| Halfling | Small | ×0.75 | slowed, louder, less nimble |"));
        assert!(races.contains("| Dwarf | Medium | ×1 | no penalty at all |"));
        let examples = text("burden-examples.md");
        assert!(examples.contains("| Human, St 10 To 10 | 45 kg | 15 kg | 30 kg | 45 kg |"));
        assert!(
            examples.contains("| Halfling, St 8 To 12 | 31.5 kg | 10.5 kg | 21 kg | 31.5 kg |")
        );
        assert!(examples.contains("| Half-orc, St 16 To 14 | 69 kg | 23 kg | 46 kg | 69 kg |"));
        assert!(text("stats.md").contains("| Strength | `St` |\n| Dexterity | `Dx` |"));
        assert!(text("stats.md").contains("| Presence | `Pr` |"));
        assert!(text("genders.md").contains("| Female | Dexterity +1 |"));
        // Skills: what each does and trains on, what the passive ones give by value, who trains
        // them as dice, and the provisional increase curve.
        let skills = text("skills.md");
        assert!(
            skills.contains(
                "| Dodging | passive | Rolling, diving, and twisting out of harm's way. | a Dodge \
                 bonus to Defence; avoiding a known trap you step onto; a softer fall into a pit or through a floor | dodging an attack or a known trap (40%) |"
            ),
            "{skills}"
        );
        assert!(skills.contains("| Swim | read by rules |"));
        assert_eq!(skills.matches("\n| ").count(), 1 + 32, "{skills}");
        // Checked by skill, benefit, and value column, so a row added elsewhere changes nothing.
        let benefits = text("skill-benefits.md");
        let benefit = |value: &str, column: &str| -> String {
            let (skill, what) = column.split_once(": ").expect("Skill: benefit");
            let mut rows: Vec<Vec<String>> = Vec::new();
            let mut last = String::new();
            for l in benefits.lines().filter(|l| l.starts_with('|')) {
                let mut r: Vec<String> = (l.trim().trim_matches('|').split('|'))
                    .map(|c| c.trim().to_string())
                    .collect();
                // A skill's later rows leave its name out: its first row's link names it.
                if r[0].is_empty() {
                    r[0] = last.clone();
                } else if let Some(name) = r[0].strip_prefix('[') {
                    r[0] = name.split(']').next().unwrap_or_default().to_string();
                }
                last = r[0].clone();
                rows.push(r);
            }
            let at = rows[0]
                .iter()
                .position(|h| h == value)
                .unwrap_or_else(|| panic!("no column {value} in {benefits}"));
            let row = rows
                .iter()
                .find(|r| r[0] == skill && r[1] == what)
                .unwrap_or_else(|| panic!("no row {column} in {benefits}"));
            row[at].to_string()
        };
        let foraging = text("foraging.md");
        assert!(
            foraging.contains("A forage takes 10 minutes."),
            "{foraging}"
        );
        assert!(
            foraging.contains(
                "| forest | 40% | `1d3` | handful of berries 27.3%, handful of hazelnuts 27.3%, \
                 mushroom 27.3%, angelica root 9.1%, apple 9.1% |"
            ),
            "{foraging}"
        );
        assert_eq!(benefit("100", "Appraise: identifying, each hour"), "12%");
        assert_eq!(benefit("100", "Athletics: speed"), "+5%");
        assert_eq!(
            benefit("100", "Balance: rough ground's extra cost"),
            "\u{2212}60%"
        );
        assert_eq!(benefit("100", "Bluff: your feint roll"), "+3");
        assert_eq!(benefit("100", "Bluff: talking past's difficulty"), "+8");
        assert_eq!(benefit("100", "Concentration: mana pool"), "+5 mana");
        assert_eq!(benefit("100", "Decipher script: reading scrolls"), "+8");
        assert_eq!(benefit("100", "Negotiation: prices"), "20% better");
        assert_eq!(benefit("100", "Decipher script: learning"), "30");
        assert_eq!(benefit("100", "Swim: wading's extra cost"), "\u{2212}60%");
        assert_eq!(benefit("100", "Dodging: Dodge"), "+5");
        assert_eq!(benefit("200", "Appraise: identifying, each hour"), "20%");
        assert_eq!(
            benefit("200", "Balance: rough ground's extra cost"),
            "\u{2212}100%"
        );
        assert_eq!(benefit("200", "Bluff: your feint roll"), "+5");
        assert_eq!(benefit("200", "Bluff: talking past's difficulty"), "+12");
        assert_eq!(benefit("200", "Decipher script: reading scrolls"), "+12");
        assert_eq!(benefit("200", "Dodging: Dodge"), "+9");
        assert_eq!(benefit("50", "Dodging: avoiding a known trap"), "+3");
        assert_eq!(benefit("100", "Dodging: avoiding a known trap"), "+5");
        assert_eq!(benefit("200", "Dodging: avoiding a known trap"), "+7");
        assert_eq!(benefit("10", "Dodging: a fall's damage"), "—");
        assert_eq!(benefit("50", "Dodging: a fall's damage"), "\u{2212}1");
        assert_eq!(benefit("200", "Dodging: a fall's damage"), "\u{2212}4");
        // Dodging's steps one by one, interleaved (#2829).
        let dodging = text("skill-dodging.md");
        let rows: Vec<&str> = (dodging.lines())
            .filter(|l| {
                l.strip_prefix("| ")
                    .is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit()))
            })
            .collect();
        assert_eq!(
            rows[..6],
            [
                "| 10 | avoiding a known trap | +1 |",
                "| 15 | a fall's damage | \u{2212}1 |",
                "| 20 | Dodge | +1 |",
                "| 30 | avoiding a known trap | +2 |",
                "| 40 | Dodge | +2 |",
                "| 50 | avoiding a known trap | +3 |",
            ]
        );
        assert_eq!(rows.len(), 20, "{dodging}");
        assert_eq!(rows.last(), Some(&"| 200 | Dodge | +9 |"));
        // Treating oneself: the difficulty and odds of each ailment.
        let heal = text("heal-targets.md");
        assert!(
            heal.contains("| Bleeding (1 degree) | 8 | 85.4% | 100% | it stops |"),
            "{heal}"
        );
        assert!(heal.contains("| Grave rot | 15 |"), "{heal}");
        // Stealing: the odds by the thief's edge, a contest of even dice.
        // Noticing: the design's per-look odds (stealth.md §4.7): an untrained pair in the dark,
        // 93% at 3 cells; a level-1 thief beside a goblin in the dark, 31%.
        let noticing = text("noticing.md");
        assert!(
            noticing.contains("| dark | 100% | 93.1% | not seen |"),
            "{noticing}"
        );
        assert!(
            noticing.contains("| dark | 31.2% | 10.4% | not seen |"),
            "{noticing}"
        );
        // A creature walking at the player in a lit room, its passive from its data (§4.7's last
        // table): the barrow spider (Dexterity +3, Stealth 50) and the drow assassin.
        assert!(
            noticing.contains("| Barrow spider (+16) | 2.1% | 25% | 54.2% | 16.5% |"),
            "{noticing}"
        );
        assert!(
            noticing.contains("| Drow assassin (+25) | 0% | 0% | 4.2% | 95.2% |"),
            "{noticing}"
        );
        // The darkling, hostile in one of the two courts it is drawn from, is listed.
        assert!(
            noticing.contains("| Darkling (+19) | 0% | 10.4% | 31.2% | 47.2% |"),
            "{noticing}"
        );
        // Wildlife is not hostile to the player, who notices it with no check: the cat and the
        // panther, sneaky as they are, never come at the player unnoticed.
        assert!(
            !noticing.contains("| Cat (") && !noticing.contains("| Panther ("),
            "{noticing}"
        );
        let stealing = text("stealing.md");
        assert!(stealing.contains("| +0 | 52.8% | 47.2% |"), "{stealing}");
        assert!(stealing.contains("| \u{2212}6 | 22% | 78% |"), "{stealing}");
        // Intimidating: the ladder of degrees, from a little skill to War cry's three.
        let intimidating = text("intimidating.md");
        assert!(
            intimidating.contains("| 0+ | +0 | 1 degree |"),
            "{intimidating}"
        );
        assert!(
            intimidating.contains("| 38+ | +3 | 2 degrees |"),
            "{intimidating}"
        );
        assert!(
            intimidating.contains("| 75+ | +6 | 3 degrees |"),
            "{intimidating}"
        );
        // Searching: the hidden things' chances for an average character, deeper down, and who
        // notices in passing.
        let features = text("search-features.md");
        assert!(
            features.contains("| Secret door | A seam in the wall | 45.8% | over 99% | 19.4% |")
        );
        assert!(
            features.contains("| Alarm trap | A tripwire |"),
            "{features}"
        );
        let depths = text("search-depths.md");
        assert!(
            depths.contains("| the Depths 3 (danger 3) | none (these floors have no doors) |"),
            "{depths}"
        );
        assert!(
            depths.contains("| the Depths 8 (danger 8) | 1 to 2 | 6.9% | 51% | 0% |"),
            "{depths}"
        );
        let races = text("search-races.md");
        assert!(
            races.contains("| Dwarf | What is hidden in stone | — |"),
            "{races}"
        );
        assert!(
            races.contains("| Elf | Everything | more easily (+2) |"),
            "{races}"
        );
        assert!(races.contains(
            "trained in Spot, who notice everything but traps in passing: Ranger, Thief."
        ));
        assert!(
            races.contains("trained in Detect traps, who notice hidden traps in passing: Thief.")
        );
        assert!(
            races.contains("| Kobold | Hidden traps | more easily (+2) |"),
            "{races}"
        );
        let grants = text("skill-grants.md");
        assert!(
            grants
                .contains("| Halfling | Herbalism `1d4+2`, Listen `1d6+4`, Stealth `1d6+4` | - |")
        );
        assert!(
            grants.contains("| Human | one of the class's skills `+2d4+4`, picked at random | - |")
        );
        assert!(grants.contains("| Drow | Spot `1d6+4`, Stealth `1d4+2` | - |"));
        assert!(grants.contains(
            "| Commoner | Athletics `2d4+4`, Handle animal `2d4+4`; one of Alchemy, Jewelcraft, \
             Metalcraft, Woodcraft `2d4+4`, picked at random | Heal `2d4` (15 %), \
             Mining `2d4` (10 %), Survival `2d4` (30 %), Swim `2d4` (20 %) |"
        ));
        let ladder = text("skill-ladder.md");
        assert!(
            ladder.contains("| 0 | `1d2` | 1.5 | `1d3` | 2.0 |"),
            "{ladder}"
        );
        assert!(
            ladder.contains("| 800 | `4d5` | 12.0 | `4d5` | 12.0 |"),
            "{ladder}"
        );
        let rolls = text("skill-rolls.md");
        // Everyone's 2, whatever the class (#2807).
        assert!(
            rolls.contains("Every character gets 2 skill rolls a level"),
            "{rolls}"
        );
        assert!(rolls.contains("| Bard | Bluff, Music |"), "{rolls}");
        assert!(rolls.contains("| Commoner | - |"), "{rolls}");
        assert!(rolls.contains("| Human | 1 |"), "{rolls}");
        assert!(
            rolls.contains("at 14 and one more for every 4 points"),
            "{rolls}"
        );
        assert!(rolls.contains("marks reach 100 rolls at once"), "{rolls}");
        // The stats spelled out above the table (#1574), and the stats apart from the rest.
        assert!(
            text("races.md").contains("**St** Strength, **Dx** Dexterity, **To** Toughness")
                && text("races.md").contains("| Race | St | Dx | To | In | Wi | Pr |\n")
                && text("races.md").contains("| Race | Vision | Starting age |"),
            "{}",
            text("races.md")
        );
        // Adjustments as written in data, dice included.
        assert!(
            text("races.md").contains("| Dwarf | +1 | \u{2212}1 | 1d2+2 | 0 | +1 | \u{2212}2 |\n")
                && text("races.md").contains("| Dwarf | Darkvision | 40–120 |"),
            "{}",
            text("races.md")
        );
        assert!(text("races.md").contains("| Human | 0 | 0 | 0 | 0 | 0 | 0 |\n"));
        assert!(text("races.md").contains("| Human | Normal | 16–35 |"));
        assert!(text("races.md").contains("| Elf | \u{2212}1 | 1d2+1 |"));
        assert!(text("races.md").contains("- **Halfling**: Small, quick"));
        // The races' gifts and flaws beyond their stats, by name; a race with none left out.
        let traits = text("race-traits.md");
        assert!(
            traits.contains("| Lizardfolk | Protection 1 (scales) | \u{2014} |"),
            "{traits}"
        );
        assert!(traits.contains("dazzled from brightness 250: sees 10 cells, to-hit \u{2212}1"));
        assert!(traits.contains("| +4 | eaten unharmed |"), "{traits}");
        assert!(!traits.contains("| Human |"), "{traits}");
        assert!(
            text("classes.md").contains("| Wizard | 0 | 0 | 0 | 2d2+1 | +1 | 0 |"),
            "{}",
            text("classes.md")
        );
        assert!(text("classes.md").contains("| Warrior | 1d3+1 | +1 | 1d3 | 0 | 0 | 0 |"));
        assert!(text("classes.md").contains("- **Merchant**: A trader"));
        // Combat: the races' hit points (a class gives none, #2807), weapons, armour, the
        // rules' odds.
        assert!(text("races.md").contains("| Normal | 16–35 | 5 |"));
        assert!(text("classes.md").contains("| Berserker |"));
        assert!(text("hit-points.md").contains("| Dwarf | 7 | 3 |"));
        assert!(!text("hit-points.md").contains("| Wizard |"));
        let weapons = text("weapons.md");
        let handling = text("weapon-handling.md");
        assert!(
            weapons.contains(
                "| Dagger | 1d4 | 20–24, ×2 | Quick | 4.2 seconds (3.6 to 4.8 seconds by material) |"
            ),
            "{weapons}"
        );
        assert!(
            handling
                .contains("| Dagger | Daggers and knives | main hand or off hand | 5 cells | - |"),
            "{handling}"
        );
        assert!(weapons.contains("| Spear | 1d8 | 22–24, ×3 | Standard |"));
        assert!(
            handling.contains("| Quarterstaff | Staves | main hand (both hands) | - | parry +1 |")
        );
        assert!(weapons.contains("| Short bow | 1d6 | 22–24, ×3 | Standard | 5.4 seconds"));
        assert!(
            handling
                .contains("| Short bow | Bows | missile weapon, shoots | - | needs Strength 10 |")
        );
        assert!(weapons.contains("| Great sword | 2d6 |") && handling.contains("| Great blades |"));
        // Mithril takes the most off a great sword's 1300: 15 %, 1105.
        assert!(weapons.contains("| Great | 7.8 seconds (6.6 to "));
        assert!(weapons.contains("a blow takes 4.2 seconds, a kick 6 seconds."));
        assert!(
            weapons.contains("| Rock | 1d3 |")
                && handling.contains("| Rock | Thrown weapons | missile weapon | 6 cells | - |")
        );
        // Magic items: rarity, bases, affixes with their tiers, and the words of rare names.
        assert!(text("magic-rarity.md").contains("| Rare | 0.5% |"));
        assert!(text("magic-rarity.md").contains("| a prefix and a suffix | 20% |"));
        assert!(text("magic-bases.md").contains("| Long sword | weapons |"));
        let prefixes = text("magic-prefixes.md");
        assert!(prefixes.contains(
            "| Sharp | damage, added to every roll | physical damage | weapons, ammunition | 1: +1 · 6: +1–2"
        ));
        // Speed is exact: the share of the time it takes off.
        assert!(prefixes.contains(
            "| Fleet | you move faster | movement speed | boots | 1: 5–8% less time · 5: 6–9%"
        ));
        assert!(text("magic-suffixes.md").contains("| of the Bear | Strength | strength |"));
        assert!(text("magic-names.md").contains("| Weapons | Bite,"));
        assert!(text("magic-names.md").contains("| Tools | Tooth, Fang, Bite, Jaw, Maw |"));
        // The flat tier roll (docs/design/item-level-40.md §4) and a drop's item level.
        assert!(
            text("magic-rarity.md").contains("drawn evenly among those its item level reaches")
        );
        assert!(text("magic-rarity.md").contains("has the creature's level as its item level"));
        // Unique items: the campaigns', exactly, never the test world's.
        let uniques = text("uniques.md");
        assert!(uniques.contains("| Widowmaker | Stiletto | 12 | of Celerity (8: attacks"));
        assert!(uniques.contains(
            "every hit adds 2d6 poison damage; every hit that leaves its target alive: 1 degree \
             of Poisoned"
        ));
        // A value set by hand (#2001) is marked so in place of a tier.
        assert!(uniques.contains("Mystic (set: +30 to maximum mana, value 30)"));
        assert!(uniques.contains("| its wearer is never Frightened |"));
        assert!(
            uniques.contains("| Mother Sallow |"),
            "who carries Widowmaker"
        );
        assert!(!uniques.contains("Stonebiter"));
        assert!(uniques.contains("| Silverstrike | Long war bow | 40 |"));
        assert!(text("lights.md").contains("| The Radiant, wielded (unique) | 20 cells |"));
        assert!(
            text("lights.md")
                .contains("| Faintly glowing magic item (Radiant, of Light) | 2 cells |")
        );
        assert!(weapons.contains("Bare hands: 1d3"));
        let armour = text("armour.md");
        assert!(
            armour.contains("| Chain mail shirt | body | +2 | Armour | 3 | +4 |"),
            "{armour}"
        );
        assert!(
            armour
                .contains("| Small shield | main hand or off hand | +1 | Shield | - | no limit |")
        );
        assert!(armour.contains("| Great helm | head | - | - | 2 | no limit | - |"));
        assert!(text("piercing.md").ends_with(
            "The crossbow bolt (2), the stiletto (2), and the war hammer (2) pierce armour, each \
             ignoring that much of the Protection of whatever it hits.\n"
        ));
        let stances = text("stances.md");
        assert!(
            stances.contains("| Aggressive | +1 | +2 | \u{2212}3 | - | - | - | - | 125% |"),
            "{stances}"
        );
        assert!(
            stances.contains("| Coward | \u{2212}4 | \u{2212}3 | +4 | - | 125% | 85% | 50% | - |")
        );
        assert!(text("hit-chances.md").contains("| 10 | 75% |"));
        assert!(text("hit-chances.md").contains("| 24 | 4.2% |"));
        assert!(text("hit-chances.md").contains("| 21 | 6.9% |"));
        assert!(
            text("threats.md").contains("| 22–24 | 4.2% | 3.1% | 20 |"),
            "{}",
            text("threats.md")
        );
        assert!(text("threats.md").contains("| 19–24 | 14.6% | 10.9% | 18–20 |"));
        assert!(text("regeneration.md").contains("| 10 | 4 minutes |"));
        assert!(text("regeneration.md").contains("| 3 | 5 minutes and 24 seconds |"));
        assert!(text("regeneration.md").contains("| 25 or more | 1 minute |"));
        assert!(text("mana-regeneration.md").contains("| 10 | 4 minutes |"));
        assert!(text("mana.md").contains("| Elf | 9 | 4 |"));
        assert!(!text("mana.md").contains("| Wizard |"));
        assert!(text("mana-paces.md").contains("| In a sanctuary | three times as fast |"));
        assert!(text("spell-shapes.md").contains("| cone | yes | ×1.6 |"));
        assert!(text("spell-shapes.md").contains("| burst, radius 3 | yes | ×3 |"));
        assert!(
            text("spell-resolutions.md")
                .contains("next to you; may critical, the damage rolled again | ×0.7 |")
        );
        let list = text("spell-list.md");
        assert!(
            list.contains(
                "| burst, area | range 10, radius 2 | 4d6 fire damage; it melts the ice it reaches, and whoever stands on it falls in; it breaks walls | Intelligence 13: 6d6, 16: 8d6, 19: 10d6, 25: 10d6+2; range Willpower 14: 11, 18: 12 | 26 | 1 |"
            ),
            "{list}"
        );
        assert!(text("wands.md").contains("| wand of fireball | Fireball | 11 | 7 | 4d6 to 8d6 |"));
        let learning = text("learning.md");
        assert!(
            learning.contains("| Decipher script | Learning |"),
            "{learning}"
        );
        for row in ["| 0 | 1 |", "| 60 | 10 |", "| 100 | 30 |", "| 150 | 70 |"] {
            assert!(learning.contains(row), "{row}: {learning}");
        }
        let resources = text("resources.md");
        assert!(
            resources.contains(
                "| Rage | 20 | 12 | a point lost every 6 seconds | +3 for a kill, +2 for a critical, +1 \
                 for being hit | ends, and its bar goes, and Raging with it |"
            ),
            "{resources}"
        );
        assert!(resources.contains(
            "| Focus | 10 | full | a point back every 6 seconds, not while resting | - | stays, empty |"
        ));
        assert!(resources.contains(
            "| Stamina | 10 + the Toughness modifier + 1 per 10 levels (at least 5) | full | a point \
             back every 12 seconds | - | stays, empty |"
        ));
        assert!(resources.contains("| +1 for a kill |"));
        let healing = text("healing.md");
        for row in [
            "| Resting (`R`) | twice as fast |",
            "| Bleeding | not at all |",
            "| Poisoned | half as fast |",
            "| Starving | not at all |",
        ] {
            assert!(healing.contains(row), "{row} in {healing}");
        }
        let statuses = text("status-effects.md");
        row_has(
            statuses,
            "| Bleeding | ",
            &[
                "| Costs a hit point every 40 seconds, faster the worse it is; hit points do not \
                 come back; shows on others as \"bleeding\" | ",
                "| Big hits and confirmed criticals; the attacks of 11 creatures; ",
                "| A degree a minute; ended at once by any magical healing, a prayer, the \
                 Heal skill (binds it), ",
            ],
        );
        for row in [
            "half as fast | The attacks of 28 creatures; eating rotten food | A degree every 2 \
             minutes; ended at once by potion of antidote, potion of full healing, ",
            "Strength \u{2212}1, Dexterity \u{2212}1 when strong",
        ] {
            assert!(statuses.contains(row), "{row} in {statuses}");
        }
        assert!(statuses.contains(
            "| Diseased | Hit points come back half as fast | Any disease, once it shows | When \
             the diseases are gone |"
        ));
        // Helpful: a raise, what it keeps you from, and what follows it.
        for row in [
            "| Raging | Strength +2, Toughness +2, Intelligence \u{2212}2; you cannot read, \
             study, or cast spells; Exhausted follows it; shows on others as \"raging\" | Holding \
             Rage | When rage ends (the Resources page) |",
            "| Exhausted | Strength \u{2212}1 | The end of Raging | After 2 minutes and 30 seconds |",
        ] {
            assert!(statuses.contains(row), "{row} in {statuses}");
        }
        // Who causes it: the creatures, a row each, the status named on its first.
        let causes = text("status-causes.md");
        for row in [
            "| Elder troll | claws | 20% | 2 degrees, unless a Toughness check against 22 is made |",
            "| Forest troll | claws | 20% | 1 degree, unless a Toughness check against 18 is made |",
            "| Giant leech | sucker | 12% | 1 degree, unless a Toughness check against 15 is made |",
            "| Barrow spider | bite | 10% | 1 degree, unless a Toughness check against 15 is made |",
            "| Giant centipede | bite | 10% | 1 degree, unless a Toughness check against 15 is made |",
            // A hold's check (#2581): the grab slipped, after its grip.
            "| Giant leech | sucker | 12% | grip 10, unless a Dexterity check against 15 is made |",
        ] {
            assert!(causes.contains(row), "{row} in {causes}");
        }
        // Each rider status's check (#2581): its stat and its difficulty by level.
        let checks = text("rider-checks.md");
        assert!(
            checks.contains("| Staggered | Strength (+1 every 6 levels) | 16 | 20 | 25 |"),
            "{checks}"
        );
        let diseases = text("diseases.md");
        row_has(
            diseases,
            "| Filth fever | ",
            &[
                "the giant rat's bite (1%)",
                "| Toughness, 54.2% | 1d3 days | Every day | 1d3 Dexterity, 1d3 Toughness | Two checks \
                 won in a row | no | Half as fast |",
            ],
        );
        row_has(
            diseases,
            "| Marsh ague | ",
            &["crossing marsh or swamp (4% an hour)"],
        );
        row_has(
            diseases,
            "| Grave rot | ",
            &["the zombie's fist (3%)", "eating rotten food |"],
        );
        row_has(
            diseases,
            "| Mummy rot | ",
            &[
                "mummy's fist (20%)",
                "| Toughness, 31.2% | 1d3 days | Every 3 days | 1d4 Toughness | Never by itself | no |",
            ],
        );
        row_has(
            diseases,
            "| Burrowing worms | ",
            &[
                "wormhost's fist (25%)",
                "| Toughness, 25% | 1 day | Every day | 1d4 Toughness, 1d3 Intelligence, 2d6 hit \
                 points | Two checks won in a row | yes |",
            ],
        );
        assert!(diseases.contains("| Never by itself | yes |"));
        assert!(diseases.contains("| Brain fever | — | Willpower, 54.2% |"));
        assert!(healing.contains("| Diseased with marsh ague | a quarter as fast |"));
        // The races' potentials have their own table.
        assert!(!text("races.md").contains("otential"));
        let horoscope = text("horoscope.md");
        assert!(
            horoscope.contains("| 3 | Manticore | +1 | 0 | +1 | 0 | 0 | \u{2212}1 |"),
            "{horoscope}"
        );
        assert!(
            horoscope.contains("| Fire | 0 | 0 | 0 | 0 | 0 | +1 |"),
            "{horoscope}"
        );
        assert!(
            horoscope.contains("began in 1321, 1381, and 1441"),
            "{horoscope}"
        );
        assert!(
            horoscope.contains("| 1 | Wood Salamander | 1321, 1381, 1441 |"),
            "{horoscope}"
        );
        assert!(
            horoscope.contains("| 4 | Metal Unicorn | 1324, 1384, 1444 |"),
            "{horoscope}"
        );
        assert!(
            horoscope.contains("| 60 | Water Barghest | 1380, 1440, 1500 |"),
            "{horoscope}"
        );
        assert_eq!(horoscope.matches(" Salamander | 1").count(), 5);
        // The signs' gifts with their exact rules, and the lucky days with their odds by race.
        let animals = text("horoscope-animals.md");
        assert!(
            animals.contains("| 1 | Salamander | **Brisk**: speed +5 %<br>**Slip away**"),
            "{animals}"
        );
        assert!(animals.contains("**Slight** (flaw)"), "{animals}");
        // A gift two animals share (Little loved: the Manticore's and the Barghest's) is anchored
        // once, in the first row, and the later row links to it (#2588).
        let raw = generate(&content);
        let animals = &(raw.iter())
            .find(|(n, _)| n == "horoscope-animals.md")
            .expect("file")
            .1;
        assert_eq!(
            animals.matches("id=\"talent-little-loved\"").count(),
            1,
            "{animals}"
        );
        let barghest = (animals.lines())
            .find(|l| l.contains("| Barghest |"))
            .expect("the Barghest's row");
        assert!(
            barghest.contains("[Little loved](") && barghest.contains("#talent-little-loved)"),
            "{barghest}"
        );
        // The sign-limited picks, by sign in the Great Race's order, the elements after.
        let picks = text("horoscope-talents.md");
        assert!(
            picks.contains(
                "| Hydra | Another head | level 9, to be born in the year of the Hydra |"
            ),
            "{picks}"
        );
        assert!(
            picks.find("| Barghest |") < picks.find("| Wood-born |"),
            "{picks}"
        );
        let lucky = text("horoscope-lucky.md");
        assert!(
            lucky.contains("| Metal Manticore | 3 | the Iron Scourge |"),
            "{lucky}"
        );
        assert!(
            lucky.contains(
                "| Human | 16 to 35 | the Deep One (1415); the Gate Warden (1428); \
                            the Iron Scourge (1419) | 212 |"
            ),
            "{lucky}"
        );
        // Starting kits, items as named, with how they are kept and when they come.
        let kits = text("class-kits.md");
        assert!(
            kits.contains(
                "| Commoner | a club (wielded); 2 turnips; a loaf of bread; 12 copper coins |"
            ),
            "{kits}"
        );
        assert!(
            kits.contains("a dagger (wielded, with Twin Blades); a stiletto (with Duelist)"),
            "{kits}"
        );
        assert!(
            kits.contains("a gold ring (on left hand, magic or rare)"),
            "{kits}"
        );
        assert!(
            text("race-kits.md")
                .contains("| Elf | a hardwood long war bow (readied); 20 arrows (quivered); ")
        );
        // Every class is listed, in order, with its objects.
        let classes = text("item-classes.md");
        assert!(
            classes.contains("| Melee weapons | Battle axes, "),
            "{classes}"
        );
        assert!(
            classes.contains(
                "| Food | Angelica roots, apples, food rations, handfuls of berries, handfuls of \
                 hazelnuts, loaves of bread, mushrooms, strips of dried meat, turnips, wafers of \
                 waybread, corpses |"
            ),
            "{classes}"
        );
        let at = |row: &str| classes.find(row).unwrap_or_else(|| panic!("{row}"));
        assert!(at("| Melee weapons |") < at("| Gems | Gems |"));
        assert!(at("| Gems | Gems |") < at("| Miscellaneous | Boulders, lutes"));
        assert!(text("creatures.md").contains("| Giant rat | `r` | Vermin | hostile | up close |"));
        assert!(text("creature-carries.md").contains("| Giant rat | - | - |"));
        assert!(text("creatures.md").contains("| Deer | `d` | Wildlife | neutral | never |"));
        assert!(text("creatures.md").contains("shoots from afar"));
        // Monsters fight the player alone but for the story feuds and the arena's rats (#612).
        row_has(text("factions.md"), "| Kobolds | ", &["you, warren rats |"]);
        row_has(text("factions.md"), "| Demons | ", &["you, devils |"]);
        assert!(text("factions.md").contains("| Wildlife | nobody |"));
        assert!(text("factions.md").contains("| Cultists | you | no |"));
        assert!(
            text("weather.md").contains("| Rainmoon | 20% | 30% | 35% | 15% |"),
            "{}",
            text("weather.md")
        );
        assert!(text("weather-effects.md").contains("| Clear | 100% | 100% | 100% | none |"));
        assert!(text("weather-effects.md").contains("| 2 cells |"));
        assert!(text("overworld-sight.md").contains("| Day, in heavy rain | 5 cells |"));
        assert!(
            text("overworld-sight.md")
                .contains("| Night, a full moon high in the sky, overcast | 3 cells |")
        );
        // Lights go by what the player sees: the terrain, the carrier, the lantern, the crystal.
        row_has(
            text("lights.md"),
            "| Torch carried by ",
            &[
                "a balor",
                "a burning skull",
                "a kobold",
                "a nightmare",
                " | 6 cells |",
            ],
        );
        for row in [
            "| Torch stand, wall torch | 7 cells |",
            "| Your lantern | 5 cells |",
            "| Light crystal (red) | 7 cells |",
            "| Faint rune | 4 cells | UV only",
        ] {
            assert!(text("lights.md").contains(row), "{row}");
        }
        let scenarios = text("scenarios.md");
        // The playable campaign only: the test world leaves the player wiki.
        assert!(scenarios.contains("| The Ascmearc | 08:00, 11 Darkening, Year 1444 |"));
        assert!(!scenarios.contains("| Showcase"), "{scenarios}");
        // Only the start a release's New run starts: the dev scenarios are left out.
        assert!(!scenarios.contains("| Cēaptūn |"), "{scenarios}");
        let places = text("overworld-places.md");
        for row in [
            "| Beorggeat | (12, 28) | Grægweall | Mountain pass | — | — |",
            "| Fennmynster | (70, 48) | Micelfenn | Dungeon entrance | Fennmynster 1 | until a quest reveals it |",
            "| Ūtgang | (103, 17) | Ascdūn | Cave mouth | Ūtgang 1 | until you climb out of it |",
        ] {
            assert!(places.contains(row), "{row}\n{places}");
        }
        // The map: 60 rows of 120 cells, the hidden ways in drawn (the wiki tells the truth),
        // and its key; the regions in the order they match.
        let map = text("overworld-map.md");
        assert!(map.contains("**The Ascmearc**, 120 by 60 cells"), "{map}");
        let rows: Vec<&str> = (map
            .split("```text\n")
            .nth(1)
            .and_then(|m| m.split("```").next()))
        .expect("a code block")
        .lines()
        .collect();
        assert_eq!(rows.len(), 60);
        assert!(rows.iter().all(|r| r.chars().count() == 120));
        assert!(map.contains("| Mountain pass |"), "{map}");
        let regions = text("overworld-regions.md");
        assert!(regions.contains("| Cēapdenu |"), "{regions}");
        assert!(!regions.contains("Wildlands"), "{regions}");
        // Hunger: the states by nutrition, each race's need, food, and corpses (what eating them
        // does is a table of its own).
        let states = text("hunger-states.md");
        assert!(
            states.contains("| Hungry | 720 to 1439 | 36 hours |"),
            "{states}"
        );
        assert!(states.contains("| Not hungry | 1440 to 3999 | (you start here) |"));
        assert!(text("hunger-races.md").contains("| Halfling | ×1.25 | 1800 |"));
        assert!(text("food.md").contains("| Food ration | 1500 | 25 hours | 4 | 500 g |"));
        // How long food keeps, exactly.
        assert!(text("food.md").contains("| 30 days | 60 days |"));
        assert!(text("food.md").contains("| 5 days | 10 days |"));
        assert!(text("corpses.md").contains("| Kobold corpse | Small | 25 kg | 400 |"));
        assert!(text("corpses.md").contains("| 8 hours | 36 hours |"));
        assert!(!text("objects.md").contains("corpse"));
        assert!(!text("corpses.md").contains("terrible"));
    }
}
