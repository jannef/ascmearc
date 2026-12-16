//! Text and JSON dumps of the simulation for developers and agents.
//!
//! Every layer except [`Layer::Truth`], [`Layer::Actors`], and [`Layer::Rooms`] is built from
//! [`World::perception`] only, so dumps cannot leak information the player does not have.
//! `Truth`, `Actors`, and `Rooms` read ground truth and are dev-only.

use crate::ability::Aim;
use crate::action::{letter, position_text};
use crate::blood::{self, Stain};
use crate::content::{Content, GiftKind, GiftTier, SpecialRoom, WeaponSkillId};
use crate::equipment;
use crate::geom::Pos;
use crate::hunger::Hunger;
use crate::ice::Ice;
use crate::light::Area;
use crate::noise::{PerceivedSound, SoundKind, Volume};
use crate::object::{Stack, format_weight};
use crate::perception::{BelowView, CellView, PerceivedLight, PerceptionView};
use crate::stats::Stat;
use crate::text::article;
use crate::weather::Weather;
use crate::world::{Cause, LevelState, World};
use serde_json::{Value, json};
use std::fmt::Write;
use std::str::FromStr;

mod abilities;
mod actors;
mod character;
mod items;
mod json;
mod kept;
mod known;
mod layer;
mod map;
mod progress;
mod quests;
mod spells;
mod story;
mod truth;
mod weapons;

pub use json::{json, json_in};
pub use layer::{Layer, parse_layers};
pub use map::{blood_digit, ice_char, light_digit, sound_char};

use abilities::*;
use actors::*;
use character::*;
use items::*;
use kept::*;
use known::*;
use layer::*;
use map::*;
use progress::*;
use quests::*;
use spells::*;
use story::*;
use truth::*;
use weapons::*;

/// Renders one layer as rows of text with trailing spaces trimmed, the logged words in English.
pub fn layer_rows(world: &World, layer: Layer) -> Vec<String> {
    layer_rows_in(world, layer, "en")
}

/// [`layer_rows`] with the words core logs said in the language `code` (`--lang`; English for
/// what it lacks): the quest log's objectives and status.
pub fn layer_rows_in(world: &World, layer: Layer, code: &str) -> Vec<String> {
    match layer {
        Layer::Truth => [
            spawn_header(world),
            encounter_header(world),
            truth_rows(world),
            chest_rows(world),
            crate::world::rigged_rows(world),
            statue_rows(world),
            grave_rows(world),
            leaving_rows(world),
            zone_rows(world),
            pit_rows(world),
        ]
        .concat(),
        Layer::Actors => [spawn_header(world), actor_rows(world), rising_rows(world)].concat(),
        Layer::Progress => progress_rows(world),
        Layer::Rooms => room_rows(world),
        Layer::Ice => ice_rows(world),
        Layer::Inventory => inventory_rows(&world.perception()),
        Layer::Equipment => equipment_rows(&world.perception()),
        Layer::Stats => stat_rows(&world.perception()),
        Layer::Skills => skill_rows(&world.perception()),
        Layer::WeaponSkills => weapon_skill_rows(&world.perception()),
        Layer::Attacks => attack_rows(&world.perception()),
        Layer::Talents => talent_rows(&world.perception()),
        Layer::Abilities => ability_rows(&world.perception()),
        Layer::Recipes => recipe_rows(&world.perception()),
        Layer::Spells => spell_rows(&world.perception()),
        Layer::Traps => trap_rows(&world.perception()),
        Layer::Ground => ground_rows(&world.perception()),
        Layer::Fire => fire_rows(&world.perception()),
        Layer::Locations => location_rows(&world.perception()),
        Layer::Quests => quest_rows(&world.perception(), code),
        Layer::Messages => (recent_messages(world, code).iter())
            .map(crate::messages::Message::display)
            .collect(),
        Layer::Story => story_rows(world),
        Layer::Companion => kept_rows(&world.perception(), Kept::Companion),
        Layer::Familiar => kept_rows(&world.perception(), Kept::Familiar),
        _ => {
            let view = world.perception();
            rows(view.level, view.focus(), |p| {
                perceived_glyph(&view, layer, p)
            })
        }
    }
}

