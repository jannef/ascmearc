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
//! `pub(super) fn table(content: &Content) -> String`; `util` holds the helpers two or more of
//! them share. [`generate`] is the one registration list: a line per generated file, in order.

mod abilities;
mod actions;
mod alignment;
mod allies;
mod altars;
mod animated;
mod background;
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

/// The generated files: name and text, in a fixed order.
///
/// This is the one registration list. A new table is its own function in the module of its
/// topic (a new module for a new topic) plus one line here, next to its topic: never at the end.
fn generate(content: &Content) -> Vec<(String, String)> {
    let tables: &[(&str, Table)] = &[
        ("install.md", install::install),
        ("calendar.md", calendar::months),
        ("actions.md", actions::action_costs),
        ("speeds.md", actions::speeds),
        ("swim-rules.md", swimming::swim_rules),
        ("swim-odds.md", swimming::swim_odds),
        ("terrain-local.md", terrain::local_terrain),
        ("terrain-overworld.md", terrain::overworld_terrain),
        ("webs.md", terrain::webs),
        ("fire-burnable.md", fire::burnable),
        ("fire-harm.md", fire::harm),
        ("overworld-sight.md", sight::overworld_sight_table),
        ("overworld-places.md", overworld::locations),
        ("overworld-map.md", overworld::map),
        ("overworld-regions.md", overworld::regions),
        ("encounter-rates.md", encounters::rates),
        ("encounter-checks.md", encounters::checks),
        ("encounter-odds.md", encounters::odds),
        ("encounter-ladders.md", encounters::ladders),
        ("encounter-positions.md", encounters::positions),
        ("encounter-tables-ascmearc.md", encounters::ascmearc_tables),
        ("moons.md", moons::moons),
        ("weather.md", weather::weather_chances),
        ("weather-effects.md", weather::weather_effects),
        ("temperature.md", temperature::temperatures),
        ("temperature-weather.md", temperature::temperature_weather),
        ("freezing.md", temperature::freezing),
        ("ice.md", temperature::ice_thickness),
        ("ice-growth.md", temperature::ice_growth),
        ("vision.md", vision::vision),
        ("lights.md", vision::lights),
        ("creatures.md", creatures::creatures),
        ("creature-carries.md", creatures::creature_carries),
        ("factions.md", creatures::factions),
        ("creature-tags.md", creatures::creature_tags),
        ("gear-condition.md", gear_condition::gear_condition),
        ("gear-item-level.md", gear_condition::gear_item_level),
        ("creature-drops.md", drops::creature_drops),
        ("drops-by-tag.md", drops::tag_drops),
        ("creature-stats.md", creatures::creature_stats),
        ("creature-levels.md", creatures::creature_levels),
        ("creature-defences.md", creatures::creature_defences),
        ("creature-attacks.md", creatures::creature_attacks),
        ("creature-throws.md", creatures::creature_throws),
        ("creature-summons.md", creatures::creature_summons),
        ("creature-splits.md", creatures::creature_splits),
        ("creature-breaths.md", creatures::creature_breaths),
        ("creature-gazes.md", creatures::creature_gazes),
        ("creature-bursts.md", creatures::creature_bursts),
        ("creature-thieves.md", creatures::creature_thieves),
        ("creature-blinks.md", creatures::creature_blinks),
        ("creature-spinners.md", creatures::creature_spinners),
        ("creature-disarmers.md", creatures::creature_disarmers),
        ("creature-unseen.md", creatures::creature_unseen),
        ("creature-signs.md", creatures::creature_signs),
        ("creature-spells.md", creatures::creature_spells),
        ("creature-auras.md", creatures::creature_auras),
        ("creature-surprise.md", creatures::creature_surprise),
        ("creature-senses.md", creatures::creature_senses),
        ("creature-size.md", creatures::creature_size),
        ("creature-grades.md", creatures::creature_grades),
        ("creature-grade-words.md", creatures::creature_grade_words),
        ("animated-tiers.md", animated::animated_tiers),
        ("animated-numbers.md", animated::animated_numbers),
        ("animated-bodies.md", animated::animated_bodies),
        ("animated-families.md", animated::animated_families),
        ("animated-groups.md", animated::animated_groups),
        ("animated-loot.md", animated::animated_loot),
        ("animated-parts.md", animated::animated_parts),
        ("mimic-bands.md", mimics::mimic_bands),
        ("dungeons.md", dungeons::dungeons),
        ("dungeon-floors.md", dungeons::dungeon_floors),
        ("dungeon-towers.md", dungeons::towers),
        ("dungeon-endless.md", dungeons::endless_branches),
        ("layer-bosses.md", dungeons::layer_bosses),
        ("danger-weights.md", dungeons::danger_weights),
        ("creature-rarities.md", dungeons::creature_rarities),
        ("neutral-weight.md", dungeons::neutral_weight),
        ("draw-odds.md", dungeons::draw_odds),
        ("dread-draws.md", dungeons::dread_draws),
        ("dialogue.md", dialogue::dialogue),
        ("rumoured-ways.md", dialogue::rumoured_ways),
        ("quests.md", dialogue::quests),
        ("guild-ranks.md", guild::guild_ranks),
        ("guild-draws.md", guild::guild_draws),
        ("services.md", services::services),
        ("towns.md", services::towns),
        ("footsteps.md", terrain::footsteps),
        ("noises.md", hearing::noises),
        ("sound-travel.md", hearing::sound_travel),
        ("muffling.md", hearing::muffling),
        ("objects.md", objects::objects),
        ("item-classes.md", objects::item_classes),
        ("shops.md", objects::shops),
        ("restock.md", objects::restock),
        ("shop-levels.md", objects::shop_levels),
        ("magic-worth.md", objects::magic_worth),
        ("equipment.md", objects::equipment),
        ("materials.md", materials::materials),
        ("material-arms.md", materials::material_arms),
        ("material-wear.md", materials::material_wear),
        ("material-work.md", materials::material_work),
        ("material-finds.md", materials::material_finds),
        ("material-odds.md", materials::material_odds),
        ("material-tribes.md", materials::material_tribes),
        ("construction.md", materials::construction),
        ("variants.md", materials::variants),
        ("fighting-metals.md", materials::fighting_metals),
        ("pieces.md", materials::pieces),
        ("gems.md", gems::gems),
        ("gem-sizes.md", gems::sizes),
        ("gem-cuts.md", gems::cuts),
        ("ornaments.md", gems::ornaments),
        ("pack.md", objects::pack),
        ("scenarios.md", scenarios::scenarios),
        ("stats.md", character::stats),
        ("stat-modifiers.md", character::stat_modifiers),
        ("stat-uses.md", character::stat_uses),
        ("potentials.md", character::potentials),
        ("race-growth.md", character::growth),
        ("stat-training.md", stats::stat_training),
        ("stat-losses.md", stats::stat_losses),
        ("stat-prices.md", stats::stat_prices),
        ("stat-odds.md", stats::stat_odds),
        ("stat-pace.md", stats::stat_pace),
        ("drain-attacks.md", stats::drain_attacks),
        ("genders.md", character::genders),
        ("races.md", character::races),
        ("race-traits.md", character::race_traits),
        ("classes.md", character::classes),
        ("classes-glance.md", class_guide::glance),
        ("class-card.md", class_guide::cards),
        ("class-limits.md", character::class_limits),
        ("faiths.md", faiths::faiths),
        ("race-faiths.md", faiths::race_faiths),
        ("horoscope.md", character::horoscope),
        ("horoscope-animals.md", horoscope::animals),
        ("horoscope-elements.md", horoscope::elements),
        ("horoscope-flavour.md", horoscope::flavour),
        ("horoscope-seasons.md", horoscope::seasons),
        ("horoscope-lucky.md", horoscope::lucky),
        ("horoscope-talents.md", horoscope::talents),
        ("background-tiers.md", background::tiers),
        ("background-points.md", background::points),
        ("background-parents.md", background::parents),
        ("background-birth.md", background::birth),
        ("background-childhood.md", background::childhood),
        ("background-youth.md", background::youth),
        ("background-trial.md", background::trial),
        ("background-fortune.md", background::fortune),
        ("background-leaving.md", background::leaving),
        ("background-companion.md", background::companion),
        ("background-road.md", background::road),
        ("class-kits.md", kits::class_kits),
        ("race-kits.md", kits::race_kits),
        ("alignment-bands.md", alignment::alignment_bands),
        ("alignment-start.md", alignment::alignment_start),
        ("alignment-deeds.md", alignment::alignment_deeds),
        ("alignment-quests.md", alignment::alignment_quests),
        ("alignment-gifts.md", alignment::alignment_gifts),
        ("alignment-shops.md", alignment::alignment_shops),
        ("talents-creation.md", talents::creation),
        ("talents-origins.md", talents::talents_origins),
        ("talents-body.md", talents::talents_body),
        ("talents-fighting.md", talents::talents_fighting),
        ("talents-exploring.md", talents::talents_exploring),
        ("talents-mind.md", talents::talents_mind),
        ("talents-racial.md", talents::racial),
        ("talents-heirlooms.md", talents::heirlooms),
        ("crafts-trades.md", talents::trades),
        ("talents-by-system.md", talents::by_system),
        ("class-levels.md", talents::class_levels),
        ("prayer-price.md", prayer::prayer_price),
        ("prayer-strain.md", prayer::prayer_strain),
        ("prayer-wrath.md", prayer::prayer_wrath),
        ("divine-wrath.md", outcomes::divine_wrath),
        ("prayer-uses.md", prayer::prayer_uses),
        ("prayer-favour.md", prayer::prayer_favour),
        ("prayer-rites.md", prayer::prayer_rites),
        ("rite-price.md", prayer::rite_price),
        ("piety-bands.md", piety::piety_bands),
        ("piety-deeds-goodly.md", piety::piety_deeds_goodly),
        ("piety-deeds-wicked.md", piety::piety_deeds_wicked),
        ("piety-deeds-faiths.md", piety::piety_deeds_faiths),
        ("piety-kills.md", piety::piety_kills),
        ("piety-start.md", piety::piety_start),
        ("piety-worship.md", piety::piety_worship),
        ("offences.md", offerings::offences),
        ("offerings.md", offerings::offerings),
        ("offerings-rates.md", offerings::offerings_rates),
        ("fletching.md", skills::fletching),
        ("crafting-groups.md", crafting::crafting_groups),
        ("crafting-work.md", crafting::crafting_work),
        ("salvage.md", crafting::salvage),
        ("crystal-colours.md", crystals::crystal_colours),
        ("crystal-rules.md", crystals::crystal_rules),
        ("recipes-enchanting.md", enchanting::recipes_enchanting),
        ("enchanting-seals.md", enchanting::enchanting_seals),
        ("recipes-jewelcraft.md", recipes::recipes_jewelcraft),
        ("recipes-metalcraft.md", recipes::recipes_metalcraft),
        ("recipes-woodcraft.md", recipes::recipes_woodcraft),
        ("crafting-grades.md", recipes::crafting_grades),
        ("recipes-finer.md", recipes::recipes_finer),
        ("gem-cutting.md", recipes::gem_cutting),
        ("recipes-alchemy.md", recipes::brews),
        ("gem-setting.md", recipes::gem_setting),
        ("foraging.md", skills::foraging),
        ("skills.md", skills::skills),
        ("skill-benefits.md", skills::skill_benefits),
        ("skill-resist.md", skills::skill_resist),
        ("skill-grants.md", skills::skill_grants),
        ("skill-ladder.md", skills::skill_ladder),
        ("skill-rolls.md", skills::skill_rolls),
        ("slipping-past.md", skills::slipping_past),
        ("stealing.md", skills::stealing),
        ("feinting.md", skills::feinting),
        ("intimidating.md", skills::intimidating),
        ("heal-targets.md", skills::heal_targets),
        ("abilities.md", abilities::abilities),
        ("songs.md", abilities::songs),
        ("song-music.md", abilities::song_music),
        ("song-odds.md", abilities::song_odds),
        ("weapons.md", combat::weapons),
        ("weapon-handling.md", combat::weapon_handling),
        ("finesse-weapons.md", combat::finesse_weapons),
        ("light-weapons.md", combat::light_weapons),
        ("launchers.md", combat::launchers),
        ("shot-distance.md", combat::shot_distance),
        ("ammunition.md", combat::ammunition),
        ("armour.md", combat::armour),
        ("piercing.md", combat::piercing),
        ("protection.md", combat::protection),
        ("damage-types.md", damage::damage_types),
        ("damage-weapons.md", damage::weapon_kinds),
        ("damage-armour.md", damage::armour_kinds),
        ("damage-elements.md", damage::elements),
        ("stances.md", combat::stances),
        ("to-hit.md", combat::to_hit),
        ("hit-chances.md", combat::hit_chances),
        ("threats.md", combat::threats),
        ("surprise-rules.md", surprise::surprise_rules),
        ("surprise-ladders.md", surprise::surprise_ladders),
        ("surprise-check.md", surprise::initiative_odds),
        ("surprise-vitals.md", surprise::no_vitals),
        ("hit-points.md", combat::hit_points),
        ("health.md", combat::health),
        ("regeneration.md", combat::regeneration),
        ("healing.md", healing::healing),
        ("status-effects.md", healing::status_effects),
        ("status-causes.md", healing::status_causes),
        ("diseases.md", healing::diseases),
        ("disease-checks.md", healing::disease_checks),
        ("mana.md", mana::races_and_classes),
        ("mana-regeneration.md", mana::regeneration),
        ("mana-paces.md", mana::paces),
        ("spell-shapes.md", spells::shapes),
        ("spell-resolutions.md", spells::resolutions),
        ("spell-list.md", spells::list),
        ("spell-ranks.md", spells::ranks),
        ("spell-types.md", spells::types),
        ("spell-ruin.md", spells::ruin),
        ("class-spells.md", spells::class_spells),
        ("spell-armour.md", spells::armour),
        ("wands.md", spells::wands),
        ("rods.md", spells::rods),
        ("spell-glow.md", spells::glow),
        ("ally-rules.md", allies::rules),
        ("summon-spells.md", allies::summon_spells),
        ("rise-spells.md", allies::rise_spells),
        ("charm-spells.md", allies::charm_spells),
        ("companion-starts.md", companions::starts),
        ("companion-growth.md", companions::growth),
        ("companion-rules.md", companions::rules),
        ("companion-taming.md", companions::taming),
        ("familiar-starts.md", familiars::starts),
        ("familiar-growth.md", familiars::growth),
        ("familiar-rules.md", familiars::rules),
        ("schools.md", schools::schools),
        ("caster-style-benefits.md", schools::caster_style_benefits),
        (
            "caster-style-abilities.md",
            weapon_abilities::caster_style_abilities,
        ),
        ("learning.md", learning::curve),
        ("study-chances.md", learning::chances),
        ("study-crumble.md", learning::crumble),
        ("study-times.md", learning::times),
        ("deepening.md", learning::deepening),
        ("study-affinities.md", learning::affinities),
        ("mishaps.md", learning::mishaps),
        ("miscast-chances.md", miscast::chances),
        ("miscast-table.md", miscast::table),
        ("resources.md", resources::resources),
        ("exploit-ladder.md", resources::exploit_ladder),
        ("experience-levels.md", experience::experience_levels),
        ("experience-factors.md", experience::experience_factors),
        ("experience-discovery.md", experience::experience_discovery),
        ("experience-zd.md", experience::experience_zero_difference),
        ("experience-scaling.md", experience::experience_scaling),
        ("experience-example.md", experience::experience_example),
        ("experience-creatures.md", experience::experience_creatures),
        ("burden.md", burden::burden_levels),
        ("burden-races.md", burden::burden_races),
        ("burden-examples.md", burden::burden_examples),
        ("doors.md", doors::doors),
        ("door-pieces.md", doors::door_pieces),
        ("keys.md", doors::keys),
        ("lock-picking.md", doors::lock_picking),
        ("chest-bands.md", chests::chest_bands),
        ("chest-descriptions.md", chests::chest_descriptions),
        ("chest-breaking.md", chests::chest_breaking),
        ("chest-loot.md", chests::chest_loot),
        ("chest-odds.md", chests::chest_odds),
        ("chest-places.md", chests::chest_places),
        ("hunger-states.md", hunger::hunger_states),
        ("hunger-facts.md", hunger::hunger_facts),
        ("hunger-races.md", hunger::hunger_races),
        ("food.md", hunger::food),
        ("corpses.md", hunger::corpses),
        ("corpse-effects.md", hunger::corpse_effects),
        ("craving.md", craving::craving),
        ("oaths.md", oaths::oaths),
        ("profane-corpses.md", profane::profane_corpses),
        ("profane-gifts.md", profane::profane_gifts),
        ("digging.md", digging::digging),
        ("digging-strength.md", digging::digging_strength),
        ("mining-walls.md", mining::mining_walls),
        ("mining-finds.md", mining::mining_finds),
        ("mining-veins.md", mining::mining_veins),
        ("mining-dungeons.md", mining::mining_dungeons),
        ("special-rooms.md", rooms::special_rooms),
        ("branch-odds.md", rooms::branch_odds),
        ("teeming-dens.md", rooms::teeming_dens),
        ("altar-outcomes.md", outcomes::altar_outcomes),
        ("altar-places.md", altars::altar_places),
        ("heresy-road.md", altars::heresy_road),
        ("altar-shares.md", outcomes::altar_shares),
        ("temper-odds.md", temper::temper_odds),
        ("temper-grades.md", temper::temper_grades),
        ("spring-outcomes.md", outcomes::spring_outcomes),
        ("risings.md", rooms::risings),
        ("magic-rarity.md", magic::magic_rarity),
        ("loot-sources.md", loot_sources::loot_sources),
        ("loot-odds.md", loot_sources::loot_odds),
        ("purses.md", purses::purses),
        ("floor-purses.md", purses::floor_purses),
        ("magic-bases.md", magic::magic_bases),
        ("magic-prefixes.md", magic::prefixes),
        ("magic-suffixes.md", magic::suffixes),
        ("magic-banes.md", magic::banes),
        ("magic-names.md", magic::rare_names),
        ("magic-systems.md", magic::systems),
        ("uniques.md", uniques::uniques),
        ("scrolls.md", scrolls::scrolls),
        ("decipher-chances.md", scrolls::decipher_chances),
        ("potions.md", potions::potions),
        ("herbs.md", herbs::herbs),
        ("gathering.md", herbs::gathering),
        ("potion-gambles.md", outcomes::gamble_outcomes),
        ("weapon-skills.md", weapon_skills::skills),
        ("weapon-marks.md", weapon_skills::marks),
        ("target-dummies.md", weapon_skills::dummies),
        ("weapon-benefits.md", weapon_skills::benefits),
        ("weapon-abilities.md", weapon_abilities::weapon_abilities),
        ("styles.md", weapon_skills::styles),
        ("style-benefits.md", weapon_skills::style_benefits),
        ("style-abilities.md", weapon_abilities::style_abilities),
        ("search-features.md", searching::search_features),
        ("search-depths.md", searching::search_depths),
        ("search-races.md", searching::search_races),
        ("traps.md", traps::traps),
        ("trap-damage.md", traps::by_danger),
        ("trap-avoid.md", traps::avoiding),
        ("trap-disarm.md", traps::disarming),
        ("rigs.md", traps::rigs),
    ];
    let mut files: Vec<(String, String)> = tables
        .iter()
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
        assert!(text("tiers").contains("| Uncommon | 12% | 64% | 0.96 | +1 to +3 | yes |"));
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
            "| Cave bat | 2000 (3 seconds) | 8 cells, Darkvision | 3 | silent |",
        );
        has("creature-size.md", "| Cave bat | 500 g | Small |");
        has(
            "creature-senses.md",
            "| Deer | 1300 (4.6 seconds) | 12 cells, Normal | 2 | 50 |",
        );
        // The companion's nose and the growth table through the rules.
        has(
            "creature-senses.md",
            "| Hound | 1200 (5 seconds) | 10 cells, Low-light | 20 | 40 |",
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
        // Hearing: loudness where made and how far you hear it, how sound fades, what muffles.
        has(
            "noises.md",
            "| Your step onto normal ground | footsteps | 60 | 5 cells (3 diagonally) |",
        );
        has(
            "noises.md",
            "| An alarm trap going off | a bell ring | 300 | 29 cells (20 diagonally) |",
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
            potions.contains("| shatters into Sleep (rung 0): radius 1, Drowsy 2; range 6 |"),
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
        // Fighting styles: their configurations, ranks, and the classes' starting ones.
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
            benefits.contains("| 1 | - | −3 | −7 |")
                && benefits.contains("| 9 | +2 | none | none |")
        );
        assert!(
            benefits.contains("| 8 | +6 | +1 roll | 15% less |"),
            "{benefits}"
        );
        assert!(text("classes.md").contains("| Twin Blades 1 or Duelist 1 |"));
        // Weapon abilities: the weapon skills' and the styles' apart, exactly.
        let weapon = text("weapon-abilities.md");
        assert!(
            weapon.contains(
                "| Deep cut | Daggers and knives, Short blades, Long blades, Great blades | 5 |"
            ),
            "{weapon}"
        );
        assert!(!weapon.contains("| Rend |"));
        let style = text("style-abilities.md");
        assert!(
            style.contains("| Rend | Twin Blades | 4 | triggered |"),
            "{style}"
        );
        assert!(style.contains("| Pinned on the one you struck, 1d3 degrees (one roll) |"));
        assert!(style.contains("Staggered on your attacker, 1 degree"));
        // The caster styles are the schools page's (where a spell is cast from).
        assert!(!style.contains("Spell guard") && !styles.contains("Sniper"));
        let casters = text("caster-style-benefits.md");
        assert!(
            casters.contains("| 5 | +2 | +2 | 1 wider | +1 cell |")
                && casters.contains("| 4 | +2 | - | - | +1 |"),
            "{casters}"
        );
        let caster_abilities = text("caster-style-abilities.md");
        assert!(
            caster_abilities.contains("| Spell guard | Battle caster | 4 | triggered |")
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
             magic missile, wand of scorching ray, wand of sleep, wand of web, wand of shatter, wand of bind, wand of fireball, \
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
                "| Long war bow | 1d8+2 | 22–24 | ×3 | 14 | 15 cells | Brittle arrows, arrows, flaming arrows | 6 \
                 seconds |"
            ),
            "{launchers}"
        );
        assert!(
            launchers.contains("| 12 seconds (reloading) |"),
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
        // Stepping past a known trap: 55% at dodge 0, 10% a point, from 15% to 90%.
        let avoid = text("trap-avoid.md");
        assert!(
            avoid.contains("| \u{2212}4 or less | 15% | Dexterity 3 or less |"),
            "{avoid}"
        );
        assert!(
            avoid.contains("| +0 | 55% | Dexterity 10 or 11 |"),
            "{avoid}"
        );
        assert!(
            avoid.contains("| +2 | 75% | Dexterity 14 or 15; Dexterity 10 with Tumble 40 |"),
            "{avoid}"
        );
        assert!(
            avoid.contains(
                "| +4 or more | 90% | Dexterity 18 or more; Dexterity 10 with Tumble 80 |"
            ),
            "{avoid}"
        );
        // Disarming: an arrow trap (14) at Dexterity 10 is 66 of 144 rolls, set off by 36 (a
        // natural 9 or less); at Dexterity 14 (+2) 89 and 21; with Disable device 100 (+8 more)
        // all but a natural 2 or 3, and never set off.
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
                "| Tumble | passive | Rolling, diving, and twisting out of harm's way. | a Dodge \
                 bonus to Defence | dodging an attack or a known trap (40%) |"
            ),
            "{skills}"
        );
        assert!(skills.contains("| Swim | read by rules |"));
        assert_eq!(skills.matches("\n| ").count(), 1 + 34, "{skills}");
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
        assert_eq!(benefit("100", "Bluff: feint's difficulty"), "+8");
        assert_eq!(benefit("100", "Concentration: mana pool"), "+5 mana");
        assert_eq!(benefit("100", "Decipher script: reading scrolls"), "+8");
        assert_eq!(benefit("100", "Sneak attack: sneak attack dice"), "5d6");
        assert_eq!(benefit("100", "Negotiation: prices"), "20% better");
        assert_eq!(benefit("100", "Decipher script: learning"), "30");
        assert_eq!(benefit("100", "Swim: wading's extra cost"), "\u{2212}60%");
        assert_eq!(benefit("100", "Tumble: Dodge"), "+5");
        assert_eq!(benefit("200", "Appraise: identifying, each hour"), "20%");
        assert_eq!(
            benefit("200", "Balance: rough ground's extra cost"),
            "\u{2212}100%"
        );
        assert_eq!(benefit("200", "Bluff: feint's difficulty"), "+12");
        assert_eq!(benefit("200", "Decipher script: reading scrolls"), "+12");
        assert_eq!(benefit("200", "Sneak attack: sneak attack dice"), "7d6");
        assert_eq!(benefit("200", "Tumble: Dodge"), "+9");
        // Treating oneself: the difficulty and odds of each ailment.
        let heal = text("heal-targets.md");
        assert!(
            heal.contains("| Bleeding (1 degree) | 8 | 85.4% | 99.3% | it stops |"),
            "{heal}"
        );
        assert!(heal.contains("| Grave rot | 15 |"), "{heal}");
        // Stealing: the odds by the thief's edge, a contest of even dice.
        let slipping = text("slipping-past.md");
        assert!(slipping.contains("for 60 turns at most"), "{slipping}");
        assert!(slipping.contains("| +0 | 52.8% | 47.2% |"), "{slipping}");
        let stealing = text("stealing.md");
        assert!(stealing.contains("| +0 | 52.8% | 47.2% |"), "{stealing}");
        assert!(
            stealing.contains("| \u{2212}6 | 22.1% | 77.9% |"),
            "{stealing}"
        );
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
            depths.contains("| the Depths 8 (danger 8) | 1 to 2 | 6.9% | 51% | 0.69% |"),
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
        assert!(
            grants.contains("| Drow | Spot `1d6+4`, Stealth `1d4+2` | Sneak attack `2d4` (40 %) |")
        );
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
        assert!(rolls.contains("| Bard | 4 | Bluff, Music |"), "{rolls}");
        assert!(rolls.contains("| Commoner | 2 | - |"), "{rolls}");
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
        // Combat: race and class hit points, weapons, armour, the rules' odds.
        assert!(text("races.md").contains("| Normal | 16–35 | 4 |"));
        assert!(
            text("classes.md").contains("| Berserker |") && text("classes.md").contains(" 8 |")
        );
        assert!(text("hit-points.md").contains("| Dwarf | 6 |"));
        assert!(text("hit-points.md").contains("| Wizard | 0 |"));
        let weapons = text("weapons.md");
        let handling = text("weapon-handling.md");
        assert!(
            weapons.contains("| Dagger | 1d4 | 20–24 | ×2 | 6 seconds |"),
            "{weapons}"
        );
        assert!(
            handling
                .contains("| Dagger | Daggers and knives | main hand or off hand | 5 cells | - |"),
            "{handling}"
        );
        assert!(weapons.contains("| Spear | 1d8 | 22–24 | ×3 |"));
        assert!(
            handling.contains("| Quarterstaff | Staves | main hand (both hands) | - | parry +1 |")
        );
        assert!(weapons.contains("| Short bow | 1d6 | 22–24 | ×3 | - |"));
        assert!(
            handling
                .contains("| Short bow | Bows | missile weapon, shoots | - | needs Strength 10 |")
        );
        assert!(weapons.contains("| Great sword | 2d6 |") && handling.contains("| Great blades |"));
        assert!(weapons.contains("| 7.2 seconds |"));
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
        assert!(text("mana.md").contains("| Wizard | 12 |"));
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
            "| Elder troll | claws | 20% | 2 degrees |",
            "| Forest troll | claws | 20% | 1 degree |",
            "| Giant leech | sucker | 12% | 1 degree |",
            "| Barrow spider | bite | 10% | 1 degree |",
            "| Giant centipede | bite | 10% | 1 degree |",
        ] {
            assert!(causes.contains(row), "{row} in {causes}");
        }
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
            animals.contains("| 1 | Salamander | **Fleet-footed**: speed +5 %<br>**Slip away**"),
            "{animals}"
        );
        assert!(animals.contains("**Slight** (flaw)"), "{animals}");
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
            "| Wall torch | 7 cells |",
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