/// One-line summary used as the dump header; under the open sky it names the weather (and the
/// weather coming, `then rain`, for a Weather-wise player; `snowing` while it snows, and the snow
/// on open ground, `snow 120mm`), and it has the temperature where the
/// player is (and `dazzled` while strong light dazzles them, `averted` while they avert their
/// eyes from a gaze).
fn summary(world: &World) -> String {
    let view = world.perception();
    // Spelled as in the JSON dump (`heavy_rain`).
    let spelled = |w: Weather| serde_json::to_value(w).ok()?.as_str().map(str::to_string);
    // While it snows, `snowing`; with snow on the ground, its depth (`snow 120mm`).
    let snowing = if view.snows() { " snowing" } else { "" };
    let pack = (view.snow_pack().filter(|&mm| mm > 0))
        .map(|mm| format!(" snow {mm}mm"))
        .unwrap_or_default();
    let weather = (view.weather())
        .and_then(spelled)
        .map(|w| format!(" weather {w}{snowing}{pack}"))
        .unwrap_or_default();
    let temperature = view.temperature();
    let (hp, max) = view.own_hp();
    let (mp, max_mp) = view.own_mana();
    // The shield beside the hit points, as the status bar shows it.
    let shield = view
        .own_shield()
        .map_or(String::new(), |s| format!(" shield {s}"));
    // The resources the player holds, as the status bar shows them.
    let resources: String = (view.own_resources().iter())
        .map(|r| {
            let id = &view.content().resource(r.resource).id;
            format!(" {id} {}/{}", r.value, r.max)
        })
        .collect();
    // How the run ended: by death, or by an ending (its row's id); else the ending offered here.
    let dead = match (world.death(), world.ending(), view.departure()) {
        (Some(_), ..) => " dead".to_string(),
        (None, Some(e), _) => format!(" ended {}", e.id),
        (None, None, Some(e)) => format!(" departure {}", e.id),
        (None, None, None) => String::new(),
    };
    // As the status bar shows it: only when it is not Not hungry.
    let hunger = (view.own_hunger())
        .filter(|h| *h != Hunger::NotHungry)
        .map_or(String::new(), |h| format!(" hunger {}", h.id()));
    let dazzled = if view.dazzled() { " dazzled" } else { "" };
    // Averted eyes (`world/creatures/avert.rs`), as the status bar shows them.
    let averted = if view.averted() { " averted" } else { "" };
    // The allies with the player: on the level or in the retinue.
    let allies = match view.allies_with() {
        0 => String::new(),
        n => format!(" allies {n}"),
    };
    // An overworld encounter to answer.
    let encounter = view.encounter().map_or(String::new(), |e| {
        let choices: Vec<&str> = e.choices.iter().map(|c| c.id()).collect();
        let name = crate::messages::english_arg(world.content(), &e.name, "bare");
        format!(" encounter pending: {name} ({})", choices.join(", "))
    });
    format!(
        "turn {} time {} level {} viewer {} hp {hp}/{max}{shield} mp {mp}/{max_mp}{resources}{dead}{hunger}{dazzled}{averted}{allies}{encounter}{weather} \
         temperature {temperature} hash {:016x}",
        world.turn(),
        world.time(),
        view.level_id(),
        view.viewer(),
        world.state_hash()
    )
}

/// Plain-text dump: a header line, then each requested layer under a `== name ==` heading.
/// Dev-only layers are headed like `== truth (DEV ONLY: ground truth) ==`.
pub fn ascii(world: &World, layers: &[Layer]) -> String {
    ascii_in(world, layers, "en")
}

/// [`ascii`] with the logged words in the language `code` ([`layer_rows_in`]).
pub fn ascii_in(world: &World, layers: &[Layer], code: &str) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "{}", summary(world));
    for &layer in layers {
        let note = if layer.is_dev_only() {
            " (DEV ONLY: ground truth)"
        } else {
            ""
        };
        let _ = writeln!(out, "== {}{note} ==", layer.name());
        for row in layer_rows_in(world, layer, code) {
            let _ = writeln!(out, "{row}");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::{Action, parse_actions};

    /// Walks north out of the start room and through the first door, then along the corridor.
    const SHOWCASE_RUN: &str = "move:N move:N move:N move:N move:N move:N move:E move:E";

    fn showcase() -> World {
        let content = crate::test_support::builtin();
        World::new(content, "showcase", None).expect("world")
    }

    fn run(world: &mut World, actions: &str) {
        for action in parse_actions(actions).expect("actions") {
            world.apply(&action);
        }
    }

    /// A dump with its state hash redacted, for the insta snapshots: the hash covers every
    /// field of the state and changes with any content or rules change, so leaving it in would
    /// churn the snapshots on every feature (determinism is `replay.rs`'s tests' job).
    fn snapshot(world: &World, layers: &[Layer]) -> String {
        let text = ascii(world, layers);
        let (header, rest) = text.split_once('\n').expect("a header line");
        let (before, hash) = header.rsplit_once(" hash ").expect("a hash in the header");
        assert_eq!(hash.len(), 16, "{header}");
        format!("{before} hash [redacted]\n{rest}")
    }

    /// The player's row says what their body weighs (`crate::body`), not their type's weight.
    #[test]
    fn the_players_row_shows_their_bodys_mass() {
        let spec = "dwarf,warrior".parse().expect("a character");
        let content = crate::test_support::builtin();
        let world =
            World::with_character(content.clone(), "showcase", None, Some(&spec)).expect("world");
        let me = world.state().player();
        let mass = crate::body::of(&content, world.character().expect("a character"), &me.stats);
        let row = (actors::actor_rows(&world).into_iter())
            .find(|r| r.contains("player"))
            .expect("the player's row");
        let want = format!("(base {} +", crate::object::format_weight(mass));
        assert!(row.contains(&want), "{want} not in {row}");
    }

    #[test]
    fn parses_layer_lists() {
        assert_eq!(
            parse_layers("view, fov,truth"),
            Ok(vec![Layer::View, Layer::Fov, Layer::Truth])
        );
        assert_eq!(parse_layers("light"), Ok(vec![Layer::Light]));
        assert!(parse_layers("view,lights").is_err());
    }

    #[test]
    fn view_hides_unseen_actors_that_truth_shows() {
        let world = showcase();
        let view = layer_rows(&world, Layer::View).join("\n");
        let truth = layer_rows(&world, Layer::Truth).join("\n");
        assert!(truth.contains('r') || truth.contains('k'));
        assert_eq!(view.matches('@').count(), 1);
        assert!(view.chars().filter(|c| *c != '\n').all(|c| c != 'k'));
    }

    #[test]
    fn json_has_documented_fields() {
        let mut world = showcase();
        world.apply(&Action::Wait);
        let value = json(&world, &[Layer::View, Layer::Fov], true);
        assert_eq!(value["turn"], 1);
        assert_eq!(value["time"]["text"], "1444-11-11 08:00:06");
        assert_eq!(value["time"]["month_name"], "Darkening");
        assert_eq!(value["level"], "hub");
        assert_eq!(value["layers"]["fov"].as_array().map(Vec::len), Some(21));
        assert!(value["layers"].get("memory").is_none());
        assert_eq!(value["state"]["turn"], 1);
        assert!(value["room"].is_null(), "not in a special room");
        assert!(value["shop"].is_null(), "not in a shop");
        assert!(value["seen_actors"][0]["kind"] == "player");
        // The player's character, and their own scores by stat id; nothing else about stats.
        assert_eq!(
            value["character"],
            json!({ "name": "Tamsin", "race": "human", "class": "thief", "age": 34,
                    "born": { "year": 1410, "month": 5, "day": 29 },
                    "sign": { "animal": "basilisk", "element": "water" } })
        );
        assert_eq!(
            value["stats"],
            json!({ "strength": 10, "dexterity": 13, "toughness": 10, "intelligence": 11,
                    "willpower": 12, "presence": 9 })
        );
        // Their own trained skills by skill id, with their values: no marks, nothing untrained.
        assert_eq!(
            value["skills"],
            json!({ "bluff": 11, "detect_traps": 17, "disable_device": 22, "dodging": 29, "escape_artist": 6, "listen": 7, "negotiation": 8, "open_lock": 17, "search": 6, "spot": 20, "steal": 12, "stealth": 15 })
        );
        assert!(json(&world, &[], false).get("state").is_none());
    }

    #[test]
    fn skills_show_the_players_trained_skills_only() {
        let content = crate::test_support::builtin();
        let world = showcase();
        assert_eq!(
            layer_rows(&world, Layer::Skills),
            [
                "Bluff 11",
                "Detect traps 17",
                "Disable device 22",
                "Dodging 29",
                "Escape artist 6",
                "Listen 7",
                "Negotiation 8",
                "Open lock 17",
                "Search 6",
                "Spot 20",
                "Steal 12",
                "Stealth 15",
            ]
        );
        assert_eq!(
            parse_layers("skills,stats"),
            Ok(vec![Layer::Skills, Layer::Stats])
        );
        assert!(!Layer::Skills.is_dev_only());
        // A creature's skills show only in the dev layer: the arena's shaman's.
        let arena = World::new(content, "arena", None).expect("world");
        let actors = layer_rows(&arena, Layer::Actors);
        let shaman = actors.iter().find(|a| a.contains(" kobold_shaman at "));
        assert!(
            shaman.is_some_and(|s| s.ends_with(
                "; skills concentration 20 (0 1d2), spellcraft 25 (0 1d2); unaware of player; \
                 resists fire 25"
            )),
            "{actors:#?}"
        );
        let text = ascii(&arena, &[Layer::Skills, Layer::View]);
        assert!(
            !text.contains("spellcraft") && !text.contains("Spellcraft"),
            "{text}"
        );
    }

    #[test]
    fn showcase_snapshots() {
        let mut world = showcase();
        let layers = [Layer::View, Layer::Fov];
        insta::assert_snapshot!("showcase_start", snapshot(&world, &layers));
        run(&mut world, &SHOWCASE_RUN[..SHOWCASE_RUN.len() / 2]);
        insta::assert_snapshot!("showcase_mid", snapshot(&world, &layers));
        let mut world = showcase();
        run(&mut world, SHOWCASE_RUN);
        insta::assert_snapshot!(
            "showcase_end",
            snapshot(&world, &[Layer::View, Layer::Memory])
        );
    }

    #[test]
    fn stats_show_the_players_scores_and_actors_show_everyones() {
        let mut world = showcase();
        // Everyone starts faithless (#2810): the faith's rows come with one taken up.
        assert!(
            !(layer_rows(&world, Layer::Stats).iter()).any(|r| r.starts_with("Faith")),
            "no faith row"
        );
        run(&mut world, "profess:mynster");
        assert_eq!(
            layer_rows(&world, Layer::Stats),
            [
                "Name Tamsin",
                "Race Human",
                "Class Thief",
                "Age 34",
                "Born 29 Greenleaf 1410",
                "Sign Water Basilisk",
                "Strength 10",
                "Dexterity 13",
                "Toughness 10",
                "Intelligence 11",
                "Willpower 12",
                "Presence 9",
                "Alignment Callous",
                "Faith the Mynster",
                "Standing heard"
            ]
        );
        let actors = layer_rows(&world, Layer::Actors);
        // Every actor's stats, then its trained skills with their marks and the ladder's die.
        assert!(
            actors[0].contains(
                "stats St 10/24 Dx 13/26 To 10/26 In 11/24 Wi 12/26 Pr 9/24; skills bluff 11 (0 1d2), detect_traps 17 (0 1d2), disable_device 22 (0 1d2), dodging 29 (0 1d2), escape_artist 6 (0 1d2), listen 7 (0 1d2), negotiation 8 (0 1d2), open_lock 17 (0 1d2), search 6 (0 1d2), spot 20 (0 1d2), steal 12 (0 1d2), stealth 15 (0 1d2); \
                 nutrition 3600 (not_hungry)"
            ),
            "{}",
            actors[0]
        );
        let kobold = actors.iter().find(|a| a.contains(" kobold at "));
        assert!(
            kobold
                .is_some_and(|k| k
                    .ends_with("St 9/9 Dx 13/13 To 6/6 In 10/10 Wi 9/9 Pr 8/8; unaware of player")),
            "{actors:#?}"
        );
        assert!(Layer::Actors.is_dev_only() && !Layer::Stats.is_dev_only());
    }

    #[test]
    fn weapon_skills_show_the_players_values_and_progress_and_actors_show_everyones() {
        // The showcase thief: daggers 20, thrown 10, and light armour 10 from the class, and (the
        // seed's pick) Duelist 10. With nothing in their hands and in no martial stance they fight in no
        // style.
        let mut world = showcase();
        let rows = layer_rows(&world, Layer::WeaponSkills);
        assert_eq!(
            rows,
            [
                "Daggers and knives 20 (0%)",
                "Thrown weapons 10 (0%)",
                "Light armour 10 (0%)",
                "Duelist 10 (0%)"
            ]
        );
        let actors = layer_rows(&world, Layer::Actors);
        assert!(
            actors[0].contains(
                "; weapon skills daggers 20 (marks 0), thrown 10 (marks 0), light_armour 10 \
                 (marks 0), duelist 10 (marks 0); stats"
            ),
            "{}",
            actors[0]
        );
        let kobold = actors.iter().find(|a| a.contains(" kobold at "));
        assert!(kobold.is_some_and(|k| k.contains("weapon skills spears 10 (marks 0)")));
        // Marks show as a share of the most, 255 (#3358).
        let content = world.content().clone();
        let table = content.weapon_skills();
        let daggers = table.id("daggers").expect("daggers");
        let mut state = world.state().clone();
        let me = state.actors.get_mut(&world.player_id()).expect("player");
        me.weapon_skills.add_marks(daggers, 102);
        world = World::from_state(content.clone(), state).expect("valid");
        assert_eq!(
            layer_rows(&world, Layer::WeaponSkills)[0],
            "Daggers and knives 20 (40%)"
        );
        let value = json(&world, &[], false);
        assert_eq!(value["weapon_skills"]["daggers"]["value"], 20);
        assert_eq!(value["weapon_skills"]["daggers"]["progress"], 40);
        assert!(value["weapon_skills"]["bows"].is_null(), "not held");
        assert_eq!(value["weapon_skills"]["duelist"]["value"], 10);
        assert_eq!(value["styles_in_use"], json!([]));
        assert!(!Layer::WeaponSkills.is_dev_only());
    }

    /// The showcase thief: the class's skills used as actions (Bluff's, throwing their voice at a
    /// cell; Disable device's, disarming a
    /// trap, Open lock's, picking a lock, and Steal's, stealing, each in a direction, greyed
    /// with nothing beside the player to use them on, #1327; Listen's left out away from a
    /// closed door; Disable device's rigging, #3125), the shield bash, which needs a shield in hand; first their birth sign's
    /// stare (a Basilisk).
    #[test]
    fn abilities_show_what_the_player_can_do_and_why_not() {
        let world = showcase();
        assert_eq!(
            layer_rows(&world, Layer::Abilities),
            [
                "Transfixing stare (sign): a cell",
                "Pray (faith): you have no god yet",
                "Throw your voice (skill): a cell",
                "Disarm a trap (skill): no known trap beside you",
                "Pick lock (skill): no lock beside you",
                "Steal (skill): no one beside you to rob",
                "Rig a trap (skill): a rig and a direction",
                "Salvage (skill): an item you carry",
                "Shield bash (weapon skill): you hold no shield",
            ]
        );
    }

    /// The JSON dump gives each ability's id, source, aim, and why not.
    #[test]
    fn the_json_dump_gives_each_abilitys_id_source_aim_and_why_not() {
        let value = json(&showcase(), &[], false);
        assert_eq!(
            value["abilities"][7],
            json!({"id": "salvage", "source": "skill", "aim": "an item you carry",
                   "unavailable": null})
        );
        assert_eq!(
            value["abilities"][8],
            json!({"id": "shield_bash", "source": "weapon_skill", "aim": "a direction",
                   "unavailable": "no_shield"})
        );
        assert_eq!(
            value["abilities"][3],
            json!({"id": "disarm", "source": "skill", "aim": "a direction",
                   "unavailable": "no_target:trap"})
        );
        assert_eq!(
            value["abilities"][4],
            json!({"id": "pick_lock", "source": "skill", "aim": "a direction",
                   "unavailable": "no_target:lock"})
        );
        assert_eq!(value["abilities"][0]["aim"], "a cell");
        assert_eq!(
            value["abilities"][5],
            json!({"id": "steal", "source": "skill", "aim": "a direction",
                   "unavailable": "no_target:mark"})
        );
    }

    /// Below the hall's door (put there, three cells north of the start): Pick lock may be
    /// used, in a direction, and Listen, every thief being trained in it (the thief design
    /// §4.4).
    #[test]
    fn below_a_door_pick_lock_and_listen_may_be_used() {
        let mut world = showcase();
        let at = world.state().player().pos;
        crate::test_support::stand_at(&mut world, crate::geom::Pos::new(at.x, at.y - 3));
        run(&mut world, "wait");
        let rows = layer_rows(&world, Layer::Abilities);
        assert_eq!(rows[4], "Listen at a door (skill): a direction");
        assert_eq!(rows[5], "Pick lock (skill): a direction");
    }

    /// A small shield in hand (wished for) with no foe beside: there is nobody to bash.
    #[test]
    fn a_shield_in_hand_with_no_foe_beside_has_nobody_to_bash() {
        let mut world = showcase();
        run(&mut world, "wish:small_shield");
        let shield = world
            .content()
            .object_id("small_shield")
            .expect("a small shield");
        let at = (world.state().player().inventory.iter())
            .position(|s| s.object == shield)
            .expect("the shield");
        let letter = char::from(b'a' + at as u8);
        run(&mut world, &format!("equip:off_hand:{letter}"));
        let rows = layer_rows(&world, Layer::Abilities);
        assert_eq!(rows[8], "Shield bash (weapon skill): no foe within reach");
        assert_eq!(
            json(&world, &[], false)["abilities"][8]["unavailable"],
            "no_target:foe"
        );
    }

    #[test]
    fn the_abilities_layer_is_not_dev_only() {
        assert!(!Layer::Abilities.is_dev_only());
    }

    #[test]
    fn light_digits_are_tenths_of_full_light() {
        let light = |rgb: [u16; 3], uv: u16| PerceivedLight {
            rgb,
            uv,
            darkvision: false,
            dist2: 0,
        };
        assert_eq!(light_digit(light([0, 0, 0], 0)), '0');
        assert_eq!(light_digit(light([25, 25, 25], 0)), '0');
        assert_eq!(light_digit(light([26, 26, 26], 0)), '1');
        assert_eq!(light_digit(light([128, 128, 128], 0)), '5');
        assert_eq!(light_digit(light([255, 255, 255], 0)), '9');
        assert_eq!(light_digit(light([900, 900, 900], 0)), '9');
        assert_eq!(
            light_digit(light([0, 0, 0], 128)),
            '5',
            "perceived UV counts"
        );
    }

    #[test]
    fn light_layer_shows_visible_cells_only() {
        let world = showcase();
        insta::assert_snapshot!("showcase_light", snapshot(&world, &[Layer::Light]));
        let rows = layer_rows(&world, Layer::Light);
        let fov = layer_rows(&world, Layer::Fov);
        for (light, fov) in rows.iter().zip(&fov) {
            assert_eq!(light.len(), fov.len());
            for (l, f) in light.chars().zip(fov.chars()) {
                assert_eq!(l.is_ascii_digit(), f == '*');
            }
        }
    }

    /// On a chunked level a map layer prints focus (`docs/design/continuous-world.md` §6.1): the
    /// 3 × 3 chunks around the player's, headed by its window, not the world-sized level.
    #[test]
    fn a_map_layer_on_a_chunked_level_prints_the_focus_window() {
        use crate::chunk::{CHUNK, Chunk};
        let anchor = Chunk::new(14, 27);
        let chunks: Vec<Chunk> = (-1..=1)
            .flat_map(|dy| (-1..=1).map(move |dx| Chunk::new(anchor.x + dx, anchor.y + dy)))
            .collect();
        let level = crate::test_support::chunked_world(&chunks);
        let o = anchor.origin();
        let w = crate::test_support::on_chunked_world(level, Pos::new(o.x + 60, o.y + 60));
        let rows = layer_rows(&w, Layer::Memory);
        let (min, max) = (Chunk::new(13, 26).origin(), Chunk::new(16, 29).origin());
        let window = format!("window {min} to {}", Pos::new(max.x - 1, max.y - 1));
        assert_eq!(rows[0], window);
        assert_eq!(rows.len(), 1 + 3 * CHUNK as usize);
        assert!(rows.iter().all(|r| r.chars().count() <= 3 * CHUNK as usize));
    }
}
